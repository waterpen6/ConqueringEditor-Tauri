use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_conquest_country_select_style_update, generate_conquest_display_order_update,
    generate_conquest_global_rules_update,
    inspect_conquest_list, read_verified_conquest_list_files, CONQUEST_LIST_FILE,
};
use domain::{
    CanonicalConquestCountrySelectStyle, CanonicalConquestListProject, CanonicalScenarioGlobalRules, CapabilityEntry,
    CapabilityStatus, CommandError, ManagedProjectResourceDescriptor, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const CONQUEST_LIST_IMPORT_ID: &str = "project-conquest-list";
pub(super) const CONQUEST_LIST_FORMAT: &str = "conquest-list-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedConquestList {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) project: CanonicalConquestListProject,
}

pub(super) struct MaterializedConquestListEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) project: CanonicalConquestListProject,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: CONQUEST_LIST_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_conquest_list,
        restore: restore_registered_conquest_list,
    }
}

fn prepare_registered_conquest_list(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_conquest_list(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    let entry_count = resource.project.entries.len();
    let opaque_entry_count = resource.project.opaque_entry_count;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: CONQUEST_LIST_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                format!(
                    "conquestlist.xml 的 {entry_count} 个征服条目已进入独立受控工作副本；另保留 {opaque_entry_count} 个不透明条目"
                )
            } else {
                "当前工程没有 conquestlist.xml；编辑器不会隐式创建征服清单".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered_conquest_list(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_conquest_list(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_conquest_list(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedConquestList, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_conquest_list(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(CONQUEST_LIST_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for (relative_path, bytes) in
        read_verified_conquest_list_files(&source_assets_root, &source)?
    {
        write_atomic(&transaction.staging_root().join(relative_path), &bytes)?;
    }
    let copied = inspect_conquest_list(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "征服列表进入受控工作副本时领域值或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedConquestList {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        project: source,
    })
}

fn restore_conquest_list(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedConquestList, CommandError> {
    let project = inspect_conquest_list(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_conquest_list(&saved_working_copy_path)?;
    }
    Ok(ImportedConquestList {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        project,
    })
}

pub(super) fn verify_imported_conquest_list(
    imported: &ImportedConquestList,
) -> Result<CanonicalConquestListProject, CommandError> {
    let actual = inspect_conquest_list(&imported.working_copy_path)?;
    if actual != imported.project {
        return Err(working_copy_error(
            "征服列表工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_conquest_global_rules_edit(
    working_copy_root: &Path,
    imported: &ImportedConquestList,
    operation_id: &str,
    rules: CanonicalScenarioGlobalRules,
) -> Result<MaterializedConquestListEdit, CommandError> {
    let current = verify_imported_conquest_list(imported)?;
    let generated =
        generate_conquest_global_rules_update(&imported.working_copy_path, &current, rules)?;
    if !generated.changed {
        return Ok(MaterializedConquestListEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: generated.project,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(CONQUEST_LIST_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(CONQUEST_LIST_FILE),
        &generated.bytes,
    )?;
    let project = inspect_conquest_list(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "征服全局规则派生工作副本与 XML 写回结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedConquestListEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

pub(super) fn materialize_conquest_display_order_edit(
    working_copy_root: &Path,
    imported: &ImportedConquestList,
    operation_id: &str,
    display_index: u32,
    display_order: String,
) -> Result<MaterializedConquestListEdit, CommandError> {
    let current = verify_imported_conquest_list(imported)?;
    let generated = generate_conquest_display_order_update(
        &imported.working_copy_path,
        &current,
        display_index,
        display_order,
    )?;
    if !generated.changed {
        return Ok(MaterializedConquestListEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: generated.project,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(CONQUEST_LIST_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(CONQUEST_LIST_FILE),
        &generated.bytes,
    )?;
    let project = inspect_conquest_list(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "征服显示顺序派生工作副本与 XML 写回结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedConquestListEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

pub(super) fn materialize_conquest_country_select_style_edit(
    working_copy_root: &Path,
    imported: &ImportedConquestList,
    operation_id: &str,
    display_index: u32,
    style: CanonicalConquestCountrySelectStyle,
) -> Result<MaterializedConquestListEdit, CommandError> {
    let current = verify_imported_conquest_list(imported)?;
    let generated = generate_conquest_country_select_style_update(
        &imported.working_copy_path,
        &current,
        display_index,
        style,
    )?;
    if !generated.changed {
        return Ok(MaterializedConquestListEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: generated.project,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(CONQUEST_LIST_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(CONQUEST_LIST_FILE),
        &generated.bytes,
    )?;
    let project = inspect_conquest_list(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "征服选国页面样式派生工作副本与 XML 写回结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedConquestListEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedConquestList {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let initialized = self.project.initialized;
        ManagedProjectResourceDescriptor {
            resource_id: CONQUEST_LIST_IMPORT_ID.into(),
            import_id: CONQUEST_LIST_IMPORT_ID.into(),
            kind: "conquest-list".into(),
            format: CONQUEST_LIST_FORMAT.into(),
            file_names: if initialized {
                vec![CONQUEST_LIST_FILE.into()]
            } else {
                Vec::new()
            },
            exportable: initialized,
            export_blocked_reason: (!initialized)
                .then(|| "尚未载入 conquestlist.xml，不能导出空征服列表".into()),
            export_blocked_reason_key: None,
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

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported_conquest_list(self)?;
        Ok(if actual.initialized {
            ValidationIssue::info(
                "CONQUEST_LIST_VALID",
                format!(
                    "conquestlist.xml 的 {} 个征服条目、{} 个不透明条目及原始字节身份已通过复检",
                    actual.entries.len(), actual.opaque_entry_count
                ),
            )
        } else {
            ValidationIssue::info(
                "CONQUEST_LIST_UNINITIALIZED",
                "当前工程未配置 conquestlist.xml；编辑器不会用默认值伪造征服列表",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_verified_conquest_list_files(&self.working_copy_path, &self.project).map(|files| {
            files
                .into_iter()
                .map(|(relative_path, bytes)| ManagedResourceStateFile {
                    relative_path,
                    bytes,
                })
                .collect()
        })
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_conquest_list(root)?;
        if staged != self.project {
            return Err(deployment_error(
                "部署暂存目录中的征服列表与受控工作副本不一致",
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
        if !self.descriptor().exportable {
            return Err(CommandError::new(
                "EXPORT_BLOCKED",
                "当前征服列表未初始化，不能导出",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "征服列表",
                backup_issue_code: "CONQUEST_LIST_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_conquest_list(root)?;
                if staged != self.project {
                    return Err(export_error("征服列表导出暂存内容与受控工作副本不一致"));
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
            "INVALID_CONQUEST_LIST",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_CONQUEST_LIST",
            "WC2 assets 根必须是非链接目录",
            false,
        ));
    }
    fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_CONQUEST_LIST",
            format!("无法规范化 WC2 assets 目录：{error}"),
            true,
        )
    })
}

#[cfg(unix)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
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
