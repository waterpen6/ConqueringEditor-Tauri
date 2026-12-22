use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use adapters::{
    encode_event_country_reference_rename, encode_scenario_country_reassignment_removal,
    encode_scenario_country_removal, encode_scenario_country_state,
    inspect_army_definitions, inspect_card_definitions,
    inspect_country_resource_inventory_with_definitions,
    inspect_country_visual_resources, inspect_scenario_events_xml, inspect_scenario_xml,
    load_scenario_xml_working_copy, load_verified_scenario_events_xml_inspection,
    load_verified_scenario_xml_working_copy, refresh_scenario_events_xml_contract,
    refresh_scenario_xml_contract, validate_scenario_country, CountryDefinitionXmlStateFile,
    CountryResourceInventory, CountryVisualAliasMutation, CountryVisualAnimationCloneMutation,
    CountryVisualStateFile, ScenarioEventsXmlStateFile, ScenarioXmlStateFile,
};
use domain::{
    CanonicalEventDefinition, CanonicalEventScenario, CanonicalScenario, CanonicalScenarioCountry,
    CanonicalScenarioEvents, ChangeSet, CommandError, CommandResult, CountryReferenceDisposition,
    CountryReferenceImpact, CountryReferenceKind, IssueLevel, ProjectSummary, ScenarioAreaUpdate,
    ScenarioCountryRosterUpdate, ScenarioCountryStructureChange, ScenarioCountryStructurePlan,
    ScenarioResourceDescriptor, ValidationIssue,
};
use storage::{prepare_derived_working_copy_batch, write_atomic};

use crate::country_definitions::{
    country_definition_decisions, encode_country_definition_decisions,
    inspect_country_definition_contracts, verify_definition_decisions,
    verify_imported_country_definitions, CountryDefinitionDecision, CountryDefinitionGroupDecision,
    ImportedCountryDefinitions, RelatedCountryDefinitionEdit, COUNTRY_DEFINITIONS_IMPORT_ID,
};
use crate::country_visuals::{
    encode_country_visual_alias_mutations, encode_country_visual_animation_clone_mutations,
    verify_country_visual_structure_contract, verify_imported_country_visuals,
    ImportedCountryVisuals, RelatedCountryVisualEdit, COUNTRY_VISUALS_IMPORT_ID,
};
use crate::{
    change_set, change_set_with_updates, increment_revision, validate_import_id,
    validate_scenario_id, ChangeSetUpdates, ImportedEventDocument, ImportedScenario,
    RelatedEventEdit, SemanticEdit, SemanticEditTarget, WorkspaceService,
};


mod service;
mod creation;
mod removal;

struct PreparedCountryEventMutation {
    import_id: String,
    before: ImportedEventDocument,
    state_file: ScenarioEventsXmlStateFile,
}

struct MaterializedCountryEvent {
    import_id: String,
    before: ImportedEventDocument,
    after_contract: adapters::ScenarioEventsXmlContract,
    after_document: CanonicalScenarioEvents,
    popup_layout: Option<domain::CanonicalEventPopupLayout>,
}

struct PreparedCountryDefinitionMutation {
    before: ImportedCountryDefinitions,
    decisions: Vec<CountryDefinitionDecision>,
    state_files: Vec<CountryDefinitionXmlStateFile>,
}

struct PreparedCountryVisualMutation {
    before: ImportedCountryVisuals,
    alias_mutations: Vec<CountryVisualAliasMutation>,
    clone_mutations: Vec<CountryVisualAnimationCloneMutation>,
    state_files: Vec<CountryVisualStateFile>,
}

struct MaterializedCountryDefinitions {
    before: ImportedCountryDefinitions,
    after_contracts: crate::country_definitions::CountryDefinitionContracts,
}

struct MaterializedCountryVisuals {
    before: ImportedCountryVisuals,
    after_contract: adapters::CountryVisualResourceContract,
}

fn encode_country_structure_scenario(
    imported: &ImportedScenario,
    change: &ScenarioCountryStructureChange,
) -> Result<ScenarioXmlStateFile, CommandError> {
    match change {
        ScenarioCountryStructureChange::Add { country } => encode_scenario_country_state(
            &imported.working_copy_path,
            &imported.contract,
            None,
            country,
        ),
        ScenarioCountryStructureChange::Rename {
            country_id,
            country,
        } => encode_scenario_country_state(
            &imported.working_copy_path,
            &imported.contract,
            Some(country_id),
            country,
        ),
        ScenarioCountryStructureChange::Remove {
            country_id,
            clear_owned_areas,
        } => encode_scenario_country_removal(
            &imported.working_copy_path,
            &imported.contract,
            country_id,
            *clear_owned_areas,
        ),
        ScenarioCountryStructureChange::RemoveAndReassign {
            country_id,
            replacement_country_id,
        } => encode_scenario_country_reassignment_removal(
            &imported.working_copy_path,
            &imported.contract,
            country_id,
            replacement_country_id,
        ),
    }
}

fn verify_country_structure_scenario(
    before: &CanonicalScenario,
    after: &CanonicalScenario,
    change: &ScenarioCountryStructureChange,
) -> Result<(), CommandError> {
    if before.id != after.id
        || before.file_name != after.file_name
        || before.mode != after.mode
        || before.map_id != after.map_id
        || before.areas_enable != after.areas_enable
        || before.world_wrap != after.world_wrap
        || before.areas.len() != after.areas.len()
        || !before.areas.keys().eq(after.areas.keys())
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家结构事务意外改变了场景身份、地图配置或地块集合",
            false,
        ));
    }
    match change {
        ScenarioCountryStructureChange::Add { country } => {
            if after.countries.len() != before.countries.len() + 1
                || after.countries.last() != Some(country.as_ref())
                || before
                    .areas
                    .iter()
                    .any(|(id, area)| after.areas.get(id) != Some(area))
            {
                return Err(country_structure_verification_failed());
            }
        }
        ScenarioCountryStructureChange::Rename {
            country_id,
            country,
        } => {
            if after.countries.len() != before.countries.len()
                || after.countries.iter().any(|value| value.id == *country_id)
                || after.countries.iter().find(|value| value.id == country.id)
                    != Some(country.as_ref())
            {
                return Err(country_structure_verification_failed());
            }
            for (id, area) in &before.areas {
                let actual = after
                    .areas
                    .get(id)
                    .ok_or_else(country_structure_verification_failed)?;
                let expected_country = if area.country_id == *country_id {
                    country.id.as_str()
                } else {
                    area.country_id.as_str()
                };
                if actual.country_id != expected_country
                    || actual.construction != area.construction
                    || actual.installation != area.installation
                    || actual.armies != area.armies
                {
                    return Err(country_structure_verification_failed());
                }
            }
        }
        ScenarioCountryStructureChange::Remove {
            country_id,
            clear_owned_areas,
        } => {
            if after.countries.len() + 1 != before.countries.len()
                || after.countries.iter().any(|value| value.id == *country_id)
            {
                return Err(country_structure_verification_failed());
            }
            for (id, area) in &before.areas {
                let actual = after
                    .areas
                    .get(id)
                    .ok_or_else(country_structure_verification_failed)?;
                if area.country_id == *country_id && *clear_owned_areas {
                    if !actual.country_id.is_empty()
                        || !actual.armies.is_empty()
                        || actual.construction.kind != domain::CanonicalConstructionKind::None
                        || actual.construction.level != 0
                        || actual.installation != domain::CanonicalInstallation::None
                    {
                        return Err(country_structure_verification_failed());
                    }
                } else if actual != area {
                    return Err(country_structure_verification_failed());
                }
            }
        }
        ScenarioCountryStructureChange::RemoveAndReassign {
            country_id,
            replacement_country_id,
        } => {
            let expected_countries = before
                .countries
                .iter()
                .filter(|country| country.id != *country_id)
                .cloned()
                .collect::<Vec<_>>();
            if after.countries != expected_countries
                || !before
                    .countries
                    .iter()
                    .any(|country| country.id == *replacement_country_id)
            {
                return Err(country_structure_verification_failed());
            }
            for (id, area) in &before.areas {
                let actual = after
                    .areas
                    .get(id)
                    .ok_or_else(country_structure_verification_failed)?;
                let expected_country = if area.country_id == *country_id {
                    replacement_country_id.as_str()
                } else {
                    area.country_id.as_str()
                };
                if actual.country_id != expected_country
                    || actual.construction != area.construction
                    || actual.installation != area.installation
                    || actual.armies != area.armies
                {
                    return Err(country_structure_verification_failed());
                }
            }
        }
    }
    Ok(())
}

