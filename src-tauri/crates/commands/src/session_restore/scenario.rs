use super::*;
use crate::scenario_area_batch::build_scenario_area_batch_transition;

fn matches_recorded_wrap_evidence(
    current: &domain::ScenarioWorldWrapEligibility,
    recorded: &domain::ScenarioWorldWrapEligibility,
) -> bool {
    if current == recorded {
        return true;
    }
    
    
    let mut migrated = recorded.clone();
    if !recorded.eligible && matches!(recorded.reason,
        domain::ScenarioWorldWrapEligibilityReason::MapIdUnsupported |
        domain::ScenarioWorldWrapEligibilityReason::MissingAreasEnableReference |
        domain::ScenarioWorldWrapEligibilityReason::AreaCountMismatch)
    {
        migrated.eligible = current.eligible;
        migrated.reason = current.reason.clone();
    } else if !recorded.eligible
        && recorded.reason == domain::ScenarioWorldWrapEligibilityReason::DisabledAreas
        && matches!((recorded.enabled_area_count, recorded.area_count), (Some(enabled), Some(total)) if enabled < total)
    {
        migrated.eligible = true;
        migrated.reason = domain::ScenarioWorldWrapEligibilityReason::Eligible;
    }
    current == &migrated
}

pub(super) fn rebuild_scenario_area_edit(
    working_copy_root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-area"
        || descriptor.import_id != expected_import_id
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    if before.scenario.id != descriptor.scenario_id || after.scenario.id != descriptor.scenario_id {
        return Err(invalid_history());
    }
    let area_id = descriptor.area_id.ok_or_else(invalid_history)?;
    if descriptor.updates_gameplay_rules != changes.contains_key(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID) { return Err(invalid_history()); }
    Ok(SemanticEditTarget::ScenarioArea {
        related_gameplay: descriptor.updates_gameplay_rules.then(|| rebuild_related_gameplay(working_copy_root, changes)).transpose()?.map(Box::new),
        scenario_id: descriptor.scenario_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(
            before
                .scenario
                .areas
                .get(&area_id)
                .cloned()
                .ok_or_else(invalid_history)?,
        ),
        after: Box::new(
            after
                .scenario
                .areas
                .get(&area_id)
                .cloned()
                .ok_or_else(invalid_history)?,
        ),
    })
}

pub(super) fn rebuild_scenario_area_enable_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioAreaEnableDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-area-enable"
        || descriptor.import_id != expected_import_id
        || descriptor.before_enabled == descriptor.after_enabled
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    let before_state = before.area_enable_state.ok_or_else(invalid_history)?;
    let after_state = after.area_enable_state.ok_or_else(invalid_history)?;
    let changed_area_ids = before_state
        .enabled_areas
        .iter()
        .zip(&after_state.enabled_areas)
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(index, _)| u32::try_from(index).map_err(|_| invalid_history()))
        .collect::<Result<Vec<_>, _>>()?;
    if before.scenario != after.scenario
        || before.scenario.id != descriptor.scenario_id
        || before.contract.file_name != after.contract.file_name
        || before.contract.sha256 != after.contract.sha256
        || before.contract.runtime_evidence.map_areas
            != after.contract.runtime_evidence.map_areas
        || before_state.file_name != descriptor.file_name
        || after_state.file_name != descriptor.file_name
        || before_state.area_count != after_state.area_count
        || before_state.enabled_areas.len() != after_state.enabled_areas.len()
        || changed_area_ids != vec![descriptor.area_id]
        || before_state.is_enabled(descriptor.area_id) != Some(descriptor.before_enabled)
        || after_state.is_enabled(descriptor.area_id) != Some(descriptor.after_enabled)
        || !matches_recorded_wrap_evidence(&before.world_wrap_eligibility, &descriptor.before_eligibility)
        || !matches_recorded_wrap_evidence(&after.world_wrap_eligibility, &descriptor.after_eligibility)
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::ScenarioAreaEnable {
        scenario_id: descriptor.scenario_id,
        area_id: descriptor.area_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(before_state),
        after: Box::new(after_state),
        before_eligibility: before.world_wrap_eligibility,
        after_eligibility: after.world_wrap_eligibility,
    })
}

