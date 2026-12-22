use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_medal_rules, inspect_medal_rules, medal_rule_extensions_equal,
    read_verified_medal_rules_file, validate_medal_rules, MEDAL_RULES_FILE,
};
use domain::{
    CanonicalMedalRules, CanonicalMedalRulesProject, CapabilityEntry, CapabilityStatus,
    CommandError, ManagedProjectResourceDescriptor, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const MEDAL_RULES_IMPORT_ID: &str = "project-medal-rules";
pub(super) const MEDAL_RULES_FORMAT: &str = "medal-rules-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedMedalRules {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) project: CanonicalMedalRulesProject,
}

#[derive(Debug)]
pub(super) struct MaterializedMedalRulesEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) project: CanonicalMedalRulesProject,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: MEDAL_RULES_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_medal_rules,
        restore: restore_registered_medal_rules,
    }
}

fn prepare_registered_medal_rules(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_medal_rules(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "medal-rules-v1".into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                "勋章三级效果与 0 到 14 级军衔规则已进入受控工作副本".into()
            } else {
                "当前工程没有 medalrules.xml；可显式初始化为 WC2 原版默认规则".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered_medal_rules(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_medal_rules(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_medal_rules(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedMedalRules, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_medal_rules(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(MEDAL_RULES_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    if let Some(bytes) = read_verified_medal_rules_file(&source_assets_root, &source)? {
        write_atomic(&transaction.staging_root().join(MEDAL_RULES_FILE), &bytes)?;
    }
    let copied = inspect_medal_rules(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "勋章规则进入受控工作副本时领域值或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedMedalRules {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        project: source,
    })
}

fn restore_medal_rules(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedMedalRules, CommandError> {
    let project = inspect_medal_rules(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_medal_rules(&saved_working_copy_path)?;
    }
    Ok(ImportedMedalRules {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        project,
    })
}

pub(super) fn verify_imported_medal_rules(
    imported: &ImportedMedalRules,
) -> Result<CanonicalMedalRulesProject, CommandError> {
    let actual = inspect_medal_rules(&imported.working_copy_path)?;
    if actual != imported.project {
        return Err(working_copy_error(
            "勋章规则工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_medal_rules_edit(
    working_copy_root: &Path,
    imported: &ImportedMedalRules,
    operation_id: &str,
    rules: &CanonicalMedalRules,
) -> Result<MaterializedMedalRulesEdit, CommandError> {
    let current = verify_imported_medal_rules(imported)?;
    validate_medal_rules(rules)?;
    if !medal_rule_extensions_equal(&current.rules, rules) {
        return Err(CommandError::new(
            "MEDAL_RULE_EXTENSIONS_CHANGED",
            "未建模的勋章 XML 扩展属性是只读数据，不能通过字段编辑修改或删除",
            false,
        )
        .field("rules"));
    }
    if current.initialized && current.rules == *rules {
        return Ok(MaterializedMedalRulesEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: current,
            changed: false,
        });
    }
    let generated = generate_medal_rules(rules)?;
    let versions_root = working_copy_root
        .join("versions")
        .join(MEDAL_RULES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(MEDAL_RULES_FILE),
        &generated.bytes,
    )?;
    let project = inspect_medal_rules(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "勋章规则派生工作副本与声明式 XML 生成结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedMedalRulesEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedMedalRules {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let initialized = self.project.initialized;
        ManagedProjectResourceDescriptor {
            resource_id: MEDAL_RULES_IMPORT_ID.into(),
            import_id: MEDAL_RULES_IMPORT_ID.into(),
            kind: "medal-rules".into(),
            format: MEDAL_RULES_FORMAT.into(),
            file_names: if initialized { vec![MEDAL_RULES_FILE.into()] } else { Vec::new() },
            exportable: initialized,
            export_blocked_reason: (!initialized)
                .then(|| "尚未初始化 medalrules.xml，不能导出空规则".into()),
            export_blocked_reason_key: (!initialized).then(|| "medals.export.uninitialized".into()),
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
        let actual = verify_imported_medal_rules(self)?;
        Ok(if actual.initialized {
            ValidationIssue::info(
                "MEDAL_RULES_VALID",
                "medalrules.xml 的六类三级效果、十五级军衔、范围、长度与 SHA-256 已通过复检",
            )
        } else {
            ValidationIssue::info(
                "MEDAL_RULES_UNINITIALIZED",
                "当前工程未配置 medalrules.xml，WC2 将使用其内置回退；编辑器不会隐式创建文件",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_verified_medal_rules_file(&self.working_copy_path, &self.project).map(|file| {
            file.into_iter()
                .map(|bytes| ManagedResourceStateFile {
                    relative_path: MEDAL_RULES_FILE.into(),
                    bytes,
                })
                .collect()
        })
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_medal_rules(root)?;
        if staged != self.project {
            return Err(deployment_error(
                "部署暂存目录中的勋章规则与受控工作副本不一致",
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
                "尚未初始化 medalrules.xml，不能导出空规则",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "勋章与军衔规则",
                backup_issue_code: "MEDAL_RULES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_medal_rules(root)?;
                if staged != self.project {
                    return Err(export_error("勋章规则导出暂存内容与受控工作副本不一致"));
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
            "INVALID_MEDAL_RULES",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_MEDAL_RULES",
            "WC2 assets 根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_MEDAL_RULES",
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

