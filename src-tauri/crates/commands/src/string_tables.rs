use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    encode_string_table_key_renames, encode_string_table_updates, inspect_string_tables,
    read_string_table_state_files, EncodedStringTableUpdates, StringTableInspection,
    STRING_TABLE_FILE_IDENTITIES,
};
use domain::{
    CapabilityEntry, CapabilityStatus, CommandError, ManagedProjectResourceDescriptor,
    StringTableValuePatch, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const STRING_TABLES_IMPORT_ID: &str = "project-string-tables";
pub(super) const STRING_TABLES_FORMAT: &str = "string-tables-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedStringTables {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: StringTableInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedStringTableEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: StringTableInspection,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: STRING_TABLES_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_string_tables,
        restore: restore_registered_string_tables,
    }
}

fn prepare_registered_string_tables(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_string_tables(working_copy_root, assets_root, operation_id)?;
    let complete = resource.inspection.project.complete;
    let present = resource.inspection.project.documents.len();
    let missing = resource.inspection.project.missing_file_names.len();
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: STRING_TABLES_FORMAT.into(),
            status: if complete {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if complete {
                "六种语言的桌面与 iPad 字符串表已进入受控工作副本".into()
            } else {
                format!(
                    "字符串表库存不完整：已接管 {present} 个文件，缺少 {missing} 个；缺失目标禁止编辑和自动部署"
                )
            },
        }],
        warnings: (!complete)
            .then(|| {
                ValidationIssue::warning(
                    "STRING_TABLES_INCOMPLETE",
                    format!("字符串表缺少 {missing} 个固定语言/设备文件"),
                )
            })
            .into_iter()
            .collect(),
    })
}