fn country_structure_verification_failed() -> CommandError {
    CommandError::new(
        "WORKING_COPY_VERIFICATION_FAILED",
        "国家结构写回结果与预检目标不一致",
        false,
    )
}

fn plan_requires_event_write(plan: &ScenarioCountryStructurePlan) -> bool {
    plan.impacts.iter().any(|impact| {
        matches!(
            impact.kind,
            CountryReferenceKind::EventTrigger
                | CountryReferenceKind::EventCondition
                | CountryReferenceKind::EventAction
                | CountryReferenceKind::EventChoiceAction
        ) && matches!(impact.disposition, CountryReferenceDisposition::Update | CountryReferenceDisposition::Remove)
    })
}

fn verify_registered_scenario_unchanged(
    service: &WorkspaceService,
    import_id: &str,
    expected: &ImportedScenario,
) -> Result<(), CommandError> {
    let current = service.imported_scenarios.get(import_id).ok_or_else(|| {
        CommandError::new(
            "STALE_COUNTRY_STRUCTURE_PLAN",
            "国家结构提交前场景工作副本已失效",
            false,
        )
    })?;
    if current.working_copy_path != expected.working_copy_path
        || current.contract != expected.contract
        || current.scenario != expected.scenario
    {
        return Err(CommandError::new(
            "STALE_COUNTRY_STRUCTURE_PLAN",
            "国家结构提交前场景工作副本已改变，请重新生成计划",
            false,
        ));
    }
    Ok(())
}

fn verify_registered_event_unchanged(
    service: &WorkspaceService,
    expected: &MaterializedCountryEvent,
) -> Result<(), CommandError> {
    let current = service
        .imported_event_documents
        .get(&expected.import_id)
        .ok_or_else(|| {
            CommandError::new(
                "STALE_COUNTRY_STRUCTURE_PLAN",
                "国家结构提交前事件工作副本已失效",
                false,
            )
        })?;
    if current.working_copy_path != expected.before.working_copy_path
        || current.contract != expected.before.contract
        || current.document != expected.before.document
        || current.popup_layout != expected.before.popup_layout
    {
        return Err(CommandError::new(
            "STALE_COUNTRY_STRUCTURE_PLAN",
            "国家结构提交前事件工作副本已改变，请重新生成计划",
            false,
        ));
    }
    Ok(())
}

fn verify_registered_country_definitions_unchanged(
    service: &WorkspaceService,
    expected: &MaterializedCountryDefinitions,
) -> Result<(), CommandError> {
    let current = service
        .managed_resources
        .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
        .ok_or_else(|| {
            CommandError::new(
                "STALE_COUNTRY_STRUCTURE_PLAN",
                "国家结构提交前项目级国家定义工作副本已失效",
                false,
            )
        })?;
    if current.working_copy_path != expected.before.working_copy_path
        || current.contracts != expected.before.contracts
        || verify_imported_country_definitions(current).is_err()
    {
        return Err(CommandError::new(
            "STALE_COUNTRY_STRUCTURE_PLAN",
            "国家结构提交前项目级国家定义工作副本已改变，请重新生成计划",
            false,
        ));
    }
    Ok(())
}

fn verify_registered_country_visuals_unchanged(
    service: &WorkspaceService,
    expected: &MaterializedCountryVisuals,
) -> Result<(), CommandError> {
    let current = service
        .managed_resources
        .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
        .ok_or_else(|| {
            CommandError::new(
                "STALE_COUNTRY_STRUCTURE_PLAN",
                "国家结构提交前项目级国家视觉工作副本已失效",
                false,
            )
        })?;
    if current.working_copy_path != expected.before.working_copy_path
        || current.contract != expected.before.contract
        || verify_imported_country_visuals(current).is_err()
    {
        return Err(CommandError::new(
            "STALE_COUNTRY_STRUCTURE_PLAN",
            "国家结构提交前项目级国家视觉工作副本已改变，请重新生成计划",
            false,
        ));
    }
    Ok(())
}

fn changed_scenario_areas(
    before: &CanonicalScenario,
    after: &CanonicalScenario,
) -> Result<
    (
        Vec<domain::CanonicalScenarioArea>,
        Vec<domain::CanonicalScenarioArea>,
    ),
    CommandError,
> {
    if before.areas.len() != after.areas.len() || !before.areas.keys().eq(after.areas.keys()) {
        return Err(country_structure_verification_failed());
    }
    let mut before_areas = Vec::new();
    let mut after_areas = Vec::new();
    for (area_id, before_area) in &before.areas {
        let after_area = after
            .areas
            .get(area_id)
            .ok_or_else(country_structure_verification_failed)?;
        if before_area != after_area {
            before_areas.push(before_area.clone());
            after_areas.push(after_area.clone());
        }
    }
    Ok((before_areas, after_areas))
}

