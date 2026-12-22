use super::*;

pub(super) fn verify_restore_evidence_unchanged(
    working_copy_root: &Path,
    expected_checkpoint: &ProjectSessionCheckpoint,
    expected_scan: &SemanticHistoryScan,
) -> Result<SemanticHistoryScan, CommandError> {
    let checkpoints = scan_project_session_checkpoints(working_copy_root).map_err(|error| {
        CommandError::new(
            "SESSION_HISTORY_INVALID",
            format!("恢复发布前无法二次扫描会话检查点：{}", error.message),
            false,
        )
    })?;
    let actual_checkpoint = checkpoints
        .valid_checkpoints()
        .find(|checkpoint| checkpoint.session_id == expected_checkpoint.session_id)
        .ok_or_else(|| {
            CommandError::new(
                "SESSION_HISTORY_INVALID",
                "恢复准备期间目标会话检查点消失或失效",
                false,
            )
        })?;
    if actual_checkpoint != expected_checkpoint {
        return Err(CommandError::new(
            "SESSION_HISTORY_INVALID",
            "恢复准备期间目标会话检查点发生变化",
            false,
        ));
    }
    let actual_scan =
        scan_semantic_history_session(working_copy_root, &expected_checkpoint.session_id).map_err(
            |error| {
                CommandError::new(
                    "SESSION_HISTORY_INVALID",
                    format!("恢复发布前无法二次扫描语义历史：{}", error.message),
                    false,
                )
            },
        )?;
    if &actual_scan != expected_scan {
        return Err(CommandError::new(
            "SESSION_HISTORY_INVALID",
            "恢复准备期间语义历史或资源内容证据发生变化",
            false,
        ));
    }
    verify_terminal_state(actual_checkpoint, &actual_scan)?;
    Ok(actual_scan)
}

pub(super) fn replay_history_ids(events: &[SemanticHistoryEvent]) -> Result<ReplayedHistory, CommandError> {
    let mut history = History::new(HISTORY_LIMIT);
    let mut records = BTreeMap::new();
    for event in events {
        match event.payload.action {
            SemanticHistoryAction::Record => {
                let edit_id = event.payload.edit_id.clone().ok_or_else(invalid_history)?;
                if records.contains_key(&edit_id) {
                    return Err(invalid_history());
                }
                let descriptor = event
                    .payload
                    .descriptor
                    .clone()
                    .ok_or_else(invalid_history)?;
                let mut changes = BTreeMap::new();
                for change in &event.payload.resource_changes {
                    let before = change.before.clone().ok_or_else(invalid_history)?;
                    let after = change.after.clone().ok_or_else(invalid_history)?;
                    changes.insert(change.resource_id.clone(), (before, after));
                }
                records.insert(
                    edit_id.clone(),
                    RecordEvent {
                        edit_id: edit_id.clone(),
                        descriptor,
                        changes,
                    },
                );
                history.record(edit_id);
            }
            SemanticHistoryAction::Undo => {
                let expected = event
                    .payload
                    .edit_id
                    .as_deref()
                    .ok_or_else(invalid_history)?;
                if history.peek_undo().map(String::as_str) != Some(expected) {
                    return Err(invalid_history());
                }
                history.undo();
            }
            SemanticHistoryAction::Redo => {
                let expected = event
                    .payload
                    .edit_id
                    .as_deref()
                    .ok_or_else(invalid_history)?;
                if history.peek_redo().map(String::as_str) != Some(expected) {
                    return Err(invalid_history());
                }
                history.redo();
            }
            SemanticHistoryAction::ExternalRefresh => {
                let refreshed: BTreeSet<_> = event.payload.resource_changes.iter()
                    .map(|change| &change.resource_id).collect();
                history.retain(|id| records.get(id).is_none_or(|record: &RecordEvent|
                    !record.changes.keys().any(|resource| refreshed.contains(resource))));
            }
            _ => {}
        }
    }
    let (undo, redo) = history.into_stacks();
    Ok(ReplayedHistory {
        undo_ids: undo,
        redo_ids: redo,
        records,
    })
}

