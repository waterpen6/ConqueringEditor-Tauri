use super::*;

pub(super) fn export_scenario_event_bundle(
    imported: &ImportedEventDocument,
    target: &Path,
    transaction_root: &Path,
    operation_id: &str,
    control: &mut TransactionalOperationControl<'_>,
) -> Result<EventBundleExportReceipt, CommandError> {
    if target.exists() {
        return Err(CommandError::new(
            "EXPORT_TARGET_EXISTS",
            "事件包导出不会隐式覆盖现有 scenario_events.xml，请选择新的空目录",
            false,
        )
        .field("targetPath"));
    }
    let target_root = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| {
            CommandError::new(
                "INVALID_EXPORT_TARGET",
                "事件包导出目标必须位于已存在的专用目录",
                false,
            )
            .field("targetPath")
        })?;
    let target_root = fs::canonicalize(target_root).map_err(|error| {
        CommandError::new(
            "INVALID_EXPORT_TARGET",
            format!("无法解析事件包导出目录：{error}"),
            false,
        )
        .field("targetPath")
    })?;
    if !target_root.is_dir() {
        return Err(CommandError::new(
            "INVALID_EXPORT_TARGET",
            "事件包导出目标的父路径不是目录",
            false,
        )
        .field("targetPath"));
    }
    let working_copy_root = fs::canonicalize(&imported.working_copy_path).map_err(|error| {
        CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("无法解析事件工作副本目录：{error}"),
            false,
        )
    })?;
    if target_root.starts_with(&working_copy_root) {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "事件包导出目标不能位于受控工作副本内部",
            false,
        )
        .field("targetPath"));
    }
    let mut entries = fs::read_dir(&target_root).map_err(|error| {
        CommandError::new(
            "INVALID_EXPORT_TARGET",
            format!("无法读取事件包导出目录：{error}"),
            false,
        )
        .field("targetPath")
    })?;
    if entries
        .next()
        .transpose()
        .map_err(|error| {
            CommandError::new(
                "INVALID_EXPORT_TARGET",
                format!("无法检查事件包导出目录：{error}"),
                false,
            )
            .field("targetPath")
        })?
        .is_some()
    {
        return Err(CommandError::new(
            "EXPORT_TARGET_NOT_EMPTY",
            "事件媒体必须作为完整包导出，请选择空的专用目录；直接写入 WC2 请使用部署流程",
            false,
        )
        .field("targetPath"));
    }

    let transaction = prepare_directory_exchange(&target_root, transaction_root, operation_id)
        .map_err(|error| {
            CommandError::new(
                "EVENT_EXPORT_TRANSACTION_FAILED",
                format!("无法准备事件包目录事务：{}", error.message),
                error.retryable,
            )
        })?;
    if fs::read_dir(transaction.staging_root())
        .map_err(|error| {
            CommandError::new(
                "EVENT_EXPORT_TRANSACTION_FAILED",
                format!("无法检查事件包暂存目录：{error}"),
                true,
            )
        })?
        .next()
        .transpose()
        .map_err(|error| {
            CommandError::new(
                "EVENT_EXPORT_TRANSACTION_FAILED",
                format!("无法检查事件包暂存目录项：{error}"),
                true,
            )
        })?
        .is_some()
    {
        return Err(CommandError::new(
            "EXPORT_TARGET_NOT_EMPTY",
            "事件包导出目录在事务准备期间发生变化，请重新选择空目录",
            true,
        )
        .field("targetPath"));
    }

    control.checkpoint(
        "staging",
        2,
        "正在暂存事件 XML 与完整媒体库存",
        "deployment.export.progress.staging",
    )?;

    let xml_bytes = fs::read(
        imported
            .working_copy_path
            .join(&imported.contract.file_name),
    )
    .map_err(|error| {
        CommandError::new(
            "READ_FAILED",
            format!("无法读取事件工作副本：{error}"),
            true,
        )
    })?;
    transaction.stage_file(Path::new(&imported.contract.file_name), &xml_bytes)?;
    let mut total_bytes = xml_bytes.len() as u64;
    for asset in &imported.contract.assets {
        control.checkpoint(
            "staging",
            2,
            "正在暂存并校验事件媒体资产",
            "deployment.export.progress.staging",
        )?;
        let bytes = read_verified_scenario_event_asset(&imported.working_copy_path, asset)?;
        transaction.stage_file(Path::new(&asset.relative_path), &bytes)?;
        total_bytes = total_bytes
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| CommandError::internal("事件包导出大小溢出"))?;
    }
    let staged = inspect_scenario_events_xml(
        &transaction
            .staging_root()
            .join(&imported.contract.file_name),
    )?;
    if staged.contract != imported.contract || staged.document != imported.document {
        return Err(CommandError::new(
            "EXPORT_VERIFICATION_FAILED",
            "事件 XML 与媒体进入导出暂存目录后契约发生变化",
            false,
        ));
    }

    control.enter_commit(
        "committing",
        3,
        "正在原子提交完整事件包目录",
        "deployment.export.progress.committing",
    )?;

    let result = transaction.commit().map_err(|error| {
        CommandError::new(
            "EVENT_EXPORT_TRANSACTION_FAILED",
            format!("无法提交事件包目录事务：{}", error.message),
            error.retryable,
        )
    })?;
    let artifact_path = result.target_path.join(&imported.contract.file_name);
    let retained_backup = match fs::remove_dir(&result.backup_path) {
        Ok(()) => {
            if let Some(transaction_path) = result.backup_path.parent() {
                let _ = fs::remove_dir(transaction_path);
            }
            None
        }
        Err(_) if result.backup_path.exists() => Some(result.backup_path),
        Err(_) => None,
    };
    Ok(EventBundleExportReceipt {
        artifact_path,
        entry_count: imported.contract.assets.len() as u64 + 1,
        total_bytes,
        retained_backup,
    })
}

