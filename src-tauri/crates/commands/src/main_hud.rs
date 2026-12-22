use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    country_content_asset_references, validate_country_content_target,
    encode_main_hud_layout_files, inspect_external_main_hud_asset, inspect_main_hud_resource,
    main_hud_asset_references, read_main_hud_state_files, render_main_hud_asset_preview,
    render_victory_result_preview_decoration,
    set_main_hud_asset_reference, validate_main_hud_layout, MainHudInspection,
    MainHudResourceContract, VictoryResultPreviewDecoration,
};
use domain::{
    CanonicalCountrySelectContent, CountrySelectContentTarget,
    CanonicalMainHudLayout, CanonicalMainHudProject, CapabilityEntry, CapabilityStatus,
    CommandError, MainHudElementId, ManagedProjectResourceDescriptor, ValidationIssue,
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

pub(super) const MAIN_HUD_IMPORT_ID: &str = "project-main-hud";
pub(super) const MAIN_HUD_FORMAT: &str = "main-hud-v1";

pub fn read_import_image(path: &Path) -> Result<Vec<u8>, CommandError> {
    inspect_external_main_hud_asset(path, MainHudElementId::CountrySelectNewPortrait).map(|asset| asset.bytes)
}

#[derive(Debug, Clone)]
pub(super) struct ImportedMainHud {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) contract: MainHudResourceContract,
    pub(super) project: CanonicalMainHudProject,
}

#[derive(Debug, Clone)]
pub(super) enum MainHudMutation {
    ReplaceLayout(Box<CanonicalMainHudLayout>),
    PutAsset {
        element: MainHudElementId,
        source_path: PathBuf,
        country_target: Option<CountrySelectContentTarget>,
    },
    RemoveAsset {
        element: MainHudElementId,
        country_target: Option<CountrySelectContentTarget>,
    },
}

#[derive(Debug)]
pub(super) struct MaterializedMainHudEdit {
    pub(super) working_copy_path: PathBuf,
    pub(super) contract: MainHudResourceContract,
    pub(super) project: CanonicalMainHudProject,
    pub(super) changed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum MainHudPreviewSelector {
    Element(MainHudElementPreviewSelector),
    Decoration(VictoryResultDecorationPreviewSelector),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MainHudElementPreviewSelector {
    element: MainHudElementId,
    #[serde(default)]
    variant: MainHudPreviewVariant,
    #[serde(default)]
    country_target: Option<CountrySelectContentTarget>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VictoryResultDecorationPreviewSelector {
    decoration: VictoryResultDecoration,
}

#[derive(Debug, Deserialize)]
enum VictoryResultDecoration {
    #[serde(rename = "victoryResultRoundLabel")]
    RoundLabel,
    #[serde(rename = "victoryResultRatingLabel")]
    RatingLabel,
    #[serde(rename = "victoryResultMedalsLabel")]
    MedalsLabel,
    #[serde(rename = "victoryResultRankBadge")]
    RankBadge,
    #[serde(rename = "victoryResultCommanderMedal")]
    CommanderMedal,
}

impl From<VictoryResultDecoration> for VictoryResultPreviewDecoration {
    fn from(value: VictoryResultDecoration) -> Self {
        match value {
            VictoryResultDecoration::RoundLabel => Self::RoundLabel,
            VictoryResultDecoration::RatingLabel => Self::RatingLabel,
            VictoryResultDecoration::MedalsLabel => Self::MedalsLabel,
            VictoryResultDecoration::RankBadge => Self::RankBadge,
            VictoryResultDecoration::CommanderMedal => Self::CommanderMedal,
        }
    }
}


#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum MainHudPreviewVariant {
    #[default]
    Normal,
    Wide,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: MAIN_HUD_IMPORT_ID,
        source_root: ManagedResourceSourceRoot::Assets,
        prepare: prepare_registered_main_hud,
        restore: restore_registered_main_hud,
    }
}

fn prepare_registered_main_hud(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ManagedResourcePreparation, CommandError> {
    let resource = prepare_project_main_hud(working_copy_root, assets_root, operation_id)?;
    let initialized = resource.project.initialized;
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: "main-hud-working-copy".into(),
            status: CapabilityStatus::Supported,
            message: if initialized {
                "主 HUD JSON、XML 与素材库存已进入项目级受控工作副本".into()
            } else {
                "工程未提供主 HUD 配置；编辑器提供未标脏的规范默认投影，首次真实修改后初始化".into()
            },
        }],
        warnings: Vec::new(),
    })
}