fn affected_country_ids(change: &ScenarioCountryStructureChange) -> Vec<String> {
    let values = match change {
        ScenarioCountryStructureChange::Add { country } => vec![country.id.clone()],
        ScenarioCountryStructureChange::Rename {
            country_id,
            country,
        } => vec![country_id.clone(), country.id.clone()],
        ScenarioCountryStructureChange::Remove { country_id, .. } => vec![country_id.clone()],
        ScenarioCountryStructureChange::RemoveAndReassign {
            country_id,
            replacement_country_id,
        } => vec![country_id.clone(), replacement_country_id.clone()],
    };
    values
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn collect_scenario_snapshots(
    assets_root: &Path,
    resources: &[ScenarioResourceDescriptor],
    imported_scenarios: &std::collections::BTreeMap<String, ImportedScenario>,
    target_import_id: &str,
    target_source_path: &Path,
) -> Result<Vec<(String, CanonicalScenario)>, CommandError> {
    let canonical_assets_root = canonical_regular_directory(assets_root)?;
    let mut snapshots = Vec::with_capacity(resources.len());
    let mut target_found = false;

    for resource in resources {
        let matching = imported_scenarios
            .iter()
            .filter(|(_, imported)| {
                imported.source_path.parent() == Some(canonical_assets_root.as_path())
                    && imported.source_path.file_name().and_then(|name| name.to_str())
                        == Some(resource.file_name.as_str())
            })
            .collect::<Vec<_>>();
        if matching.len() > 1 {
            return Err(CommandError::new(
                "AMBIGUOUS_SCENARIO_IMPORT",
                format!(
                    "场景资源 {} 存在多个当前工作副本，无法确定结构计划应读取哪一个",
                    resource.file_name
                ),
                false,
            )
            .field("importId"));
        }
        let source_path = if let Some((_, imported)) = matching.first() {
            registered_resource_source_path(
                &canonical_assets_root, resource, &imported.source_path, &imported.working_copy_path,
            )?
        } else {
            verified_resource_path(&canonical_assets_root, resource, None)?
        };

        let scenario = if let Some((import_id, imported)) = matching.first() {
            if source_path == target_source_path {
                if import_id.as_str() != target_import_id {
                    return Err(CommandError::new(
                        "AMBIGUOUS_SCENARIO_IMPORT",
                        "计划目标与场景目录当前工作副本身份不一致",
                        false,
                    )
                    .field("importId"));
                }
                target_found = true;
            }
            verified_imported_scenario(imported)?
        } else {
            inspect_scenario_xml(&source_path)?.scenario
        };
        snapshots.push((resource.resource_id.clone(), scenario));
    }

    if !target_found {
        return Err(CommandError::new(
            "SCENARIO_OUTSIDE_PROJECT_CATALOG",
            "国家结构计划只允许面向当前 WC2 工程目录中的场景资源",
            false,
        )
        .field("importId"));
    }
    Ok(snapshots)
}

struct CollectedEventSnapshot {
    document: CanonicalScenarioEvents,
    import_id: Option<String>,
}

fn collect_event_snapshot(
    assets_root: &Path,
    imported_documents: &std::collections::BTreeMap<String, ImportedEventDocument>,
) -> Result<Option<CollectedEventSnapshot>, CommandError> {
    let source_path = assets_root.join("scenario_events.xml");
    let matching = imported_documents
        .iter()
        .filter(|(_, imported)| imported.source_path == source_path)
        .collect::<Vec<_>>();
    if matching.len() > 1 {
        return Err(CommandError::new(
            "AMBIGUOUS_EVENT_IMPORT",
            "scenario_events.xml 存在多个当前工作副本，无法确定国家引用计划应读取哪一个",
            false,
        ));
    }
    if let Some((import_id, imported)) = matching.first() {
        let inspection = load_verified_scenario_events_xml_inspection(
            &imported.working_copy_path,
            &imported.contract,
        )?;
        if inspection.document != imported.document {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件工作副本的磁盘模型与内存模型不一致",
                false,
            ));
        }
        return Ok(Some(CollectedEventSnapshot {
            document: inspection.document,
            import_id: Some((*import_id).clone()),
        }));
    }

    match fs::symlink_metadata(&source_path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(reference_scan_error(
                    "scenario_events.xml 必须是非符号链接普通文件",
                ));
            }
            Ok(Some(CollectedEventSnapshot {
                document: inspect_scenario_events_xml(&source_path)?.document,
                import_id: None,
            }))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(reference_scan_error(format!(
            "无法读取 scenario_events.xml：{error}"
        ))),
    }
}

pub(super) fn verified_imported_scenario(
    imported: &ImportedScenario,
) -> Result<CanonicalScenario, CommandError> {
    let scenario =
        load_verified_scenario_xml_working_copy(&imported.working_copy_path, &imported.contract)?;
    if scenario != imported.scenario {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景工作副本的磁盘模型与内存模型不一致",
            false,
        ));
    }
    Ok(scenario)
}

fn canonical_regular_directory(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| reference_scan_error(format!("无法读取 WC2 资产目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(reference_scan_error("WC2 资产目录必须是非符号链接目录"));
    }
    fs::canonicalize(path)
        .map_err(|error| reference_scan_error(format!("无法规范化 WC2 资产目录：{error}")))
}

fn registered_resource_source_path(
    assets_root: &Path,
    resource: &ScenarioResourceDescriptor,
    source_path: &Path,
    working_copy: &Path,
) -> Result<PathBuf, CommandError> {
    let relative = format!("app/src/main/assets/{}", resource.file_name);
    if source_path.parent() != Some(assets_root)
        || source_path.file_name().and_then(|name| name.to_str()) != Some(resource.file_name.as_str())
        || resource.resource_id != relative || resource.relative_path != relative
    {
        return Err(reference_scan_error("场景目录与已注册来源身份不一致"));
    }
    
    
    let mut current = resource.clone();
    current.artifact_path = working_copy.join(&resource.file_name).to_string_lossy().into_owned();
    verified_resource_path(assets_root, &current, Some(working_copy))?;
    Ok(source_path.to_path_buf())
}

fn verified_resource_path(
    canonical_assets_root: &Path,
    resource: &ScenarioResourceDescriptor,
    registered_working_copy: Option<&Path>,
) -> Result<PathBuf, CommandError> {
    let path = Path::new(&resource.artifact_path);
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        reference_scan_error(format!("无法读取场景资源 {}：{error}", resource.file_name))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(reference_scan_error(format!(
            "场景资源必须是非符号链接普通文件：{}",
            resource.file_name
        )));
    }
    let canonical = fs::canonicalize(path).map_err(|error| {
        reference_scan_error(format!(
            "无法规范化场景资源 {}：{error}",
            resource.file_name
        ))
    })?;
    let working_copy_root = registered_working_copy.map(canonical_regular_directory).transpose()?;
    let parent_is_registered = canonical.parent() == Some(canonical_assets_root)
        || working_copy_root.as_deref().is_some_and(|root| canonical.parent() == Some(root));
    if !parent_is_registered
        || canonical.file_name().and_then(|name| name.to_str()) != Some(resource.file_name.as_str())
    {
        return Err(reference_scan_error(format!(
            "场景资源身份或目录位置已改变：{}",
            resource.file_name
        )));
    }
    Ok(canonical)
}

fn reference_scan_error(message: impl Into<String>) -> CommandError {
    CommandError::new("COUNTRY_REFERENCE_SCAN_FAILED", message, false)
}

