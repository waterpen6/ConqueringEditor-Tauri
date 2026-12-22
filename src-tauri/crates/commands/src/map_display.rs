use std::{fs, path::{Path, PathBuf}};

use adapters::{
    generate_map_display, inspect_map_display, read_verified_map_display_file, MAP_DISPLAY_FILE,
};
use domain::{
    CanonicalFogOfWarOverride, CanonicalMapDisplayOverride, CanonicalMapDisplayProject,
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

pub(super) const MAP_DISPLAY_IMPORT_ID: &str = "project-map-display";
pub(super) const MAP_DISPLAY_FORMAT: &str = "map-display-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedMapDisplay {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) project: CanonicalMapDisplayProject,
}

#[derive(Debug)]
pub(super) struct MaterializedMapDisplayEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) project: CanonicalMapDisplayProject,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: MAP_DISPLAY_IMPORT_ID,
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
    let resource = prepare_map_display(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    let override_count = resource.project.scenario_overrides.len();
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: MAP_DISPLAY_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                format!(
                    "地图显示倍率已进入受控工作副本，包含 {override_count} 个单剧本覆盖"
                )
            } else {
                "当前工程未配置地图显示倍率；运行端使用 100% 默认值，首次修改后初始化".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_map_display(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_map_display(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedMapDisplay, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_map_display(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(MAP_DISPLAY_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    if let Some(bytes) = read_verified_map_display_file(&source_assets_root, &source)? {
        write_atomic(&transaction.staging_root().join(MAP_DISPLAY_FILE), &bytes)?;
    }
    let copied = inspect_map_display(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "地图显示配置进入受控工作副本时领域值或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedMapDisplay {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        project: source,
    })
}

fn restore_map_display(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedMapDisplay, CommandError> {
    let project = inspect_map_display(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_map_display(&saved_working_copy_path)?;
    }
    Ok(ImportedMapDisplay {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        project,
    })
}

pub(super) fn verify_imported_map_display(
    imported: &ImportedMapDisplay,
) -> Result<CanonicalMapDisplayProject, CommandError> {
    let actual = inspect_map_display(&imported.working_copy_path)?;
    if actual != imported.project {
        return Err(working_copy_error(
            "地图显示配置工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_map_display_edit(
    working_copy_root: &Path,
    imported: &ImportedMapDisplay,
    operation_id: &str,
    global_scale_percent: u16,
    scenario_overrides: &[CanonicalMapDisplayOverride],
    fog_overrides: &[CanonicalFogOfWarOverride],
) -> Result<MaterializedMapDisplayEdit, CommandError> {
    let current = verify_imported_map_display(imported)?;
    let generated = generate_map_display(global_scale_percent, scenario_overrides, fog_overrides)?;
    if current.initialized && current == generated.project {
        return Ok(MaterializedMapDisplayEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: current,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(MAP_DISPLAY_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(MAP_DISPLAY_FILE),
        &generated.bytes,
    )?;
    let project = inspect_map_display(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "地图显示配置派生工作副本与声明式 XML 生成结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedMapDisplayEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedMapDisplay {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor {
            resource_id: MAP_DISPLAY_IMPORT_ID.into(),
            import_id: MAP_DISPLAY_IMPORT_ID.into(),
            kind: "map-display".into(),
            format: MAP_DISPLAY_FORMAT.into(),
            file_names: if self.project.initialized {
                vec![MAP_DISPLAY_FILE.into()]
            } else {
                Vec::new()
            },
            exportable: self.project.initialized,
            export_blocked_reason: (!self.project.initialized)
                .then(|| "尚未初始化 mapdisplay.xml，不能导出空配置".into()),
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
        let actual = verify_imported_map_display(self)?;
        Ok(if actual.initialized {
            ValidationIssue::info(
                "MAP_DISPLAY_VALID",
                format!(
                    "mapdisplay.xml 的全局倍率及 {} 个单剧本覆盖已通过复检",
                    actual.scenario_overrides.len()
                ),
            )
        } else {
            ValidationIssue::info(
                "MAP_DISPLAY_UNINITIALIZED",
                "当前工程未配置 mapdisplay.xml；WC2 使用 100% 默认显示倍率",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_verified_map_display_file(&self.working_copy_path, &self.project).map(|file| {
            file.into_iter()
                .map(|bytes| ManagedResourceStateFile {
                    relative_path: MAP_DISPLAY_FILE.into(),
                    bytes,
                })
                .collect()
        })
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        if inspect_map_display(root)? != self.project {
            return Err(deployment_error(
                "部署暂存目录中的地图显示配置与受控工作副本不一致",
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
                "尚未初始化 mapdisplay.xml，不能导出空配置",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "地图显示倍率",
                backup_issue_code: "MAP_DISPLAY_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                if inspect_map_display(root)? != self.project {
                    return Err(export_error(
                        "地图显示配置导出暂存内容与受控工作副本不一致",
                    ));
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

fn canonical_assets_root(root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root).map_err(|error| {
        CommandError::new(
            "INVALID_MAP_DISPLAY",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_MAP_DISPLAY",
            "WC2 assets 根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "INVALID_MAP_DISPLAY",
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