fn restore_registered_string_tables(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_string_tables(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_string_tables(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedStringTables, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_string_tables(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(STRING_TABLES_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_string_table_state_files(&source_assets_root, &source.contract)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_string_tables(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "字符串表进入受控工作副本时文件库存、领域值或字节身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedStringTables {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn restore_string_tables(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedStringTables, CommandError> {
    let inspection = inspect_string_tables(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_string_tables(&saved_working_copy_path)?;
    }
    Ok(ImportedStringTables {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn verify_imported_string_tables(
    imported: &ImportedStringTables,
) -> Result<StringTableInspection, CommandError> {
    let actual = inspect_string_tables(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "字符串表工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_string_table_edit(
    working_copy_root: &Path,
    imported: &ImportedStringTables,
    operation_id: &str,
    updates: &[StringTableValuePatch],
) -> Result<MaterializedStringTableEdit, CommandError> {
    let current = verify_imported_string_tables(imported)?;
    let encoded =
        encode_string_table_updates(&imported.working_copy_path, &current.contract, updates)?;
    materialize_encoded_string_table_edit(
        working_copy_root,
        imported,
        operation_id,
        current,
        encoded,
    )
}

pub(super) fn materialize_string_table_key_renames(
    working_copy_root: &Path,
    imported: &ImportedStringTables,
    operation_id: &str,
    renames: &BTreeMap<String, String>,
) -> Result<MaterializedStringTableEdit, CommandError> {
    let current = verify_imported_string_tables(imported)?;
    let encoded = encode_string_table_key_renames(
        &imported.working_copy_path,
        &current.contract,
        renames,
    )?;
    materialize_encoded_string_table_edit(
        working_copy_root,
        imported,
        operation_id,
        current,
        encoded,
    )
}

fn materialize_encoded_string_table_edit(
    working_copy_root: &Path,
    imported: &ImportedStringTables,
    operation_id: &str,
    current: StringTableInspection,
    encoded: EncodedStringTableUpdates,
) -> Result<MaterializedStringTableEdit, CommandError> {
    if encoded.changed_files.is_empty() {
        return Ok(MaterializedStringTableEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: current,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(STRING_TABLES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for state in &encoded.changed_files {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let inspection = inspect_string_tables(transaction.staging_root())?;
    if inspection != encoded.inspection {
        return Err(working_copy_error(
            "字符串表派生工作副本与确定性改写结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedStringTableEdit {
        working_copy_path,
        inspection,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedStringTables {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let present_file_names = self.inspection.contract.file_names();
        let exportable = !present_file_names.is_empty();
        let file_names = if exportable {
            present_file_names
        } else {
            STRING_TABLE_FILE_IDENTITIES
                .iter()
                .map(|identity| identity.file_name.to_owned())
                .collect()
        };
        ManagedProjectResourceDescriptor {
            resource_id: STRING_TABLES_IMPORT_ID.into(),
            import_id: STRING_TABLES_IMPORT_ID.into(),
            kind: "string-tables".into(),
            format: STRING_TABLES_FORMAT.into(),
            file_names,
            exportable,
            export_blocked_reason: (!exportable)
                .then(|| "当前工程没有任何固定字符串表，不能导出空目录".into()),
            export_blocked_reason_key: (!exportable).then(|| "string-tables.export.empty".into()),
        }
    }

    fn session_state(&self) -> ManagedResourceSessionState {
        ManagedResourceSessionState {
            descriptor: self.descriptor(),
            source_path: self.source_assets_root.clone(),
            working_copy_path: self.working_copy_path.clone(),
            saved_working_copy_path: self.saved_working_copy_path.clone(),
        }
    }

    fn is_dirty(&self) -> bool {
        self.working_copy_path != self.saved_working_copy_path
    }

    fn checkpoint(&mut self) {
        self.saved_working_copy_path = self.working_copy_path.clone();
    }

    fn deployment_blocker(&self) -> Option<String> {
        (!self.inspection.contract.is_empty() && !self.inspection.project.complete).then(|| {
            "字符串表固定库存不完整；为避免部署出语言/设备缺口，必须补齐 12 个文件后再部署".into()
        })
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported_string_tables(self)?;
        Ok(if actual.project.complete {
            let entry_count: usize = actual
                .project
                .documents
                .iter()
                .map(|document| document.entries.len())
                .sum();
            ValidationIssue::info(
                "STRING_TABLES_VALID",
                format!(
                    "12 个字符串表、{entry_count} 个精确 key/value、plist 方言与 SHA-256 已通过复检"
                ),
            )
        } else {
            ValidationIssue::warning(
                "STRING_TABLES_INCOMPLETE",
                format!(
                    "字符串表缺少 {} 个固定文件；现有文件可显式导出，但编辑缺失目标与自动部署均被阻断",
                    actual.project.missing_file_names.len()
                ),
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_string_table_state_files(&self.working_copy_path, &self.inspection.contract).map(
            |files| {
                files
                    .into_iter()
                    .map(|state| ManagedResourceStateFile {
                        relative_path: state.relative_path,
                        bytes: state.bytes,
                    })
                    .collect()
            },
        )
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_string_tables(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的字符串表与受控工作副本不一致",
            ));
        }
        Ok(())
    }

    fn export(
        &self,
        target: &Path,
        transaction_root: &Path,
        operation_id: &str,
    ) -> Result<ManagedResourceExportReceipt, CommandError> {
        if self.inspection.contract.is_empty() {
            return Err(CommandError::new(
                "EXPORT_BLOCKED",
                "当前工程没有任何固定字符串表，不能导出空目录",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "多语言字符串表",
                backup_issue_code: "STRING_TABLES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_string_tables(root)?;
                if staged != self.inspection {
                    return Err(export_error("字符串表导出暂存内容与受控工作副本不一致"));
                }
                Ok(())
            },
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn canonical_assets_root(assets_root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_STRING_TABLES",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_STRING_TABLES",
            "WC2 assets 根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_STRING_TABLES",
            format!("无法规范化 WC2 assets 目录：{error}"),
            true,
        )
    })
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn deployment_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOYMENT_VERIFICATION_FAILED", message, false)
}

fn export_error(message: impl Into<String>) -> CommandError {
    CommandError::new("EXPORT_VERIFICATION_FAILED", message, false)
}
