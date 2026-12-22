use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_app_icons, generate_app_name_update, inspect_app_icons, inspect_app_names,
    read_app_icon_files, read_app_name_files, render_app_icon_preview, AppIconInspection,
    AppNameInspection, APP_ICON_FILES, APP_NAME_FILES,
};
use domain::{
    AppIconDensity, AppIconShape, CapabilityEntry, CapabilityStatus, CommandError,
    DeployTargetScope, ManagedProjectResourceDescriptor, ValidationIssue,
};
use serde::Deserialize;
use serde_json::Value;
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const APP_ICONS_IMPORT_ID: &str = "project-app-icons";
pub(super) const APP_ICONS_FORMAT: &str = "app-icons-v1";
pub(super) const APP_NAMES_IMPORT_ID: &str = "project-app-names";
pub(super) const APP_NAMES_FORMAT: &str = "app-names-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedAppIcons {
    pub(super) source_main_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: AppIconInspection,
}

#[derive(Debug, Clone)]
pub(super) struct ImportedAppNames {
    pub(super) source_main_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: AppNameInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedAppIconEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: AppIconInspection,
    pub(super) changed: bool,
}

#[derive(Debug)]
pub(super) struct MaterializedAppNameEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: AppNameInspection,
    pub(super) changed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AppIconPreviewSelector {
    density: AppIconDensity,
    shape: AppIconShape,
}

pub(super) fn app_icon_provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: APP_ICONS_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Main,
        prepare: prepare_registered_app_icons,
        restore: restore_registered_app_icons,
    }
}

pub(super) fn app_name_provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: APP_NAMES_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Main,
        prepare: prepare_registered_app_names,
        restore: restore_registered_app_names,
    }
}

fn prepare_registered_app_icons(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_app_icons(working_copy_root, assets_root, operation_id)?;
    let complete = resource.inspection.project.complete;
    let initialized = resource.inspection.project.initialized;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "app-icon-working-copy".into(),
            status: CapabilityStatus::Supported,
            message: if complete {
                "应用图标十文件聚合已进入受控工作副本".into()
            } else if initialized {
                "应用图标库存不完整；可从单张源图重新生成十文件聚合".into()
            } else {
                "当前工程没有应用图标；可从单张源图初始化十文件聚合".into()
            },
        }],
        warnings: (initialized && !complete)
            .then(|| {
                ValidationIssue::warning(
                    "APP_ICONS_INCOMPLETE",
                    "应用图标只存在部分密度或形状；重新生成前导出和部署保持阻断",
                )
            })
            .into_iter()
            .collect(),
    })
}

fn prepare_registered_app_names(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_app_names(working_copy_root, assets_root, operation_id)?;
    let complete = resource.inspection.project.complete;
    let initialized = resource.inspection.project.initialized;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "app-name-working-copy".into(),
            status: if complete {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Blocked
            },
            message: if complete {
                "六份本地化应用名称 XML 已作为原子聚合进入受控工作副本".into()
            } else if initialized {
                "应用名称 XML 库存不完整，不能安全同步全部语言".into()
            } else {
                "当前工程没有可编辑的应用名称 XML 聚合".into()
            },
        }],
        warnings: (initialized && !complete)
            .then(|| {
                ValidationIssue::warning(
                    "APP_NAMES_INCOMPLETE",
                    "六份应用名称 XML 库存不完整；名称修改、导出和部署保持阻断",
                )
            })
            .into_iter()
            .collect(),
    })
}