pub(super) fn rebuild_scenario_area_brush_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioAreaBrushDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-area-brush"
        || descriptor.import_id != expected_import_id
        || descriptor.country_id.is_empty()
        || descriptor.area_ids.is_empty()
        || descriptor.area_ids.len() > MAX_NATIVE_AREA_COUNT as usize
        || descriptor.area_ids.windows(2).any(|pair| pair[0] >= pair[1])
        || descriptor
            .created_area_ids
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
        || descriptor
            .created_area_ids
            .iter()
            .any(|area_id| descriptor.area_ids.binary_search(area_id).is_err())
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    let before_state = before.area_enable_state.ok_or_else(invalid_history)?;
    let after_state = after.area_enable_state.ok_or_else(invalid_history)?;
    if !before
        .scenario
        .countries
        .iter()
        .any(|country| country.id == descriptor.country_id)
    {
        return Err(invalid_history());
    }
    let mut before_identity = before.scenario.clone();
    let mut after_identity = after.scenario.clone();
    before_identity.areas.clear();
    after_identity.areas.clear();
    let xml_changed = before
        .scenario
        .areas
        .keys()
        .chain(after.scenario.areas.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|area_id| {
            before.scenario.areas.get(area_id) != after.scenario.areas.get(area_id)
        });
    let runtime_changed = before_state
        .enabled_areas
        .iter()
        .zip(&after_state.enabled_areas)
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(index, _)| u32::try_from(index).map_err(|_| invalid_history()))
        .collect::<Result<Vec<_>, _>>()?;
    let actual_area_ids = xml_changed
        .chain(runtime_changed)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let actual_created_area_ids = descriptor
        .area_ids
        .iter()
        .copied()
        .filter(|area_id| {
            !before.scenario.areas.contains_key(area_id)
                && after.scenario.areas.contains_key(area_id)
        })
        .collect::<Vec<_>>();
    if before.scenario.id != descriptor.scenario_id
        || after.scenario.id != descriptor.scenario_id
        || before_identity != after_identity
        || before.contract.file_name != after.contract.file_name
        || before.contract.runtime_evidence.map_areas
            != after.contract.runtime_evidence.map_areas
        || before_state.file_name != descriptor.file_name
        || after_state.file_name != descriptor.file_name
        || before_state.area_count != after_state.area_count
        || before_state.enabled_areas.len() != after_state.enabled_areas.len()
        || before_state.enabled_area_count != descriptor.before_enabled_area_count
        || after_state.enabled_area_count != descriptor.after_enabled_area_count
        || actual_area_ids != descriptor.area_ids
        || actual_created_area_ids != descriptor.created_area_ids
    {
        return Err(invalid_history());
    }

    let mut before_areas = BTreeMap::<u32, Option<CanonicalScenarioArea>>::new();
    let mut after_areas = BTreeMap::<u32, Option<CanonicalScenarioArea>>::new();
    for &area_id in &descriptor.area_ids {
        let before_area = before.scenario.areas.get(&area_id).cloned();
        let after_area = after
            .scenario
            .areas
            .get(&area_id)
            .cloned()
            .ok_or_else(invalid_history)?;
        let valid_area_transition = match &before_area {
            Some(current) => {
                let mut expected = current.clone();
                expected.country_id.clone_from(&descriptor.country_id);
                expected == after_area
            }
            None => {
                after_area.country_id == descriptor.country_id
                    && after_area.construction.kind == CanonicalConstructionKind::None
                    && after_area.construction.level == 0
                    && after_area.installation == CanonicalInstallation::None
                    && after_area.armies.is_empty()
            }
        };
        if !valid_area_transition || after_state.is_enabled(area_id) != Some(true) {
            return Err(invalid_history());
        }
        before_areas.insert(area_id, before_area);
        after_areas.insert(area_id, Some(after_area));
    }

    Ok(SemanticEditTarget::ScenarioAreaBrush {
        scenario_id: descriptor.scenario_id,
        country_id: descriptor.country_id,
        area_ids: descriptor.area_ids.into_boxed_slice(),
        before_contract: before.contract,
        after_contract: after.contract,
        before_areas,
        after_areas,
        before_area_enable: Box::new(before_state),
        after_area_enable: Box::new(after_state),
        before_eligibility: before.world_wrap_eligibility,
        after_eligibility: after.world_wrap_eligibility,
    })
}