pub(super) fn validate_scenario_event_bundle(
    document: &CanonicalScenarioEvents,
    contract: &ScenarioEventsXmlContract,
    popup_layout: Option<&CanonicalEventPopupLayout>,
) -> Vec<ValidationIssue> {
    let mut issues = validation::validate_scenario_events(document);
    issues.extend(validation::validate_scenario_event_asset_references(
        document,
        &contract.assets,
    ));
    issues.extend(validation::validate_event_popup_asset_references(
        popup_layout,
        &contract.assets,
    ));
    issues.extend(validation::validate_event_popup_style_references(
        document,
        popup_layout,
    ));
    issues
}

pub(super) fn referenced_event_asset_paths(
    document: &CanonicalScenarioEvents,
    popup_layout: Option<&CanonicalEventPopupLayout>,
) -> BTreeSet<String> {
    let mut references = BTreeSet::new();
    for scenario in &document.scenarios {
        for event in &scenario.events {
            for image in &event.notice.images {
                if let Some(path) = image
                    .attributes
                    .get("src")
                    .filter(|value| !value.is_empty())
                {
                    references.insert(path.clone());
                }
            }
            for name in ["background", "popupBackground", "audio"] {
                if let Some(path) = event
                    .notice
                    .attributes
                    .get(name)
                    .filter(|value| !value.is_empty())
                {
                    references.insert(path.clone());
                }
            }
        }
    }

    if let Some(layout) = popup_layout {
        let mut collect = |background: &str,
                           elements: &domain::EventPopupElementAssets,
                           choice: &domain::EventPopupChoiceStyle,
                           confirm: &domain::EventPopupConfirmStyle| {
            if !background.is_empty() {
                references.insert(background.to_owned());
            }
            for path in [
                &elements.image,
                &elements.title,
                &elements.body,
                &elements.effect,
                &elements.choices,
                &elements.confirm,
            ] {
                if !path.is_empty() {
                    references.insert(path.clone());
                }
            }
            if confirm.mode == domain::EventPopupConfirmMode::Image && !confirm.asset.is_empty() {
                references.insert(confirm.asset.clone());
            }
            if choice.fill_mode == domain::EventPopupChoiceFillMode::Image
                && !choice.asset.is_empty()
            {
                references.insert(choice.asset.clone());
            }
        };
        collect(
            &layout.background,
            &layout.element_assets,
            &layout.choice_style,
            &layout.confirm_style,
        );
        for style in &layout.styles {
            collect(
                &style.background,
                &style.element_assets,
                &style.choice_style,
                &style.confirm_style,
            );
        }
    }
    references
}

