use std::path::{Path, PathBuf};

use adapters::{
    encode_string_table_updates, generate_campaign_card_complete_image_files,
    generate_campaign_card_embedded_files, generate_campaign_card_managed_text_files,
    generate_conquest_background_file, generate_conquest_button_visual_files,
    generate_main_menu_element_visual_files,
    inspect_campaign_card_atlases,
    inspect_string_tables, CampaignCardManagedTextInput, StringTableInspection,
};
use domain::{
    CampaignCardSeries, CampaignCardTextMode, CanonicalCampaignCardAtlasProject,
    CanonicalStringTableDocument, CanonicalStringTableProject, CommandError, CommandResult,
    MainMenuElementId, StringTableDevice, StringTableLocale, StringTableValuePatch,
    ValidationIssue,
};
use serde::{Deserialize, Serialize};
use storage::{prepare_derived_working_copy_batch, write_atomic};

use super::{
    change_set, change_set_with_updates, increment_revision, validate_import_id,
    verify_imported_campaign_card_atlases, verify_imported_string_tables,
    CampaignCardAtlasProjectUpdate, ChangeSet, ChangeSetUpdates, ImportedCampaignCardAtlases,
    ImportedStringTables, ProjectSummary, RelatedStringTableEdit, SemanticEdit,
    SemanticEditTarget, WorkspaceService, CAMPAIGN_CARD_ATLASES_IMPORT_ID,
    STRING_TABLES_IMPORT_ID,
};

pub(super) const CAMPAIGN_CARD_RENDERER_IDENTITY: &str = "webview2-canvas-v1";
const STORED_VALUE_PREFIX: &str = "v1:";
const TITLE_KEY_PREFIX: &str = "editor battle series title ";
const TIME_KEY_PREFIX: &str = "editor battle series time ";
const ENABLED_KEY_PREFIX: &str = "editor battle series text enabled ";
const TITLE_MAX_CHARS: usize = 8;
const TIME_MAX_CHARS: usize = 16;