pub(super) fn rebuild_scenario_area_batch_edit(
    working_copy_root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioAreaBatchDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-area-batch"
        || descriptor.import_id != expected_import_id
        || (descriptor.area_ids.is_empty() && !descriptor.updates_gameplay_rules)
        || descriptor.area_ids.len() > 50_000
        || descriptor.area_ids.windows(2).any(|pair| pair[0] >= pair[1])
        || descriptor
            .created_area_ids
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
        || descriptor
            .created_area_ids
            .iter()
            .any(|area_id| descriptor.area_ids.binary_search(area_id).is_err())
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    let before_state = before.area_enable_state.ok_or_else(invalid_history)?;
    let after_state = after.area_enable_state.ok_or_else(invalid_history)?;
    let transition = build_scenario_area_batch_transition(
        &before.scenario,
        &before_state,
        &descriptor.operation,
    )
    .map_err(|_| invalid_history())?;
    let created_area_ids = transition
        .before_areas
        .iter()
        .filter_map(|(&area_id, area)| {
            (area.is_none()
                && transition
                    .after_areas
                    .get(&area_id)
                    .is_some_and(Option::is_some))
            .then_some(area_id)
        })
        .collect::<Vec<_>>();
    if before.scenario.id != descriptor.scenario_id
        || after.scenario.id != descriptor.scenario_id
        || before.contract.file_name != after.contract.file_name
        || before.contract.runtime_evidence.map_areas
            != after.contract.runtime_evidence.map_areas
        || before_state.file_name != descriptor.file_name
        || after_state.file_name != descriptor.file_name
        || before_state.enabled_area_count != descriptor.before_enabled_area_count
        || after_state.enabled_area_count != descriptor.after_enabled_area_count
        || transition.area_ids != descriptor.area_ids
        || created_area_ids != descriptor.created_area_ids
        || transition.after_scenario != after.scenario
        || transition.after_area_enable != after_state
    {
        return Err(invalid_history());
    }

    Ok(SemanticEditTarget::ScenarioAreaBatch {
        related_gameplay: if descriptor.updates_gameplay_rules {
            let related = rebuild_related_gameplay(working_copy_root, changes)?;
            let mut expected = related.before.project.clone();
            if let Some(scenario) = expected.scenarios.iter_mut().find(|entry| entry.file == before.scenario.file_name) {
                match &descriptor.operation {
                    ScenarioAreaBatchOperation::ClearBuildings => scenario.buildings.clear(),
                    ScenarioAreaBatchOperation::ClearObjects { area_ids, buildings: true, .. } => {
                        let targets = area_ids.iter().copied().collect::<std::collections::BTreeSet<_>>();
                        scenario.buildings.retain(|building| !targets.contains(&building.area_id));
                    }
                    ScenarioAreaBatchOperation::SetConstruction { area_ids, .. } => {
                        let targets = area_ids.iter().copied().filter(|&id|
                            before_state.enabled_areas.get(id as usize) == Some(&true)
                        ).collect::<std::collections::BTreeSet<_>>();
                        scenario.buildings.retain(|building| !targets.contains(&building.area_id));
                    }
                    _ => {}
                }
            }
            if matches!(descriptor.operation, ScenarioAreaBatchOperation::ClearBuildings | ScenarioAreaBatchOperation::SetConstruction { .. } | ScenarioAreaBatchOperation::ClearObjects { buildings: true, .. }) {
                expected.scenarios.sort_by(|a, b| a.file.cmp(&b.file));
            }
            let mapping = crate::gameplay_rules::batch_army_target_mapping(&before.scenario, &after.scenario, &descriptor.operation);
            crate::gameplay_rules::remap_army_targets(&mut expected, &before.scenario.file_name, &mapping).map_err(|_| invalid_history())?;
            if expected != related.after.project { return Err(invalid_history()); }
            Some(Box::new(related))
        } else {
            if changes.contains_key(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID) { return Err(invalid_history()); }
            None
        },
        scenario_id: descriptor.scenario_id,
        operation: descriptor.operation,
        area_ids: descriptor.area_ids.into_boxed_slice(),
        before_contract: before.contract,
        after_contract: after.contract,
        before_areas: transition.before_areas,
        after_areas: transition.after_areas,
        before_area_enable: Box::new(before_state),
        after_area_enable: Box::new(after_state),
        before_eligibility: before.world_wrap_eligibility,
        after_eligibility: after.world_wrap_eligibility,
    })
}