fn restore_registered_main_hud(
    request: ManagedResourceRestoreRequest,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    restore_project_main_hud(
        request.source_path,
        request.working_copy_path,
        request.saved_working_copy_path,
    )
    .map(|resource| Box::new(resource) as Box<dyn ManagedProjectResource>)
}

fn prepare_project_main_hud(
    working_copy_root: &Path,
    assets_root: &Path,
    operation_id: &str,
) -> Result<ImportedMainHud, CommandError> {
    let source_assets_root = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "MAIN_HUD_WORKING_COPY_FAILED",
            format!("无法规范化主 HUD 资产根目录：{error}"),
            true,
        )
    })?;
    let source = inspect_main_hud_resource(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(MAIN_HUD_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_main_hud_state_files(&source_assets_root, &source.contract)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_main_hud_resource(transaction.staging_root())?;
    if copied != source {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "主 HUD 进入受控工作副本时布局、库存或文件身份发生变化",
            false,
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedMainHud {
        source_assets_root,
        saved_working_copy_path: working_copy_path.clone(),
        working_copy_path,
        contract: source.contract,
        project: source.project,
    })
}

fn restore_project_main_hud(
    source_assets_root: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
) -> Result<ImportedMainHud, CommandError> {
    let current = inspect_main_hud_resource(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_main_hud_resource(&saved_working_copy_path)?;
    }
    Ok(ImportedMainHud {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        contract: current.contract,
        project: current.project,
    })
}

pub(super) fn verify_imported_main_hud(
    imported: &ImportedMainHud,
) -> Result<MainHudInspection, CommandError> {
    let actual = inspect_main_hud_resource(&imported.working_copy_path)?;
    if actual.contract != imported.contract || actual.project != imported.project {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "主 HUD 工作副本的磁盘合约与注册状态不一致",
            false,
        ));
    }
    Ok(actual)
}

pub(super) fn materialize_main_hud_edit(
    working_copy_root: &Path,
    imported: &ImportedMainHud,
    operation_id: &str,
    mutation: MainHudMutation,
) -> Result<MaterializedMainHudEdit, CommandError> {
    verify_imported_main_hud(imported)?;
    let mut layout = imported.project.layout.clone();
    let mut asset_write = None;
    let mut removable_asset = None;
    match mutation {
        MainHudMutation::ReplaceLayout(next) => {
            validate_main_hud_layout(&next)?;
            if main_hud_asset_references(&next) != main_hud_asset_references(&layout)
                || country_content_asset_references(&next) != country_content_asset_references(&layout) {
                return Err(CommandError::new(
                    "MAIN_HUD_ASSET_REFERENCE_LOCKED",
                    "布局命令不能修改素材路径；请通过固定构件素材命令导入或移除图片",
                    false,
                )
                .field("layout"));
            }
            layout = *next;
        }
        MainHudMutation::PutAsset {
            element,
            source_path,
            country_target,
        } => {
            let mut asset = inspect_external_main_hud_asset(&source_path, element)?;
            let previous = if let Some(target) = country_target {
                let reference = country_asset_reference(&mut layout, &target, element)?;
                let previous = reference.clone();
                let extension = asset.relative_path.rsplit('.').next().unwrap_or("png");
                asset.relative_path = format!("main_hud/country_{}_{}_{}.{}",
                    target.conquest_index, target.country_id.to_ascii_lowercase(), element.file_stem(), extension);
                asset.asset.path = asset.relative_path.clone();
                *reference = asset.relative_path.clone();
                previous
            } else {
                let previous = main_hud_asset_references(&layout).get(&element).cloned().unwrap_or_default();
                set_main_hud_asset_reference(&mut layout, element, asset.relative_path.clone());
                previous
            };
            if !previous.is_empty() && previous != asset.relative_path {
                removable_asset = Some(previous);
            }
            asset_write = Some(asset);
        }
        MainHudMutation::RemoveAsset { element, country_target } => {
            let previous = if let Some(target) = country_target {
                std::mem::take(country_asset_reference(&mut layout, &target, element)?)
            } else {
                let previous = main_hud_asset_references(&layout).get(&element).cloned().unwrap_or_default();
                set_main_hud_asset_reference(&mut layout, element, String::new());
                previous
            };
            if previous.is_empty() {
                return Ok(unchanged(imported));
            }
            removable_asset = Some(previous);
        }
    }
    if imported.project.initialized
        && layout == imported.project.layout
        && asset_write.is_none()
        && removable_asset.is_none()
    {
        return Ok(unchanged(imported));
    }

    let versions_root = working_copy_root.join("versions").join(MAIN_HUD_IMPORT_ID);
    validate_main_hud_layout(&layout)?;
    let transaction =
        prepare_derived_working_copy(&imported.working_copy_path, &versions_root, operation_id)?;
    if let Some(asset) = &asset_write {
        write_atomic(
            &transaction.staging_root().join(&asset.relative_path),
            &asset.bytes,
        )?;
    }
    if let Some(path) = removable_asset {
        let still_referenced = main_hud_asset_references(&layout)
            .values()
            .any(|reference| reference == &path)
            || country_content_asset_references(&layout).values().any(|reference| reference == &path);
        if !still_referenced {
            remove_staged_asset(transaction.staging_root(), &path)?;
        }
    }
    for state in encode_main_hud_layout_files(&layout)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let inspected = inspect_main_hud_resource(transaction.staging_root())?;
    if !inspected.project.initialized || inspected.project.layout != layout {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "主 HUD 派生工作副本与声明式变更不一致",
            false,
        ));
    }
    if inspected.project == imported.project {
        return Ok(unchanged(imported));
    }
    let working_copy_path = transaction.commit()?;
    Ok(MaterializedMainHudEdit {
        working_copy_path,
        contract: inspected.contract,
        project: inspected.project,
        changed: true,
    })
}