pub(super) fn rebuild_edit(
    working_copy_root: &Path,
    edit_id: &str,
    record: &RecordEvent,
) -> Result<SemanticEdit, CommandError> {
    if record.edit_id != edit_id {
        return Err(invalid_history());
    }
    let common: CommonDescriptor =
        serde_json::from_value(record.descriptor.clone()).map_err(|_| invalid_history())?;
    if common.schema_version != 1
        && !(common.kind == "scenario-lifecycle" && matches!(common.schema_version, 2 | 3))
    {
        return Err(invalid_history());
    }
    let (before_resource, after_resource) = record
        .changes
        .get(&common.import_id)
        .cloned()
        .ok_or_else(invalid_history)?;
    let before_path =
        resolve_working_copy_locator(working_copy_root, &before_resource.current_version)?;
    let after_path =
        resolve_working_copy_locator(working_copy_root, &after_resource.current_version)?;
    let target = match common.kind.as_str() {
        "map-area"
        | "map-area-economy-batch"
        | "map-area-terrain-batch"
        | "map-area-movement-cost-batch"
        | "map-area-unit-capacity-batch"
        | "map-area-combat-bonus-batch"
        | "map-blocked-edge"
        | "map-passage"
        | "map-physical-edge"
        | "map-raster-cells"
        | "map-wrap-x"
        | "map-presentation"
        | "map-annotations"
        | "map-presentation-asset" => rebuild_map_edit(
            &common,
            &record.descriptor,
            &before_resource,
            &after_resource,
            &before_path,
            &after_path,
        )?,
        "scenario-lifecycle" => rebuild_scenario_lifecycle_edit(
            working_copy_root,
            &record.descriptor,
            &common.import_id,
            &record.changes,
        )?,
        "scenario-area" => rebuild_scenario_area_edit(
            working_copy_root,
            &record.changes,
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-area-enable" => rebuild_scenario_area_enable_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-area-brush" => rebuild_scenario_area_brush_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-area-batch" => rebuild_scenario_area_batch_edit(
            working_copy_root,
            &record.changes,
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-dialogues" => rebuild_scenario_dialogue_edit_with_resources(
            working_copy_root,
            &record.descriptor,
            &common.import_id,
            &record.changes,
            &before_path,
            &after_path,
        )?,
        "scenario-diplomacy" => rebuild_scenario_diplomacy_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-maintenance" => rebuild_scenario_maintenance_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-tax" => rebuild_scenario_tax_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-world-wrap" => rebuild_scenario_world_wrap_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "scenario-countries" => rebuild_scenario_country_edit(
            working_copy_root,
            &record.descriptor,
            &common.import_id,
            &record.changes,
            &before_path,
            &after_path,
        )?,
        "army-definitions" => rebuild_army_definition_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "card-definitions" => rebuild_card_definition_edit(
            working_copy_root,
            &record.descriptor,
            &common.import_id,
            &record.changes,
            &before_path,
            &after_path,
        )?,
        "card-ui" => rebuild_card_ui_edit(&common.import_id, &before_path, &after_path)?,
        "main-hud" => rebuild_main_hud_edit(&common.import_id, &before_path, &after_path)?,
        "main-menu-backgrounds" => {
            rebuild_main_menu_background_edit(&common.import_id, &before_path, &after_path)?
        }
        "main-menu-title-atlases" => {
            rebuild_main_menu_title_atlas_edit(&common.import_id, &before_path, &after_path)?
        }
        "general-portraits" => {
            rebuild_general_portrait_edit(&common.import_id, &before_path, &after_path)?
        }
        "country-visuals" => {
            rebuild_country_visual_edit(
                &record.descriptor,
                &common.import_id,
                &before_path,
                &after_path,
            )?
        }
        "commander-definitions" => {
            rebuild_commander_definition_edit(&common.import_id, &before_path, &after_path)?
        }
        "commander-identity-rename" => rebuild_commander_identity_rename(
            working_copy_root,
            &record.descriptor,
            &common.import_id,
            &record.changes,
            &before_path,
            &after_path,
        )?,
        "campaign-card-atlases" => rebuild_campaign_card_atlas_edit(
            working_copy_root,
            &record.descriptor,
            &common.import_id,
            &record.changes,
            &before_path,
            &after_path,
        )?,
        "battle-entry-atlases" => rebuild_battle_entry_atlas_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "battle-presentation" => rebuild_battle_presentation_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "conquest-list" => rebuild_conquest_list_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "battle-music" => rebuild_battle_music_edit(&common.import_id, &before_path, &after_path)?,
        "sound-effects" => {
            let inspect = match common.import_id.as_str() {
                crate::sound_effects::IMPORT_ID => crate::sound_effects::inspect,
                crate::sound_effects::EXTRA_IMPORT_ID => crate::sound_effects::inspect_extra,
                _ => return Err(invalid_history()),
            };
            SemanticEditTarget::SoundEffects {
                before: inspect(&before_path)?,
                after: inspect(&after_path)?,
            }
        },
        "map-display" => rebuild_map_display_edit(&common.import_id, &before_path, &after_path)?,
        "gameplay-rules" => {
            if common.import_id != crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID { return Err(invalid_history()); }
            SemanticEditTarget::GameplayRules { before: Box::new(adapters::inspect_gameplay_rules(&before_path)?), after: Box::new(adapters::inspect_gameplay_rules(&after_path)?) }
        },
        "country-profiles" => {
            rebuild_country_profile_edit(working_copy_root, &record.descriptor, &record.changes,
                &common.import_id, &before_path, &after_path)?
        }
        "map-object-scale" => {
            rebuild_map_object_scale_edit(&common.import_id, &before_path, &after_path)?
        }
        "asset-library" => {
            rebuild_asset_library_edit(&common.import_id, &before_path, &after_path)?
        }
        "app-icons" => rebuild_app_icon_edit(&common.import_id, &before_path, &after_path)?,
        "app-names" => rebuild_app_name_edit(&common.import_id, &before_path, &after_path)?,
        "app-build-identity" => {
            rebuild_app_build_identity_edit(&common.import_id, &before_path, &after_path)?
        }
        "medal-rules" => rebuild_medal_rule_edit(&common.import_id, &before_path, &after_path)?,
        "string-tables" => rebuild_string_table_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "event-trigger" => rebuild_event_trigger_edit(
            &record.descriptor,
            &common.import_id,
            &before_path,
            &after_path,
        )?,
        "event-document" | "event-asset" | "event-popup-layout" => {
            rebuild_event_edit(&before_path, &after_path)?
        }
        _ => return Err(invalid_history()),
    };
    Ok(SemanticEdit {
        edit_id: edit_id.into(),
        import_id: common.import_id,
        target,
        before_working_copy_path: before_path,
        after_working_copy_path: after_path,
    })
}