pub(super) fn rebuild_scenario_dialogue_edit_with_resources(
    working_copy_root: &Path,
    descriptor: &Value,
    expected_import_id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioDialogueDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-dialogues"
        || descriptor.import_id != expected_import_id
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    if before.scenario.id != descriptor.scenario_id
        || after.scenario.id != descriptor.scenario_id
        || before.scenario.mode != CanonicalScenarioMode::Battle
        || after.scenario.mode != CanonicalScenarioMode::Battle
        || before.scenario.dialogues.len() != descriptor.before_dialogue_count
        || after.scenario.dialogues.len() != descriptor.after_dialogue_count
        || before.scenario.dialogues == after.scenario.dialogues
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
        let before_strings = inspect_string_tables(&before_string_path)?;
        let after_strings = inspect_string_tables(&after_string_path)?;
        if before_strings == after_strings {
            return Err(invalid_history());
        }
        Some(Box::new(RelatedStringTableEdit {
            before_working_copy_path: before_string_path,
            after_working_copy_path: after_string_path,
            before: Box::new(before_strings),
            after: Box::new(after_strings),
        }))
    } else {
        None
    };
    Ok(SemanticEditTarget::ScenarioDialogues {
        scenario_id: descriptor.scenario_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: before.scenario.dialogues.into_boxed_slice(),
        after: after.scenario.dialogues.into_boxed_slice(),
        related_string_tables,
    })
}

pub(super) fn rebuild_scenario_diplomacy_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioDiplomacyDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-diplomacy"
        || descriptor.import_id != expected_import_id
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    if before.scenario.id != descriptor.scenario_id
        || after.scenario.id != descriptor.scenario_id
        || before.scenario.diplomacy.is_some() != descriptor.before_configured
        || after.scenario.diplomacy.is_some() != descriptor.after_configured
        || before
            .scenario
            .diplomacy
            .as_ref()
            .map_or(0, |rules| rules.relations.len())
            != descriptor.before_relation_count
        || after
            .scenario
            .diplomacy
            .as_ref()
            .map_or(0, |rules| rules.relations.len())
            != descriptor.after_relation_count
        || before.scenario.diplomacy == after.scenario.diplomacy
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::ScenarioDiplomacy {
        scenario_id: descriptor.scenario_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: before.scenario.diplomacy.map(Box::new),
        after: after.scenario.diplomacy.map(Box::new),
    })
}

pub(super) fn rebuild_scenario_maintenance_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioMaintenanceDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-maintenance"
        || descriptor.import_id != expected_import_id
        || (descriptor.before == descriptor.after
            && descriptor.before_inheritance == descriptor.after_inheritance)
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    let before_inheritance = descriptor
        .before_inheritance
        .unwrap_or(before.scenario.rule_inheritance);
    let after_inheritance = descriptor
        .after_inheritance
        .unwrap_or(after.scenario.rule_inheritance);
    let mut expected_after = before.scenario.clone();
    expected_after.maintenance = descriptor.after.clone();
    expected_after.rule_inheritance = after_inheritance;
    if before.scenario.id != descriptor.scenario_id
        || after.scenario.id != descriptor.scenario_id
        || before.scenario.maintenance != descriptor.before
        || after.scenario.maintenance != descriptor.after
        || before.scenario.rule_inheritance != before_inheritance
        || after.scenario.rule_inheritance != after_inheritance
        || after.scenario != expected_after
        || before.world_wrap_eligibility != after.world_wrap_eligibility
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::ScenarioMaintenance {
        scenario_id: descriptor.scenario_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: descriptor.before,
        after: descriptor.after,
        before_inheritance,
        after_inheritance,
    })
}