fn country_asset_reference<'a>(
    layout: &'a mut CanonicalMainHudLayout,
    target: &CountrySelectContentTarget,
    element: MainHudElementId,
) -> Result<&'a mut String, CommandError> {
    validate_country_content_target(target.conquest_index, &target.country_id)?;
    if element != MainHudElementId::CountrySelectNewPortrait {
        return Err(preview_error("欧三页面国家专属素材仅支持人物图"));
    }
    let countries = &mut layout.country_select_new_page.countries;
    let index = countries.iter().position(|entry| entry.conquest_index == target.conquest_index
        && entry.country_id.eq_ignore_ascii_case(&target.country_id)).unwrap_or_else(|| {
        countries.push(CanonicalCountrySelectContent {
            conquest_index: target.conquest_index,
            country_id: target.country_id.clone(),
            ..CanonicalCountrySelectContent::default()
        });
        countries.len() - 1
    });
    let entry = &mut countries[index];
    Ok(&mut entry.portrait)
}

fn unchanged(imported: &ImportedMainHud) -> MaterializedMainHudEdit {
    MaterializedMainHudEdit {
        working_copy_path: imported.working_copy_path.clone(),
        contract: imported.contract.clone(),
        project: imported.project.clone(),
        changed: false,
    }
}

fn remove_staged_asset(root: &Path, relative_path: &str) -> Result<(), CommandError> {
    let Some(file_name) = relative_path.strip_prefix("main_hud/") else {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "主 HUD 待删除素材越出 main_hud 目录",
            false,
        ));
    };
    if file_name.is_empty()
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains("..")
        || file_name.contains(':')
    {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "主 HUD 待删除素材路径不安全",
            false,
        ));
    }
    let path = root.join("main_hud").join(file_name);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_file() => {
            fs::remove_file(&path).map_err(|error| {
                CommandError::new(
                    "MAIN_HUD_WORKING_COPY_FAILED",
                    format!("无法从派生工作副本移除旧素材：{error}"),
                    true,
                )
            })
        }
        Ok(_) => Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "主 HUD 待删除素材不是普通文件",
            false,
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(CommandError::new(
            "MAIN_HUD_WORKING_COPY_FAILED",
            format!("无法检查主 HUD 旧素材：{error}"),
            true,
        )),
    }
}

impl ManagedProjectResource for ImportedMainHud {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        ManagedProjectResourceDescriptor {
            resource_id: MAIN_HUD_IMPORT_ID.into(),
            import_id: MAIN_HUD_IMPORT_ID.into(),
            kind: "main-hud".into(),
            format: MAIN_HUD_FORMAT.into(),
            file_names: self.contract.file_names(),
            exportable: self.project.initialized,
            export_blocked_reason: (!self.project.initialized)
                .then(|| "主 HUD 尚未初始化；请先保存布局或导入素材".into()),
            export_blocked_reason_key: (!self.project.initialized)
                .then(|| "main-hud.export.uninitialized".into()),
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