pub(super) fn validate_area_patch(value: &AreaPropertyPatch) -> Result<(), CommandError> {
    if value
        .name
        .as_ref()
        .is_some_and(|name| name.trim().is_empty() || name.chars().count() > 200)
    {
        return Err(
            CommandError::new("INVALID_COMMAND", "地块名称必须为 1 到 200 个字符", false)
                .field("patch.name"),
        );
    }
    if value
        .color
        .as_deref()
        .is_some_and(|color| !is_canonical_hex_color(color))
    {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "地块颜色必须使用 #RGB、#RGBA、#RRGGBB 或 #RRGGBBAA 十六进制格式",
            false,
        )
        .field("patch.color"));
    }
    if value
        .tax
        .is_some_and(|tax| !(-9_999..=9_999).contains(&tax))
    {
        return Err(
            CommandError::new("INVALID_COMMAND", "税收必须位于 -9999 到 9999 之间", false)
                .field("patch.tax"),
        );
    }
    if value
        .industry
        .is_some_and(|industry| !(-9_999..=9_999).contains(&industry))
    {
        return Err(
            CommandError::new("INVALID_COMMAND", "工业必须位于 -9999 到 9999 之间", false)
                .field("patch.industry"),
        );
    }
    if let Some(bounds) = value.bounds {
        validate_coordinate(bounds.x, "patch.bounds.x")?;
        validate_coordinate(bounds.y, "patch.bounds.y")?;
        validate_coordinate(bounds.width, "patch.bounds.width")?;
        validate_coordinate(bounds.height, "patch.bounds.height")?;
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "地块边界宽度和高度必须为正数",
                false,
            )
            .field("patch.bounds"));
        }
    }
    if let Some(anchors) = value.anchors {
        for (point, field) in [
            (anchors.army, "patch.anchors.army"),
            (anchors.construction, "patch.anchors.construction"),
            (anchors.installation, "patch.anchors.installation"),
        ] {
            validate_coordinate(point.x, &format!("{field}.x"))?;
            validate_coordinate(point.y, &format!("{field}.y"))?;
        }
    }
    Ok(())
}

pub(super) fn validate_coordinate(value: f64, field: &str) -> Result<(), CommandError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(CommandError::new("INVALID_COMMAND", "坐标必须是有限数", false).field(field))
    }
}

pub(super) fn validate_native_spatial_patch(value: &AreaPropertyPatch) -> Result<(), CommandError> {
    if let Some(bounds) = value.bounds {
        for (candidate, field) in [
            (bounds.x, "patch.bounds.x"),
            (bounds.y, "patch.bounds.y"),
            (bounds.width, "patch.bounds.width"),
            (bounds.height, "patch.bounds.height"),
        ] {
            validate_native_coordinate(candidate, field)?;
        }
    }
    if let Some(anchors) = value.anchors {
        for (point, field) in [
            (anchors.army, "patch.anchors.army"),
            (anchors.construction, "patch.anchors.construction"),
            (anchors.installation, "patch.anchors.installation"),
        ] {
            validate_native_coordinate(point.x, &format!("{field}.x"))?;
            validate_native_coordinate(point.y, &format!("{field}.y"))?;
        }
    }
    Ok(())
}

pub(super) fn validate_native_coordinate(value: f64, field: &str) -> Result<(), CommandError> {
    if value.fract() == 0.0 && value >= f64::from(i32::MIN) && value <= f64::from(i32::MAX) {
        return Ok(());
    }
    Err(CommandError::new(
        "LOSSY_EDIT_BLOCKED",
        "native area.bin 只能无损表达 i32 整数坐标",
        false,
    )
    .field(field))
}

