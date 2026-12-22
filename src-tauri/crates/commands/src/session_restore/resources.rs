use super::*;


pub(super) fn rebuild_card_ui_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != CARD_UI_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_card_ui_resource(before_path)?;
    let after = inspect_card_ui_resource(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::CardUi {
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(before.project),
        after: Box::new(after.project),
    })
}

pub(super) fn rebuild_main_hud_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != MAIN_HUD_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_main_hud_resource(before_path)?;
    let after = inspect_main_hud_resource(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::MainHud {
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(before.project),
        after: Box::new(after.project),
    })
}

pub(super) fn rebuild_main_menu_background_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != MAIN_MENU_BACKGROUNDS_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_main_menu_backgrounds(before_path)?;
    let after = inspect_main_menu_backgrounds(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::MainMenuBackgrounds {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_main_menu_title_atlas_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != MAIN_MENU_TITLE_ATLASES_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_main_menu_title_atlases(before_path)?;
    let after = inspect_main_menu_title_atlases(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::MainMenuTitleAtlases {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_general_portrait_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != GENERAL_PORTRAITS_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_general_portraits(before_path)?;
    let after = inspect_general_portraits(after_path)?;
    verify_history_transition(&before, &after).map_err(|_| invalid_history())?;
    Ok(SemanticEditTarget::GeneralPortraits {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_country_visual_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: CountryVisualDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if expected_import_id != COUNTRY_VISUALS_IMPORT_ID
        || descriptor.import_id != expected_import_id
        || descriptor.kind != "country-visuals"
        || descriptor.schema_version != 1
    {
        return Err(invalid_history());
    }
    let before = inspect_country_visual_resources(before_path)?;
    let after = inspect_country_visual_resources(after_path)?;
    let before_project = adapters::canonical_country_visual_project(before_path, &before)?;
    let after_project = adapters::canonical_country_visual_project(after_path, &after)?;
    if descriptor.before_atlas_count != before_project.atlases.len()
        || descriptor.after_atlas_count != after_project.atlases.len()
        || descriptor.before_sprite_count
            != before_project
                .atlases
                .iter()
                .map(|atlas| atlas.sprites.len())
                .sum::<usize>()
        || descriptor.after_sprite_count
            != after_project
                .atlases
                .iter()
                .map(|atlas| atlas.sprites.len())
                .sum::<usize>()
    {
        return Err(invalid_history());
    }
    let actual_targets = changed_country_visual_sprites(&before_project, &after_project);
    let expected_targets = if descriptor.changed_sprites.is_empty() {
        if actual_targets.len() != 1 {
            return Err(invalid_history());
        }
        actual_targets
    } else {
        descriptor.changed_sprites
    };
    verify_country_visual_history_transition(
        before_path,
        &before,
        after_path,
        &after,
        &expected_targets,
    )
    .map_err(|_| invalid_history())?;
    Ok(SemanticEditTarget::CountryVisuals {
        before: Box::new(before),
        after: Box::new(after),
        before_project: Box::new(before_project),
        after_project: Box::new(after_project),
    })
}

pub(super) fn rebuild_commander_definition_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != COMMANDER_DEFINITIONS_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_commander_definitions(before_path)?;
    let after = inspect_commander_definitions(after_path)?;
    if before == after
        || !before.initialized
        || !after.initialized
        || before.extensions_present != after.extensions_present
        || before.source_attributes != after.source_attributes
    {
        return Err(invalid_history());
    }
    let field_edit = before.commanders.len() == after.commanders.len()
        && before
            .commanders
            .iter()
            .zip(&after.commanders)
            .all(|(left, right)| {
                left.name == right.name
                    && left.extensions_present == right.extensions_present
                    && left.source_attributes == right.source_attributes
            })
        && before
            .commanders
            .iter()
            .zip(&after.commanders)
            .filter(|(left, right)| left != right)
            .count()
            == 1;
    let appended_definition = after.commanders.len() == before.commanders.len() + 1
        && before.commanders.as_slice() == &after.commanders[..before.commanders.len()]
        && after.commanders.last().is_some_and(|definition| {
            !definition.extensions_present && definition.source_attributes.is_empty()
        });
    if !field_edit && !appended_definition {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::CommanderDefinitions {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_commander_identity_rename(
    working_copy_root: &Path,
    descriptor: &Value,
    expected_import_id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: CommanderIdentityRenameDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "commander-identity-rename"
        || descriptor.import_id != expected_import_id
        || expected_import_id != COMMANDER_DEFINITIONS_IMPORT_ID
        || descriptor.current_name == descriptor.new_name
        || descriptor.current_name.is_empty()
        || descriptor.new_name.is_empty()
    {
        return Err(invalid_history());
    }
    let unique_scenarios = descriptor
        .scenario_import_ids
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    if unique_scenarios.len() != descriptor.scenario_import_ids.len() {
        return Err(invalid_history());
    }
    let mut expected_change_ids = unique_scenarios.clone();
    expected_change_ids.insert(COMMANDER_DEFINITIONS_IMPORT_ID.into());
    expected_change_ids.insert(GENERAL_PORTRAITS_IMPORT_ID.into());
    if descriptor.updates_tutorial {
        expected_change_ids.insert(TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID.into());
    }
    if descriptor.updates_string_tables {
        expected_change_ids.insert(STRING_TABLES_IMPORT_ID.into());
    }
    if changes.keys().cloned().collect::<BTreeSet<_>>() != expected_change_ids {
        return Err(invalid_history());
    }

    let before = inspect_commander_definitions(before_path)?;
    let after = inspect_commander_definitions(after_path)?;
    if before.file.as_ref().map(|file| file.sha256.as_str())
        != descriptor.before_file_sha256.as_deref()
        || after.file.as_ref().map(|file| file.sha256.as_str())
            != descriptor.after_file_sha256.as_deref()
        || !before.initialized
        || !after.initialized
        || before.commanders.len() != after.commanders.len()
        || before.extensions_present != after.extensions_present
        || before.source_attributes != after.source_attributes
    {
        return Err(invalid_history());
    }
    let mut renamed_definition_count = 0usize;
    for (current, renamed) in before.commanders.iter().zip(&after.commanders) {
        if current.name == descriptor.current_name {
            let mut expected = current.clone();
            expected.name.clone_from(&descriptor.new_name);
            if renamed != &expected {
                return Err(invalid_history());
            }
            renamed_definition_count = renamed_definition_count.saturating_add(1);
        } else if current != renamed {
            return Err(invalid_history());
        }
    }
    if renamed_definition_count != 1 {
        return Err(invalid_history());
    }

    let (portrait_before_resource, portrait_after_resource) = changes
        .get(GENERAL_PORTRAITS_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    let portrait_before_path = resolve_working_copy_locator(
        working_copy_root,
        &portrait_before_resource.current_version,
    )?;
    let portrait_after_path = resolve_working_copy_locator(
        working_copy_root,
        &portrait_after_resource.current_version,
    )?;
    let portrait_before = inspect_general_portraits(&portrait_before_path)?;
    let portrait_after = inspect_general_portraits(&portrait_after_path)?;
    verify_materialized_rename(
        &portrait_before,
        &portrait_after,
        &descriptor.current_name,
        &descriptor.new_name,
    )
    .map_err(|_| invalid_history())?;
    let related_portrait = RelatedCommanderPortraitRename {
        before_working_copy_path: portrait_before_path,
        after_working_copy_path: portrait_after_path,
        before: Box::new(portrait_before),
        after: Box::new(portrait_after),
    };

    let mut key_renames = BTreeMap::new();
    let mut related_scenarios = Vec::with_capacity(descriptor.scenario_import_ids.len());
    for scenario_import_id in &descriptor.scenario_import_ids {
        let (before_resource, after_resource) =
            changes.get(scenario_import_id).ok_or_else(invalid_history)?;
        let scenario_before_path =
            resolve_working_copy_locator(working_copy_root, &before_resource.current_version)?;
        let scenario_after_path =
            resolve_working_copy_locator(working_copy_root, &after_resource.current_version)?;
        let scenario_before = inspect_scenario_xml_from_root(&scenario_before_path)?;
        let scenario_after = inspect_scenario_xml_from_root(&scenario_after_path)?;
        if scenario_before.scenario.id != scenario_after.scenario.id {
            return Err(invalid_history());
        }
        let mut expected_scenario = scenario_before.scenario.clone();
        let mut changed_references = 0usize;
        for country in &mut expected_scenario.countries {
            if country.commander == descriptor.current_name {
                country.commander.clone_from(&descriptor.new_name);
                changed_references = changed_references.saturating_add(1);
            }
        }
        for dialogue in &mut expected_scenario.dialogues {
            if dialogue.commander == descriptor.current_name {
                if let Some(current_key) =
                    battle_dialogue_string_key(&scenario_before.scenario, dialogue)
                {
                    let mut renamed = dialogue.clone();
                    renamed.commander.clone_from(&descriptor.new_name);
                    let new_key = battle_dialogue_string_key(&scenario_before.scenario, &renamed)
                        .ok_or_else(invalid_history)?;
                    if key_renames.insert(current_key, new_key).is_some() {
                        return Err(invalid_history());
                    }
                }
                dialogue.commander.clone_from(&descriptor.new_name);
                changed_references = changed_references.saturating_add(1);
            }
        }
        if changed_references == 0 || expected_scenario != scenario_after.scenario {
            return Err(invalid_history());
        }
        related_scenarios.push(RelatedCommanderScenarioRename {
            import_id: scenario_import_id.clone(),
            before_working_copy_path: scenario_before_path,
            after_working_copy_path: scenario_after_path,
            before_contract: scenario_before.contract,
            after_contract: scenario_after.contract,
            before: Box::new(scenario_before.scenario),
            after: Box::new(scenario_after.scenario),
        });
    }

    let related_tutorial = if descriptor.updates_tutorial {
        let (before_resource, after_resource) = changes
            .get(TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID)
            .ok_or_else(invalid_history)?;
        let tutorial_before_path =
            resolve_working_copy_locator(working_copy_root, &before_resource.current_version)?;
        let tutorial_after_path =
            resolve_working_copy_locator(working_copy_root, &after_resource.current_version)?;
        let tutorial_before = adapters::inspect_tutorial_commander_reference_document(
            &tutorial_before_path.join(TUTORIAL_SCENARIO_FILE),
            TUTORIAL_COMMANDER_RESOURCE_PATH,
        )?;
        let tutorial_after = adapters::inspect_tutorial_commander_reference_document(
            &tutorial_after_path.join(TUTORIAL_SCENARIO_FILE),
            TUTORIAL_COMMANDER_RESOURCE_PATH,
        )?;
        let mut expected_references = tutorial_before.references.clone();
        let mut changed = 0usize;
        for reference in &mut expected_references {
            if reference.identity == descriptor.current_name {
                reference.identity.clone_from(&descriptor.new_name);
                changed = changed.saturating_add(1);
            }
        }
        if changed == 0 || expected_references != tutorial_after.references {
            return Err(invalid_history());
        }
        Some(Box::new(RelatedTutorialCommanderRename {
            before_working_copy_path: tutorial_before_path,
            after_working_copy_path: tutorial_after_path,
            before: Box::new(tutorial_before),
            after: Box::new(tutorial_after),
        }))
    } else {
        None
    };

    let related_string_tables = if descriptor.updates_string_tables {
        if key_renames.is_empty() {
            return Err(invalid_history());
        }
        let (before_resource, after_resource) = changes
            .get(STRING_TABLES_IMPORT_ID)
            .ok_or_else(invalid_history)?;
        let strings_before_path =
            resolve_working_copy_locator(working_copy_root, &before_resource.current_version)?;
        let strings_after_path =
            resolve_working_copy_locator(working_copy_root, &after_resource.current_version)?;
        let strings_before = inspect_string_tables(&strings_before_path)?;
        let strings_after = inspect_string_tables(&strings_after_path)?;
        if !strings_before.project.complete
            || !strings_after.project.complete
            || strings_before.project.documents.len() != strings_after.project.documents.len()
        {
            return Err(invalid_history());
        }
        for (before_document, after_document) in strings_before
            .project
            .documents
            .iter()
            .zip(&strings_after.project.documents)
        {
            if before_document.file_name != after_document.file_name
                || before_document.locale != after_document.locale
                || before_document.device != after_document.device
                || before_document.entries.len() != after_document.entries.len()
            {
                return Err(invalid_history());
            }
            let mut expected_entries = before_document.entries.clone();
            for entry in &mut expected_entries {
                if let Some(next) = key_renames.get(&entry.key) {
                    entry.key.clone_from(next);
                }
            }
            if expected_entries != after_document.entries {
                return Err(invalid_history());
            }
        }
        Some(Box::new(RelatedStringTableEdit {
            before_working_copy_path: strings_before_path,
            after_working_copy_path: strings_after_path,
            before: Box::new(strings_before),
            after: Box::new(strings_after),
        }))
    } else {
        if !key_renames.is_empty() {
            return Err(invalid_history());
        }
        None
    };

    Ok(SemanticEditTarget::CommanderIdentityRename {
        current_name: descriptor.current_name,
        new_name: descriptor.new_name,
        before: Box::new(before),
        after: Box::new(after),
        related_portrait: Box::new(related_portrait),
        related_scenarios: related_scenarios.into_boxed_slice(),
        related_tutorial,
        related_string_tables,
    })
}

pub(super) fn rebuild_campaign_card_atlas_edit(
    working_copy_root: &Path,
    descriptor: &Value,
    expected_import_id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: CampaignCardAtlasDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "campaign-card-atlases"
        || descriptor.import_id != expected_import_id
        || expected_import_id != CAMPAIGN_CARD_ATLASES_IMPORT_ID
    {
        return Err(invalid_history());
    }
    let before = inspect_campaign_card_atlases(before_path)?;
    let after = inspect_campaign_card_atlases(after_path)?;
    if before.project.complete != descriptor.before_complete
        || after.project.complete != descriptor.after_complete
    {
        return Err(invalid_history());
    }
    let related_string_tables = if descriptor.updates_string_tables {
        let (before_resource, after_resource) = changes
            .get(STRING_TABLES_IMPORT_ID)
            .ok_or_else(invalid_history)?;
        let before_string_path =
            resolve_working_copy_locator(working_copy_root, &before_resource.current_version)?;
        let after_string_path =
            resolve_working_copy_locator(working_copy_root, &after_resource.current_version)?;
        Some(Box::new(RelatedStringTableEdit {
            before_working_copy_path: before_string_path.clone(),
            after_working_copy_path: after_string_path.clone(),
            before: Box::new(inspect_string_tables(&before_string_path)?),
            after: Box::new(inspect_string_tables(&after_string_path)?),
        }))
    } else {
        None
    };
    if before == after && related_string_tables.is_none() {
        return Err(invalid_history());
    }
    let before_metadata = descriptor.before_metadata.unwrap_or_else(|| {
        metadata_state_from_project(
            &before.project,
            related_string_tables
                .as_ref()
                .map(|related| &related.before.project),
        )
    });
    let after_metadata = descriptor.after_metadata.unwrap_or_else(|| {
        metadata_state_from_project(
            &after.project,
            related_string_tables
                .as_ref()
                .map(|related| &related.after.project),
        )
    });
    if let Some(related) = &related_string_tables {
        if metadata_state_from_project(&before.project, Some(&related.before.project))
            != before_metadata
            || metadata_state_from_project(&after.project, Some(&related.after.project))
                != after_metadata
        {
            return Err(invalid_history());
        }
    }
    Ok(SemanticEditTarget::CampaignCardAtlases {
        before: Box::new(before),
        after: Box::new(after),
        before_metadata,
        after_metadata,
        related_string_tables,
    })
}

pub(super) fn rebuild_battle_entry_atlas_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: BattleEntryAtlasDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "battle-entry-atlases"
        || descriptor.import_id != expected_import_id
        || descriptor.import_id != BATTLE_ENTRY_ATLASES_IMPORT_ID
    {
        return Err(invalid_history());
    }
    let before = inspect_battle_entry_atlases(before_path)?;
    let after = inspect_battle_entry_atlases(after_path)?;
    if before == after
        || before.project.complete != descriptor.before_complete
        || after.project.complete != descriptor.after_complete
        || before.project.files != descriptor.before_files
        || after.project.files != descriptor.after_files
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::BattleEntryAtlases {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_battle_presentation_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: BattlePresentationDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "battle-presentation"
        || descriptor.import_id != expected_import_id
        || descriptor.import_id != BATTLE_PRESENTATION_IMPORT_ID
    {
        return Err(invalid_history());
    }
    let before = inspect_battle_presentation(before_path)?;
    let after = inspect_battle_presentation(after_path)?;
    let affected = crate::battle_presentation_mutation_identities(&before, &after);
    let global_rules_changed = before.global_rules != after.global_rules;
    let before_cover_assets = battle_presentation_cover_evidence(&before);
    let after_cover_assets = battle_presentation_cover_evidence(&after);
    if (affected.is_empty() && !global_rules_changed)
        || affected != descriptor.affected_battles
        || global_rules_changed != descriptor.global_rules_changed
        || before.initialized != descriptor.before_initialized
        || after.initialized != descriptor.after_initialized
        || before.battles.len() != descriptor.before_battle_count
        || after.battles.len() != descriptor.after_battle_count
        || before.file.as_ref().map(|file| file.sha256.as_str())
            != descriptor.before_file_sha256.as_deref()
        || after.file.as_ref().map(|file| file.sha256.as_str())
            != descriptor.after_file_sha256.as_deref()
        || descriptor
            .before_cover_assets
            .as_ref()
            .is_some_and(|expected| &before_cover_assets != expected)
        || descriptor
            .after_cover_assets
            .as_ref()
            .is_some_and(|expected| &after_cover_assets != expected)
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::BattlePresentation {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_conquest_list_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ConquestListDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "conquest-list"
        || descriptor.import_id != expected_import_id
        || descriptor.import_id != CONQUEST_LIST_IMPORT_ID
    {
        return Err(invalid_history());
    }
    let before = inspect_conquest_list(before_path)?;
    let after = inspect_conquest_list(after_path)?;
    let global_rules_changed = before.global_rules != after.global_rules;
    if !global_rules_changed
        || global_rules_changed != descriptor.global_rules_changed
        || before.initialized != descriptor.before_initialized
        || after.initialized != descriptor.after_initialized
        || before.entries.len() != descriptor.before_entry_count
        || after.entries.len() != descriptor.after_entry_count
        || before.file.as_ref().map(|file| file.sha256.as_str())
            != descriptor.before_file_sha256.as_deref()
        || after.file.as_ref().map(|file| file.sha256.as_str())
            != descriptor.after_file_sha256.as_deref()
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::ConquestList {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn battle_presentation_cover_evidence(
    project: &domain::CanonicalBattlePresentationProject,
) -> Vec<BattlePresentationCoverEvidence> {
    project
        .battles
        .iter()
        .filter_map(|battle| {
            battle
                .cover_asset
                .clone()
                .map(|asset| BattlePresentationCoverEvidence {
                    identity: BattlePresentationIdentity::new(battle.series.clone(), battle.level),
                    asset,
                })
        })
        .collect()
}

pub(super) fn rebuild_battle_music_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != BATTLE_MUSIC_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_battle_music(before_path)?;
    let after = inspect_battle_music(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::BattleMusic {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_asset_library_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != ASSET_LIBRARY_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_asset_library(before_path)?;
    let after = inspect_asset_library(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::AssetLibrary {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_app_icon_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != APP_ICONS_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_app_icons(before_path)?;
    let after = inspect_app_icons(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::AppIcons {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_app_name_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != APP_NAMES_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_app_names(before_path)?;
    let after = inspect_app_names(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::AppNames {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_app_build_identity_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != APP_BUILD_IDENTITY_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_app_build_identity(before_path)?;
    let after = inspect_app_build_identity(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::AppBuildIdentity {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_map_display_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != MAP_DISPLAY_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_map_display(before_path)?;
    let after = inspect_map_display(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::MapDisplay {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_country_profile_edit(
    root: &Path,
    descriptor: &Value,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != COUNTRY_PROFILES_IMPORT_ID {
        return Err(invalid_history());
    }
    let descriptor: CountryProfileDescriptor = serde_json::from_value(descriptor.clone())
        .map_err(|_| invalid_history())?;
    if descriptor.updates_country_visuals != changes.contains_key(COUNTRY_VISUALS_IMPORT_ID) {
        return Err(invalid_history());
    }
    let related_visuals = if descriptor.updates_country_visuals {
        Some(Box::new(rebuild_related_visuals(root, changes)?))
    } else {
        None
    };
    let before = inspect_country_profiles(before_path)?;
    let after = inspect_country_profiles(after_path)?;
    let mut related_scenarios = Vec::new();
    let mut ids = BTreeSet::new();
    for id in descriptor.scenario_import_ids {
        if !ids.insert(id.clone()) { return Err(invalid_history()); }
        let (before_resource, after_resource) = changes.get(&id).ok_or_else(invalid_history)?;
        let scenario_before_path = resolve_working_copy_locator(root, &before_resource.current_version)?;
        let scenario_after_path = resolve_working_copy_locator(root, &after_resource.current_version)?;
        let previous = inspect_scenario_xml_from_root(&scenario_before_path)?;
        let next = inspect_scenario_xml_from_root(&scenario_after_path)?;
        let mut expected = previous.scenario.clone();
        expected.countries = expected.countries.iter().map(|country| {
            if descriptor.preserve_scenario_alliances {
                after.country_after_profile_edit(&before, &previous.contract.file_name, country)
            } else {
                after.effective_country(&previous.contract.file_name, country)
            }
        }).collect();
        if expected == previous.scenario || expected != next.scenario { return Err(invalid_history()); }
        related_scenarios.push(crate::country_profile_batch::RelatedCountryProfileScenarioEdit {
            import_id: id, before_working_copy_path: scenario_before_path, after_working_copy_path: scenario_after_path,
            before_contract: previous.contract, after_contract: next.contract,
            before: Box::new(previous.scenario), after: Box::new(next.scenario),
        });
    }
    let mut expected_ids = ids;
    expected_ids.insert(COUNTRY_PROFILES_IMPORT_ID.to_owned());
    if descriptor.updates_country_visuals { expected_ids.insert(COUNTRY_VISUALS_IMPORT_ID.to_owned()); }
    if expected_ids != changes.keys().cloned().collect() { return Err(invalid_history()); }
    if before == after && related_scenarios.is_empty() {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::CountryProfiles {
        preserve_scenario_alliances: descriptor.preserve_scenario_alliances,
        before: Box::new(before),
        after: Box::new(after),
        related_visuals,
        related_scenarios: related_scenarios.into_boxed_slice(),
    })
}

pub(super) fn rebuild_related_country_profiles(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<crate::RelatedCountryProfileEdit, CommandError> {
    let (before, after) = changes.get(COUNTRY_PROFILES_IMPORT_ID).ok_or_else(invalid_history)?;
    let before_path = resolve_working_copy_locator(root, &before.current_version)?;
    let after_path = resolve_working_copy_locator(root, &after.current_version)?;
    let before = inspect_country_profiles(&before_path)?;
    let after = inspect_country_profiles(&after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(crate::RelatedCountryProfileEdit {
        before_working_copy_path: before_path,
        after_working_copy_path: after_path,
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_map_object_scale_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != MAP_OBJECT_SCALE_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_map_object_scale(before_path)?;
    let after = inspect_map_object_scale(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::MapObjectScale {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_medal_rule_edit(
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    if expected_import_id != MEDAL_RULES_IMPORT_ID {
        return Err(invalid_history());
    }
    let before = inspect_medal_rules(before_path)?;
    let after = inspect_medal_rules(after_path)?;
    if before == after {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::MedalRules {
        before: Box::new(before),
        after: Box::new(after),
    })
}

pub(super) fn rebuild_string_table_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: StringTableDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "string-tables"
        || descriptor.import_id != expected_import_id
        || descriptor.import_id != STRING_TABLES_IMPORT_ID
    {
        return Err(invalid_history());
    }
    let before = inspect_string_tables(before_path)?;
    let after = inspect_string_tables(after_path)?;
    if before == after
        || descriptor.before_complete != before.project.complete
        || descriptor.after_complete != after.project.complete
        || descriptor.before_file_count != before.project.documents.len()
        || descriptor.after_file_count != after.project.documents.len()
        || descriptor.affected_coordinates
            != crate::changed_string_table_entities(&before.project, &after.project)
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::StringTables {
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(before.project),
        after: Box::new(after.project),
    })
}

pub(super) fn rebuild_army_definition_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ArmyDefinitionDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "army-definitions"
        || descriptor.import_id != expected_import_id
        || descriptor.import_id != COUNTRY_DEFINITIONS_IMPORT_ID
    {
        return Err(invalid_history());
    }
    let before_contracts = inspect_country_definition_contracts(before_path)?;
    let after_contracts = inspect_country_definition_contracts(after_path)?;
    if before_contracts.card != after_contracts.card {
        return Err(invalid_history());
    }
    let before = inspect_army_definitions(before_path)?;
    let after = inspect_army_definitions(after_path)?;
    let affected = crate::army_mutation_identities(&before, &after);
    if (affected.is_empty() && before.combat_rules == after.combat_rules
        && before.removed_country_ids == after.removed_country_ids
        && before.groups == after.groups)
        || affected != descriptor.affected_identities {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::ArmyDefinitions {
        before_contracts,
        after_contracts,
        before: Box::new(before),
        after: Box::new(after),
        affected: affected.into_boxed_slice(),
    })
}

pub(super) fn rebuild_card_definition_edit(
    working_copy_root: &Path,
    descriptor: &Value,
    expected_import_id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: CardDefinitionDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "card-definitions"
        || descriptor.import_id != expected_import_id
        || descriptor.import_id != COUNTRY_DEFINITIONS_IMPORT_ID
    {
        return Err(invalid_history());
    }
    let before_contracts = inspect_country_definition_contracts(before_path)?;
    let after_contracts = inspect_country_definition_contracts(after_path)?;
    if before_contracts.army != after_contracts.army {
        return Err(invalid_history());
    }
    let before = inspect_card_definitions(before_path)?;
    let after = inspect_card_definitions(after_path)?;
    let affected = crate::card_mutation_identities(&before, &after);
    if descriptor.affected_identities.is_empty()
        || (!affected.is_empty() && affected != descriptor.affected_identities)
        || (affected.is_empty() && !descriptor.updates_country_visuals)
    {
        return Err(invalid_history());
    }
    if affected.is_empty()
        && descriptor.affected_identities.iter().any(|identity| {
            !before.groups.iter().any(|group| {
                group
                    .definitions
                    .iter()
                    .any(|definition| definition.identity(&group.country_id) == *identity)
            })
        })
    {
        return Err(invalid_history());
    }
    let related_visuals = if descriptor.updates_country_visuals {
        Some(Box::new(rebuild_related_visuals(
            working_copy_root,
            changes,
        )?))
    } else {
        None
    };
    Ok(SemanticEditTarget::CardDefinitions {
        before_contracts,
        after_contracts,
        before: Box::new(before),
        after: Box::new(after),
        affected: descriptor.affected_identities.into_boxed_slice(),
        related_visuals,
    })
}