pub(super) fn rebuild_scenario_tax_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioTaxDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-tax"
        || descriptor.import_id != expected_import_id
        || descriptor.before == descriptor.after
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    let mut expected_after = before.scenario.clone();
    expected_after.tax_rules.clone_from(&descriptor.after);
    if before.scenario.id != descriptor.scenario_id
        || after.scenario.id != descriptor.scenario_id
        || before.scenario.tax_rules != descriptor.before
        || after.scenario.tax_rules != descriptor.after
        || after.scenario != expected_after
        || before.world_wrap_eligibility != after.world_wrap_eligibility
        || before.area_enable_state != after.area_enable_state
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::ScenarioTax {
        scenario_id: descriptor.scenario_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(descriptor.before),
        after: Box::new(descriptor.after),
    })
}

pub(super) fn rebuild_scenario_world_wrap_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioWorldWrapDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-world-wrap"
        || descriptor.import_id != expected_import_id
        || (descriptor.before_enabled == descriptor.after_enabled
            && descriptor.before_inheritance == descriptor.after_inheritance)
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    let before_inheritance = descriptor
        .before_inheritance
        .unwrap_or(before.scenario.rule_inheritance);
    let after_inheritance = descriptor
        .after_inheritance
        .unwrap_or(after.scenario.rule_inheritance);
    let mut expected_after = before.scenario.clone();
    expected_after.world_wrap = descriptor.after_enabled;
    expected_after.rule_inheritance = after_inheritance;
    if before.scenario.id != descriptor.scenario_id
        || after.scenario.id != descriptor.scenario_id
        || before.scenario.world_wrap != descriptor.before_enabled
        || after.scenario.world_wrap != descriptor.after_enabled
        || before.scenario.rule_inheritance != before_inheritance
        || after.scenario.rule_inheritance != after_inheritance
        || after.scenario != expected_after
        || !matches_recorded_wrap_evidence(&before.world_wrap_eligibility, &descriptor.eligibility)
        || !matches_recorded_wrap_evidence(&after.world_wrap_eligibility, &descriptor.eligibility)
    {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::ScenarioWorldWrap {
        scenario_id: descriptor.scenario_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: descriptor.before_enabled,
        after: descriptor.after_enabled,
        before_inheritance,
        after_inheritance,
        eligibility: after.world_wrap_eligibility,
    })
}