fn prepare_app_icons(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedAppIcons, CommandError> {
    let source_main_root = canonical_main_root(assets_root)?;
    let source = inspect_app_icons(&source_main_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(APP_ICONS_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_app_icon_files(&source_main_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_app_icons(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "应用图标进入受控工作副本时库存或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedAppIcons {
        source_main_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn prepare_app_names(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedAppNames, CommandError> {
    let source_main_root = canonical_main_root(assets_root)?;
    let source = inspect_app_names(&source_main_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(APP_NAMES_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_app_name_files(&source_main_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_app_names(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "应用名称进入受控工作副本时本地化值或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedAppNames {
        source_main_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        inspection: source,
    })
}

fn restore_registered_app_icons(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_app_icons(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn restore_registered_app_names(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_app_names(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

pub(super) fn restore_app_icons(
    source_main_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedAppIcons, CommandError> {
    let inspection = inspect_app_icons(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_app_icons(&saved_working_copy_path)?;
    }
    Ok(ImportedAppIcons {
        source_main_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn restore_app_names(
    source_main_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedAppNames, CommandError> {
    let inspection = inspect_app_names(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_app_names(&saved_working_copy_path)?;
    }
    Ok(ImportedAppNames {
        source_main_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn verify_imported_app_icons(
    imported: &ImportedAppIcons,
) -> Result<AppIconInspection, CommandError> {
    let actual = inspect_app_icons(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "应用图标工作副本的磁盘状态与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn verify_imported_app_names(
    imported: &ImportedAppNames,
) -> Result<AppNameInspection, CommandError> {
    let actual = inspect_app_names(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "应用名称工作副本的磁盘状态与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_app_icon_edit(
    working_copy_root: &Path,
    imported: &ImportedAppIcons,
    operation_id: &str,
    source_path: &Path,
) -> Result<MaterializedAppIconEdit, CommandError> {
    verify_imported_app_icons(imported)?;
    let generated = generate_app_icons(source_path)?;
    if generated.inspection == imported.inspection {
        return Ok(MaterializedAppIconEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root.join("versions").join(APP_ICONS_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for state in generated.files {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let inspection = inspect_app_icons(transaction.staging_root())?;
    if !inspection.project.complete || inspection != generated.inspection {
        return Err(working_copy_error(
            "应用图标派生工作副本与声明式十文件生成结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedAppIconEdit {
        working_copy_path,
        inspection,
        changed: true,
    })
}

pub(super) fn materialize_app_name_edit(
    working_copy_root: &Path,
    imported: &ImportedAppNames,
    operation_id: &str,
    value: &str,
) -> Result<MaterializedAppNameEdit, CommandError> {
    verify_imported_app_names(imported)?;
    let generated =
        generate_app_name_update(&imported.working_copy_path, &imported.inspection, value)?;
    if generated.inspection == imported.inspection {
        return Ok(MaterializedAppNameEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: imported.inspection.clone(),
            changed: false,
        });
    }
    let versions_root = working_copy_root.join("versions").join(APP_NAMES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for state in generated.files {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let inspection = inspect_app_names(transaction.staging_root())?;
    if !inspection.project.complete
        || !inspection.project.synchronized
        || inspection != generated.inspection
    {
        return Err(working_copy_error(
            "应用名称派生工作副本与声明式六语言同步结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedAppNameEdit {
        working_copy_path,
        inspection,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedAppIcons {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let complete = self.inspection.project.complete;
        ManagedProjectResourceDescriptor {
            resource_id: APP_ICONS_IMPORT_ID.into(),
            import_id: APP_ICONS_IMPORT_ID.into(),
            kind: "app-icons".into(),
            format: APP_ICONS_FORMAT.into(),
            file_names: APP_ICON_FILES.into_iter().map(str::to_owned).collect(),
            exportable: complete,
            export_blocked_reason: (!complete)
                .then(|| "应用图标必须精确包含五种密度的普通与圆形 PNG".into()),
            export_blocked_reason_key: (!complete)
                .then(|| "interface.app-icons.export.incomplete".into()),
        }
    }

    fn target_scope(&self) -> DeployTargetScope {
        DeployTargetScope::Main
    }

    fn session_state(&self) -> ManagedResourceSessionState {
        ManagedResourceSessionState {
            descriptor: self.descriptor(),
            source_path: self.source_main_root.clone(),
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
        (self.inspection.project.initialized && !self.inspection.project.complete)
            .then(|| "应用图标只包含部分密度或形状，必须重新生成完整十文件聚合后才能部署".into())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported_app_icons(self)?;
        Ok(if actual.project.complete {
            ValidationIssue::info(
                "APP_ICONS_VALID",
                "十个应用图标 PNG 的路径、固定尺寸、真实格式、长度与 SHA-256 已通过复检",
            )
        } else {
            ValidationIssue::warning(
                "APP_ICONS_INCOMPLETE",
                "应用图标库存不完整，可重新生成但不能导出或部署",
            )
        })
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<AppIconPreviewSelector>(selector.clone())
            .map_err(|error| preview_error(format!("应用图标预览 selector 无效：{error}")))?;
        render_app_icon_preview(
            &self.working_copy_path,
            &self.inspection,
            selector.density,
            selector.shape,
        )
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_app_icon_files(&self.working_copy_path, &self.inspection).map(|files| {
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
        let staged = inspect_app_icons(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的应用图标与受控工作副本不一致",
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
            self.source_main_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "应用图标聚合",
                backup_issue_code: "APP_ICONS_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_app_icons(root)?;
                if staged != self.inspection {
                    return Err(export_error("应用图标导出暂存内容与受控工作副本不一致"));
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

impl ManagedProjectResource for ImportedAppNames {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let complete = self.inspection.project.complete;
        ManagedProjectResourceDescriptor {
            resource_id: APP_NAMES_IMPORT_ID.into(),
            import_id: APP_NAMES_IMPORT_ID.into(),
            kind: "app-names".into(),
            format: APP_NAMES_FORMAT.into(),
            file_names: APP_NAME_FILES.into_iter().map(str::to_owned).collect(),
            exportable: complete,
            export_blocked_reason: (!complete)
                .then(|| "应用名称必须包含默认、简中、繁中、日、韩、俄六份 XML".into()),
            export_blocked_reason_key: (!complete)
                .then(|| "interface.app-names.export.incomplete".into()),
        }
    }

    fn target_scope(&self) -> DeployTargetScope {
        DeployTargetScope::Main
    }

    fn session_state(&self) -> ManagedResourceSessionState {
        ManagedResourceSessionState {
            descriptor: self.descriptor(),
            source_path: self.source_main_root.clone(),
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
        (self.inspection.project.initialized && !self.inspection.project.complete)
            .then(|| "应用名称 XML 库存不完整，不能安全部署本地化聚合".into())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported_app_names(self)?;
        Ok(if actual.project.complete {
            ValidationIssue::info(
                "APP_NAMES_VALID",
                "六份应用名称 XML 的 UTF-8、app_name 唯一性、长度与 SHA-256 已通过复检",
            )
        } else {
            ValidationIssue::warning(
                "APP_NAMES_INCOMPLETE",
                "应用名称 XML 库存不完整，不能修改、导出或部署",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_app_name_files(&self.working_copy_path, &self.inspection).map(|files| {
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
        let staged = inspect_app_names(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的应用名称与受控工作副本不一致",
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
            self.source_main_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "应用名称聚合",
                backup_issue_code: "APP_NAMES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_app_names(root)?;
                if staged != self.inspection {
                    return Err(export_error("应用名称导出暂存内容与受控工作副本不一致"));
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

fn canonical_main_root(assets_root: &Path) -> Result<PathBuf, CommandError> {
    let main_root = assets_root.parent().ok_or_else(|| {
        CommandError::new("UNSAFE_PATH", "assets 目录缺少 app/src/main 父目录", false)
    })?;
    let metadata = fs::symlink_metadata(main_root).map_err(|error| {
        CommandError::new(
            "INVALID_APPLICATION_IDENTITY",
            format!("无法读取 app/src/main：{error}"),
            true,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_APPLICATION_IDENTITY",
            "app/src/main 必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(main_root).map_err(|error| {
        CommandError::new(
            "INVALID_APPLICATION_IDENTITY",
            format!("无法规范化 app/src/main：{error}"),
            true,
        )
    })
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", message, false).field("selector")
}

fn deployment_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOYMENT_VERIFICATION_FAILED", message, false)
}

fn export_error(message: impl Into<String>) -> CommandError {
    CommandError::new("EXPORT_VERIFICATION_FAILED", message, false)
}
