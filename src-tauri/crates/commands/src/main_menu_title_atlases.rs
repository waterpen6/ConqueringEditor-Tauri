use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    generate_main_menu_layout_file, generate_main_menu_title_atlas_files,
    inspect_main_menu_title_atlases, read_main_menu_title_atlas_files,
    render_main_menu_title_atlas_preview, MainMenuTitleAtlasInspection,
};
use domain::{
    CanonicalMainMenuLayout, CapabilityEntry, CapabilityStatus, CommandError,
    MainMenuTitleAtlasLocale, ManagedProjectResourceDescriptor, ValidationIssue,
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

pub(super) const MAIN_MENU_TITLE_ATLASES_IMPORT_ID: &str = "project-main-menu-title-atlases";
pub(super) const MAIN_MENU_TITLE_ATLASES_FORMAT: &str = "main-menu-title-atlases-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedMainMenuTitleAtlases {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: MainMenuTitleAtlasInspection,
}

#[derive(Debug)]
pub(super) struct MaterializedMainMenuTitleAtlasEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) inspection: MainMenuTitleAtlasInspection,
    pub(super) changed: bool,
}

#[derive(Debug, Clone)]
pub(super) enum MainMenuTitleAtlasMutation {
    ReplaceImage(PathBuf),
    RestoreImage,
    SetLayout(CanonicalMainMenuLayout),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MainMenuTitleAtlasPreviewSelector {
    locale: MainMenuTitleAtlasLocale,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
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
    let project = &resource.inspection.project;
    let mut warnings = Vec::new();
    if project.initialized && !project.complete {
        warnings.push(ValidationIssue::warning(
            "MAIN_MENU_TITLE_ATLASES_INCOMPLETE",
            "主菜单标题图集库存不完整；导出和部署已阻断，缺失 XML 时不会猜测修复",
        ));
    }
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: MAIN_MENU_TITLE_ATLASES_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: "支持严格复检两套单精灵标题图集，并从同一源图同步生成两张 989x204 PNG".into(),
        }],
        warnings,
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
) -> Result<ImportedMainMenuTitleAtlases, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_main_menu_title_atlases(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(MAIN_MENU_TITLE_ATLASES_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_main_menu_title_atlas_files(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_main_menu_title_atlases(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "主菜单标题图集进入受控工作副本时库存或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedMainMenuTitleAtlases {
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
) -> Result<ImportedMainMenuTitleAtlases, CommandError> {
    let inspection = inspect_main_menu_title_atlases(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_main_menu_title_atlases(&saved_working_copy_path)?;
    }
    Ok(ImportedMainMenuTitleAtlases {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedMainMenuTitleAtlases,
) -> Result<MainMenuTitleAtlasInspection, CommandError> {
    let actual = inspect_main_menu_title_atlases(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "主菜单标题图集工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_edit(
    working_copy_root: &Path,
    imported: &ImportedMainMenuTitleAtlases,
    operation_id: &str,
    mutation: &MainMenuTitleAtlasMutation,
) -> Result<MaterializedMainMenuTitleAtlasEdit, CommandError> {
    verify_imported(imported)?;
    let generated = match mutation {
        MainMenuTitleAtlasMutation::ReplaceImage(source_path) => {
            generate_main_menu_title_atlas_files(
                source_path,
                &imported.working_copy_path,
                &imported.inspection,
            )?
        }
        MainMenuTitleAtlasMutation::RestoreImage => {
            let source = inspect_main_menu_title_atlases(&imported.source_assets_root)?;
            let atlas = source.project.atlases.first().ok_or_else(|| {
                working_copy_error("游戏原始标题图集没有可恢复的纹理")
            })?;
            generate_main_menu_title_atlas_files(
                &imported.source_assets_root.join(&atlas.texture_path),
                &imported.working_copy_path,
                &imported.inspection,
            )?
        }
        MainMenuTitleAtlasMutation::SetLayout(layout) => vec![generate_main_menu_layout_file(
            &imported.working_copy_path,
            &imported.inspection,
            layout,
        )?],
    };
    let versions_root = working_copy_root
        .join("versions")
        .join(MAIN_MENU_TITLE_ATLASES_IMPORT_ID);
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    for state in generated {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let inspected = inspect_main_menu_title_atlases(transaction.staging_root())?;
    let generated_contract_valid = match mutation {
        MainMenuTitleAtlasMutation::ReplaceImage(_) | MainMenuTitleAtlasMutation::RestoreImage => {
            inspected.project.complete && inspected.project.synchronized
        }
        MainMenuTitleAtlasMutation::SetLayout(layout) => {
            inspected.project.layout_initialized && &inspected.project.layout == layout
        }
    };
    if !generated_contract_valid {
        return Err(working_copy_error(
            "主菜单界面派生工作副本未形成请求的完整资源状态",
        ));
    }
    if inspected == imported.inspection {
        return Ok(MaterializedMainMenuTitleAtlasEdit {
            working_copy_path: imported.working_copy_path.clone(),
            inspection: inspected,
            changed: false,
        });
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedMainMenuTitleAtlasEdit {
        working_copy_path,
        inspection: inspected,
        changed: true,
    })
}

impl ManagedProjectResource for ImportedMainMenuTitleAtlases {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let complete = self.inspection.project.complete;
        ManagedProjectResourceDescriptor {
            resource_id: MAIN_MENU_TITLE_ATLASES_IMPORT_ID.into(),
            import_id: MAIN_MENU_TITLE_ATLASES_IMPORT_ID.into(),
            kind: "main-menu-title-atlases".into(),
            format: MAIN_MENU_TITLE_ATLASES_FORMAT.into(),
            file_names: self.inspection.files.keys().cloned().collect(),
            exportable: complete,
            export_blocked_reason: (!complete)
                .then(|| "主菜单标题图集必须完整包含两份 XML 与两张 989x204 PNG".into()),
            export_blocked_reason_key: (!complete)
                .then(|| "interface.titles.export.incomplete".into()),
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
        (self.inspection.project.initialized && !self.inspection.project.complete)
            .then(|| "主菜单标题图集库存不完整，必须恢复双 XML/PNG 原子集合后才能部署".into())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        Ok(if actual.project.complete {
            ValidationIssue::info(
                "MAIN_MENU_TITLE_ATLASES_VALID",
                "两套标题 XML 单精灵边界、PNG 尺寸、长度与 SHA-256 已通过复检",
            )
        } else if actual.project.initialized {
            ValidationIssue::warning(
                "MAIN_MENU_TITLE_ATLASES_INCOMPLETE",
                "主菜单标题图集库存不完整，可检查来源但不能导出或部署",
            )
        } else {
            ValidationIssue::info(
                "MAIN_MENU_TITLE_ATLASES_UNINITIALIZED",
                "当前工程没有主菜单标题图集；编辑器只会在显式选择源图后初始化",
            )
        })
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<MainMenuTitleAtlasPreviewSelector>(
            selector.clone(),
        )
        .map_err(|error| preview_error(format!("主菜单标题图集预览 selector 无效：{error}")))?;
        render_main_menu_title_atlas_preview(
            &self.working_copy_path,
            &self.inspection,
            selector.locale,
        )
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_main_menu_title_atlas_files(&self.working_copy_path, &self.inspection).map(|files| {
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
        let staged = inspect_main_menu_title_atlases(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的主菜单标题图集与受控工作副本不一致",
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
        if !self.inspection.project.complete {
            return Err(CommandError::new(
                "MAIN_MENU_TITLE_ATLASES_INCOMPLETE",
                "主菜单标题图集库存不完整，拒绝有损导出",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "主菜单标题图集",
                backup_issue_code: "MAIN_MENU_TITLE_ATLASES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_main_menu_title_atlases(root)?;
                if staged != self.inspection {
                    return Err(export_error(
                        "主菜单标题图集导出暂存内容与受控工作副本不一致",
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

fn canonical_assets_root(path: &Path) -> Result<PathBuf, CommandError> {
    fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "MAIN_MENU_TITLE_ATLAS_WORKING_COPY_FAILED",
            format!("无法规范化 WC2 assets 根目录：{error}"),
            true,
        )
    })
}

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", message, false).field("selector")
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
