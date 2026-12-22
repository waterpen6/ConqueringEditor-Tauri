use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_country_display_names, COUNTRY_DISPLAY_NAMES_FILE,
    generate_country_profiles, inspect_country_profiles, read_verified_country_profiles_file,
    COUNTRY_PROFILES_FILE,
};
use domain::{
    CanonicalCountryProfileProject, CapabilityEntry, CapabilityStatus, CommandError,
    ManagedProjectResourceDescriptor, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const COUNTRY_PROFILES_IMPORT_ID: &str = "project-country-profiles";
pub(super) const COUNTRY_PROFILES_FORMAT: &str = "country-profiles-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedCountryProfiles {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) project: CanonicalCountryProfileProject,
}

#[derive(Debug)]
pub(super) struct MaterializedCountryProfileEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) project: CanonicalCountryProfileProject,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: COUNTRY_PROFILES_IMPORT_ID,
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
    let resource = prepare_country_profiles(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    let profile_count = resource.project.profiles.len();
    let override_count = resource.project.scenario_overrides.len();
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: COUNTRY_PROFILES_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                format!(
                    "国家通用档案已进入受控工作副本，包含 {profile_count} 个国家和 {override_count} 条剧本覆盖"
                )
            } else {
                "当前工程尚未建立国家通用档案；首次保存时由已导入剧本生成通用层与字段覆盖".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_country_profiles(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_country_profiles(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedCountryProfiles, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_country_profiles(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(COUNTRY_PROFILES_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    if let Some(bytes) = read_verified_country_profiles_file(&source_assets_root, &source)? {
        write_atomic(&transaction.staging_root().join(COUNTRY_PROFILES_FILE), &bytes)?;
    }
    let copied = inspect_country_profiles(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "国家通用档案进入受控工作副本时领域值发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedCountryProfiles {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        project: source,
    })
}

fn restore_country_profiles(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedCountryProfiles, CommandError> {
    let project = inspect_country_profiles(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_country_profiles(&saved_working_copy_path)?;
    }
    Ok(ImportedCountryProfiles {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        project,
    })
}

pub(super) fn verify_imported_country_profiles(
    imported: &ImportedCountryProfiles,
) -> Result<CanonicalCountryProfileProject, CommandError> {
    let actual = inspect_country_profiles(&imported.working_copy_path)?;
    if actual != imported.project {
        return Err(working_copy_error(
            "国家通用档案工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_country_profile_edit(
    working_copy_root: &Path,
    imported: &ImportedCountryProfiles,
    operation_id: &str,
    project: &CanonicalCountryProfileProject,
) -> Result<MaterializedCountryProfileEdit, CommandError> {
    let current = verify_imported_country_profiles(imported)?;
    let generated = generate_country_profiles(project)?;
    if current.initialized && current == generated.project {
        return Ok(MaterializedCountryProfileEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: current,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(COUNTRY_PROFILES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(COUNTRY_PROFILES_FILE),
        &generated.bytes,
    )?;
    let actual = inspect_country_profiles(transaction.staging_root())?;
    if actual != generated.project {
        return Err(working_copy_error(
            "国家通用档案派生工作副本与声明式 JSON 生成结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedCountryProfileEdit {
        working_copy_path,
        project: actual,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedCountryProfiles {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor {
            resource_id: COUNTRY_PROFILES_IMPORT_ID.into(),
            import_id: COUNTRY_PROFILES_IMPORT_ID.into(),
            kind: "country-profiles".into(),
            format: COUNTRY_PROFILES_FORMAT.into(),
            file_names: if self.project.initialized {
                vec![COUNTRY_PROFILES_FILE.into(), COUNTRY_DISPLAY_NAMES_FILE.into()]
            } else {
                Vec::new()
            },
            exportable: self.project.initialized,
            export_blocked_reason: (!self.project.initialized)
                .then(|| "尚未初始化国家通用档案，不能导出空配置".into()),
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
        let actual = verify_imported_country_profiles(self)?;
        Ok(if actual.initialized {
            ValidationIssue::info(
                "COUNTRY_PROFILES_VALID",
                format!(
                    "国家通用档案的 {} 个国家和 {} 条剧本覆盖已通过复检",
                    actual.profiles.len(),
                    actual.scenario_overrides.len()
                ),
            )
        } else {
            ValidationIssue::info(
                "COUNTRY_PROFILES_UNINITIALIZED",
                "当前工程尚未初始化国家通用档案",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        let Some(bytes) = read_verified_country_profiles_file(&self.working_copy_path, &self.project)? else {
            return Ok(Vec::new());
        };
        Ok(vec![
            ManagedResourceStateFile { relative_path: COUNTRY_PROFILES_FILE.into(), bytes },
            ManagedResourceStateFile { relative_path: COUNTRY_DISPLAY_NAMES_FILE.into(),
                bytes: generate_country_display_names(&self.project)? },
        ])
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        if inspect_country_profiles(root)? != self.project {
            return Err(deployment_error(
                "部署暂存目录中的国家通用档案与受控工作副本不一致",
            ));
        }
        if self.project.initialized && fs::read(root.join(COUNTRY_DISPLAY_NAMES_FILE))
            .map_err(|error| deployment_error(format!("无法复检国家显示名：{error}")))?
            != generate_country_display_names(&self.project)? {
            return Err(deployment_error("部署国家显示名与通用档案不一致"));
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
                "尚未初始化国家通用档案，不能导出空配置",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "国家通用档案",
                backup_issue_code: "COUNTRY_PROFILES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                self.verify_staged(root)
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

fn canonical_assets_root(root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root).map_err(|error| {
        CommandError::new(
            "INVALID_COUNTRY_PROFILES",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_COUNTRY_PROFILES",
            "WC2 assets 根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "INVALID_COUNTRY_PROFILES",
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