struct CountryStructurePlanInput<'a> {
    import_id: String,
    scenario_id: String,
    revision: u64,
    target: &'a CanonicalScenario,
    scenarios: &'a [(String, CanonicalScenario)],
    events: Option<&'a CanonicalScenarioEvents>,
    event_writable: bool,
    inventory: &'a CountryResourceInventory,
    change: ScenarioCountryStructureChange,
}

fn build_country_structure_plan(
    input: CountryStructurePlanInput<'_>,
) -> Result<ScenarioCountryStructurePlan, CommandError> {
    let CountryStructurePlanInput {
        import_id,
        scenario_id,
        revision,
        target,
        scenarios,
        events,
        event_writable,
        inventory,
        change,
    } = input;
    if target.id != scenario_id {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO",
            format!("导入工作副本不包含场景 {scenario_id}"),
            false,
        )
        .field("scenarioId"));
    }

    let mut impacts = Vec::new();
    let mut issues = Vec::new();
    let (source, destination) = validate_change(target, &change)?;

    impacts.push(roster_impact(target, &change, source, destination));
    append_area_impacts(target, &change, source, &mut impacts, &mut issues);
    append_shared_scenario_impacts(
        target,
        scenarios,
        source.map(|country| country.id.as_str()),
        &mut impacts,
    );
    append_event_impacts(
        target,
        events,
        EventImpactContext {
            change: &change,
            source_id: source.map(|country| country.id.as_str()),
            destination_id: destination.map(|country| country.id.as_str()),
            writable: event_writable,
        },
        &mut impacts,
        &mut issues,
    );
    append_definition_group_impacts(
        inventory,
        &change,
        source,
        destination,
        &mut impacts,
        &mut issues,
    );
    append_visual_impacts(
        inventory,
        &change,
        source,
        destination,
        &mut impacts,
        &mut issues,
    );

    let blocked = impacts
        .iter()
        .any(|impact| impact.disposition == CountryReferenceDisposition::Blocked)
        || issues.iter().any(|issue| issue.level == IssueLevel::Error);

    Ok(ScenarioCountryStructurePlan {
        import_id,
        scenario_id,
        revision,
        change,
        blocked,
        impacts,
        issues,
    })
}

fn validate_change<'a>(
    target: &'a CanonicalScenario,
    change: &'a ScenarioCountryStructureChange,
) -> Result<
    (
        Option<&'a CanonicalScenarioCountry>,
        Option<&'a CanonicalScenarioCountry>,
    ),
    CommandError,
> {
    match change {
        ScenarioCountryStructureChange::Add { country } => {
            validate_scenario_country(country)?;
            if target.countries.iter().any(|value| value.id == country.id) {
                return Err(CommandError::new(
                    "DUPLICATE_COUNTRY_ID",
                    format!("场景中已存在国家 {}", country.id),
                    false,
                )
                .field("change.country.id"));
            }
            Ok((None, Some(country)))
        }
        ScenarioCountryStructureChange::Rename {
            country_id,
            country,
        } => {
            validate_scenario_country(country)?;
            let source = target
                .countries
                .iter()
                .find(|value| value.id == *country_id)
                .ok_or_else(|| unknown_country(country_id))?;
            if source.id == country.id {
                return Err(CommandError::new(
                    "INVALID_COMMAND",
                    "国家结构改名必须提供不同的目标 ID",
                    false,
                )
                .field("change.country.id"));
            }
            if target
                .countries
                .iter()
                .any(|value| value.id == country.id && value.id != source.id)
            {
                return Err(CommandError::new(
                    "DUPLICATE_COUNTRY_ID",
                    format!("场景中已存在目标国家 ID {}", country.id),
                    false,
                )
                .field("change.country.id"));
            }
            Ok((Some(source), Some(country)))
        }
        ScenarioCountryStructureChange::Remove { country_id, .. } => {
            let source = target
                .countries
                .iter()
                .find(|value| value.id == *country_id)
                .ok_or_else(|| unknown_country(country_id))?;
            Ok((Some(source), None))
        }
        ScenarioCountryStructureChange::RemoveAndReassign {
            country_id,
            replacement_country_id,
        } => {
            let source = target
                .countries
                .iter()
                .find(|value| value.id == *country_id)
                .ok_or_else(|| unknown_country(country_id))?;
            if country_id == replacement_country_id {
                return Err(CommandError::new(
                    "INVALID_COMMAND",
                    "领土接收国家不能与要删除的国家相同",
                    false,
                )
                .field("change.replacementCountryId"));
            }
            let destination = target
                .countries
                .iter()
                .find(|value| value.id == *replacement_country_id)
                .ok_or_else(|| {
                    unknown_country(replacement_country_id)
                        .field("change.replacementCountryId")
                })?;
            Ok((Some(source), Some(destination)))
        }
    }
}

fn roster_impact(
    target: &CanonicalScenario,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    destination: Option<&CanonicalScenarioCountry>,
) -> CountryReferenceImpact {
    let (value, disposition, message) = match change {
        ScenarioCountryStructureChange::Add { .. } => (
            destination
                .map(|country| country.id.clone())
                .unwrap_or_default(),
            CountryReferenceDisposition::Create,
            "在目标场景国家表中新增国家".to_string(),
        ),
        ScenarioCountryStructureChange::Rename { .. } => (
            format!(
                "{} -> {}",
                source
                    .map(|country| country.id.as_str())
                    .unwrap_or_default(),
                destination
                    .map(|country| country.id.as_str())
                    .unwrap_or_default()
            ),
            CountryReferenceDisposition::Update,
            "更新目标场景国家身份和属性".to_string(),
        ),
        ScenarioCountryStructureChange::Remove { .. } => (
            source.map(|country| country.id.clone()).unwrap_or_default(),
            CountryReferenceDisposition::Remove,
            "从目标场景国家表移除国家".to_string(),
        ),
        ScenarioCountryStructureChange::RemoveAndReassign { .. } => (
            format!(
                "{} -> {}",
                source
                    .map(|country| country.id.as_str())
                    .unwrap_or_default(),
                destination
                    .map(|country| country.id.as_str())
                    .unwrap_or_default()
            ),
            CountryReferenceDisposition::Remove,
            "从目标场景国家表移除国家，并将已知引用重分配给接收国家".to_string(),
        ),
    };
    impact(
        CountryReferenceLocation {
            kind: CountryReferenceKind::ScenarioCountry,
            resource_id: target.id.clone(),
            relative_path: target.file_name.clone(),
            locator: "scenario.countries".into(),
        },
        value,
        1,
        disposition,
        message,
    )
}

