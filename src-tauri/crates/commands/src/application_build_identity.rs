use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_app_build_identity_update, inspect_app_build_identity, read_app_build_identity_files,
    AppBuildIdentityInspection, APP_BUILD_IDENTITY_FILES, APP_BUILD_IDENTITY_FORMAT,
    APP_BUILD_IDENTITY_IMPORT_ID,
};
use domain::{
    CapabilityEntry, CapabilityStatus, CommandError, DeployTargetScope,
    ManagedProjectResourceDescriptor, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const IMPORT_ID: &str = APP_BUILD_IDENTITY_IMPORT_ID;
pub(super) const FORMAT: &str = APP_BUILD_IDENTITY_FORMAT;

#[derive(Debug, Clone)]
pub(super) struct ImportedAppBuildIdentity {
    pub(super) source_app_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: AppBuildIdentityInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedAppBuildIdentityEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: AppBuildIdentityInspection,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: IMPORT_ID,
        source_root: ManagedResourceSourceRoot::App,
        prepare: prepare_registered,
        restore: restore_registered,
    }
}

fn prepare_registered(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_resource(working_copy_root, assets_root, operation_id)?;
    let project = &resource.inspection.project;
    let status = if project.complete {
        CapabilityStatus::Supported
    } else {
        CapabilityStatus::Blocked
    };
    let message = if project.complete && project.synchronized {
        "Manifest 与 Gradle 构建身份已作为 app 作用域原子聚合进入受控工作副本"
    } else if project.complete {
        "Manifest 与 Gradle 构建身份存在显式冲突；编辑命令可统一两份声明"
    } else if project.initialized {
        "Manifest 或 Gradle 构建身份文件缺失，不能安全修改或发布"
    } else {
        "当前工程没有可管理的应用构建身份文件"
    };
    let warnings = if project.complete && !project.synchronized {
        vec![ValidationIssue::warning(
            "APP_BUILD_IDENTITY_CONFLICT",
            "AndroidManifest.xml 与 app/build.gradle 的包名或版本声明不一致；导出和部署保持阻断，直到显式统一",
        )]
    } else if project.initialized && !project.complete {
        vec![ValidationIssue::warning(
            "APP_BUILD_IDENTITY_INCOMPLETE",
            "应用构建身份文件库存不完整；修改、导出和部署保持阻断",
        )]
    } else {
        Vec::new()
    };
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "app-build-identity-working-copy".into(),
            status,
            message: message.into(),
        }],
        warnings,
    })
}