pub(super) fn materialize_event_scenario(
    before: Option<&CanonicalEventScenario>,
    source_index: u32,
    state: EventScenarioState,
) -> Result<CanonicalEventScenario, CommandError> {
    validate_event_scenario_shape(&state)?;
    let mut used_sources = BTreeSet::new();
    let mut events = Vec::with_capacity(state.events.len());
    for (index, mut draft) in state.events.into_iter().enumerate() {
        match draft.source_index {
            Some(event_source_index) => {
                if !used_sources.insert(event_source_index) {
                    return Err(CommandError::new(
                        "INVALID_EVENT_STATE",
                        "同一来源事件不能在目标顺序中出现多次",
                        false,
                    )
                    .field(format!("state.events.{index}.sourceIndex")));
                }
                let original = before
                    .and_then(|scenario| scenario.events.get(event_source_index as usize))
                    .ok_or_else(|| {
                        CommandError::new(
                            "STALE_EVENT_STATE",
                            format!("来源事件索引 {event_source_index} 已不存在，请刷新后重试"),
                            false,
                        )
                        .field(format!("state.events.{index}.sourceIndex"))
                    })?;
                draft.source_index = Some(event_source_index);
                draft.extension_locked = original.extension_locked;
            }
            None => {
                if draft.extension_locked {
                    return Err(CommandError::new(
                        "INVALID_EVENT_STATE",
                        "新事件不能伪造未知 XML 扩展锁定状态",
                        false,
                    )
                    .field(format!("state.events.{index}.extensionLocked")));
                }
                draft.extension_locked = false;
            }
        }
        if !draft.extension_locked {
            draft.normalize_routing();
        }
        events.push(draft);
    }
    if let Some(before) = before {
        if let Some((locked_index, locked)) =
            before.events.iter().enumerate().find(|(index, event)| {
                event.extension_locked && !used_sources.contains(&(*index as u32))
            })
        {
            return Err(CommandError::new(
                "EVENT_EXTENSION_LOCKED",
                format!(
                    "事件 {} 含未知 XML 子节点，整体场景替换不能省略该事件",
                    locked.id()
                ),
                false,
            )
            .field(format!("state.events.{locked_index}")));
        }
    }
    Ok(CanonicalEventScenario {
        source_index,
        attributes: state.attributes,
        events,
        extensions_present: before.is_some_and(|scenario| scenario.extensions_present),
    })
}

pub(super) fn materialize_scenario_area_state(
    before: &CanonicalScenarioArea,
    state: ScenarioAreaObjectState,
    stable_army_ids: bool,
) -> Result<CanonicalScenarioArea, CommandError> {
    if state.armies.len() > 4 {
        return Err(CommandError::new(
            "INVALID_SCENARIO_OBJECT",
            "每个地块最多配置 4 个驻军",
            false,
        )
        .field("state.armies"));
    }
    let existing = before
        .armies
        .iter()
        .map(|army| (army.instance_id.as_str(), army))
        .collect::<BTreeMap<_, _>>();
    let mut used = BTreeSet::new();
    let mut armies = Vec::with_capacity(state.armies.len());
    for (index, draft) in state.armies.into_iter().enumerate() {
        let source_attributes = match draft.instance_id.as_deref() {
            Some(instance_id) => {
                if !used.insert(instance_id.to_owned()) {
                    return Err(CommandError::new(
                        "INVALID_SCENARIO_OBJECT",
                        "同一驻军实例不能在目标顺序中出现多次",
                        false,
                    )
                    .field(format!("state.armies.{index}.instanceId")));
                }
                existing
                    .get(instance_id)
                    .ok_or_else(|| {
                        CommandError::new(
                            "STALE_SCENARIO_OBJECT",
                            format!("驻军实例 {instance_id} 已不存在，请刷新后重试"),
                            false,
                        )
                        .field(format!("state.armies.{index}.instanceId"))
                    })?
                    .source_attributes
                    .clone()
            }
            None => BTreeMap::new(),
        };
        armies.push(scenario_army_from_draft(
            before.id,
            index,
            draft,
            source_attributes,
            stable_army_ids,
        )?);
    }
    Ok(CanonicalScenarioArea {
        id: before.id,
        country_id: before.country_id.clone(),
        construction: state.construction,
        installation: state.installation,
        armies,
    })
}