#[derive(Debug, Clone, Copy)]
enum ConquestVisualMutation {
    Button,
    Background,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CampaignCardMetadataEntry {
    pub(super) series: CampaignCardSeries,
    pub(super) title: String,
    pub(super) time_text: String,
    pub(super) text_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CampaignCardMetadataState {
    pub(super) entries: Vec<CampaignCardMetadataEntry>,
    pub(super) editable: bool,
    pub(super) synchronized: bool,
    pub(super) documents: Vec<String>,
}

enum CampaignCardMutation {
    CompleteImage {
        source_path: PathBuf,
    },
    Composition {
        title: String,
        time_text: String,
        text_mode: CampaignCardTextMode,
        renderer_identity: Option<String>,
        title_png_bytes: Vec<u8>,
        time_png_bytes: Vec<u8>,
        clean_base_path: Option<PathBuf>,
    },
}

pub(super) fn metadata_state_from_project(
    atlas: &CanonicalCampaignCardAtlasProject,
    tables: Option<&CanonicalStringTableProject>,
) -> CampaignCardMetadataState {
    let documents = chinese_documents(tables);
    let document_names = documents
        .iter()
        .map(|document| document.file_name.clone())
        .collect::<Vec<_>>();
    let mut synchronized = !documents.is_empty();
    let mut editable = !documents.is_empty();
    let entries = CampaignCardSeries::ALL
        .into_iter()
        .map(|series| {
            let visual_enabled = atlas
                .cards
                .iter()
                .find(|card| card.series == series)
                .is_none_or(|card| card.text_mode == CampaignCardTextMode::ManagedOverlay);
            let (title, title_synchronized) = read_metadata_value(
                &documents,
                &format!("{TITLE_KEY_PREFIX}{}", series.as_str()),
                series.default_title(),
            );
            let (time_text, time_synchronized) = read_metadata_value(
                &documents,
                &format!("{TIME_KEY_PREFIX}{}", series.as_str()),
                series.default_time_text(),
            );
            let (enabled_value, enabled_synchronized) = read_metadata_value(
                &documents,
                &format!("{ENABLED_KEY_PREFIX}{}", series.as_str()),
                if visual_enabled { "1" } else { "0" },
            );
            let stored_enabled = match enabled_value.to_ascii_lowercase().as_str() {
                "1" | "true" => true,
                "0" | "false" => false,
                _ => {
                    editable = false;
                    visual_enabled
                }
            };
            synchronized &= title_synchronized
                && time_synchronized
                && enabled_synchronized
                && stored_enabled == visual_enabled;
            if validate_metadata_text(&title, TITLE_MAX_CHARS).is_err()
                || validate_metadata_text(&time_text, TIME_MAX_CHARS).is_err()
            {
                editable = false;
            }
            CampaignCardMetadataEntry {
                series,
                title,
                time_text,
                text_enabled: visual_enabled,
            }
        })
        .collect();
    CampaignCardMetadataState {
        entries,
        editable,
        synchronized,
        documents: document_names,
    }
}

pub(super) fn compose_campaign_card_project(
    atlas: &CanonicalCampaignCardAtlasProject,
    metadata: &CampaignCardMetadataState,
) -> CanonicalCampaignCardAtlasProject {
    let mut project = atlas.clone();
    project.managed_text_editing_supported = project.complete && metadata.editable;
    project.metadata_synchronized = metadata.synchronized;
    project.metadata_documents.clone_from(&metadata.documents);
    for card in &mut project.cards {
        if let Some(entry) = metadata
            .entries
            .iter()
            .find(|entry| entry.series == card.series)
        {
            card.title.clone_from(&entry.title);
            card.time_text.clone_from(&entry.time_text);
            card.text_mode = if entry.text_enabled {
                CampaignCardTextMode::ManagedOverlay
            } else {
                CampaignCardTextMode::Embedded
            };
        }
    }
    project
}

pub(super) fn reserved_campaign_card_metadata_key(key: &str) -> bool {
    [TITLE_KEY_PREFIX, TIME_KEY_PREFIX, ENABLED_KEY_PREFIX]
        .iter()
        .any(|prefix| key.starts_with(prefix))
}

impl WorkspaceService {
    pub(super) fn mutate_conquest_button_visual(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        index: u32,
        source_path: PathBuf,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.mutate_conquest_visual(
            operation_id,
            current,
            import_id,
            index,
            source_path,
            ConquestVisualMutation::Button,
        )
    }

    pub(super) fn mutate_conquest_background(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        index: u32,
        source_path: PathBuf,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.mutate_conquest_visual(
            operation_id,
            current,
            import_id,
            index,
            source_path,
            ConquestVisualMutation::Background,
        )
    }

    pub(super) fn mutate_main_menu_element_visual(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        element: MainMenuElementId,
        source_path: Option<PathBuf>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_campaign_import_id(&import_id)?;
        if element == MainMenuElementId::Title {
            return Err(CommandError::new(
                "MAIN_MENU_TITLE_VISUAL_WRONG_RESOURCE",
                "主菜单标题必须通过独立标题图集替换",
                false,
            )
            .field("element"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let imported = self
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .ok_or_else(unknown_campaign_resource)?;
        let before = verify_imported_campaign_card_atlases(imported)?;
        let before_path = imported.working_copy_path.clone();
        let source_assets_root = imported.source_assets_root.clone();
        let string_project = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(verify_imported_string_tables)
            .transpose()?;
        let metadata = metadata_state_from_project(
            &before.project,
            string_project.as_ref().map(|inspection| &inspection.project),
        );
        let states = generate_main_menu_element_visual_files(
            source_path.as_deref(),
            element,
            &source_assets_root,
            &before_path,
            &before,
        )?;
        if states.is_empty() {
            return self.campaign_card_noop(
                operation_id,
                current,
                import_id,
                &before.project,
                &metadata,
            );
        }
        let allowed_path = match element {
            MainMenuElementId::Campaign
            | MainMenuElementId::Conquest
            | MainMenuElementId::Tutorial
            | MainMenuElementId::Commander
            | MainMenuElementId::Options
            | MainMenuElementId::QuitGame => "mui_cn_hd.png",
            MainMenuElementId::MoreGame => "mui_hd.webp",
            MainMenuElementId::Mail => "image_newgame_hd.png",
            MainMenuElementId::Title => unreachable!("标题已在入口拒绝"),
        };
        let transaction = prepare_derived_working_copy_batch(
            &[("campaign-card-atlases", before_path.as_path())],
            &working_copy_root.join("transactions"),
            &operation_id,
        )?;
        let staging = transaction.staging_member("campaign-card-atlases")?;
        for state in states {
            write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
        }
        let after = inspect_campaign_card_atlases(&staging)?;
        if before.project != after.project {
            return Err(working_copy_error(
                "主菜单元素素材事务改变了战役卡或征服资源的规范语义",
            ));
        }
        for path in before.files.keys().chain(after.files.keys()) {
            if before.files.get(path) != after.files.get(path) && path != allowed_path {
                return Err(working_copy_error(format!(
                    "主菜单元素素材事务越界修改了 {path}"
                )));
            }
        }
        if metadata_state_from_project(
            &after.project,
            string_project.as_ref().map(|inspection| &inspection.project),
        ) != metadata
        {
            return Err(working_copy_error(
                "主菜单元素素材事务意外改变了战役卡文字元数据",
            ));
        }
        self.verify_campaign_sources_unchanged(&before_path, &before, None, None)?;
        let next_revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let after_path = committed.member("campaign-card-atlases")?.to_path_buf();
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CampaignCardAtlases {
                before: Box::new(before),
                after: Box::new(after.clone()),
                before_metadata: metadata.clone(),
                after_metadata: metadata,
                related_string_tables: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .expect("主菜单元素素材事务提交前已复检的受控资源必须仍存在");
        imported.working_copy_path = after_path;
        imported.inspection = after;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        self.pending_batch_adoptions
            .insert(operation_id.clone(), committed);
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    campaign_card_atlas_updates: edit.campaign_card_atlas_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "MAIN_MENU_ELEMENT_VISUAL_STORED",
                if source_path.is_some() {
                    format!("主菜单元素 {element:?} 的素材已写入受控 Atlas")
                } else {
                    format!("主菜单元素 {element:?} 已恢复游戏原始素材")
                },
            )],
        })
    }

    fn mutate_conquest_visual(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        index: u32,
        source_path: PathBuf,
        mutation: ConquestVisualMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_campaign_import_id(&import_id)?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let imported = self
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .ok_or_else(unknown_campaign_resource)?;
        let before = verify_imported_campaign_card_atlases(imported)?;
        let before_path = imported.working_copy_path.clone();
        let string_project = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(verify_imported_string_tables)
            .transpose()?;
        let metadata = metadata_state_from_project(
            &before.project,
            string_project.as_ref().map(|inspection| &inspection.project),
        );
        let states = match mutation {
            ConquestVisualMutation::Button => generate_conquest_button_visual_files(
                &source_path,
                index,
                &before_path,
                &before,
            )?,
            ConquestVisualMutation::Background => generate_conquest_background_file(
                &source_path,
                index,
                &before_path,
                &before,
            )?,
        };
        if states.is_empty() {
            return self.campaign_card_noop(
                operation_id,
                current,
                import_id,
                &before.project,
                &metadata,
            );
        }
        let transaction = prepare_derived_working_copy_batch(
            &[("campaign-card-atlases", before_path.as_path())],
            &working_copy_root.join("transactions"),
            &operation_id,
        )?;
        let staging = transaction.staging_member("campaign-card-atlases")?;
        for state in states {
            write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
        }
        let after = inspect_campaign_card_atlases(&staging)?;
        if before.project.cards != after.project.cards
            || before.project.complete != after.project.complete
            || before.project.missing_paths != after.project.missing_paths
            || before.project.source_extensions_present
                != after.project.source_extensions_present
        {
            return Err(working_copy_error(match mutation {
                ConquestVisualMutation::Button => {
                    "征服入口图片事务改变了四大战役卡片或共享 Atlas 结构状态"
                }
                ConquestVisualMutation::Background => {
                    "征服背景事务改变了四大战役卡片或共享 Atlas 结构状态"
                }
            }));
        }
        let allowed_paths = match mutation {
            ConquestVisualMutation::Button if index <= 6 => {
                vec!["mui_hd.xml".to_owned(), "mui_hd.webp".to_owned()]
            }
            ConquestVisualMutation::Button => {
                vec!["mui2_hd.xml".to_owned(), "mui2_hd.png".to_owned()]
            }
            ConquestVisualMutation::Background => {
                vec![format!("panelbg_conquest_01_{index}.webp")]
            }
        };
        for path in before.files.keys().chain(after.files.keys()) {
            if before.files.get(path) != after.files.get(path)
                && !allowed_paths.iter().any(|allowed| allowed == path)
            {
                return Err(working_copy_error(format!(
                    "征服视觉资源事务越界修改了 {path}"
                )));
            }
        }
        if metadata_state_from_project(
            &after.project,
            string_project.as_ref().map(|inspection| &inspection.project),
        ) != metadata
        {
            return Err(working_copy_error(
                "征服视觉资源事务意外改变了战役卡文字元数据",
            ));
        }
        self.verify_campaign_sources_unchanged(&before_path, &before, None, None)?;
        let next_revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let after_path = committed.member("campaign-card-atlases")?.to_path_buf();
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CampaignCardAtlases {
                before: Box::new(before),
                after: Box::new(after.clone()),
                before_metadata: metadata.clone(),
                after_metadata: metadata,
                related_string_tables: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .expect("征服视觉资源事务提交前已复检的受控资源必须仍存在");
        imported.working_copy_path = after_path;
        imported.inspection = after;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        self.pending_batch_adoptions
            .insert(operation_id.clone(), committed);
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    campaign_card_atlas_updates: edit.campaign_card_atlas_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![match mutation {
                ConquestVisualMutation::Button => ValidationIssue::info(
                    "CONQUEST_BUTTON_VISUAL_STORED",
                    format!("征服入口 #{index} 已写入受控 Atlas 并进入语义历史"),
                ),
                ConquestVisualMutation::Background => ValidationIssue::info(
                    "CONQUEST_BACKGROUND_STORED",
                    format!("征服 #{index} 的 500x500 内部背景已写入受控视觉资源并进入语义历史"),
                ),
            }],
        })
    }

    pub(super) fn mutate_campaign_card_atlases(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        series: CampaignCardSeries,
        source_path: PathBuf,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.apply_campaign_card_mutation(
            operation_id,
            current,
            import_id,
            series,
            CampaignCardMutation::CompleteImage { source_path },
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_campaign_card_composition(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        series: CampaignCardSeries,
        title: String,
        time_text: String,
        text_mode: CampaignCardTextMode,
        renderer_identity: Option<String>,
        title_png_bytes: Vec<u8>,
        time_png_bytes: Vec<u8>,
        clean_base_path: Option<PathBuf>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.apply_campaign_card_mutation(
            operation_id,
            current,
            import_id,
            series,
            CampaignCardMutation::Composition {
                title,
                time_text,
                text_mode,
                renderer_identity,
                title_png_bytes,
                time_png_bytes,
                clean_base_path,
            },
        )
    }

    pub(super) fn save_campaign_card_composition_checkpoint(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_campaign_import_id(&import_id)?;
        if !self
            .managed_resources
            .checkpoint(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
        {
            return Err(unknown_campaign_resource());
        }
        self.managed_resources.checkpoint(STRING_TABLES_IMPORT_ID);
        let mut next = current;
        self.deploy_plans.clear();
        next.dirty_import_ids = self.dirty_import_ids();
        next.dirty = !next.dirty_import_ids.is_empty();
        next.pending_deployment_import_ids = self.pending_deployment_import_ids();
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set(&next, Vec::new(), Vec::new()),
            warnings: Vec::new(),
        })
    }

    fn apply_campaign_card_mutation(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        series: CampaignCardSeries,
        mutation: CampaignCardMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_campaign_import_id(&import_id)?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let imported = self
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .ok_or_else(unknown_campaign_resource)?;
        let atlas_before = verify_imported_campaign_card_atlases(imported)?;
        let atlas_before_path = imported.working_copy_path.clone();
        let string_before = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(verify_imported_string_tables)
            .transpose()?;
        let string_before_path = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(|resource| resource.working_copy_path.clone());
        let metadata_before = metadata_state_from_project(
            &atlas_before.project,
            string_before.as_ref().map(|inspection| &inspection.project),
        );
        let current_entry = metadata_entry(&metadata_before, series)?.clone();
        let current_metadata_synchronized = metadata_series_synchronized(
            &atlas_before.project,
            string_before.as_ref().map(|inspection| &inspection.project),
            series,
        );

        let (atlas_states, mut metadata_after, update_text_metadata, message_code, message) =
            match mutation {
                CampaignCardMutation::CompleteImage { source_path } => {
                    let states = generate_campaign_card_complete_image_files(
                        &source_path,
                        series,
                        &atlas_before_path,
                        &atlas_before,
                    )?;
                    let mut metadata = metadata_before.clone();
                    metadata_entry_mut(&mut metadata, series)?.text_enabled = false;
                    (
                        states,
                        metadata,
                        false,
                        "CAMPAIGN_CARD_COMPLETE_IMAGE_STORED",
                        format!(
                            "{} 战役成品卡已写入固定精灵并切换为嵌入文字模式",
                            series.as_str()
                        ),
                    )
                }
                CampaignCardMutation::Composition {
                    title,
                    time_text,
                    text_mode,
                    renderer_identity,
                    title_png_bytes,
                    time_png_bytes,
                    clean_base_path,
                } => {
                    validate_metadata_text(&title, TITLE_MAX_CHARS)?;
                    validate_metadata_text(&time_text, TIME_MAX_CHARS)?;
                    if !metadata_before.editable || string_before.is_none() {
                        return Err(CommandError::new(
                            "CAMPAIGN_CARD_METADATA_UNAVAILABLE",
                            "可编辑战役文字需要至少一份受控中文字符串表，且现有元数据必须有效",
                            false,
                        ));
                    }
                    let desired_enabled = text_mode == CampaignCardTextMode::ManagedOverlay;
                    if !desired_enabled
                        && (title != current_entry.title || time_text != current_entry.time_text)
                    {
                        return Err(CommandError::new(
                            "CAMPAIGN_CARD_EMBEDDED_METADATA_CHANGE_BLOCKED",
                            "嵌入文字模式不能隐藏修改标题或时间；请先重新启用独立文字覆盖",
                            false,
                        ));
                    }
                    if desired_enabled
                        && current_entry.text_enabled
                        && title == current_entry.title
                        && time_text == current_entry.time_text
                        && current_metadata_synchronized
                    {
                        return self.campaign_card_noop(
                            operation_id,
                            current,
                            import_id,
                            &atlas_before.project,
                            &metadata_before,
                        );
                    }
                    let states = if desired_enabled {
                        if renderer_identity.as_deref() != Some(CAMPAIGN_CARD_RENDERER_IDENTITY) {
                            return Err(CommandError::new(
                                "CAMPAIGN_CARD_RENDERER_UNSUPPORTED",
                                "战役卡文字栅格缺少受支持的 WebView2 渲染器身份",
                                false,
                            )
                            .field("rendererIdentity"));
                        }
                        if current_entry.text_enabled && clean_base_path.is_some() {
                            return Err(CommandError::new(
                                "CAMPAIGN_CARD_CLEAN_BASE_UNEXPECTED",
                                "当前卡片已经是独立文字模式，不接受替换干净底图",
                                false,
                            )
                            .field("cleanBasePath"));
                        }
                        if !current_entry.text_enabled && clean_base_path.is_none() {
                            return Err(CommandError::new(
                                "CAMPAIGN_CARD_CLEAN_BASE_REQUIRED",
                                "从嵌入文字模式恢复时必须显式选择无标题、无时间的 424x151 干净底图",
                                false,
                            )
                            .field("cleanBasePath"));
                        }
                        generate_campaign_card_managed_text_files(
                            series,
                            &atlas_before_path,
                            &atlas_before,
                            CampaignCardManagedTextInput {
                                title_png_bytes: &title_png_bytes,
                                time_png_bytes: &time_png_bytes,
                                clean_base_path: clean_base_path.as_deref(),
                            },
                        )?
                    } else if current_entry.text_enabled {
                        if renderer_identity.is_some()
                            || !title_png_bytes.is_empty()
                            || !time_png_bytes.is_empty()
                            || clean_base_path.is_some()
                        {
                            return Err(CommandError::new(
                                "CAMPAIGN_CARD_EMBEDDED_PAYLOAD_INVALID",
                                "切换到嵌入文字模式时不得提交文字栅格或干净底图",
                                false,
                            ));
                        }
                        generate_campaign_card_embedded_files(
                            series,
                            &atlas_before_path,
                            &atlas_before,
                        )?
                    } else if current_metadata_synchronized {
                        return self.campaign_card_noop(
                            operation_id,
                            current,
                            import_id,
                            &atlas_before.project,
                            &metadata_before,
                        );
                    } else {
                        Vec::new()
                    };
                    let mut metadata = metadata_before.clone();
                    let entry = metadata_entry_mut(&mut metadata, series)?;
                    entry.title = title;
                    entry.time_text = time_text;
                    entry.text_enabled = desired_enabled;
                    (
                        states,
                        metadata,
                        true,
                        "CAMPAIGN_CARD_COMPOSITION_STORED",
                        format!(
                            "{} 战役卡标题、时间与最终组合已通过 Atlas/字符串表批事务写入",
                            series.as_str()
                        ),
                    )
                }
            };

        let encoded_strings = match (&string_before, &string_before_path) {
            (Some(inspection), Some(path)) => {
                let patches = metadata_patches(
                    inspection,
                    metadata_entry(&metadata_after, series)?,
                    update_text_metadata,
                )?;
                if patches.is_empty() {
                    None
                } else {
                    Some(encode_string_table_updates(
                        path,
                        &inspection.contract,
                        &patches,
                    )?)
                }
            }
            _ => None,
        };
        let string_changes = encoded_strings
            .as_ref()
            .is_some_and(|encoded| !encoded.changed_files.is_empty());
        let transactions_root = working_copy_root.join("transactions");
        let mut sources = vec![("campaign-card-atlases", atlas_before_path.as_path())];
        if string_changes {
            sources.push((
                "string-tables",
                string_before_path
                    .as_deref()
                    .expect("字符串表改写必须具有受控来源路径"),
            ));
        }
        let transaction =
            prepare_derived_working_copy_batch(&sources, &transactions_root, &operation_id)?;
        let atlas_staging = transaction.staging_member("campaign-card-atlases")?;
        for state in atlas_states {
            write_atomic(&atlas_staging.join(&state.relative_path), &state.bytes)?;
        }
        let atlas_after = inspect_campaign_card_atlases(&atlas_staging)?;
        verify_target_only(&atlas_before.project, &atlas_after.project, series)?;

        let string_after = if string_changes {
            let encoded = encoded_strings
                .as_ref()
                .expect("字符串表改写状态已由 string_changes 证明");
            let staging = transaction.staging_member("string-tables")?;
            for state in &encoded.changed_files {
                write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
            }
            let inspection = inspect_string_tables(&staging)?;
            if inspection != encoded.inspection {
                return Err(working_copy_error(
                    "战役卡批事务中的字符串表与确定性改写结果不一致",
                ));
            }
            let actual_metadata =
                metadata_state_from_project(&atlas_after.project, Some(&inspection.project));
            if actual_metadata.entries != metadata_after.entries
                || actual_metadata.documents != metadata_after.documents
                || (update_text_metadata && !actual_metadata.editable)
            {
                return Err(working_copy_error(
                    "战役卡批事务中的字符串表元数据与请求后的组合状态不一致",
                ));
            }
            metadata_after = actual_metadata;
            Some(inspection)
        } else {
            string_before.clone()
        };

        self.verify_campaign_sources_unchanged(
            &atlas_before_path,
            &atlas_before,
            string_before_path.as_deref(),
            string_before.as_ref(),
        )?;
        if atlas_after == atlas_before && !string_changes {
            return self.campaign_card_noop(
                operation_id,
                current,
                import_id,
                &atlas_before.project,
                &metadata_before,
            );
        }

        let next_revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let atlas_after_path = committed.member("campaign-card-atlases")?.to_path_buf();
        let related_string_tables = if string_changes {
            Some(Box::new(RelatedStringTableEdit {
                before_working_copy_path: string_before_path
                    .clone()
                    .expect("字符串表改写必须具有变更前路径"),
                after_working_copy_path: committed.member("string-tables")?.to_path_buf(),
                before: Box::new(
                    string_before
                        .clone()
                        .expect("字符串表改写必须具有变更前 inspection"),
                ),
                after: Box::new(
                    string_after
                        .clone()
                        .expect("字符串表改写必须具有变更后 inspection"),
                ),
            }))
        } else {
            None
        };
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CampaignCardAtlases {
                before: Box::new(atlas_before),
                after: Box::new(atlas_after.clone()),
                before_metadata: metadata_before,
                after_metadata: metadata_after,
                related_string_tables,
            },
            before_working_copy_path: atlas_before_path,
            after_working_copy_path: atlas_after_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .expect("战役卡批事务提交前已复检的 Atlas 资源必须仍存在");
        imported.working_copy_path = atlas_after_path;
        imported.inspection = atlas_after;
        if let SemanticEditTarget::CampaignCardAtlases {
            related_string_tables: Some(related),
            ..
        } = &edit.target
        {
            let imported = self
                .managed_resources
                .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                .expect("战役卡批事务提交前已复检的字符串表资源必须仍存在");
            imported.working_copy_path = related.after_working_copy_path.clone();
            imported.inspection = related.after.as_ref().clone();
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        self.pending_batch_adoptions
            .insert(operation_id.clone(), committed);
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    campaign_card_atlas_updates: edit.campaign_card_atlas_update(true),
                    string_table_updates: edit.string_table_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(message_code, message)],
        })
    }

