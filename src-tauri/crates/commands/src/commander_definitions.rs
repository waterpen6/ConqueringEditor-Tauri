use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_commander_definition_addition, generate_commander_definition_identity_rename,
    generate_commander_definition_update, inspect_commander_definitions,
    read_verified_commander_definition_file, COMMANDER_DEFINITIONS_FILE,
};
use domain::{
    CanonicalCommanderDefinition, CanonicalCommanderDefinitionProject, CapabilityEntry,
    CapabilityStatus, CommandError, ManagedProjectResourceDescriptor, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const COMMANDER_DEFINITIONS_IMPORT_ID: &str = "project-commander-definitions";
pub(super) const COMMANDER_DEFINITIONS_FORMAT: &str = "commander-definitions-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedCommanderDefinitions {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) project: CanonicalCommanderDefinitionProject,
}

#[derive(Debug)]
pub(super) struct MaterializedCommanderDefinitionEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) project: CanonicalCommanderDefinitionProject,
    pub(super) changed: bool,
}

#[derive(Debug)]
pub(super) enum CommanderDefinitionMutation {
    Replace(CanonicalCommanderDefinition),
    Add(CanonicalCommanderDefinition),
    Rename {
        current_name: String,
        new_name: String,
    },
}

impl CommanderDefinitionMutation {
    pub(super) fn stored_issue(&self) -> ValidationIssue {
        match self {
            Self::Replace(definition) => ValidationIssue::info(
                "COMMANDER_DEFINITION_STORED",
                format!(
                    "将领 {} 的国家归属、军衔与六项勋章等级已写入项目级受控工作副本",
                    definition.name
                ),
            ),
            Self::Add(definition) => ValidationIssue::info(
                "COMMANDER_DEFINITION_ADDED",
                format!(
                    "将领 {} 已与现有立绘身份核对并追加到项目级受控工作副本",
                    definition.name
                ),
            ),
            Self::Rename {
                current_name,
                new_name,
            } => ValidationIssue::info(
                "COMMANDER_IDENTITY_RENAMED",
                format!("将领身份已从 {current_name} 原子重命名为 {new_name}"),
            ),
        }
    }
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: COMMANDER_DEFINITIONS_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered,
        restore: restore_registered,
    }
}

fn prepare_registered(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "commander-definitions-v1".into(),
            status: if initialized {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if initialized {
                "支持既有将领国家归属与数值编辑，以及从完整立绘库存追加新定义；既有名称保持受保护".into()
            } else {
                "当前工程没有 commanderdef.xml；编辑器不会猜测或创建将领定义".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedCommanderDefinitions, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_commander_definitions(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(COMMANDER_DEFINITIONS_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    if let Some(bytes) = read_verified_commander_definition_file(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(COMMANDER_DEFINITIONS_FILE),
            &bytes,
        )?;
    }
    let copied = inspect_commander_definitions(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "将领配置进入受控工作副本时领域值或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedCommanderDefinitions {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        project: source,
    })
}

fn restore(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedCommanderDefinitions, CommandError> {
    let project = inspect_commander_definitions(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_commander_definitions(&saved_working_copy_path)?;
    }
    Ok(ImportedCommanderDefinitions {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        project,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedCommanderDefinitions,
) -> Result<CanonicalCommanderDefinitionProject, CommandError> {
    let actual = inspect_commander_definitions(&imported.working_copy_path)?;
    if actual != imported.project {
        return Err(working_copy_error(
            "将领配置工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_mutation(
    working_copy_root: &Path,
    imported: &ImportedCommanderDefinitions,
    operation_id: &str,
    mutation: &CommanderDefinitionMutation,
) -> Result<MaterializedCommanderDefinitionEdit, CommandError> {
    let current = verify_imported(imported)?;
    let generated = match mutation {
        CommanderDefinitionMutation::Replace(definition) => {
            generate_commander_definition_update(
                &imported.working_copy_path,
                &current,
                definition,
            )?
        }
        CommanderDefinitionMutation::Add(definition) => {
            generate_commander_definition_addition(
                &imported.working_copy_path,
                &current,
                definition,
            )?
        }
        CommanderDefinitionMutation::Rename {
            current_name,
            new_name,
        } => generate_commander_definition_identity_rename(
            &imported.working_copy_path,
            &current,
            current_name,
            new_name,
        )?,
    };
    if !generated.changed {
        return Ok(MaterializedCommanderDefinitionEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: current,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(COMMANDER_DEFINITIONS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(COMMANDER_DEFINITIONS_FILE),
        &generated.bytes,
    )?;
    let project = inspect_commander_definitions(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "将领配置派生工作副本与单目标写入结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedCommanderDefinitionEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedCommanderDefinitions {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let initialized = self.project.initialized;
        ManagedProjectResourceDescriptor {
            resource_id: COMMANDER_DEFINITIONS_IMPORT_ID.into(),
            import_id: COMMANDER_DEFINITIONS_IMPORT_ID.into(),
            kind: "commander-definitions".into(),
            format: COMMANDER_DEFINITIONS_FORMAT.into(),
            file_names: if initialized { vec![COMMANDER_DEFINITIONS_FILE.into()] } else { Vec::new() },
            exportable: initialized,
            export_blocked_reason: (!initialized)
                .then(|| "当前工程没有 commanderdef.xml，不能导出空将领配置".into()),
            export_blocked_reason_key: (!initialized)
                .then(|| "commander-definitions.export.uninitialized".into()),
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
        None
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        Ok(if actual.initialized {
            ValidationIssue::info(
                "COMMANDER_DEFINITIONS_VALID",
                format!(
                    "commanderdef.xml 的 {} 个既有将领、军衔、六项勋章等级、长度与 SHA-256 已通过复检",
                    actual.commanders.len()
                ),
            )
        } else {
            ValidationIssue::warning(
                "COMMANDER_DEFINITIONS_UNINITIALIZED",
                "当前工程没有 commanderdef.xml；编辑器不会隐式创建将领配置",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_verified_commander_definition_file(&self.working_copy_path, &self.project).map(
            |file| {
                file.into_iter()
                    .map(|bytes| ManagedResourceStateFile {
                        relative_path: COMMANDER_DEFINITIONS_FILE.into(),
                        bytes,
                    })
                    .collect()
            },
        )
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_commander_definitions(root)?;
        if staged != self.project {
            return Err(deployment_error(
                "部署暂存目录中的将领配置与受控工作副本不一致",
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
        if !self.project.initialized {
            return Err(CommandError::new(
                "EXPORT_BLOCKED",
                "当前工程没有 commanderdef.xml，不能导出空将领配置",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "将领配置",
                backup_issue_code: "COMMANDER_DEFINITIONS_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_commander_definitions(root)?;
                if staged != self.project {
                    return Err(export_error("将领配置导出暂存内容与受控工作副本不一致"));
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
            "INVALID_COMMANDER_DEFINITIONS",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_COMMANDER_DEFINITIONS",
            "WC2 assets 根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_COMMANDER_DEFINITIONS",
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