pub(super) fn rebuild_scenario_lifecycle_edit(
    working_copy_root: &Path,
    descriptor: &Value,
    expected_import_id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioLifecycleDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    let reset = descriptor.before_present && descriptor.after_present;
    if !matches!(descriptor.schema_version, 1 | 2 | 3)
        || descriptor.kind != "scenario-lifecycle"
        || descriptor.import_id != expected_import_id
        || (!reset && descriptor.before_present == descriptor.after_present)
        || (descriptor.schema_version == 1
            && (reset
                || descriptor.reset
                || descriptor.updates_campaign_card_atlases
                || descriptor.before_campaign_metadata.is_some()
                || descriptor.after_campaign_metadata.is_some()))
        || (descriptor.schema_version >= 2 && descriptor.reset != reset)
        || (descriptor.schema_version == 3 && !reset)
        || descriptor.updates_campaign_card_atlases
            != descriptor.before_campaign_metadata.is_some()
        || descriptor.updates_campaign_card_atlases
            != descriptor.after_campaign_metadata.is_some()
    {
        return Err(invalid_history());
    }
    let identity = ScenarioLifecycleIdentity {
        scenario_id: descriptor.scenario_id,
        file_name: descriptor.file_name,
        mode: descriptor.mode,
        map_id: descriptor.map_id,
        areas_enable: descriptor.areas_enable,
    };
    validate_scenario_lifecycle_identity(&identity)?;
    if reset {
        match identity.mode {
            CanonicalScenarioMode::Conquest
                if descriptor.updates_conquest_list
                    || descriptor.updates_battle_presentation
                    || descriptor.updates_battle_entry_atlases =>
            {
                return Err(invalid_history());
            }
            CanonicalScenarioMode::Battle
                if descriptor.updates_conquest_list
                    || descriptor.updates_battle_entry_atlases
                    || descriptor.updates_campaign_card_atlases
                    || descriptor.updates_string_tables
                    || (descriptor.schema_version < 3 && descriptor.related_event_import_id.is_some()) =>
            {
                return Err(invalid_history());
            }
            _ => {}
        }
    } else {
        match identity.mode {
            CanonicalScenarioMode::Conquest
                if !descriptor.updates_conquest_list
                    || descriptor.updates_battle_presentation
                    || descriptor.updates_battle_entry_atlases
                    || !descriptor.updates_string_tables =>
            {
                return Err(invalid_history());
            }
            CanonicalScenarioMode::Battle
                if descriptor.updates_conquest_list
                    || !descriptor.updates_battle_presentation
                    || descriptor.updates_campaign_card_atlases
                    || descriptor.updates_string_tables =>
            {
                return Err(invalid_history());
            }
            _ => {}
        }
        
        if descriptor.schema_version == 1
            && identity.mode == CanonicalScenarioMode::Battle
            && descriptor.after_present
            && !descriptor.updates_battle_entry_atlases
        {
            return Err(invalid_history());
        }
        if descriptor.related_event_import_id.is_some()
            && (!descriptor.before_present || descriptor.after_present)
        {
            return Err(invalid_history());
        }
    }

    let mut expected_change_ids = BTreeSet::from([expected_import_id.to_owned()]);
    if descriptor.updates_gameplay_rules { expected_change_ids.insert(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID.into()); }
    if descriptor.updates_conquest_list {
        expected_change_ids.insert(CONQUEST_LIST_IMPORT_ID.into());
    }
    if descriptor.updates_battle_presentation {
        expected_change_ids.insert(BATTLE_PRESENTATION_IMPORT_ID.into());
    }
    if descriptor.updates_battle_entry_atlases {
        expected_change_ids.insert(BATTLE_ENTRY_ATLASES_IMPORT_ID.into());
    }
    if descriptor.updates_campaign_card_atlases {
        expected_change_ids.insert(CAMPAIGN_CARD_ATLASES_IMPORT_ID.into());
    }
    if descriptor.updates_string_tables {
        expected_change_ids.insert(STRING_TABLES_IMPORT_ID.into());
    }
    if let Some(import_id) = &descriptor.related_event_import_id {
        expected_change_ids.insert(import_id.clone());
    }
    if changes.keys().cloned().collect::<BTreeSet<_>>() != expected_change_ids {
        return Err(invalid_history());
    }

    let (before_resource, after_resource) = changes
        .get(expected_import_id)
        .ok_or_else(invalid_history)?;
    validate_history_resource_pair(
        before_resource,
        after_resource,
        expected_import_id,
        ProjectSessionResourceKind::Scenario,
        "scenario-xml",
    )?;
    let before = rebuild_scenario_lifecycle_version(working_copy_root, before_resource)?;
    let after = rebuild_scenario_lifecycle_version(working_copy_root, after_resource)?;
    if matches!(before, ScenarioLifecycleVersion::Present(_)) != descriptor.before_present
        || matches!(after, ScenarioLifecycleVersion::Present(_)) != descriptor.after_present
        || scenario_lifecycle_version_identity(&before)? != identity
        || if descriptor.schema_version == 3 {
            let target = scenario_lifecycle_version_identity(&after)?;
            validate_scenario_lifecycle_identity(&target)?;
            !identity.same_resource(&target)
                || (target.map_id == identity.map_id
                    && !(identity.mode == CanonicalScenarioMode::Battle && descriptor.related_event_import_id.is_some()))
        } else {
            scenario_lifecycle_version_identity(&after)? != identity
        }
    {
        return Err(invalid_history());
    }

    let related_conquest_list = descriptor
        .updates_conquest_list
        .then(|| rebuild_related_conquest_list(working_copy_root, changes))
        .transpose()?
        .map(Box::new);
    let related_battle_presentation = descriptor
        .updates_battle_presentation
        .then(|| rebuild_related_battle_presentation(working_copy_root, changes))
        .transpose()?
        .map(Box::new);
    let related_battle_entry_atlases = descriptor
        .updates_battle_entry_atlases
        .then(|| rebuild_related_battle_entry_atlases(working_copy_root, changes))
        .transpose()?
        .map(Box::new);
    let related_campaign_card_atlases = descriptor
        .updates_campaign_card_atlases
        .then(|| {
            rebuild_related_campaign_card_atlases(
                working_copy_root,
                changes,
                descriptor
                    .before_campaign_metadata
                    .clone()
                    .ok_or_else(invalid_history)?,
                descriptor
                    .after_campaign_metadata
                    .clone()
                    .ok_or_else(invalid_history)?,
            )
        })
        .transpose()?
        .map(Box::new);
    let related_string_tables = descriptor
        .updates_string_tables
        .then(|| rebuild_related_lifecycle_string_tables(working_copy_root, changes))
        .transpose()?
        .map(Box::new);
    if let (Some(atlases), Some(strings)) =
        (&related_campaign_card_atlases, &related_string_tables)
    {
        let before_metadata = crate::campaign_card_composition::metadata_state_from_project(
            &atlases.before.inspection.project,
            Some(&strings.before.inspection.project),
        );
        let after_metadata = crate::campaign_card_composition::metadata_state_from_project(
            &atlases.after.inspection.project,
            Some(&strings.after.inspection.project),
        );
        if before_metadata != atlases.before_metadata || after_metadata != atlases.after_metadata {
            return Err(invalid_history());
        }
    }
    let related_events = descriptor
        .related_event_import_id
        .as_deref()
        .map(|import_id| rebuild_related_lifecycle_event(working_copy_root, import_id, changes))
        .transpose()?
        .map(Box::new);

    Ok(SemanticEditTarget::ScenarioLifecycle {
        identity,
        before,
        after,
        related_conquest_list,
        related_battle_presentation,
        related_battle_entry_atlases,
        related_campaign_card_atlases,
        related_string_tables,
        related_events,
        related_gameplay: descriptor.updates_gameplay_rules.then(|| rebuild_related_gameplay(working_copy_root, changes)).transpose()?.map(Box::new),
    })
}

