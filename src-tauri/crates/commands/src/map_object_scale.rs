use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_map_object_scale_with_visibility, inspect_map_object_scale, read_verified_map_object_scale_file,
    MAP_OBJECT_SCALE_FILE,
};
use domain::{
    CanonicalMapObjectScaleProject, CapabilityEntry, CapabilityStatus, CommandError,
    ManagedProjectResourceDescriptor, ValidationIssue,
};
use storage::{prepare_derived_working_copy, prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const MAP_OBJECT_SCALE_IMPORT_ID: &str = "project-map-object-scale";
pub(super) const MAP_OBJECT_SCALE_FORMAT: &str = "map-object-scale-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedMapObjectScale {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) project: CanonicalMapObjectScaleProject,
}

#[derive(Debug)]
pub(super) struct MaterializedMapObjectScaleEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) project: CanonicalMapObjectScaleProject,
    pub(super) changed: bool,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: MAP_OBJECT_SCALE_IMPORT_ID,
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
    let resource = prepare_map_object_scale(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: MAP_OBJECT_SCALE_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                "地图兵模、建筑/设施与旗帜缩放已进入受控工作副本".into()
            } else {
                "当前工程未配置对象缩放；WC2 使用 100% 默认值，首次修改后初始化".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_map_object_scale(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_map_object_scale(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedMapObjectScale, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_map_object_scale(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(MAP_OBJECT_SCALE_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    if let Some(bytes) = read_verified_map_object_scale_file(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(MAP_OBJECT_SCALE_FILE),
            &bytes,
        )?;
    }
    let copied = inspect_map_object_scale(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "地图对象缩放配置进入受控工作副本时领域值或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedMapObjectScale {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        project: source,
    })
}

fn restore_map_object_scale(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedMapObjectScale, CommandError> {
    let project = inspect_map_object_scale(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_map_object_scale(&saved_working_copy_path)?;
    }
    Ok(ImportedMapObjectScale {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        project,
    })
}

pub(super) fn verify_imported_map_object_scale(
    imported: &ImportedMapObjectScale,
) -> Result<CanonicalMapObjectScaleProject, CommandError> {
    let actual = inspect_map_object_scale(&imported.working_copy_path)?;
    if actual != imported.project {
        return Err(working_copy_error(
            "地图对象缩放工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_map_object_scale_edit(
    working_copy_root: &Path,
    imported: &ImportedMapObjectScale,
    operation_id: &str,
    army_scale_percent: u16,
    building_scale_percent: u16,
    construction_scale_percent: u16,
    flag_scale_percent: u16,
    flags_only_with_armies: Option<bool>,
    placements: Option<&std::collections::BTreeMap<String, Option<domain::MapObjectTransform>>>,
) -> Result<MaterializedMapObjectScaleEdit, CommandError> {
    let current = verify_imported_map_object_scale(imported)?;
    let mut generated = generate_map_object_scale_with_visibility(
        army_scale_percent,
        building_scale_percent,
        construction_scale_percent,
        flag_scale_percent,
        flags_only_with_armies.unwrap_or(current.flags_only_with_armies),
    )?;
    if let Some(original) = read_verified_map_object_scale_file(&imported.working_copy_path, &current)? {
        generated = adapters::preserve_map_object_scale_extensions(&original, generated)?;
    }
    if let Some(placements) = placements {
        generated = adapters::patch_map_object_placements(generated, placements)?;
    }
    if current.initialized && current == generated.project {
        return Ok(MaterializedMapObjectScaleEdit {
            working_copy_path: imported.working_copy_path.clone(),
            project: current,
            changed: false,
        });
    }
    let versions_root = working_copy_root
        .join("versions")
        .join(MAP_OBJECT_SCALE_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    write_atomic(
        &transaction.staging_root().join(MAP_OBJECT_SCALE_FILE),
        &generated.bytes,
    )?;
    let project = inspect_map_object_scale(transaction.staging_root())?;
    if project != generated.project {
        return Err(working_copy_error(
            "地图对象缩放派生工作副本与声明式 XML 生成结果不一致",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedMapObjectScaleEdit {
        working_copy_path,
        project,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedMapObjectScale {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor {
            resource_id: MAP_OBJECT_SCALE_IMPORT_ID.into(),
            import_id: MAP_OBJECT_SCALE_IMPORT_ID.into(),
            kind: "map-object-scale".into(),
            format: MAP_OBJECT_SCALE_FORMAT.into(),
            file_names: if self.project.initialized {
                vec![MAP_OBJECT_SCALE_FILE.into()]
            } else {
                Vec::new()
            },
            exportable: self.project.initialized,
            export_blocked_reason: (!self.project.initialized)
                .then(|| "尚未初始化 mapobjectscale.xml，不能导出空配置".into()),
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
        let actual = verify_imported_map_object_scale(self)?;
        Ok(if actual.initialized {
            ValidationIssue::info(
                "MAP_OBJECT_SCALE_VALID",
                format!(
                    "mapobjectscale.xml 已通过复检：兵模 {}%，建筑/设施 {}%，城市/工厂 {}%，旗帜 {}%",
                    actual.army_scale_percent,
                    actual.building_scale_percent,
                    actual
                        .construction_scale_percent
                        .unwrap_or(actual.building_scale_percent),
                    actual.flag_scale_percent,
                ),
            )
        } else {
            ValidationIssue::info(
                "MAP_OBJECT_SCALE_UNINITIALIZED",
                "当前工程未配置 mapobjectscale.xml；WC2 使用 100% 默认对象倍率",
            )
        })
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_verified_map_object_scale_file(&self.working_copy_path, &self.project).map(|file| {
            file.into_iter()
                .map(|bytes| ManagedResourceStateFile {
                    relative_path: MAP_OBJECT_SCALE_FILE.into(),
                    bytes,
                })
                .collect()
        })
    }

    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        if inspect_map_object_scale(root)? != self.project {
            return Err(deployment_error(
                "部署暂存目录中的地图对象缩放与受控工作副本不一致",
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
                "尚未初始化 mapobjectscale.xml，不能导出空配置",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "地图对象缩放",
                backup_issue_code: "MAP_OBJECT_SCALE_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                if inspect_map_object_scale(root)? != self.project {
                    return Err(export_error(
                        "地图对象缩放导出暂存内容与受控工作副本不一致",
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
            "INVALID_MAP_OBJECT_SCALE",
            format!("无法读取 WC2 assets 目录：{error}"),
            true,
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "INVALID_MAP_OBJECT_SCALE",
            "WC2 assets 根必须是非符号链接目录",
            false,
        ));
    }
    fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "INVALID_MAP_OBJECT_SCALE",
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