pub(super) fn scenario_army_from_draft(
    area_id: u32,
    index: usize,
    draft: ScenarioArmyDraft,
    mut source_attributes: BTreeMap<String, String>,
    stable_army_ids: bool,
) -> Result<CanonicalScenarioArmy, CommandError> {
    static NEXT_INSTANCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let existing = source_attributes.get("editorInstanceId").cloned().or_else(||
        (!source_attributes.is_empty()).then(|| draft.instance_id.clone()).flatten());
    let instance_id = if !stable_army_ids { format!("area:{area_id}:army:{index}") } else { match existing.or(draft.client_instance_id) {
        Some(id) => id,
        None => {
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .map_err(|error| CommandError::internal(format!("无法建立驻军身份：{error}")))?.as_nanos();
            let sequence = NEXT_INSTANCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            format!("unit:{area_id}:{index}:{stamp:x}:{sequence:x}")
        }
    } };
    if !domain::valid_army_instance_identity(&instance_id) {
        return Err(CommandError::new("INVALID_SCENARIO_OBJECT", "驻军实例身份格式无效", false).field("instanceId"));
    }
    if stable_army_ids { source_attributes.insert("editorInstanceId".into(), instance_id.clone()); }
    if let Some(portrait) = draft.commander_portrait {
        if portrait.len() > 128 || portrait.trim() != portrait || portrait.chars().any(char::is_control) {
            return Err(CommandError::new("INVALID_SCENARIO_OBJECT", "指挥官头像标识无效", false)
                .field("commanderPortrait"));
        }
        if portrait.is_empty() { source_attributes.remove("commanderPortrait"); }
        else { source_attributes.insert("commanderPortrait".into(), portrait); }
    }
    if let Some(absolute) = draft.absolute_hp {
        if absolute { source_attributes.insert("editorHpMode".into(), "absolute-v1".into()); }
        else { source_attributes.remove("editorHpMode"); }
    }
    Ok(CanonicalScenarioArmy {
        instance_id,
        unit_type: draft.unit_type,
        display_name: draft
            .display_name
            .filter(|value| !value.trim().is_empty()),
        level: draft.level,
        cards: draft.cards,
        strength: draft.strength,
        hp: draft.hp,
        max_hp: draft.max_hp,
        movement: draft.movement,
        min_attack: draft.min_attack,
        max_attack: draft.max_attack,
        exp: draft.exp,
        active: draft.active,
        direction: draft.direction,
        morale: draft.morale,
        morale_up_turn: draft.morale_up_turn,
        source_attributes,
    })
}

#[cfg(test)]
mod hp_mode_tests {
    use super::*;

    #[test]
    fn fuxing_hp_mode_is_optional_and_preserves_legacy_requests() {
        let draft: ScenarioArmyDraft = serde_json::from_value(serde_json::json!({
            "unitType": "caravel", "level": 1, "cards": 0, "hp": 180
        })).unwrap();
        assert_eq!(draft.absolute_hp, None);
        let old = BTreeMap::from([("loading".into(), "2".into()), ("hp".into(), "180".into())]);
        let legacy = scenario_army_from_draft(3, 0, draft.clone(), old.clone(), false).unwrap();
        assert!(!legacy.source_attributes.contains_key("editorHpMode"));
        let mut absolute = draft.clone(); absolute.absolute_hp = Some(true);
        let changed = scenario_army_from_draft(3, 0, absolute, old.clone(), false).unwrap();
        assert_eq!(changed.source_attributes["editorHpMode"], "absolute-v1");
        let retained = scenario_army_from_draft(3, 0, draft.clone(), changed.source_attributes, false).unwrap();
        assert_eq!(retained.source_attributes["editorHpMode"], "absolute-v1");
        let mut scaled = draft; scaled.absolute_hp = Some(false);
        let restored = scenario_army_from_draft(3, 0, scaled, retained.source_attributes, false).unwrap();
        assert_eq!(restored.source_attributes, old);
    }
}