    fn deployment_blocker(&self) -> Option<String> {
        let defaults = domain::default_interface_screen_elements();
        let changed = ["battleIntroTitle", "battleIntroAge", "battleIntroDescription", "battleIntroVictory", "battleIntroGreatVictory", "countrySelectVictoryText"]
            .iter().any(|id| self.project.layout.interface_screens.get(*id) != defaults.get(*id));
        if !changed { return None; }
        let source = self.source_assets_root.parent().map(|p| p.join("cpp/code/MainHudConfig.h"));
        if source.and_then(|p| fs::read_to_string(p).ok()).is_some_and(|s| s.contains("#define WC2_VICTORY_LAYOUT_VERSION 1")) { None }
        else { Some("目标游戏尚不支持胜利文字布局，请同步新版游戏工程逻辑后部署".into()) }
    }

    fn checkpoint(&mut self) {
        self.saved_working_copy_path = self.working_copy_path.clone();
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        verify_imported_main_hud(self)?;
        Ok(ValidationIssue::info(
            "MAIN_HUD_WORKING_COPY_VALID",
            "主 HUD JSON/XML、素材库存、真实图片格式与 SHA-256 已通过复检",
        ))
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<MainHudPreviewSelector>(selector.clone())
            .map_err(|error| preview_error(format!("主 HUD 预览 selector 无效：{error}")))?;
        match selector {
            MainHudPreviewSelector::Element(selector) => {
                let mut project = self.project.clone();
                if let Some(target) = selector.country_target {
                    let reference = country_asset_reference(&mut project.layout, &target, selector.element)?.clone();
                    if !reference.is_empty() {
                        set_main_hud_asset_reference(&mut project.layout, selector.element, reference);
                    } else if main_hud_asset_references(&project.layout).get(&selector.element).is_none_or(String::is_empty) {
                        return adapters::render_country_select_source_portrait(&self.source_assets_root, target.conquest_index, &target.country_id);
                    }
                }
                render_main_hud_asset_preview(
                &self.working_copy_path,
                &self.source_assets_root,
                &self.contract,
                &project,
                selector.element,
                matches!(selector.variant, MainHudPreviewVariant::Wide),
                )
            },
            MainHudPreviewSelector::Decoration(selector) => {
                render_victory_result_preview_decoration(
                    &self.source_assets_root,
                    selector.decoration.into(),
                )
            }
        }
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_main_hud_state_files(&self.working_copy_path, &self.contract).map(|files| {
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
        let staged = inspect_main_hud_resource(root)?;
        if staged.contract != self.contract || staged.project != self.project {
            return Err(CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                "部署暂存目录中的主 HUD 与受控工作副本不一致",
                false,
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
                "MAIN_HUD_NOT_INITIALIZED",
                "主 HUD 尚未初始化，不能导出空的默认投影；请先保存布局或导入素材",
                false,
            )
            .field("importId"));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "主 HUD 聚合",
                backup_issue_code: "MAIN_HUD_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |staging_root| {
                let staged = inspect_main_hud_resource(staging_root)?;
                if staged.contract != self.contract || staged.project != self.project {
                    return Err(CommandError::new(
                        "EXPORT_VERIFICATION_FAILED",
                        "主 HUD 导出暂存内容与受控工作副本不一致",
                        false,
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

impl crate::WorkspaceService {
    pub fn query_country_select_source_content(
        &self,
        request: domain::CommandEnvelope<u32>,
    ) -> Result<domain::CommandResult<Vec<adapters::CountrySelectSourceContent>>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let resource = self.managed_resources.get_typed::<ImportedMainHud>(MAIN_HUD_IMPORT_ID)
            .ok_or_else(|| preview_error("主界面资源尚未载入"))?;
        Ok(domain::CommandResult {
            operation_id: request.operation_id,
            revision: self.project_summary()?.revision,
            value: adapters::read_country_select_source_content(&resource.source_assets_root, request.payload)?,
            warnings: Vec::new(),
        })
    }
}

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MANAGED_RESOURCE_PREVIEW", message, false).field("selector")
}
