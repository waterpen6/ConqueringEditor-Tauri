use std::{
    fs,
    path::{Path, PathBuf},
};

use adapters::{
    inspect_campaign_card_atlases, read_campaign_card_atlas_files,
    render_campaign_card_sprite_preview, render_conquest_background_preview,
    render_conquest_button_preview, render_main_menu_sprite_preview,
    CampaignCardAtlasInspection, CampaignCardPreviewLayer, MainMenuPreviewSprite,
};
use domain::{
    CampaignCardSeries, CapabilityEntry, CapabilityStatus, CommandError,
    ManagedProjectResourceDescriptor, ValidationIssue,
};
use serde::Deserialize;
use serde_json::Value;
use storage::{prepare_working_copy, write_atomic};

use crate::managed_resources::{
    export_managed_directory, ManagedDirectoryExportRequest, ManagedProjectResource,
    ManagedResourceExportReceipt, ManagedResourcePreparation, ManagedResourceProviderRegistration,
    ManagedResourceRestoreRequest, ManagedResourceSessionState, ManagedResourceSourceRoot,
    ManagedResourceStateFile,
};

pub(super) const CAMPAIGN_CARD_ATLASES_IMPORT_ID: &str = "project-campaign-card-atlases";
pub(super) const CAMPAIGN_CARD_ATLASES_FORMAT: &str = "campaign-card-atlases-v1";