#[derive(Default)]
pub(super) struct ChangeSetUpdates {
    pub(super) map_wrap_x_updates: Vec<MapWrapXUpdate>,
    pub(super) map_topology_updates: Vec<MapTopologyUpdate>,
    pub(super) map_resize_updates: Vec<MapResizeUpdate>,
    pub(super) map_presentation_updates: Vec<MapPresentationUpdate>,
    pub(super) map_annotation_updates: Vec<MapAnnotationUpdate>,
    pub(super) scenario_area_updates: Vec<ScenarioAreaUpdate>,
    pub(super) scenario_area_removals: Vec<ScenarioAreaRemoval>,
    pub(super) scenario_area_enable_updates: Vec<ScenarioAreaEnableUpdate>,
    pub(super) scenario_country_updates: Vec<ScenarioCountryRosterUpdate>,
    pub(super) scenario_dialogue_updates: Vec<ScenarioDialogueUpdate>,
    pub(super) scenario_diplomacy_updates: Vec<ScenarioDiplomacyUpdate>,
    pub(super) scenario_maintenance_updates: Vec<ScenarioMaintenanceUpdate>,
    pub(super) scenario_tax_updates: Vec<ScenarioTaxUpdate>,
    pub(super) scenario_world_wrap_updates: Vec<ScenarioWorldWrapUpdate>,
    pub(super) scenario_lifecycle_updates: Vec<ScenarioLifecycleUpdate>,
    pub(super) scenario_runtime_identity_updates: Vec<domain::ScenarioRuntimeIdentityUpdate>,
    pub(super) event_artifact_updates: Vec<ImportPreview>,
    pub(super) event_document_updates: Vec<EventDocumentUpdate>,
    pub(super) event_trigger_updates: Vec<EventTriggerUpdate>,
    pub(super) event_asset_updates: Vec<EventAssetInventoryUpdate>,
    pub(super) event_popup_layout_updates: Vec<EventPopupLayoutUpdate>,
    pub(super) army_definition_updates: Vec<ArmyDefinitionUpdate>,
    pub(super) card_definition_updates: Vec<CardDefinitionUpdate>,
    pub(super) card_ui_updates: Vec<CardUiProjectUpdate>,
    pub(super) main_hud_updates: Vec<MainHudProjectUpdate>,
    pub(super) main_menu_background_updates: Vec<MainMenuBackgroundProjectUpdate>,
    pub(super) main_menu_title_atlas_updates: Vec<MainMenuTitleAtlasProjectUpdate>,
    pub(super) general_portrait_updates: Vec<GeneralPortraitProjectUpdate>,
    pub(super) country_visual_updates: Vec<CountryVisualProjectUpdate>,
    pub(super) commander_definition_updates: Vec<CommanderDefinitionProjectUpdate>,
    pub(super) commander_reference_index_updates: Vec<domain::CommanderReferenceIndexUpdate>,
    pub(super) campaign_card_atlas_updates: Vec<CampaignCardAtlasProjectUpdate>,
    pub(super) battle_entry_atlas_updates: Vec<BattleEntryAtlasProjectUpdate>,
    pub(super) battle_presentation_updates: Vec<BattlePresentationProjectUpdate>,
    pub(super) conquest_list_updates: Vec<ConquestListProjectUpdate>,
    pub(super) battle_music_updates: Vec<BattleMusicProjectUpdate>,
    pub(super) map_display_updates: Vec<MapDisplayProjectUpdate>,
    pub(super) country_profile_updates: Vec<CountryProfileProjectUpdate>,
    pub(super) gameplay_rules_updates: Vec<domain::GameplayRules>,
    pub(super) map_object_scale_updates: Vec<MapObjectScaleProjectUpdate>,
    pub(super) asset_library_updates: Vec<AssetLibraryProjectUpdate>,
    pub(super) app_icon_updates: Vec<AppIconProjectUpdate>,
    pub(super) app_name_updates: Vec<AppNameProjectUpdate>,
    pub(super) app_build_identity_updates: Vec<AppBuildIdentityProjectUpdate>,
    pub(super) medal_rule_updates: Vec<MedalRulesProjectUpdate>,
    pub(super) string_table_updates: Vec<StringTableProjectUpdate>,
}