fn append_area_impacts(
    target: &CanonicalScenario,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    impacts: &mut Vec<CountryReferenceImpact>,
    issues: &mut Vec<ValidationIssue>,
) {
    let Some(source_id) = source.map(|country| country.id.as_str()) else {
        return;
    };
    let count = target
        .areas
        .values()
        .filter(|area| area.country_id == source_id)
        .count();
    if count == 0 {
        return;
    }
    let (disposition, message) = match change {
        ScenarioCountryStructureChange::Rename { .. } => (
            CountryReferenceDisposition::Update,
            "同步更新目标场景的地块所属国家".to_string(),
        ),
        ScenarioCountryStructureChange::Remove {
            clear_owned_areas: true,
            ..
        } => {
            issues.push(issue(
                IssueLevel::Warning,
                "COUNTRY_AREA_CONTENT_WILL_BE_CLEARED",
                format!("删除国家将清空 {count} 个所属地块的建筑、设施和驻军"),
                "change.clearOwnedAreas",
            ));
            (
                CountryReferenceDisposition::Clear,
                "显式清空所属地块及其对象".to_string(),
            )
        }
        ScenarioCountryStructureChange::Remove { .. } => {
            issues.push(issue(
                IssueLevel::Error,
                "COUNTRY_OWNS_AREAS",
                format!("国家仍拥有 {count} 个地块，必须显式确认清空"),
                "change.clearOwnedAreas",
            ));
            (
                CountryReferenceDisposition::Blocked,
                "仍有地块引用该国家，删除被阻断".to_string(),
            )
        }
        ScenarioCountryStructureChange::RemoveAndReassign {
            replacement_country_id,
            ..
        } => {
            issues.push(issue(
                IssueLevel::Info,
                "COUNTRY_AREA_OWNERSHIP_REASSIGN_PLANNED",
                format!(
                    "将把 {count} 个所属地块重分配给 {replacement_country_id}，并保留建筑、设施和驻军"
                ),
                "change.replacementCountryId",
            ));
            (
                CountryReferenceDisposition::Update,
                format!(
                    "将地块所属国家更新为 {replacement_country_id}，保留地块对象"
                ),
            )
        }
        ScenarioCountryStructureChange::Add { .. } => return,
    };
    impacts.push(impact(
        CountryReferenceLocation {
            kind: CountryReferenceKind::ScenarioAreaOwnership,
            resource_id: target.id.clone(),
            relative_path: target.file_name.clone(),
            locator: "scenario.areas[*].countryId".into(),
        },
        source_id.to_string(),
        bounded_count(count),
        disposition,
        message,
    ));
}

fn append_shared_scenario_impacts(
    target: &CanonicalScenario,
    scenarios: &[(String, CanonicalScenario)],
    source_id: Option<&str>,
    impacts: &mut Vec<CountryReferenceImpact>,
) {
    let Some(source_id) = source_id else {
        return;
    };
    for (resource_id, scenario) in scenarios {
        if scenario.file_name == target.file_name
            || !scenario
                .countries
                .iter()
                .any(|country| country.id == source_id)
        {
            continue;
        }
        impacts.push(impact(
            CountryReferenceLocation {
                kind: CountryReferenceKind::SharedScenarioIdentity,
                resource_id: resource_id.clone(),
                relative_path: scenario.file_name.clone(),
                locator: "scenario.countries".into(),
            },
            source_id.to_string(),
            1,
            CountryReferenceDisposition::Preserve,
            "其他场景仍使用同一国家 ID；全局资源不能随目标场景删除或移动".into(),
        ));
    }
}

struct EventImpactContext<'a> {
    change: &'a ScenarioCountryStructureChange,
    source_id: Option<&'a str>,
    destination_id: Option<&'a str>,
    writable: bool,
}

struct EventImpactCollector<'a, 'output> {
    change: &'a ScenarioCountryStructureChange,
    source_id: &'a str,
    destination_id: Option<&'a str>,
    writable: bool,
    impacts: &'output mut Vec<CountryReferenceImpact>,
    issues: &'output mut Vec<ValidationIssue>,
}

fn append_event_impacts(
    target: &CanonicalScenario,
    events: Option<&CanonicalScenarioEvents>,
    context: EventImpactContext<'_>,
    impacts: &mut Vec<CountryReferenceImpact>,
    issues: &mut Vec<ValidationIssue>,
) {
    if let (Some(events), ScenarioCountryStructureChange::Remove { country_id, clear_owned_areas: true }) = (events, context.change) {
        for (index, removed) in removal::event_removals(events, target, country_id) {
            let disposition = if context.writable { CountryReferenceDisposition::Remove } else { CountryReferenceDisposition::Blocked };
            impacts.push(impact(CountryReferenceLocation { kind: CountryReferenceKind::EventTrigger,
                resource_id: "scenario-events".into(), relative_path: "scenario_events.xml".into(),
                locator: format!("scenarioEvents.scenarios[{index}]") }, country_id.clone(), removed.len() as u32,
                disposition, "移除当前剧本中引用该国家及依赖链的事件；保留其他剧本和全局媒体".into()));
        }
        return;
    }
    let (Some(events), Some(source_id)) = (events, context.source_id) else {
        return;
    };
    let mut collector = EventImpactCollector {
        change: context.change,
        source_id,
        destination_id: context.destination_id,
        writable: context.writable,
        impacts,
        issues,
    };
    collector.collect(events, &target.file_name);
}

impl EventImpactCollector<'_, '_> {
    fn collect(&mut self, events: &CanonicalScenarioEvents, target_file_name: &str) {
        for scenario in events
            .scenarios
            .iter()
            .filter(|binding| event_binding_matches(binding, target_file_name))
        {
            self.collect_scenario(scenario);
        }
    }

    fn collect_scenario(&mut self, scenario: &CanonicalEventScenario) {
        for event in &scenario.events {
            self.append_attribute(
                scenario,
                event,
                &event.trigger_attributes,
                CountryReferenceKind::EventTrigger,
                "triggerAttributes.country",
            );
            for (index, condition) in event.conditions.iter().enumerate() {
                self.append_attribute(
                    scenario,
                    event,
                    &condition.attributes,
                    CountryReferenceKind::EventCondition,
                    &format!("conditions[{index}].attributes.country"),
                );
            }
            for (index, action) in event.actions.iter().enumerate() {
                self.append_attribute(
                    scenario,
                    event,
                    &action.attributes,
                    CountryReferenceKind::EventAction,
                    &format!("actions[{index}].attributes.country"),
                );
            }
            for (choice_index, choice) in event.choices.iter().enumerate() {
                for (action_index, action) in choice.actions.iter().enumerate() {
                    self.append_attribute(
                        scenario,
                        event,
                        &action.attributes,
                        CountryReferenceKind::EventChoiceAction,
                        &format!(
                            "choices[{choice_index}].actions[{action_index}].attributes.country"
                        ),
                    );
                }
            }
        }
    }