    fn campaign_card_noop(
        &self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        atlas: &CanonicalCampaignCardAtlasProject,
        metadata: &CampaignCardMetadataState,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        Ok(CommandResult {
            operation_id,
            revision: current.revision,
            value: change_set_with_updates(
                &current,
                Vec::new(),
                Vec::new(),
                ChangeSetUpdates {
                    campaign_card_atlas_updates: vec![CampaignCardAtlasProjectUpdate {
                        import_id,
                        project: compose_campaign_card_project(atlas, metadata),
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: Vec::new(),
        })
    }

    fn verify_campaign_sources_unchanged(
        &self,
        atlas_path: &Path,
        atlas: &adapters::CampaignCardAtlasInspection,
        string_path: Option<&Path>,
        strings: Option<&StringTableInspection>,
    ) -> Result<(), CommandError> {
        let registered = self
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .ok_or_else(unknown_campaign_resource)?;
        if registered.working_copy_path != atlas_path
            || verify_imported_campaign_card_atlases(registered)? != *atlas
        {
            return Err(working_copy_error("战役卡批事务提交前 Atlas 来源已经变化"));
        }
        if let (Some(path), Some(expected)) = (string_path, strings) {
            let registered = self
                .managed_resources
                .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                .ok_or_else(|| working_copy_error("战役卡批事务提交前字符串表资源已失效"))?;
            if registered.working_copy_path != path
                || verify_imported_string_tables(registered)? != *expected
            {
                return Err(working_copy_error("战役卡批事务提交前字符串表来源已经变化"));
            }
        }
        Ok(())
    }
}

fn chinese_documents(
    project: Option<&CanonicalStringTableProject>,
) -> Vec<&CanonicalStringTableDocument> {
    let mut documents = project
        .into_iter()
        .flat_map(|project| &project.documents)
        .filter(|document| document.locale == StringTableLocale::Cn)
        .collect::<Vec<_>>();
    documents.sort_by_key(|document| match document.device {
        StringTableDevice::Desktop => 0,
        StringTableDevice::Ipad => 1,
    });
    documents
}

fn read_metadata_value(
    documents: &[&CanonicalStringTableDocument],
    key: &str,
    fallback: &str,
) -> (String, bool) {
    let values = documents
        .iter()
        .map(|document| {
            document
                .entries
                .iter()
                .find(|entry| entry.key == key)
                .map(|entry| strip_stored_prefix(&entry.value).to_owned())
                .unwrap_or_else(|| fallback.to_owned())
        })
        .collect::<Vec<_>>();
    let synchronized = values
        .first()
        .is_none_or(|first| values.iter().all(|value| value == first));
    (
        values
            .into_iter()
            .next()
            .unwrap_or_else(|| fallback.to_owned()),
        synchronized,
    )
}

fn metadata_series_synchronized(
    atlas: &CanonicalCampaignCardAtlasProject,
    tables: Option<&CanonicalStringTableProject>,
    series: CampaignCardSeries,
) -> bool {
    let documents = chinese_documents(tables);
    if documents.is_empty() {
        return false;
    }
    let visual_enabled = atlas
        .cards
        .iter()
        .find(|card| card.series == series)
        .is_none_or(|card| card.text_mode == CampaignCardTextMode::ManagedOverlay);
    let (_, title_synchronized) = read_metadata_value(
        &documents,
        &format!("{TITLE_KEY_PREFIX}{}", series.as_str()),
        series.default_title(),
    );
    let (_, time_synchronized) = read_metadata_value(
        &documents,
        &format!("{TIME_KEY_PREFIX}{}", series.as_str()),
        series.default_time_text(),
    );
    let (enabled, enabled_synchronized) = read_metadata_value(
        &documents,
        &format!("{ENABLED_KEY_PREFIX}{}", series.as_str()),
        if visual_enabled { "1" } else { "0" },
    );
    let stored_enabled = match enabled.to_ascii_lowercase().as_str() {
        "1" | "true" => true,
        "0" | "false" => false,
        _ => return false,
    };
    title_synchronized
        && time_synchronized
        && enabled_synchronized
        && stored_enabled == visual_enabled
}

fn strip_stored_prefix(value: &str) -> &str {
    value.strip_prefix(STORED_VALUE_PREFIX).unwrap_or(value)
}

fn validate_metadata_text(value: &str, maximum_chars: usize) -> Result<(), CommandError> {
    if value.trim() != value
        || value.chars().count() > maximum_chars
        || value.chars().any(char::is_control)
    {
        return Err(CommandError::new(
            "CAMPAIGN_CARD_TEXT_INVALID",
            format!("战役卡文字必须去除首尾空白、不得含控制字符，且不能超过 {maximum_chars} 个 Unicode 码点"),
            false,
        ));
    }
    Ok(())
}

fn metadata_entry(
    metadata: &CampaignCardMetadataState,
    series: CampaignCardSeries,
) -> Result<&CampaignCardMetadataEntry, CommandError> {
    metadata
        .entries
        .iter()
        .find(|entry| entry.series == series)
        .ok_or_else(|| working_copy_error("战役卡元数据缺少固定系列"))
}

fn metadata_entry_mut(
    metadata: &mut CampaignCardMetadataState,
    series: CampaignCardSeries,
) -> Result<&mut CampaignCardMetadataEntry, CommandError> {
    metadata
        .entries
        .iter_mut()
        .find(|entry| entry.series == series)
        .ok_or_else(|| working_copy_error("战役卡元数据缺少固定系列"))
}

fn metadata_patches(
    inspection: &StringTableInspection,
    entry: &CampaignCardMetadataEntry,
    update_text_metadata: bool,
) -> Result<Vec<StringTableValuePatch>, CommandError> {
    let documents = chinese_documents(Some(&inspection.project));
    let mut patches = Vec::new();
    for document in documents {
        let mut values = vec![(
            ENABLED_KEY_PREFIX,
            if entry.text_enabled { "1" } else { "0" },
        )];
        if update_text_metadata {
            values.extend([
                (TITLE_KEY_PREFIX, entry.title.as_str()),
                (TIME_KEY_PREFIX, entry.time_text.as_str()),
            ]);
        }
        for (prefix, value) in values {
            patches.push(StringTableValuePatch {
                locale: document.locale,
                device: document.device,
                key: format!("{prefix}{}", entry.series.as_str()),
                value: format!("{STORED_VALUE_PREFIX}{value}"),
            });
        }
    }
    Ok(patches)
}

fn verify_target_only(
    before: &CanonicalCampaignCardAtlasProject,
    after: &CanonicalCampaignCardAtlasProject,
    series: CampaignCardSeries,
) -> Result<(), CommandError> {
    if !after.complete
        || before.missing_paths != after.missing_paths
        || before.source_extensions_present != after.source_extensions_present
    {
        return Err(working_copy_error(
            "战役卡派生工作副本改变了共享库存或来源扩展状态",
        ));
    }
    for current in &before.cards {
        if current.series != series
            && after
                .cards
                .iter()
                .find(|card| card.series == current.series)
                != Some(current)
        {
            return Err(working_copy_error("战役卡派生工作副本意外改变了非目标系列"));
        }
    }
    Ok(())
}

fn validate_campaign_import_id(import_id: &str) -> Result<(), CommandError> {
    validate_import_id(import_id)?;
    if import_id != CAMPAIGN_CARD_ATLASES_IMPORT_ID {
        return Err(CommandError::new(
            "UNKNOWN_IMPORT",
            "战役卡组合只能通过项目级受管资源修改",
            false,
        )
        .field("importId"));
    }
    Ok(())
}

fn unknown_campaign_resource() -> CommandError {
    CommandError::new(
        "UNKNOWN_IMPORT",
        "项目级战役卡 Atlas 工作副本不存在或已失效",
        false,
    )
    .field("importId")
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}