pub(super) fn change_set(
    summary: &ProjectSummary,
    affected_entities: Vec<String>,
    dirty_chunks: Vec<DirtyChunk>,
) -> ChangeSet {
    change_set_with_updates(
        summary,
        affected_entities,
        dirty_chunks,
        ChangeSetUpdates::default(),
    )
}

pub(super) fn change_set_with_updates(
    summary: &ProjectSummary,
    affected_entities: Vec<String>,
    dirty_chunks: Vec<DirtyChunk>,
    updates: ChangeSetUpdates,
) -> ChangeSet {
    let ChangeSetUpdates {
        map_wrap_x_updates,
        map_topology_updates,
        map_resize_updates,
        map_presentation_updates,
        map_annotation_updates,
        scenario_area_updates,
        scenario_area_removals,
        scenario_area_enable_updates,
        scenario_country_updates,
        scenario_dialogue_updates,
        scenario_diplomacy_updates,
        scenario_maintenance_updates,
        scenario_tax_updates,
        scenario_world_wrap_updates,
        scenario_lifecycle_updates,
        scenario_runtime_identity_updates,
        event_artifact_updates,
        event_document_updates,
        event_trigger_updates,
        event_asset_updates,
        event_popup_layout_updates,
        army_definition_updates,
        card_definition_updates,
        card_ui_updates,
        main_hud_updates,
        main_menu_background_updates,
        main_menu_title_atlas_updates,
        general_portrait_updates,
        country_visual_updates,
        commander_definition_updates,
        commander_reference_index_updates,
        campaign_card_atlas_updates,
        battle_entry_atlas_updates,
        battle_presentation_updates,
        conquest_list_updates,
        battle_music_updates,
        map_display_updates,
        country_profile_updates,
        gameplay_rules_updates,
        map_object_scale_updates,
        asset_library_updates,
        app_icon_updates,
        app_name_updates,
        app_build_identity_updates,
        medal_rule_updates,
        string_table_updates,
    } = updates;
    let presentation_asset_changed = affected_entities
        .iter()
        .any(|entity| entity.contains(":presentation:asset:"));
    let invalidated_validation_scopes = if affected_entities.is_empty() {
        Vec::new()
    } else if !map_wrap_x_updates.is_empty() {
        vec![
            "map-wrap-x".into(),
            "wc2map-v1-v8".into(),
            "deployment".into(),
        ]
    } else if !map_resize_updates.is_empty() {
        vec![
            "map-dimensions".into(),
            "map-presentation".into(),
            "wc2map-v6".into(),
            "deployment".into(),
        ]
    } else if !map_presentation_updates.is_empty() || presentation_asset_changed {
        vec![
            "map-presentation".into(),
            "wc2map-v6".into(),
            "deployment".into(),
        ]
    } else if !map_annotation_updates.is_empty() {
        vec![
            "map-annotations".into(),
            "native-v3".into(),
            "deployment".into(),
        ]
    } else if !event_artifact_updates.is_empty()
        || !event_document_updates.is_empty()
        || !event_trigger_updates.is_empty()
        || !event_asset_updates.is_empty()
        || !event_popup_layout_updates.is_empty()
    {
        vec![
            "scenario-events".into(),
            "event-media".into(),
            "event-popup-layout".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !card_ui_updates.is_empty() {
        vec![
            "card-ui".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !main_hud_updates.is_empty() {
        vec![
            "main-hud".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !main_menu_background_updates.is_empty() {
        vec![
            "main-menu-backgrounds".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !main_menu_title_atlas_updates.is_empty() {
        vec![
            "main-menu-title-atlases".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !general_portrait_updates.is_empty() {
        vec![
            "general-portraits".into(),
            "scenario-commanders".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !country_visual_updates.is_empty() {
        vec![
            "country-visuals".into(),
            "army-sprites".into(),
            "country-flags".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !commander_definition_updates.is_empty() {
        vec![
            "commander-definitions".into(),
            "scenario-commanders".into(),
            "medal-rules".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !campaign_card_atlas_updates.is_empty() {
        vec![
            "campaign-card-atlases".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !battle_entry_atlas_updates.is_empty() {
        vec![
            "battle-entry-atlases".into(),
            "campaign".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !scenario_lifecycle_updates.is_empty() || !conquest_list_updates.is_empty() {
        vec![
            "scenario-lifecycle".into(),
            "campaign".into(),
            "conquest".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !battle_presentation_updates.is_empty() {
        vec![
            "battle-presentation".into(),
            "campaign".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !battle_music_updates.is_empty() {
        vec![
            "battle-music".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !country_profile_updates.is_empty() {
        vec![
            "country-profiles".into(),
            "scenario-countries".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !map_display_updates.is_empty() {
        vec![
            "map-display".into(),
            "map-performance".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !map_object_scale_updates.is_empty() {
        vec![
            "map-object-scale".into(),
            "map-interaction".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !asset_library_updates.is_empty() {
        vec![
            "asset-library".into(),
            "media".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !app_icon_updates.is_empty() {
        vec![
            "app-icons".into(),
            "remake-application".into(),
            "deployment".into(),
        ]
    } else if !app_name_updates.is_empty() {
        vec![
            "app-names".into(),
            "remake-application".into(),
            "deployment".into(),
        ]
    } else if !app_build_identity_updates.is_empty() {
        vec![
            "app-build-identity".into(),
            "remake-application".into(),
            "remake-build".into(),
            "deployment".into(),
        ]
    } else if !medal_rule_updates.is_empty() {
        vec![
            "medal-rules".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !string_table_updates.is_empty() {
        vec![
            "string-tables".into(),
            "localization".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if !army_definition_updates.is_empty() || !card_definition_updates.is_empty() {
        vec![
            "army-definitions".into(),
            "card-definitions".into(),
            "country-definitions".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    } else if scenario_area_updates.is_empty()
        && scenario_area_removals.is_empty()
        && scenario_area_enable_updates.is_empty()
        && scenario_country_updates.is_empty()
        && scenario_dialogue_updates.is_empty()
        && scenario_diplomacy_updates.is_empty()
        && scenario_maintenance_updates.is_empty()
        && scenario_tax_updates.is_empty()
        && scenario_world_wrap_updates.is_empty()
    {
        vec!["map".into(), "native-v3".into(), "deployment".into()]
    } else {
        vec![
            "scenario".into(),
            "remake-runtime".into(),
            "deployment".into(),
        ]
    };
    ChangeSet {
        revision: summary.revision,
        dirty: summary.dirty,
        dirty_import_ids: summary.dirty_import_ids.clone(),
        pending_deployment_import_ids: summary.pending_deployment_import_ids.clone(),
        can_undo: summary.can_undo,
        can_redo: summary.can_redo,
        affected_entities,
        dirty_chunks,
        invalidated_validation_scopes,
        managed_resources: Vec::new(),
        scenario_resource_catalog: None,
        map_wrap_x_updates,
        map_topology_updates,
        map_resize_updates,
        map_presentation_updates,
        map_annotation_updates,
        scenario_area_updates,
        scenario_area_removals,
        scenario_area_enable_updates,
        scenario_country_updates,
        scenario_dialogue_updates,
        scenario_diplomacy_updates,
        scenario_maintenance_updates,
        scenario_tax_updates,
        scenario_world_wrap_updates,
        scenario_lifecycle_updates,
        scenario_runtime_identity_updates,
        country_structure_plans: Vec::new(),
        event_artifact_updates,
        event_document_updates,
        event_trigger_updates,
        event_asset_updates,
        event_popup_layout_updates,
        army_definition_updates,
        card_definition_updates,
        card_ui_updates,
        main_hud_updates,
        main_menu_background_updates,
        main_menu_title_atlas_updates,
        general_portrait_updates,
        country_visual_updates,
        commander_definition_updates,
        commander_reference_index_updates,
        campaign_card_atlas_updates,
        battle_entry_atlas_updates,
        battle_presentation_updates,
        conquest_list_updates,
        battle_music_updates,
        map_display_updates,
        country_profile_updates,
        gameplay_rules_updates,
        map_object_scale_updates,
        asset_library_updates,
        app_icon_updates,
        app_name_updates,
        app_build_identity_updates,
        medal_rule_updates,
        string_table_updates,
    }
}