fn prepare_resource(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedAppBuildIdentity, CommandError> {
    let source_app_root = canonical_app_root(assets_root)?;
    let source = inspect_app_build_identity(&source_app_root)?;
    let transaction_root = working_copy_root.join("project-resources").join(IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_app_build_identity_files(&source_app_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_app_build_identity(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "应用构建身份进入受控工作副本时字段或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedAppBuildIdentity {
        source_app_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn restore_registered(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_resource(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

pub(super) fn restore_resource(
    source_app_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedAppBuildIdentity, CommandError> {
    let inspection = inspect_app_build_identity(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_app_build_identity(&saved_working_copy_path)?;
    }
    Ok(ImportedAppBuildIdentity {
        source_app_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedAppBuildIdentity,
) -> Result<AppBuildIdentityInspection, CommandError> {
    let actual = inspect_app_build_identity(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "应用构建身份工作副本的磁盘状态与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_edit(
    working_copy_root: &Path,
    imported: &ImportedAppBuildIdentity,
    operation_id: &str,
    package_name: &str,
    version_code: u32,
    version_name: &str,
) -> Result<MaterializedAppBuildIdentityEdit, CommandError> {
    verify_imported(imported)?;
    if !imported.inspection.project.complete {
        return Err(CommandError::new(
            "APP_BUILD_IDENTITY_INCOMPLETE",
            "Manifest 与 Gradle 文件库存不完整，不能安全统一构建身份",
            false,
        ));
    }
    let generated = generate_app_build_identity_update(
        &imported.working_copy_path,
        &imported.inspection,
        package_name,
        version_code,
        version_name,
    )?;
    if generated.inspection == imported.inspection {
        return Ok(MaterializedAppBuildIdentityEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root.join("versions").join(IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for state in generated.files {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let inspection = inspect_app_build_identity(transaction.staging_root())?;
    if !inspection.project.complete
        || !inspection.project.synchronized
        || inspection != generated.inspection
    {
        return Err(working_copy_error(
            "应用构建身份派生工作副本与声明式双文件生成结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedAppBuildIdentityEdit {
        working_copy_path,
        inspection,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedAppBuildIdentity {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let publishable = self.inspection.project.complete && self.inspection.project.synchronized;
        ManagedProjectResourceDescriptor {
            resource_id: IMPORT_ID.into(),
            import_id: IMPORT_ID.into(),
            kind: "app-build-identity".into(),
            format: FORMAT.into(),
            file_names: APP_BUILD_IDENTITY_FILES
                .into_iter()
                .map(str::to_owned)
                .collect(),
            exportable: publishable,
            export_blocked_reason: (!publishable).then(|| {
                "Manifest 与 Gradle 必须同时存在且包名、versionCode、versionName 完全一致".into()
            }),
            export_blocked_reason_key: (!publishable)
                .then(|| "interface.app-build-identity.export.blocked".into()),
        }
    }

    fn target_scope(&self) -> DeployTargetScope {
        DeployTargetScope::App
    }

    fn session_state(&self) -> ManagedResourceSessionState {
        ManagedResourceSessionState {
            descriptor: self.descriptor(),
            source_path: self.source_app_root.clone(),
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
        (!self.inspection.project.complete || !self.inspection.project.synchronized)
            .then(|| "应用构建身份不完整或存在 Manifest/Gradle 冲突，必须显式统一后才能部署".into())
    }

    fn verify_deployment_source(&self) -> Result<(), CommandError> {
        let actual = inspect_app_build_identity(&self.source_app_root)?;
        if actual != self.inspection {
            return Err(deployment_error(
                "应用构建身份来源已变化，必须重新打开工程后再继续",
            ));
        }
        Ok(())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        Ok(if actual.project.complete && actual.project.synchronized {
            ValidationIssue::info(
                "APP_BUILD_IDENTITY_VALID",
                "Manifest 与 Gradle 的包名、版本、文件长度与 SHA-256 已通过一致性复检",
            )
        } else {
            ValidationIssue::warning(
                "APP_BUILD_IDENTITY_CONFLICT",
                "Manifest 与 Gradle 的应用构建身份尚未形成可发布的一致状态",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_app_build_identity_files(&self.working_copy_path, &self.inspection).map(|files| {
            files
                .into_iter()
                .map(|file| ManagedResourceStateFile {
                    relative_path: file.relative_path,
                    bytes: file.bytes,
                })
                .collect()
        })
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        let staged = inspect_app_build_identity(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的应用构建身份与受控工作副本不一致",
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
            self.source_app_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "应用构建身份聚合",
                backup_issue_code: "APP_BUILD_IDENTITY_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_app_build_identity(root)?;
                if staged != self.inspection {
                    return Err(export_error("应用构建身份导出暂存内容与受控工作副本不一致"));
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

fn canonical_app_root(assets_root: &Path) -> Result<PathBuf, CommandError> {
    let assets = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("无法解析 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    let main = assets.parent().filter(|path| path.ends_with("main"));
    let src = main
        .and_then(Path::parent)
        .filter(|path| path.ends_with("src"));
    let app = src
        .and_then(Path::parent)
        .filter(|path| path.ends_with("app"));
    let app = app.ok_or_else(|| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            "WC2 assets 目录不符合 app/src/main/assets 结构",
            false,
        )
    })?;
    fs::canonicalize(app).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("无法规范化 WC2 app 目录：{error}"),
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