pub(super) fn rebuild_scenario_country_edit(
    working_copy_root: &Path,
    descriptor: &Value,
    expected_import_id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: ScenarioDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "scenario-countries"
        || descriptor.import_id != expected_import_id
    {
        return Err(invalid_history());
    }
    if descriptor.updates_country_profiles != changes.contains_key(COUNTRY_PROFILES_IMPORT_ID) {
        return Err(invalid_history());
    }
    if descriptor.updates_gameplay_rules != changes.contains_key(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID) { return Err(invalid_history()); }
    let related_profiles = if descriptor.updates_country_profiles {
        Some(Box::new(rebuild_related_country_profiles(working_copy_root, changes)?))
    } else {
        None
    };
    let before = inspect_scenario_xml_from_root(before_path)?;
    let after = inspect_scenario_xml_from_root(after_path)?;
    if before.scenario.id != descriptor.scenario_id || after.scenario.id != descriptor.scenario_id {
        return Err(invalid_history());
    }
    let changed_area_ids = before
        .scenario
        .areas
        .keys()
        .chain(after.scenario.areas.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|area_id| before.scenario.areas.get(area_id) != after.scenario.areas.get(area_id))
        .collect::<Vec<_>>();
    let before_areas: Vec<_> = changed_area_ids
        .iter()
        .filter_map(|id| before.scenario.areas.get(id).cloned())
        .collect();
    let after_areas: Vec<_> = changed_area_ids
        .iter()
        .filter_map(|id| after.scenario.areas.get(id).cloned())
        .collect();
    let related_event = descriptor
        .related_event_import_id
        .as_deref()
        .map(|id| rebuild_related_event(working_copy_root, id, changes))
        .transpose()?
        .map(Box::new);
    let related_definitions = if descriptor.updates_country_definitions {
        Some(Box::new(rebuild_related_definitions(
            working_copy_root,
            changes,
        )?))
    } else {
        None
    };
    let related_visuals = if descriptor.updates_country_visuals {
        Some(Box::new(rebuild_related_visuals(
            working_copy_root,
            changes,
        )?))
    } else {
        None
    };
    Ok(SemanticEditTarget::ScenarioCountries {
        related_diplomacy: (before.scenario.diplomacy != after.scenario.diplomacy)
            .then(|| Box::new((before.scenario.diplomacy.clone(), after.scenario.diplomacy.clone()))),
        related_gameplay: descriptor.updates_gameplay_rules.then(|| rebuild_related_gameplay(working_copy_root, changes)).transpose()?.map(Box::new),
        scenario_id: descriptor.scenario_id,
        before_contract: before.contract,
        after_contract: after.contract,
        before: before.scenario.countries.into_boxed_slice(),
        after: after.scenario.countries.into_boxed_slice(),
        before_areas: before_areas.into_boxed_slice(),
        after_areas: after_areas.into_boxed_slice(),
        affected_country_ids: descriptor.affected_country_ids.into_boxed_slice(),
        related_event,
        related_definitions,
        related_visuals,
        related_profiles,
    })
}

pub(super) fn rebuild_event_edit(
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let before = inspect_scenario_events_xml(&before_path.join("scenario_events.xml"))?;
    let after = inspect_scenario_events_xml(&after_path.join("scenario_events.xml"))?;
    let affected_asset = changed_event_asset(&before.contract, &after.contract)?;
    Ok(SemanticEditTarget::EventDocument {
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(before.document),
        after: Box::new(after.document),
        before_popup_layout: before.popup_layout.map(Box::new),
        after_popup_layout: after.popup_layout.map(Box::new),
        affected_asset,
        affected_trigger: None,
    })
}

pub(super) fn rebuild_event_trigger_edit(
    descriptor: &Value,
    expected_import_id: &str,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: EventTriggerDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != "event-trigger"
        || descriptor.import_id != expected_import_id
        || descriptor.before == descriptor.after
    {
        return Err(invalid_history());
    }
    let before = inspect_scenario_events_xml(&before_path.join("scenario_events.xml"))?;
    let after = inspect_scenario_events_xml(&after_path.join("scenario_events.xml"))?;
    if before.contract.file_name != after.contract.file_name
        || before.contract.assets != after.contract.assets
        || before.popup_layout != after.popup_layout
    {
        return Err(invalid_history());
    }
    let before_scenario = before
        .document
        .scenarios
        .get(descriptor.scenario_index as usize)
        .ok_or_else(invalid_history)?;
    let after_scenario = after
        .document
        .scenarios
        .get(descriptor.scenario_index as usize)
        .ok_or_else(invalid_history)?;
    let before_event = before_scenario
        .events
        .get(descriptor.event_index as usize)
        .ok_or_else(invalid_history)?;
    let after_event = after_scenario
        .events
        .get(descriptor.event_index as usize)
        .ok_or_else(invalid_history)?;
    if before_event.id() != descriptor.event_id || after_event.id() != descriptor.event_id {
        return Err(invalid_history());
    }
    let before_rules = parse_event_trigger_rules(
        &before_event.attributes,
        &before_event.trigger_attributes,
    )?;
    let after_rules = parse_event_trigger_rules(
        &after_event.attributes,
        &after_event.trigger_attributes,
    )?;
    if before_rules != descriptor.before || after_rules != descriptor.after {
        return Err(invalid_history());
    }
    let mut expected_after = before.document.clone();
    let expected_scenario = expected_after
        .scenarios
        .get_mut(descriptor.scenario_index as usize)
        .ok_or_else(invalid_history)?;
    let expected_event = expected_scenario
        .events
        .get_mut(descriptor.event_index as usize)
        .ok_or_else(invalid_history)?;
    expected_event
        .trigger_attributes
        .clone_from(&after_event.trigger_attributes);
    
    expected_event.normalize_routing();
    if expected_after != after.document {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::EventDocument {
        before_contract: before.contract,
        after_contract: after.contract,
        before: Box::new(before.document),
        after: Box::new(after.document),
        before_popup_layout: before.popup_layout.map(Box::new),
        after_popup_layout: after.popup_layout.map(Box::new),
        affected_asset: None,
        affected_trigger: Some(Box::new(crate::EventTriggerEditIdentity {
            scenario_index: descriptor.scenario_index,
            event_index: descriptor.event_index,
            event_id: descriptor.event_id,
            before: descriptor.before,
            after: descriptor.after,
        })),
    })
}