pub(super) fn validate_scenario_lifecycle_identity(
    identity: &ScenarioLifecycleIdentity,
) -> Result<(), CommandError> {
    let expected_id = identity
        .file_name
        .strip_suffix(".xml")
        .filter(|_| is_scenario_xml_file_name(&identity.file_name))
        .ok_or_else(invalid_history)?;
    let expected_mode = if identity.file_name.starts_with("conquest_") {
        CanonicalScenarioMode::Conquest
    } else {
        CanonicalScenarioMode::Battle
    };
    if identity.scenario_id != expected_id
        || identity.mode != expected_mode
        || !(1..=MAX_NATIVE_MAP_ID).contains(&identity.map_id)
        || identity.areas_enable != format!("{expected_id}.bin")
    {
        return Err(invalid_history());
    }
    Ok(())
}

pub(super) fn rebuild_scenario_lifecycle_version(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ScenarioLifecycleVersion, CommandError> {
    match project_session_resource_version_presence(root, resource, &resource.current_version)? {
        ProjectSessionResourceVersionPresence::Present => {
            Ok(ScenarioLifecycleVersion::Present(Box::new(restore_scenario(
                root, resource,
            )?)))
        }
        ProjectSessionResourceVersionPresence::Absent => Ok(ScenarioLifecycleVersion::Absent(
            Box::new(restore_scenario_tombstone(root, resource)?),
        )),
    }
}

pub(super) fn scenario_lifecycle_version_identity(
    version: &ScenarioLifecycleVersion,
) -> Result<ScenarioLifecycleIdentity, CommandError> {
    match version {
        ScenarioLifecycleVersion::Present(imported) =>
            ScenarioLifecycleIdentity::from_scenario(&imported.scenario)
                .map_err(|_| invalid_history()),
        ScenarioLifecycleVersion::Absent(imported) => Ok(imported.identity.clone()),
    }
}

pub(super) fn rebuild_related_gameplay(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<crate::gameplay_rules::RelatedGameplayEdit, CommandError> {
    use crate::gameplay_rules::{GAMEPLAY_RULES_IMPORT_ID, ImportedGameplayRules, RelatedGameplayEdit};
    let (before, after) = changes.get(GAMEPLAY_RULES_IMPORT_ID).ok_or_else(invalid_history)?;
    validate_history_resource_pair(before, after, GAMEPLAY_RULES_IMPORT_ID, ProjectSessionResourceKind::ManagedProjectResource, "gameplay-rules-v1")?;
    let restore = |resource: &ProjectSessionResource| -> Result<ImportedGameplayRules, CommandError> {
        let working_copy_path = resolve_working_copy_locator(root, &resource.current_version)?;
        let saved_working_copy_path = resolve_working_copy_locator(root, &resource.saved_version)?;
        let project = adapters::inspect_gameplay_rules(&working_copy_path)?;
        for name in adapters::gameplay_icon_names(&project) { adapters::read_gameplay_icon(&working_copy_path, &name)?; }
        adapters::inspect_gameplay_rules(&saved_working_copy_path)?;
        Ok(ImportedGameplayRules { source_assets_root: required_source_path(resource)?, project, working_copy_path, saved_working_copy_path })
    };
    Ok(RelatedGameplayEdit { before: restore(before)?, after: restore(after)? })
}

pub(super) fn rebuild_related_conquest_list(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedConquestListLifecycleEdit, CommandError> {
    let (before, after) = changes
        .get(CONQUEST_LIST_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    validate_history_resource_pair(
        before,
        after,
        CONQUEST_LIST_IMPORT_ID,
        ProjectSessionResourceKind::ManagedProjectResource,
        CONQUEST_LIST_FORMAT,
    )?;
    let before = restore_conquest_list_version(root, before)?;
    let after = restore_conquest_list_version(root, after)?;
    if before.project == after.project {
        return Err(invalid_history());
    }
    Ok(RelatedConquestListLifecycleEdit {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn restore_conquest_list_version(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedConquestList, CommandError> {
    let working_copy_path = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved_working_copy_path = resolve_working_copy_locator(root, &resource.saved_version)?;
    inspect_conquest_list(&saved_working_copy_path)?;
    Ok(ImportedConquestList {
        source_assets_root: required_source_path(resource)?,
        project: inspect_conquest_list(&working_copy_path)?,
        working_copy_path,
        saved_working_copy_path,
    })
}

pub(super) fn rebuild_related_battle_presentation(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedBattlePresentationLifecycleEdit, CommandError> {
    let (before, after) = changes
        .get(BATTLE_PRESENTATION_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    validate_history_resource_pair(
        before,
        after,
        BATTLE_PRESENTATION_IMPORT_ID,
        ProjectSessionResourceKind::ManagedProjectResource,
        BATTLE_PRESENTATION_FORMAT,
    )?;
    let before = restore_battle_presentation_version(root, before)?;
    let after = restore_battle_presentation_version(root, after)?;
    if before.project == after.project {
        return Err(invalid_history());
    }
    Ok(RelatedBattlePresentationLifecycleEdit {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn restore_battle_presentation_version(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedBattlePresentation, CommandError> {
    let working_copy_path = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved_working_copy_path = resolve_working_copy_locator(root, &resource.saved_version)?;
    inspect_battle_presentation(&saved_working_copy_path)?;
    Ok(ImportedBattlePresentation {
        source_assets_root: required_source_path(resource)?,
        project: inspect_battle_presentation(&working_copy_path)?,
        working_copy_path,
        saved_working_copy_path,
    })
}

pub(super) fn rebuild_related_battle_entry_atlases(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedBattleEntryAtlasLifecycleEdit, CommandError> {
    let (before, after) = changes
        .get(BATTLE_ENTRY_ATLASES_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    validate_history_resource_pair(
        before,
        after,
        BATTLE_ENTRY_ATLASES_IMPORT_ID,
        ProjectSessionResourceKind::ManagedProjectResource,
        BATTLE_ENTRY_ATLASES_FORMAT,
    )?;
    let before = restore_battle_entry_atlases_version(root, before)?;
    let after = restore_battle_entry_atlases_version(root, after)?;
    if before.inspection == after.inspection {
        return Err(invalid_history());
    }
    Ok(RelatedBattleEntryAtlasLifecycleEdit {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn restore_battle_entry_atlases_version(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedBattleEntryAtlases, CommandError> {
    let working_copy_path = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved_working_copy_path = resolve_working_copy_locator(root, &resource.saved_version)?;
    inspect_battle_entry_atlases(&saved_working_copy_path)?;
    Ok(ImportedBattleEntryAtlases {
        source_assets_root: required_source_path(resource)?,
        inspection: inspect_battle_entry_atlases(&working_copy_path)?,
        working_copy_path,
        saved_working_copy_path,
    })
}

pub(super) fn rebuild_related_campaign_card_atlases(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    before_metadata: CampaignCardMetadataState,
    after_metadata: CampaignCardMetadataState,
) -> Result<RelatedCampaignCardAtlasLifecycleEdit, CommandError> {
    let (before, after) = changes
        .get(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    validate_history_resource_pair(
        before,
        after,
        CAMPAIGN_CARD_ATLASES_IMPORT_ID,
        ProjectSessionResourceKind::ManagedProjectResource,
        CAMPAIGN_CARD_ATLASES_FORMAT,
    )?;
    let before = restore_campaign_card_atlases_version(root, before)?;
    let after = restore_campaign_card_atlases_version(root, after)?;
    if before.inspection == after.inspection {
        return Err(invalid_history());
    }
    Ok(RelatedCampaignCardAtlasLifecycleEdit {
        before: Box::new(before),
        after: Box::new(after),
        before_metadata,
        after_metadata,
    })
}

pub(super) fn restore_campaign_card_atlases_version(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedCampaignCardAtlases, CommandError> {
    let working_copy_path = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved_working_copy_path = resolve_working_copy_locator(root, &resource.saved_version)?;
    inspect_campaign_card_atlases(&saved_working_copy_path)?;
    Ok(ImportedCampaignCardAtlases {
        source_assets_root: required_source_path(resource)?,
        inspection: inspect_campaign_card_atlases(&working_copy_path)?,
        working_copy_path,
        saved_working_copy_path,
    })
}

pub(super) fn rebuild_related_lifecycle_string_tables(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedStringTableLifecycleEdit, CommandError> {
    let (before, after) = changes
        .get(STRING_TABLES_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    validate_history_resource_pair(
        before,
        after,
        STRING_TABLES_IMPORT_ID,
        ProjectSessionResourceKind::ManagedProjectResource,
        STRING_TABLES_FORMAT,
    )?;
    let before = restore_string_tables_version(root, before)?;
    let after = restore_string_tables_version(root, after)?;
    if before.inspection == after.inspection {
        return Err(invalid_history());
    }
    Ok(RelatedStringTableLifecycleEdit {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn restore_string_tables_version(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedStringTables, CommandError> {
    let working_copy_path = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved_working_copy_path = resolve_working_copy_locator(root, &resource.saved_version)?;
    inspect_string_tables(&saved_working_copy_path)?;
    Ok(ImportedStringTables {
        source_assets_root: required_source_path(resource)?,
        inspection: inspect_string_tables(&working_copy_path)?,
        working_copy_path,
        saved_working_copy_path,
    })
}

pub(super) fn rebuild_related_lifecycle_event(
    root: &Path,
    import_id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedScenarioEventLifecycleEdit, CommandError> {
    let (before_resource, after_resource) = changes
        .get(import_id)
        .ok_or_else(invalid_history)?;
    validate_history_resource_pair(
        before_resource,
        after_resource,
        import_id,
        ProjectSessionResourceKind::ScenarioEvents,
        "scenario-events-xml",
    )?;
    let before = restore_events(root, before_resource)?;
    let after = restore_events(root, after_resource)?;
    if before.document == after.document
        || before.popup_layout != after.popup_layout
        || before.contract.assets != after.contract.assets
    {
        return Err(invalid_history());
    }
    Ok(RelatedScenarioEventLifecycleEdit {
        import_id: import_id.into(),
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn validate_history_resource_pair(
    before: &ProjectSessionResource,
    after: &ProjectSessionResource,
    expected_id: &str,
    expected_kind: ProjectSessionResourceKind,
    expected_format: &str,
) -> Result<(), CommandError> {
    if before.resource_id != expected_id
        || after.resource_id != expected_id
        || before.resource_kind != expected_kind
        || after.resource_kind != expected_kind
        || before.format != expected_format
        || after.format != expected_format
        || before.source_path != after.source_path
        || before.source_artifact_sha256 != after.source_artifact_sha256
        || before.saved_version != after.saved_version
        || before.source_baseline_sha256 != after.source_baseline_sha256
        || before.migration_report != after.migration_report
        || before.current_version == after.current_version
    {
        return Err(invalid_history());
    }
    Ok(())
}