    fn append_attribute(
        &mut self,
        scenario: &CanonicalEventScenario,
        event: &CanonicalEventDefinition,
        attributes: &std::collections::BTreeMap<String, String>,
        kind: CountryReferenceKind,
        suffix: &str,
    ) {
        if attributes.get("country").map(String::as_str) != Some(self.source_id) {
            return;
        }
        let event_id = event.id();
        let locator = format!(
            "scenarioEvents.scenarios[{}].events[{}].{suffix}",
            scenario.source_index,
            if event_id.is_empty() { "?" } else { event_id }
        );
        let (disposition, message) = match self.change {
            ScenarioCountryStructureChange::Rename { .. }
            | ScenarioCountryStructureChange::RemoveAndReassign { .. }
                if event.extension_locked =>
            {
                self.issues.push(issue(
                    IssueLevel::Error,
                    "COUNTRY_EVENT_EXTENSION_LOCKED",
                    format!("事件 {event_id} 含未知 XML 子结构，不能安全改写国家引用"),
                    &locator,
                ));
                (
                    CountryReferenceDisposition::Blocked,
                    "扩展锁定事件中的国家引用不能重写".to_string(),
                )
            }
            ScenarioCountryStructureChange::Rename { .. }
            | ScenarioCountryStructureChange::RemoveAndReassign { .. }
                if !self.writable =>
            {
                self.issues.push(issue(
                    IssueLevel::Error,
                    "COUNTRY_EVENT_WORKING_COPY_REQUIRED",
                    "事件国家引用需要改写，但当前工程内的 scenario_events.xml 尚未进入受控工作副本",
                    &locator,
                ));
                (
                    CountryReferenceDisposition::Blocked,
                    "必须先导入工程内的 scenario_events.xml，再重新生成计划".to_string(),
                )
            }
            ScenarioCountryStructureChange::Rename { .. }
            | ScenarioCountryStructureChange::RemoveAndReassign { .. } => (
                CountryReferenceDisposition::Update,
                format!(
                    "事件国家引用将更新为 {}",
                    self.destination_id.unwrap_or_default()
                ),
            ),
            ScenarioCountryStructureChange::Remove { .. } => {
                self.issues.push(issue(
                    IssueLevel::Error,
                    "COUNTRY_EVENT_REFERENCE_REQUIRES_DECISION",
                    format!("事件 {event_id} 仍引用待删除国家，必须先改写或删除该节点"),
                    &locator,
                ));
                (
                    CountryReferenceDisposition::Blocked,
                    "删除国家前必须显式处理事件引用".to_string(),
                )
            }
            ScenarioCountryStructureChange::Add { .. } => return,
        };
        self.impacts.push(impact(
            CountryReferenceLocation {
                kind,
                resource_id: "scenario-events".into(),
                relative_path: "scenario_events.xml".into(),
                locator,
            },
            self.source_id.to_string(),
            1,
            disposition,
            message,
        ));
    }
}

fn append_definition_group_impacts(
    inventory: &CountryResourceInventory,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    destination: Option<&CanonicalScenarioCountry>,
    impacts: &mut Vec<CountryReferenceImpact>,
    issues: &mut Vec<ValidationIssue>,
) {
    for decision in country_definition_decisions(inventory, change, source, destination) {
        let (kind, locator) = match decision.kind {
            adapters::CountryDefinitionKind::Army => {
                (CountryReferenceKind::ArmyDefinitionGroup, "country@name")
            }
            adapters::CountryDefinitionKind::Card => {
                (CountryReferenceKind::CardDefinitionGroup, "country@call")
            }
        };
        let (value, disposition, message, notice) = match decision.decision {
            CountryDefinitionGroupDecision::None => continue,
            CountryDefinitionGroupDecision::Create { target_key } => (
                target_key.clone(),
                CountryReferenceDisposition::Create,
                "在项目级国家定义聚合中创建空资源组".into(),
                Some((
                    "COUNTRY_DEFINITION_GROUP_CREATE_PLANNED",
                    format!("{} 将创建国家资源组 {target_key}", decision.file_name),
                )),
            ),
            CountryDefinitionGroupDecision::Clone {
                source_key,
                target_key,
            } => (
                format!("{source_key} -> {target_key}"),
                CountryReferenceDisposition::Create,
                "在项目级国家定义聚合中无损克隆资源组".into(),
                Some((
                    "COUNTRY_DEFINITION_GROUP_CLONE_PLANNED",
                    format!(
                        "{} 将把国家资源组 {source_key} 克隆为 {target_key}",
                        decision.file_name
                    ),
                )),
            ),
            CountryDefinitionGroupDecision::Reuse { key } => (
                key,
                CountryReferenceDisposition::Reuse,
                "复用已有国家资源组".into(),
                None,
            ),
            CountryDefinitionGroupDecision::Preserve { key } => (
                key,
                CountryReferenceDisposition::Preserve,
                if matches!(
                    change,
                    ScenarioCountryStructureChange::Remove { .. }
                        | ScenarioCountryStructureChange::RemoveAndReassign { .. }
                ) {
                    "全局资源组不随单场景国家删除；孤立资源清理必须独立执行".into()
                } else {
                    "资源名称未变化，保留现有国家资源组".into()
                },
                None,
            ),
        };
        impacts.push(impact(
            CountryReferenceLocation {
                kind,
                resource_id: decision.file_name.into(),
                relative_path: decision.file_name.into(),
                locator: locator.into(),
            },
            value,
            1,
            disposition,
            message,
        ));
        if let Some((code, message)) = notice {
            issues.push(issue(IssueLevel::Info, code, message, decision.file_name));
        }
    }
}

