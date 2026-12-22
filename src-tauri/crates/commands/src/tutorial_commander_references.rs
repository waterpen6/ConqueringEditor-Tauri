use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    encode_tutorial_commander_identity_rename,
    inspect_tutorial_commander_reference_document,
    read_tutorial_commander_reference_state_file, TutorialCommanderReferenceInspection,
    TUTORIAL_SCENARIO_FILE,
};
use domain::{
    CapabilityEntry, CapabilityStatus, CommandError, ManagedProjectResourceDescriptor,
    ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const IMPORT_ID: &str = "project-tutorial-commander-references";
pub(super) const FORMAT: &str = "tutorial-commander-references-v1";
pub(super) const RESOURCE_PATH: &str = "app/src/main/assets/tutorails.xml";

#[derive(Debug, Clone)]
pub(super) struct ImportedTutorialCommanderReferences {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: TutorialCommanderReferenceInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedTutorialCommanderReferenceEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: TutorialCommanderReferenceInspection,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: IMPORT_ID,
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
    if !assets_root.join(TUTORIAL_SCENARIO_FILE).exists() {
        return Ok(ManagedResourcePreparation {
            resource: None,
            capabilities: vec![CapabilityEntry {
                capability: FORMAT.into(),
                status: CapabilityStatus::Blocked,
                message: "当前工程没有 tutorails.xml，不能证明或迁移教程中的指挥官引用"
                    .into(),
            }],
            warnings: Vec::new(),
        });
    }
    let resource = prepare(working_copy_root, assets_root, operation_id)?;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: "tutorails.xml 的国家与对话指挥官引用已进入受控工作副本".into(),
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
) -> Result<ImportedTutorialCommanderReferences, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_tutorial_commander_reference_document(
        &source_assets_root.join(TUTORIAL_SCENARIO_FILE),
        RESOURCE_PATH,
    )?;
    let transaction_root = working_copy_root.join("project-resources").join(IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    let state = read_tutorial_commander_reference_state_file(
        &source_assets_root,
        &source,
        RESOURCE_PATH,
    )?;
    write_atomic(
        &transaction.staging_root().join(&state.relative_path),
        &state.bytes,
    )?;
    let copied = inspect_tutorial_commander_reference_document(
        &transaction.staging_root().join(TUTORIAL_SCENARIO_FILE),
        RESOURCE_PATH,
    )?;
    if copied != source {
        return Err(working_copy_error(
            "tutorails.xml 进入受控工作副本时引用、长度或 SHA-256 发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedTutorialCommanderReferences {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn restore(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedTutorialCommanderReferences, CommandError> {
    let inspection = inspect_tutorial_commander_reference_document(
        &working_copy_path.join(TUTORIAL_SCENARIO_FILE),
        RESOURCE_PATH,
    )?;
    if saved_working_copy_path != working_copy_path {
        inspect_tutorial_commander_reference_document(
            &saved_working_copy_path.join(TUTORIAL_SCENARIO_FILE),
            RESOURCE_PATH,
        )?;
    }
    Ok(ImportedTutorialCommanderReferences {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedTutorialCommanderReferences,
) -> Result<TutorialCommanderReferenceInspection, CommandError> {
    let actual = inspect_tutorial_commander_reference_document(
        &imported.working_copy_path.join(TUTORIAL_SCENARIO_FILE),
        RESOURCE_PATH,
    )?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "tutorails.xml 工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_identity_rename(
    working_copy_root: &Path,
    imported: &ImportedTutorialCommanderReferences,
    operation_id: &str,
    current_name: &str,
    new_name: &str,
) -> Result<MaterializedTutorialCommanderReferenceEdit, CommandError> {
    let current = verify_imported(imported)?;
    let generated = encode_tutorial_commander_identity_rename(
        &imported.working_copy_path,
        &current,
        RESOURCE_PATH,
        current_name,
        new_name,
    )?;
    if !generated.changed {
        return Ok(MaterializedTutorialCommanderReferenceEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: current,
            changed: false,
        });
    }
    let versions_root = working_copy_root.join("versions").join(IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction
            .staging_root()
            .join(&generated.state_file.relative_path),
        &generated.state_file.bytes,
    )?;
    let inspection = inspect_tutorial_commander_reference_document(
        &transaction.staging_root().join(TUTORIAL_SCENARIO_FILE),
        RESOURCE_PATH,
    )?;
    if inspection != generated.inspection {
        return Err(working_copy_error(
            "tutorails.xml 派生工作副本与确定性重命名结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedTutorialCommanderReferenceEdit {
        working_copy_path,
        inspection,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedTutorialCommanderReferences {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor {
            resource_id: IMPORT_ID.into(),
            import_id: IMPORT_ID.into(),
            kind: "tutorial-commander-references".into(),
            format: FORMAT.into(),
            file_names: vec![TUTORIAL_SCENARIO_FILE.into()],
            exportable: true,
            export_blocked_reason: None,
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

    fn deployment_blocker(&self) -> Option<String> {
        None
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        Ok(ValidationIssue::info(
            "TUTORIAL_COMMANDER_REFERENCES_VALID",
            format!(
                "tutorails.xml 的 {} 个指挥官引用、长度与 SHA-256 已通过复检",
                actual.references.len()
            ),
        ))
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        let state = read_tutorial_commander_reference_state_file(
            &self.working_copy_path,
            &self.inspection,
            RESOURCE_PATH,
        )?;
        Ok(vec![ManagedResourceStateFile {
            relative_path: state.relative_path,
            bytes: state.bytes,
        }])
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_tutorial_commander_reference_document(
            &root.join(TUTORIAL_SCENARIO_FILE),
            RESOURCE_PATH,
        )?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的 tutorails.xml 与受控工作副本不一致",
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
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "教程指挥官引用",
                backup_issue_code: "TUTORIAL_REFERENCES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| self.verify_staged(root),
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
    let canonical = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_TUTORIAL_REFERENCES",
            format!("无法解析教程资产目录：{error}"),
            false,
        )
    })?;
    let metadata = fs::symlink_metadata(&canonical).map_err(|error| {
        CommandError::new(
            "INVALID_TUTORIAL_REFERENCES",
            format!("无法检查教程资产目录：{error}"),
            false,
        )
    })?;
    if !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_TUTORIAL_REFERENCES",
            "教程资产根路径必须是目录",
            false,
        ));
    }
    Ok(canonical)
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn deployment_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOYMENT_FAILED", message, true)
}