#[derive(Debug, Clone)]
pub(super) struct ImportedCampaignCardAtlases {
    pub(super) source_assets_root: PathBuf,
    pub(super) working_copy_path: PathBuf,
    pub(super) saved_working_copy_path: PathBuf,
    pub(super) inspection: CampaignCardAtlasInspection,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CampaignCardSeriesPreviewSelector {
    series: CampaignCardSeries,
    layer: CampaignCardPreviewLayerSelector,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConquestButtonPreviewSelector {
    conquest_index: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConquestBackgroundPreviewSelector {
    conquest_background_index: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MainMenuSpritePreviewSelector {
    main_menu_sprite: MainMenuPreviewSpriteSelector,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum MainMenuPreviewSpriteSelector {
    Button,
    CampaignLabel,
    ConquestLabel,
    TutorialLabel,
    CommanderLabel,
    OptionsLabel,
    QuitGameLabel,
    MoreGameButton,
    MailButton,
    NewGameTip,
}

impl From<MainMenuPreviewSpriteSelector> for MainMenuPreviewSprite {
    fn from(value: MainMenuPreviewSpriteSelector) -> Self {
        match value {
            MainMenuPreviewSpriteSelector::Button => Self::Button,
            MainMenuPreviewSpriteSelector::CampaignLabel => Self::CampaignLabel,
            MainMenuPreviewSpriteSelector::ConquestLabel => Self::ConquestLabel,
            MainMenuPreviewSpriteSelector::TutorialLabel => Self::TutorialLabel,
            MainMenuPreviewSpriteSelector::CommanderLabel => Self::CommanderLabel,
            MainMenuPreviewSpriteSelector::OptionsLabel => Self::OptionsLabel,
            MainMenuPreviewSpriteSelector::QuitGameLabel => Self::QuitGameLabel,
            MainMenuPreviewSpriteSelector::MoreGameButton => Self::MoreGameButton,
            MainMenuPreviewSpriteSelector::MailButton => Self::MailButton,
            MainMenuPreviewSpriteSelector::NewGameTip => Self::NewGameTip,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CampaignCardPreviewSelector {
    Campaign(CampaignCardSeriesPreviewSelector),
    MainMenu(MainMenuSpritePreviewSelector),
    ConquestBackground(ConquestBackgroundPreviewSelector),
    Conquest(ConquestButtonPreviewSelector),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum CampaignCardPreviewLayerSelector {
    Base,
    Title,
    Composition,
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration {
        resource_id: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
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
            "CAMPAIGN_CARD_ATLASES_INCOMPLETE",
            "四大战役卡片共享 atlas 库存不完整；替换、导出和部署已阻断",
        ));
    }
    Ok(ManagedResourcePreparation {
        resource: Some(Box::new(resource)),
        capabilities: vec![CapabilityEntry {
            capability: CAMPAIGN_CARD_ATLASES_FORMAT.into(),
            status: CapabilityStatus::Supported,
            message: "支持四张 424x151 成品卡、征服入口图片、500x500 征服内部背景、最终组合预览和受限像素复检；文字编辑能力由战役卡组合模块与中文字符串表共同门禁".into(),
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
) -> Result<ImportedCampaignCardAtlases, CommandError> {
    let source_assets_root = canonical_assets_root(assets_root)?;
    let source = inspect_campaign_card_atlases(&source_assets_root)?;
    let transaction_root = working_copy_root
        .join("project-resources")
        .join(CAMPAIGN_CARD_ATLASES_IMPORT_ID);
    let transaction = prepare_working_copy(&transaction_root, operation_id)?;
    for state in read_campaign_card_atlas_files(&source_assets_root, &source)? {
        write_atomic(
            &transaction.staging_root().join(&state.relative_path),
            &state.bytes,
        )?;
    }
    let copied = inspect_campaign_card_atlases(transaction.staging_root())?;
    if copied != source {
        return Err(working_copy_error(
            "四大战役卡片进入受控工作副本时库存或文件身份发生变化",
        ));
    }
    let working_copy_path = transaction.commit()?;
    Ok(ImportedCampaignCardAtlases {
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
) -> Result<ImportedCampaignCardAtlases, CommandError> {
    let inspection = inspect_campaign_card_atlases(&working_copy_path)?;
    if saved_working_copy_path != working_copy_path {
        inspect_campaign_card_atlases(&saved_working_copy_path)?;
    }
    Ok(ImportedCampaignCardAtlases {
        source_assets_root,
        working_copy_path,
        saved_working_copy_path,
        inspection,
    })
}

pub(super) fn verify_imported(
    imported: &ImportedCampaignCardAtlases,
) -> Result<CampaignCardAtlasInspection, CommandError> {
    let actual = inspect_campaign_card_atlases(&imported.working_copy_path)?;
    if actual != imported.inspection {
        return Err(working_copy_error(
            "四大战役卡片工作副本的磁盘内容与注册状态不一致",
        ));
    }
    Ok(actual)
}

impl ManagedProjectResource for ImportedCampaignCardAtlases {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let project = &self.inspection.project;
        let atlas_incomplete = project.initialized && !project.complete;
        let exportable = !self.inspection.files.is_empty() && !atlas_incomplete;
        ManagedProjectResourceDescriptor {
            resource_id: CAMPAIGN_CARD_ATLASES_IMPORT_ID.into(),
            import_id: CAMPAIGN_CARD_ATLASES_IMPORT_ID.into(),
            kind: "campaign-card-atlases".into(),
            format: CAMPAIGN_CARD_ATLASES_FORMAT.into(),
            file_names: self.inspection.files.keys().cloned().collect(),
            exportable,
            export_blocked_reason: (!exportable).then(|| {
                if atlas_incomplete {
                    "四大战役卡片必须完整包含双 atlas XML 与双纹理".into()
                } else {
                    "当前工程没有可导出的战役或征服视觉资源".into()
                }
            }),
            export_blocked_reason_key: atlas_incomplete
                .then(|| "interface.campaign-cards.export.incomplete".into()),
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
            .then(|| "四大战役卡片共享 atlas 库存不完整，必须恢复四文件后才能部署".into())
    }

    fn validate(&self) -> Result<ValidationIssue, CommandError> {
        let actual = verify_imported(self)?;
        Ok(if actual.project.complete {
            ValidationIssue::info(
                "CAMPAIGN_CARD_ATLASES_VALID",
                "四张底图、标题精灵及已存在的征服入口与内部背景资源已通过边界、格式、尺寸和 SHA-256 复检",
            )
        } else if actual.project.initialized {
            ValidationIssue::warning(
                "CAMPAIGN_CARD_ATLASES_INCOMPLETE",
                "四大战役卡片共享 atlas 库存不完整，不能替换、导出或部署",
            )
        } else if !actual.files.is_empty() {
            ValidationIssue::info(
                "CONQUEST_BACKGROUNDS_VALID",
                "已存在的征服内部背景资源已通过格式、尺寸和 SHA-256 复检",
            )
        } else {
            ValidationIssue::info(
                "CAMPAIGN_CARD_ATLASES_UNINITIALIZED",
                "当前工程没有四大战役卡片共享 atlas；编辑器不会猜测生成共享资源",
            )
        })
    }

    fn image_preview_png(&self, selector: &Value) -> Result<Vec<u8>, CommandError> {
        let selector = serde_json::from_value::<CampaignCardPreviewSelector>(selector.clone())
            .map_err(|error| preview_error(format!("四大战役卡片预览 selector 无效：{error}")))?;
        match selector {
            CampaignCardPreviewSelector::Campaign(selector) => {
                let layer = match selector.layer {
                    CampaignCardPreviewLayerSelector::Base => CampaignCardPreviewLayer::Base,
                    CampaignCardPreviewLayerSelector::Title => CampaignCardPreviewLayer::Title,
                    CampaignCardPreviewLayerSelector::Composition => {
                        CampaignCardPreviewLayer::Composition
                    }
                };
                render_campaign_card_sprite_preview(
                    &self.working_copy_path,
                    &self.inspection,
                    selector.series,
                    layer,
                )
            }
            CampaignCardPreviewSelector::MainMenu(selector) => {
                render_main_menu_sprite_preview(
                    &self.working_copy_path,
                    &self.inspection,
                    selector.main_menu_sprite.into(),
                )
            }
            CampaignCardPreviewSelector::Conquest(selector) => render_conquest_button_preview(
                &self.working_copy_path,
                &self.inspection,
                selector.conquest_index,
            ),
            CampaignCardPreviewSelector::ConquestBackground(selector) => {
                render_conquest_background_preview(
                    &self.working_copy_path,
                    &self.inspection,
                    &self.source_assets_root,
                    selector.conquest_background_index,
                )
            }
        }
    }

    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        read_campaign_card_atlas_files(&self.working_copy_path, &self.inspection).map(|files| {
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
        let staged = inspect_campaign_card_atlases(root)?;
        if staged != self.inspection {
            return Err(deployment_error(
                "部署暂存目录中的四大战役卡片与受控工作副本不一致",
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
        if self.inspection.project.initialized && !self.inspection.project.complete {
            return Err(CommandError::new(
                "CAMPAIGN_CARD_ATLASES_INCOMPLETE",
                "四大战役卡片共享 atlas 库存不完整，拒绝有损导出",
                false,
            ));
        }
        if self.inspection.files.is_empty() {
            return Err(CommandError::new(
                "CAMPAIGN_CARD_ATLASES_UNINITIALIZED",
                "当前工程没有可导出的战役或征服视觉资源",
                false,
            ));
        }
        let protected_roots = [
            self.working_copy_path.as_path(),
            self.source_assets_root.as_path(),
        ];
        export_managed_directory(
            ManagedDirectoryExportRequest {
                resource_label: "战役与征服视觉资源",
                backup_issue_code: "CAMPAIGN_CARD_ATLASES_EXPORT_BACKUP_RETAINED",
                target,
                transaction_root,
                operation_id,
                protected_roots: &protected_roots,
                state_files: self.state_files()?,
            },
            |root| {
                let staged = inspect_campaign_card_atlases(root)?;
                if staged != self.inspection {
                    return Err(export_error("四大战役卡片导出暂存内容与受控工作副本不一致"));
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
            "CAMPAIGN_CARD_ATLAS_WORKING_COPY_FAILED",
            format!("无法规范化 WC2 assets 根目录：{error}"),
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