pub(super) fn rebuild_related_event(
    root: &Path,
    id: &str,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedEventEdit, CommandError> {
    let (before, after) = changes.get(id).ok_or_else(invalid_history)?;
    let before_path = resolve_working_copy_locator(root, &before.current_version)?;
    let after_path = resolve_working_copy_locator(root, &after.current_version)?;
    let before_inspection = inspect_scenario_events_xml(&before_path.join("scenario_events.xml"))?;
    let after_inspection = inspect_scenario_events_xml(&after_path.join("scenario_events.xml"))?;
    if before_inspection.popup_layout != after_inspection.popup_layout {
        return Err(invalid_history());
    }
    Ok(RelatedEventEdit {
        import_id: id.into(),
        before_working_copy_path: before_path,
        after_working_copy_path: after_path,
        before_contract: before_inspection.contract,
        after_contract: after_inspection.contract,
        before: Box::new(before_inspection.document),
        after: Box::new(after_inspection.document),
        popup_layout: before_inspection.popup_layout.map(Box::new),
    })
}

pub(super) fn rebuild_related_definitions(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedCountryDefinitionEdit, CommandError> {
    let (before, after) = changes
        .get(COUNTRY_DEFINITIONS_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    let before_path = resolve_working_copy_locator(root, &before.current_version)?;
    let after_path = resolve_working_copy_locator(root, &after.current_version)?;
    Ok(RelatedCountryDefinitionEdit {
        before_armies: inspect_army_definitions(&before_path)?,
        after_armies: inspect_army_definitions(&after_path)?,
        before_cards: inspect_card_definitions(&before_path)?,
        after_cards: inspect_card_definitions(&after_path)?,
        before_contracts: inspect_country_definition_contracts(&before_path)?,
        after_contracts: inspect_country_definition_contracts(&after_path)?,
        before_working_copy_path: before_path,
        after_working_copy_path: after_path,
    })
}

pub(super) fn rebuild_related_visuals(
    root: &Path,
    changes: &BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
) -> Result<RelatedCountryVisualEdit, CommandError> {
    let (before, after) = changes
        .get(COUNTRY_VISUALS_IMPORT_ID)
        .ok_or_else(invalid_history)?;
    let before_path = resolve_working_copy_locator(root, &before.current_version)?;
    let after_path = resolve_working_copy_locator(root, &after.current_version)?;
    let before_contract = inspect_country_visual_resources(&before_path)?;
    let after_contract = inspect_country_visual_resources(&after_path)?;
    let before_project =
        adapters::canonical_country_visual_project(&before_path, &before_contract)?;
    let after_project =
        adapters::canonical_country_visual_project(&after_path, &after_contract)?;
    Ok(RelatedCountryVisualEdit {
        before_project,
        after_project,
        before_contract,
        after_contract,
        before_working_copy_path: before_path,
        after_working_copy_path: after_path,
    })
}