fn append_visual_impacts(
    inventory: &CountryResourceInventory,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    destination: Option<&CanonicalScenarioCountry>,
    impacts: &mut Vec<CountryReferenceImpact>,
    issues: &mut Vec<ValidationIssue>,
) {
    let source_key = source.and_then(primary_resource_key);
    let destination_key = destination.and_then(primary_resource_key);
    match change {
        ScenarioCountryStructureChange::Add { .. } => {
            let Some(destination_key) = destination_key else {
                return;
            };
            append_required_flag(
                inventory,
                "flag_hd.xml",
                &format!("flag_{destination_key}.png"),
                CountryReferenceKind::FlagAtlasSprite,
                impacts,
                issues,
            );
            append_required_flag(
                inventory,
                "flag.xml",
                &format!("flag_{destination_key}.png"),
                CountryReferenceKind::FlagAtlasSprite,
                impacts,
                issues,
            );
            append_required_flag(
                inventory,
                "selcountry_hd.xml",
                &format!("sflag_{destination_key}.png"),
                CountryReferenceKind::CountrySelectionSprite,
                impacts,
                issues,
            );
            append_required_flag(
                inventory,
                "army_hd.xml",
                &format!("flag_{destination_key}.png"),
                CountryReferenceKind::FlagAtlasSprite,
                impacts,
                issues,
            );
        }
        ScenarioCountryStructureChange::Rename { .. } => {
            let (Some(source_key), Some(destination_key)) = (source_key, destination_key) else {
                return;
            };
            if source_key == destination_key {
                return;
            }
            let atlas_migrations = atlas_visual_migrations(inventory, change, source, destination);
            let alias_count = atlas_migrations
                .iter()
                .filter(|migration| !migration.target_exists)
                .count();
            for migration in atlas_migrations {
                append_atlas_visual_migration(migration, impacts);
            }
            if alias_count > 0 {
                let mut alias_issue = ValidationIssue::warning(
                    "COUNTRY_VISUAL_ALIAS_CREATE_PLANNED",
                    format!(
                        "将创建 {alias_count} 个同像素 Atlas 别名；纹理不会重编码，运行时效果仍需在 WC2 中验证"
                    ),
                )
                .localized("countries.structure.issue.visual-alias-create-planned")
                .message_param("count", alias_count);
                alias_issue.field = Some(COUNTRY_VISUALS_IMPORT_ID.into());
                issues.push(alias_issue);
            }
            let animation_migrations =
                animation_visual_migrations(inventory, change, source, destination);
            let clone_count = animation_migrations
                .iter()
                .filter(|migration| migration.can_clone())
                .count();
            let incomplete_source_count = animation_migrations
                .iter()
                .filter(|migration| !migration.source_complete())
                .count();
            let incomplete_target_count = animation_migrations
                .iter()
                .filter(|migration| migration.target_incomplete())
                .count();
            for migration in animation_migrations {
                append_animation_visual_migration(migration, impacts);
            }
            if clone_count > 0 {
                let mut clone_issue = ValidationIssue::warning(
                    "COUNTRY_ANIMATION_CLONE_PLANNED",
                    format!(
                        "将无损克隆 {clone_count} 组独立兵种动画；PNG/BIN 原字节复制，XML 只更新纹理引用"
                    ),
                )
                .localized("countries.structure.issue.animation-clone-planned")
                .message_param("count", clone_count);
                clone_issue.field = Some(COUNTRY_VISUALS_IMPORT_ID.into());
                issues.push(clone_issue);
            }
            if incomplete_source_count > 0 {
                let mut incomplete_issue = ValidationIssue::error(
                    "COUNTRY_ANIMATION_SOURCE_INCOMPLETE",
                    format!(
                        "发现 {incomplete_source_count} 组来源独立兵种动画缺少 XML、PNG 或 BIN，无法无损迁移"
                    ),
                )
                .localized("countries.structure.issue.animation-source-incomplete")
                .message_param("count", incomplete_source_count);
                incomplete_issue.field = Some(COUNTRY_VISUALS_IMPORT_ID.into());
                issues.push(incomplete_issue);
            }
            if incomplete_target_count > 0 {
                let mut incomplete_issue = ValidationIssue::error(
                    "COUNTRY_ANIMATION_TARGET_INCOMPLETE",
                    format!(
                        "发现 {incomplete_target_count} 组目标独立兵种动画已存在部分文件，禁止覆盖或混合复用"
                    ),
                )
                .localized("countries.structure.issue.animation-target-incomplete")
                .message_param("count", incomplete_target_count);
                incomplete_issue.field = Some(COUNTRY_VISUALS_IMPORT_ID.into());
                issues.push(incomplete_issue);
            }
        }
        ScenarioCountryStructureChange::Remove { .. }
        | ScenarioCountryStructureChange::RemoveAndReassign { .. } => {
            let Some(source_key) = source_key else {
                return;
            };
            let mut count = 0usize;
            for atlas in [
                "flag_hd.xml",
                "flag.xml",
                "selcountry_hd.xml",
                "army_hd.xml",
            ] {
                count += inventory
                    .sprites_for(atlas, &format!("_{source_key}.png"))
                    .len();
            }
            count += inventory.army_visual_files_for(source_key).len();
            if count > 0 {
                impacts.push(impact(
                    CountryReferenceLocation {
                        kind: CountryReferenceKind::FlagAtlasSprite,
                        resource_id: "global-visual-resources".into(),
                        relative_path: "app/src/main/assets".into(),
                        locator: format!("*_{source_key}.*"),
                    },
                    source_key.to_string(),
                    bounded_count(count),
                    CountryReferenceDisposition::Preserve,
                    "全局视觉资源不随单场景国家删除；资源清理需要独立引用审计".into(),
                ));
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AtlasVisualMigration {
    atlas: &'static str,
    kind: CountryReferenceKind,
    source: String,
    destination: String,
    target_exists: bool,
}

fn atlas_visual_migrations(
    inventory: &CountryResourceInventory,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    destination: Option<&CanonicalScenarioCountry>,
) -> Vec<AtlasVisualMigration> {
    if !matches!(change, ScenarioCountryStructureChange::Rename { .. }) {
        return Vec::new();
    }
    let (Some(source_key), Some(destination_key)) = (
        source.and_then(primary_resource_key),
        destination.and_then(primary_resource_key),
    ) else {
        return Vec::new();
    };
    if source_key == destination_key {
        return Vec::new();
    }

    let source_suffix = format!("_{source_key}.png");
    let mut migrations = Vec::new();
    for (atlas, kind) in [
        ("flag_hd.xml", CountryReferenceKind::FlagAtlasSprite),
        ("flag.xml", CountryReferenceKind::FlagAtlasSprite),
        (
            "selcountry_hd.xml",
            CountryReferenceKind::CountrySelectionSprite,
        ),
        ("army_hd.xml", CountryReferenceKind::ArmyAtlasSprite),
    ] {
        let target_sprites = inventory.atlas_sprites.get(atlas);
        for source_sprite in inventory.sprites_for(atlas, &source_suffix) {
            let prefix = source_sprite
                .strip_suffix(&source_suffix)
                .expect("sprites_for 已保证来源名称具有所需后缀");
            let destination = format!("{prefix}_{destination_key}.png");
            migrations.push(AtlasVisualMigration {
                atlas,
                kind,
                source: source_sprite.to_owned(),
                target_exists: target_sprites.is_some_and(|sprites| sprites.contains(&destination)),
                destination,
            });
        }
    }
    migrations
}

fn append_required_flag(
    inventory: &CountryResourceInventory,
    atlas: &str,
    sprite: &str,
    kind: CountryReferenceKind,
    impacts: &mut Vec<CountryReferenceImpact>,
    issues: &mut Vec<ValidationIssue>,
) {
    let exists = inventory
        .atlas_sprites
        .get(atlas)
        .is_some_and(|sprites| sprites.contains(sprite));
    impacts.push(impact(
        CountryReferenceLocation {
            kind,
            resource_id: atlas.into(),
            relative_path: atlas.into(),
            locator: format!("Image@name={sprite}"),
        },
        sprite.into(),
        1,
        if exists {
            CountryReferenceDisposition::Reuse
        } else {
            CountryReferenceDisposition::Blocked
        },
        if exists {
            "复用已有国家视觉资源".into()
        } else {
            "缺少目标国家视觉资源，新增被阻断".into()
        },
    ));
    if !exists {
        issues.push(issue(
            IssueLevel::Error,
            "COUNTRY_FLAG_RESOURCE_MISSING",
            format!("{atlas} 缺少 {sprite}"),
            atlas,
        ));
    }
}

fn append_atlas_visual_migration(
    migration: AtlasVisualMigration,
    impacts: &mut Vec<CountryReferenceImpact>,
) {
    impacts.push(impact(
        CountryReferenceLocation {
            kind: migration.kind,
            resource_id: migration.atlas.into(),
            relative_path: migration.atlas.into(),
            locator: migration.source.clone(),
        },
        format!("{} -> {}", migration.source, migration.destination),
        1,
        if migration.target_exists {
            CountryReferenceDisposition::Reuse
        } else {
            CountryReferenceDisposition::Create
        },
        if migration.target_exists {
            "目标 Atlas Sprite 已存在，复用目标并保留来源".into()
        } else {
            "创建指向来源矩形的同像素 Atlas 别名；纹理与独立动画文件保持不变".into()
        },
    ));
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AnimationVisualMigration {
    source_stem: String,
    target_stem: String,
    source_extensions: BTreeSet<String>,
    target_extensions: BTreeSet<String>,
}

impl AnimationVisualMigration {
    fn source_complete(&self) -> bool {
        self.source_extensions == animation_visual_extensions()
    }

    fn target_complete(&self) -> bool {
        self.target_extensions == animation_visual_extensions()
    }

    fn target_incomplete(&self) -> bool {
        !self.target_extensions.is_empty() && !self.target_complete()
    }

    fn can_clone(&self) -> bool {
        self.source_complete() && self.target_extensions.is_empty()
    }
}

fn animation_visual_migrations(
    inventory: &CountryResourceInventory,
    change: &ScenarioCountryStructureChange,
    source: Option<&CanonicalScenarioCountry>,
    destination: Option<&CanonicalScenarioCountry>,
) -> Vec<AnimationVisualMigration> {
    if !matches!(change, ScenarioCountryStructureChange::Rename { .. }) {
        return Vec::new();
    }
    let (Some(source_key), Some(destination_key)) = (
        source.and_then(primary_resource_key),
        destination.and_then(primary_resource_key),
    ) else {
        return Vec::new();
    };
    if source_key == destination_key {
        return Vec::new();
    }
    let source_suffix = format!("_{source_key}_hd");
    let source_sets = animation_visual_sets(inventory, source_key);
    let destination_sets = animation_visual_sets(inventory, destination_key);
    source_sets
        .into_iter()
        .filter_map(|(source_stem, source_extensions)| {
            let prefix = source_stem.strip_suffix(&source_suffix)?;
            let target_stem = format!("{prefix}_{destination_key}_hd");
            Some(AnimationVisualMigration {
                target_extensions: destination_sets
                    .get(&target_stem)
                    .cloned()
                    .unwrap_or_default(),
                source_extensions,
                source_stem,
                target_stem,
            })
        })
        .collect()
}

fn animation_visual_sets(
    inventory: &CountryResourceInventory,
    resource_key: &str,
) -> BTreeMap<String, BTreeSet<String>> {
    let supported_extensions = animation_visual_extensions();
    inventory
        .army_visual_files_for(resource_key)
        .into_iter()
        .filter_map(|file_name| {
            let (stem, extension) = file_name.rsplit_once('.')?;
            let extension = extension.to_ascii_lowercase();
            supported_extensions
                .contains(&extension)
                .then(|| (stem.to_owned(), extension))
        })
        .fold(BTreeMap::new(), |mut sets, (stem, extension)| {
            sets.entry(stem).or_default().insert(extension);
            sets
        })
}

fn animation_visual_extensions() -> BTreeSet<String> {
    ["bin", "png", "xml"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn append_animation_visual_migration(
    migration: AnimationVisualMigration,
    impacts: &mut Vec<CountryReferenceImpact>,
) {
    let (disposition, details) = if !migration.source_complete() {
        (
            CountryReferenceDisposition::Blocked,
            "来源独立兵种动画不是完整的 XML/PNG/BIN 三件套，禁止迁移".into(),
        )
    } else if migration.target_incomplete() {
        (
            CountryReferenceDisposition::Blocked,
            "目标独立兵种动画仅存在部分文件，禁止覆盖或混合复用".into(),
        )
    } else if migration.target_complete() {
        (
            CountryReferenceDisposition::Reuse,
            "目标独立兵种动画三件套已存在，复用目标并保留来源".into(),
        )
    } else {
        (
            CountryReferenceDisposition::Create,
            "克隆 XML/PNG/BIN 三件套；PNG/BIN 保持原字节，XML 只更新纹理文件名".into(),
        )
    };
    impacts.push(impact(
        CountryReferenceLocation {
            kind: CountryReferenceKind::ArmyVisualFile,
            resource_id: "assets".into(),
            relative_path: "app/src/main/assets".into(),
            locator: migration.source_stem.clone(),
        },
        format!("{} -> {}", migration.source_stem, migration.target_stem),
        3,
        disposition,
        details,
    ));
}

fn event_binding_matches(binding: &CanonicalEventScenario, file_name: &str) -> bool {
    let stem = file_name.strip_suffix(".xml").unwrap_or(file_name);
    if ["file", "name", "key", "id"].iter().any(|name| {
        binding
            .attributes
            .get(*name)
            .is_some_and(|value| value == file_name || value == stem)
    }) {
        return true;
    }
    let Some((series, level)) = battle_series_level(file_name) else {
        return false;
    };
    binding.attributes.get("series").map(String::as_str) == Some(series)
        && binding.attributes.get("level").map(String::as_str) == Some(level)
}

fn battle_series_level(file_name: &str) -> Option<(&str, &str)> {
    let value = file_name.strip_prefix("battle_")?.strip_suffix(".xml")?;
    let split = value
        .char_indices()
        .find(|(_, character)| character.is_ascii_digit())?
        .0;
    let (series, level) = value.split_at(split);
    (!series.is_empty() && !level.is_empty() && level.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some((series, level))
}

fn primary_resource_key(country: &CanonicalScenarioCountry) -> Option<&str> {
    [&country.name, &country.id]
        .into_iter()
        .map(|value| value.trim())
        .find(|value| !value.is_empty())
}

struct CountryReferenceLocation {
    kind: CountryReferenceKind,
    resource_id: String,
    relative_path: String,
    locator: String,
}

fn impact(
    location: CountryReferenceLocation,
    value: String,
    count: u32,
    disposition: CountryReferenceDisposition,
    message: String,
) -> CountryReferenceImpact {
    let CountryReferenceLocation {
        kind,
        resource_id,
        relative_path,
        locator,
    } = location;
    CountryReferenceImpact {
        kind,
        resource_id,
        relative_path,
        locator,
        value,
        count,
        disposition,
        message,
    }
}

fn issue(
    level: IssueLevel,
    code: &str,
    message: impl Into<String>,
    field: &str,
) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        level,
        message: message.into(),
        message_key: None,
        message_params: Default::default(),
        field: Some(field.into()),
    }
}

fn unknown_country(country_id: &str) -> CommandError {
    CommandError::new(
        "UNKNOWN_COUNTRY",
        format!("场景中不存在国家 {country_id}"),
        false,
    )
    .field("change.countryId")
}

fn bounded_count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

