use std::collections::{BTreeMap, BTreeSet};

use domain::{
    CanonicalConstruction, CanonicalConstructionKind, CanonicalScenario,
    CanonicalScenarioArea, ChangeSet, CommandError,
    CommandResult, ProjectSummary, ScenarioAreaBatchOperation, ScenarioAreaEnableState,
    ValidationIssue,
};
use storage::{prepare_derived_working_copy_batch, write_atomic};

use super::{
    change_set, change_set_with_updates, encode_scenario_area_enable_states,
    encode_scenario_areas_state, increment_revision, load_verified_scenario_xml_inspection,
    normalize_scenario_area_for_xml, refresh_scenario_xml_contract, validate_import_id,
    validate_scenario_area,
    validate_scenario_id, ChangeSetUpdates, SemanticEdit, SemanticEditTarget, WorkspaceService,
};

const MAX_SCENARIO_AREA_BATCH_AREAS: usize = 50_000;

pub(super) struct ScenarioAreaBatchTransition {
    pub(super) area_ids: Vec<u32>,
    pub(super) before_areas: BTreeMap<u32, Option<CanonicalScenarioArea>>,
    pub(super) after_areas: BTreeMap<u32, Option<CanonicalScenarioArea>>,
    pub(super) xml_replacements: BTreeMap<u32, Option<CanonicalScenarioArea>>,
    pub(super) enable_updates: BTreeMap<u32, bool>,
    pub(super) after_scenario: CanonicalScenario,
    pub(super) after_area_enable: ScenarioAreaEnableState,
}

impl WorkspaceService {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_scenario_area_batch(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        mut operation: ScenarioAreaBatchOperation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        let imported = self.imported_scenarios.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                .field("importId")
        })?;
        if imported.scenario.id != scenario_id {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO",
                "场景 ID 与导入工作副本不一致",
                false,
            )
            .field("scenarioId"));
        }

        let verified =
            load_verified_scenario_xml_inspection(&imported.working_copy_path, &imported.contract)?;
        if verified.scenario != imported.scenario
            || verified.world_wrap_eligibility != imported.world_wrap_eligibility
            || verified.area_enable_state != imported.area_enable_state
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "全图地块操作基线与受控工作副本不一致",
                false,
            ));
        }
        let before_area_enable = verified.area_enable_state.clone().ok_or_else(|| {
            CommandError::new(
                "SCENARIO_AREA_BATCH_UNAVAILABLE",
                "场景缺少与地图地块数量一致的受控 areasenable 运行证据",
                false,
            )
        })?;
        let mut warnings = Vec::new();
        if let ScenarioAreaBatchOperation::PlaceArmies { placements } = &mut operation {
            if placements.is_empty() || placements.len() > MAX_SCENARIO_AREA_BATCH_AREAS {
                return Err(batch_error("部队笔划的地块数量无效"));
            }
            let map = self.scenario_map_for_army_capacity(&verified.scenario)?;
            let mut seen = BTreeSet::new();
            let mut skipped = BTreeSet::new();
            for placement in placements.iter() {
                let id = placement.area_id;
                if !seen.insert(id) { return Err(batch_error("同一部队笔划不能重复添加同一个地块")); }
                let area = verified.scenario.areas.get(&id)
                    .ok_or_else(|| batch_error(format!("地块 {id} 不存在")))?;
                let enabled = before_area_enable.enabled_areas.get(id as usize)
                    .ok_or_else(|| batch_error(format!("地块 {id} 不在启用表范围内")))?;
                let capacity = map.and_then(|map| map.areas.get(&id)).map_or(4, |area| area.unit_capacity) as usize;
                if !enabled || area.country_id.is_empty() || area.armies.len() >= capacity {
                    skipped.insert(id);
                }
            }
            if !skipped.is_empty() {
                placements.retain(|placement| !skipped.contains(&placement.area_id));
                warnings.push(ValidationIssue::info("SCENARIO_ARMY_BRUSH_TARGETS_SKIPPED",
                    format!("已按最新剧本状态跳过 {} 个驻军已满、未启用或无归属的地块：{}", skipped.len(),
                        skipped.iter().map(u32::to_string).collect::<Vec<_>>().join(","))));
            }
            if placements.is_empty() {
                return Ok(CommandResult { operation_id, revision: current.revision,
                    value: change_set(&current, Vec::new(), Vec::new()), warnings });
            }
        }
        let transition = build_scenario_area_batch_transition(
            &verified.scenario,
            &before_area_enable,
            &operation,
        )?;
        let gameplay = if matches!(operation, ScenarioAreaBatchOperation::ClearBuildings | ScenarioAreaBatchOperation::SetConstruction { .. } | ScenarioAreaBatchOperation::ClearObjects { buildings: true, .. }) {
            let replacement = self.managed_resources.get_typed::<crate::gameplay_rules::ImportedGameplayRules>(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID)
                .and_then(|resource| resource.project.scenarios.iter().find(|s| s.file == imported.scenario.file_name)).cloned();
            if let Some(mut replacement) = replacement {
                if let ScenarioAreaBatchOperation::SetConstruction { area_ids, .. } = &operation {
                    let targets = area_ids.iter().copied().filter(|&id|
                        before_area_enable.enabled_areas.get(id as usize) == Some(&true)
                    ).collect::<BTreeSet<_>>();
                    replacement.buildings.retain(|building| !targets.contains(&building.area_id));
                } else if let ScenarioAreaBatchOperation::ClearObjects { area_ids, .. } = &operation {
                    let targets = area_ids.iter().copied().collect::<BTreeSet<_>>();
                    replacement.buildings.retain(|building| !targets.contains(&building.area_id));
                } else {
                    replacement.buildings.clear();
                }
                self.prepare_scenario_gameplay_change(&imported.scenario.file_name, Some(replacement))?
            } else { None }
        } else { None };
        let target_mapping = crate::gameplay_rules::batch_army_target_mapping(&verified.scenario, &transition.after_scenario, &operation);
        let gameplay = self.prepare_army_target_change(&imported.scenario.file_name, &target_mapping, gameplay)?;
        if transition.area_ids.is_empty() && gameplay.is_none() {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings,
            });
        }
        for area in transition.after_areas.values().flatten() {
            validate_scenario_area(area)?;
        }
        self.validate_scenario_areas_armies_for_runtime(
            &verified.scenario, transition.after_areas.values().flatten(),
        )?;

        let scenario_file = (!transition.xml_replacements.is_empty())
            .then(|| {
                encode_scenario_areas_state(
                    &imported.working_copy_path,
                    &imported.contract,
                    &transition.xml_replacements,
                )
            })
            .transpose()?;
        let runtime_file = (!transition.enable_updates.is_empty())
            .then(|| {
                encode_scenario_area_enable_states(
                    &imported.working_copy_path,
                    &imported.contract.runtime_evidence,
                    &transition.enable_updates,
                )
            })
            .transpose()?;
        let next_revision = increment_revision(current.revision)?;
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(&import_id);
        let mut sources = vec![("scenario", imported.working_copy_path.as_path())];
        if let Some(change) = &gameplay { sources.push(("gameplay-rules", change.before.working_copy_path.as_path())); }
        let transaction = prepare_derived_working_copy_batch(&sources, &versions_root, &operation_id)?;
        let staging = transaction.staging_member("scenario")?;
        crate::gameplay_rules::stage_related_gameplay(&transaction, gameplay.as_ref())?;
        if let Some(file) = scenario_file {
            write_atomic(
                &staging.join(&file.relative_path),
                &file.bytes,
            )?;
        }
        if let Some(file) = runtime_file {
            write_atomic(
                &staging.join(&file.relative_path),
                &file.bytes,
            )?;
        }
        let after_contract =
            refresh_scenario_xml_contract(&staging, &imported.contract)?;
        let inspection =
            load_verified_scenario_xml_inspection(&staging, &after_contract)?;
        if inspection.scenario != transition.after_scenario
            || inspection.area_enable_state.as_ref() != Some(&transition.after_area_enable)
            || after_contract.file_name != imported.contract.file_name
            || after_contract.runtime_evidence.map_areas
                != imported.contract.runtime_evidence.map_areas
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本除目标批处理地块外发生了意外变化",
                false,
            ));
        }

        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let before_eligibility = imported.world_wrap_eligibility.clone();
        let committed = transaction.commit()?;
        let after_path = committed.member("scenario")?.to_path_buf();
        let related_gameplay = self.commit_related_gameplay(&committed, gameplay)?;
        let after_eligibility = inspection.world_wrap_eligibility.clone();
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioAreaBatch {
                related_gameplay,
                scenario_id: scenario_id.clone(),
                operation,
                area_ids: transition.area_ids.into_boxed_slice(),
                before_contract,
                after_contract: after_contract.clone(),
                before_areas: transition.before_areas,
                after_areas: transition.after_areas,
                before_area_enable: Box::new(before_area_enable),
                after_area_enable: Box::new(transition.after_area_enable),
                before_eligibility,
                after_eligibility: after_eligibility.clone(),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let (active_map_id, country_count, army_count) = {
            let imported = self.imported_scenarios.get_mut(&import_id).ok_or_else(|| {
                CommandError::internal("全图地块操作提交时场景注册信息意外丢失")
            })?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.scenario = inspection.scenario;
            imported.world_wrap_eligibility = after_eligibility;
            imported.area_enable_state = inspection.area_enable_state;
            (
                imported.scenario.map_id,
                imported.scenario.countries.len(),
                imported.scenario.army_count(),
            )
        };
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = scenario_id;
        next.active_map_id = active_map_id;
        next.country_count = country_count;
        next.army_count = army_count;
        self.summary = Some(next.clone());
        let changed_count = match &edit.target {
            SemanticEditTarget::ScenarioAreaBatch { area_ids, .. } => area_ids.len(),
            _ => unreachable!("全图地块操作必须生成对应语义编辑"),
        };
        warnings.push(ValidationIssue::info(
            "SCENARIO_AREA_BATCH_APPLIED",
            format!("全图地块操作已原子更新 {changed_count} 个地块"),
        ));
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    gameplay_rules_updates: edit.gameplay_rules_update(true),
                    scenario_area_updates: edit.scenario_area_update(true),
                    scenario_area_removals: edit.scenario_area_removal(true),
                    scenario_area_enable_updates: edit.scenario_area_enable_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings,
        })
    }
}

pub(super) fn build_scenario_area_batch_transition(
    scenario: &CanonicalScenario,
    before_area_enable: &ScenarioAreaEnableState,
    operation: &ScenarioAreaBatchOperation,
) -> Result<ScenarioAreaBatchTransition, CommandError> {
    let mut before_areas = BTreeMap::new();
    let mut after_areas = BTreeMap::new();
    let mut xml_replacements = BTreeMap::new();
    let mut enable_updates = BTreeMap::new();

    match operation {
        ScenarioAreaBatchOperation::ClearObjects { area_ids, armies, cities, buildings, installations } => {
            if area_ids.is_empty() || area_ids.len() > MAX_SCENARIO_AREA_BATCH_AREAS
                || !(*armies || *cities || *buildings || *installations) {
                return Err(batch_error("请选择有效的清除范围和对象").field("operation"));
            }
            for area_id in area_ids.iter().copied().collect::<BTreeSet<_>>() {
                if area_id >= before_area_enable.area_count
                    || before_area_enable.enabled_areas.get(area_id as usize).is_none() {
                    return Err(batch_error("清除目标超出受控地块范围").field("operation.areaIds"));
                }
                let Some(before) = scenario.areas.get(&area_id) else { continue; };
                let mut after = before.clone();
                if *armies { after.armies.clear(); }
                if *buildings || (*cities && after.construction.kind == CanonicalConstructionKind::City) {
                    after.construction = CanonicalConstruction { kind: CanonicalConstructionKind::None, level: 0 };
                }
                if *installations { after.installation = domain::CanonicalInstallation::None; }
                insert_area_transition(area_id, Some(before.clone()), Some(after),
                    &mut before_areas, &mut after_areas, &mut xml_replacements);
            }
        }
        ScenarioAreaBatchOperation::SetConstruction { area_ids, .. }
        | ScenarioAreaBatchOperation::SetInstallation { area_ids, .. } => {
            if area_ids.is_empty() || area_ids.len() > MAX_SCENARIO_AREA_BATCH_AREAS {
                return Err(batch_error("建筑笔划的地块数量无效").field("operation.areaIds"));
            }
            if let ScenarioAreaBatchOperation::SetConstruction { construction, .. } = operation {
                let valid = match construction.kind {
                    CanonicalConstructionKind::None => construction.level == 0,
                    CanonicalConstructionKind::City | CanonicalConstructionKind::Industry =>
                        construction.level > 0 && construction.level <= construction.kind.maximum_level(),
                    _ => false,
                };
                if !valid {
                    return Err(batch_error("请选择有效的城市或工厂等级").field("operation.construction"));
                }
            }
            if let ScenarioAreaBatchOperation::SetInstallation { installation, .. } = operation {
                if !matches!(installation, domain::CanonicalInstallation::Fort
                    | domain::CanonicalInstallation::Entrenchment | domain::CanonicalInstallation::Antiaircraft
                    | domain::CanonicalInstallation::None) {
                    return Err(batch_error("请选择要塞、战壕或防空炮").field("operation.installation"));
                }
            }
            for area_id in area_ids.iter().copied().collect::<BTreeSet<_>>() {
                let enabled = before_area_enable.enabled_areas.get(area_id as usize)
                    .filter(|_| area_id < before_area_enable.area_count)
                    .ok_or_else(|| batch_error("建筑目标超出受控地块范围").field("operation.areaIds"))?;
                if !enabled { continue; }
                let before = scenario.areas.get(&area_id).cloned();
                let mut after = before.clone().unwrap_or_else(|| CanonicalScenarioArea {
                    id: area_id,
                    country_id: String::new(),
                    construction: CanonicalConstruction { kind: CanonicalConstructionKind::None, level: 0 },
                    installation: domain::CanonicalInstallation::None,
                    armies: Vec::new(),
                });
                match operation {
                    ScenarioAreaBatchOperation::SetConstruction { construction, .. } => after.construction = construction.clone(),
                    ScenarioAreaBatchOperation::SetInstallation { installation, .. } => after.installation = *installation,
                    _ => unreachable!(),
                }
                insert_area_transition(area_id, before, Some(after),
                    &mut before_areas, &mut after_areas, &mut xml_replacements);
            }
        }
        ScenarioAreaBatchOperation::PlaceArmies { placements } => {
            if placements.is_empty() || placements.len() > MAX_SCENARIO_AREA_BATCH_AREAS {
                return Err(batch_error("部队笔划的地块数量无效"));
            }
            for placement in placements {
                let area_id = placement.area_id;
                if before_areas.contains_key(&area_id) {
                    return Err(batch_error("同一部队笔划不能重复添加同一个地块"));
                }
                let area = scenario.areas.get(&area_id)
                    .ok_or_else(|| batch_error(format!("地块 {area_id} 不存在")))?;
                if area.country_id.is_empty()
                    || before_area_enable.enabled_areas.get(area_id as usize) != Some(&true) {
                    return Err(batch_error(format!("地块 {area_id} 必须启用并有所属国家")));
                }
                let mut after = area.clone();
                after.armies.push(super::event_materialization::scenario_army_from_draft(
                    area_id, after.armies.len(), placement.army.clone(), BTreeMap::new(),
                    scenario.stable_army_ids,
                )?);
                insert_area_transition(area_id, Some(area.clone()), Some(after),
                    &mut before_areas, &mut after_areas, &mut xml_replacements);
            }
        }
        ScenarioAreaBatchOperation::MoveArmy {
            source_area_id,
            target_area_id,
            ..
        } | ScenarioAreaBatchOperation::MoveArmies {
            source_area_id,
            target_area_id,
            ..
        } => {
            if source_area_id == target_area_id {
                return Err(batch_error("兵模移动的源地块与目标地块不能相同"));
            }
            let source = scenario.areas.get(source_area_id).cloned().ok_or_else(|| {
                batch_error(format!("兵模源地块 {source_area_id} 不存在"))
                    .field("operation.sourceAreaId")
            })?;
            let target = scenario.areas.get(target_area_id).cloned().ok_or_else(|| {
                batch_error(format!("兵模目标地块 {target_area_id} 不存在"))
                    .field("operation.targetAreaId")
            })?;
            if source.country_id.is_empty() || target.country_id.is_empty() {
                return Err(batch_error("兵模只能移动到有国家归属的地块")
                    .field("operation.targetAreaId"));
            }
            let indices: BTreeSet<usize> = match operation {
                ScenarioAreaBatchOperation::MoveArmy { source_army_index, .. } => {
                    let index = *source_army_index as usize;
                    if index >= source.armies.len() { return Err(batch_error("待移动兵模已经失效")); }
                    BTreeSet::from([index])
                }
                ScenarioAreaBatchOperation::MoveArmies { source_army_instance_ids, .. } => {
                    if source_army_instance_ids.is_empty() || source_army_instance_ids.len() > source.armies.len() {
                        return Err(batch_error("请选择当前源地块中需要移动的兵模"));
                    }
                    let mut indices = BTreeSet::new();
                    for id in source_army_instance_ids {
                        let index = source.armies.iter().position(|army| &army.instance_id == id)
                            .ok_or_else(|| batch_error("待移动兵模已发生变化，请重新选择"))?;
                        if !indices.insert(index) { return Err(batch_error("移动兵模列表包含重复目标")); }
                    }
                    indices
                }
                _ => unreachable!(),
            };
            let mut source_after = source.clone();
            let mut target_after = target.clone();
            source_after.armies = source.armies.iter().enumerate()
                .filter(|(index, _)| !indices.contains(index)).map(|(_, army)| army.clone()).collect();
            target_after.armies.extend(source.armies.iter().enumerate()
                .filter(|(index, _)| indices.contains(index)).map(|(_, army)| army.clone()));
            reindex_area_armies(&mut source_after, scenario.stable_army_ids);
            reindex_area_armies(&mut target_after, scenario.stable_army_ids);
            insert_area_transition(
                source.id,
                Some(source),
                Some(source_after),
                &mut before_areas,
                &mut after_areas,
                &mut xml_replacements,
            );
            insert_area_transition(
                target.id,
                Some(target),
                Some(target_after),
                &mut before_areas,
                &mut after_areas,
                &mut xml_replacements,
            );
        }
        ScenarioAreaBatchOperation::ClearArmies => {
            for area in scenario.areas.values().filter(|area| !area.armies.is_empty()) {
                let mut after = area.clone();
                after.armies.clear();
                insert_area_transition(
                    area.id,
                    Some(area.clone()),
                    Some(after),
                    &mut before_areas,
                    &mut after_areas,
                    &mut xml_replacements,
                );
            }
        }
        ScenarioAreaBatchOperation::ClearBuildings => {
            for area in scenario.areas.values().filter(|area| {
                area.construction.kind != CanonicalConstructionKind::None
                    || area.construction.level != 0
            }) {
                let mut after = area.clone();
                after.construction = CanonicalConstruction {
                    kind: CanonicalConstructionKind::None,
                    level: 0,
                };
                insert_area_transition(
                    area.id,
                    Some(area.clone()),
                    Some(after),
                    &mut before_areas,
                    &mut after_areas,
                    &mut xml_replacements,
                );
            }
        }
        ScenarioAreaBatchOperation::ClearInstallations => {
            for area in scenario
                .areas
                .values()
                .filter(|area| area.installation != domain::CanonicalInstallation::None)
            {
                let mut after = area.clone();
                after.installation = domain::CanonicalInstallation::None;
                insert_area_transition(
                    area.id,
                    Some(area.clone()),
                    Some(after),
                    &mut before_areas,
                    &mut after_areas,
                    &mut xml_replacements,
                );
            }
        }
        ScenarioAreaBatchOperation::SetEnabled { enabled, area_ids } => {
            let targets = if let Some(ids) = area_ids {
                if ids.is_empty() || ids.len() > MAX_SCENARIO_AREA_BATCH_AREAS {
                    return Err(batch_error("批量开放或关闭的地块数量无效")
                        .field("operation.areaIds"));
                }
                if ids.iter().any(|&id| {
                    id >= before_area_enable.area_count
                        || before_area_enable.enabled_areas.get(id as usize).is_none()
                }) {
                    return Err(batch_error("目标地块不在受控地块启用表的有效范围内")
                        .field("operation.areaIds"));
                }
                Some(ids.iter().copied().collect::<std::collections::BTreeSet<_>>())
            } else {
                None
            };
            for (index, current) in before_area_enable.enabled_areas.iter().copied().enumerate() {
                if current == *enabled {
                    continue;
                }
                let area_id = u32::try_from(index)
                    .map_err(|_| batch_error("地块启用表索引超出 u32 范围"))?;
                if targets.as_ref().is_some_and(|ids| !ids.contains(&area_id)) {
                    continue;
                }
                let area = scenario.areas.get(&area_id).cloned();
                before_areas.insert(area_id, area.clone());
                after_areas.insert(area_id, area);
                enable_updates.insert(area_id, *enabled);
            }
        }
        ScenarioAreaBatchOperation::ClearOwnership => {
            if scenario.areas.values().any(|area| !area.armies.is_empty()) {
                return Err(batch_error(
                    "仍有驻军的场景不能清空地块归属；请先执行全图移除部队",
                ));
            }
            for area in scenario.areas.values().filter(|area| !area.country_id.is_empty()) {
                let mut after = area.clone();
                after.country_id.clear();
                insert_area_transition(
                    area.id,
                    Some(area.clone()),
                    Some(after),
                    &mut before_areas,
                    &mut after_areas,
                    &mut xml_replacements,
                );
            }
        }
    }

    let area_ids = before_areas.keys().copied().collect::<Vec<_>>();
    if area_ids.len() > MAX_SCENARIO_AREA_BATCH_AREAS {
        return Err(batch_error(format!(
            "单次全图操作不能超过 {MAX_SCENARIO_AREA_BATCH_AREAS} 个地块",
        )));
    }
    let mut after_scenario = scenario.clone();
    for (&area_id, replacement) in &xml_replacements {
        match replacement {
            Some(area) => {
                after_scenario.areas.insert(area_id, area.clone());
            }
            None => {
                after_scenario.areas.remove(&area_id);
            }
        }
    }
    let mut after_area_enable = before_area_enable.clone();
    for (&area_id, &enabled) in &enable_updates {
        let slot = after_area_enable
            .enabled_areas
            .get_mut(area_id as usize)
            .ok_or_else(|| batch_error("目标地块超出地块启用表范围"))?;
        *slot = enabled;
    }
    after_area_enable.enabled_area_count = after_area_enable
        .enabled_areas
        .iter()
        .filter(|enabled| **enabled)
        .count()
        .try_into()
        .map_err(|_| batch_error("地块启用数量超出 u32 范围"))?;

    Ok(ScenarioAreaBatchTransition {
        area_ids,
        before_areas,
        after_areas,
        xml_replacements,
        enable_updates,
        after_scenario,
        after_area_enable,
    })
}

fn reindex_area_armies(area: &mut CanonicalScenarioArea, stable_army_ids: bool) {
    for (index, army) in area.armies.iter_mut().enumerate() {
        if stable_army_ids { army.source_attributes.insert("editorInstanceId".into(), army.instance_id.clone()); }
        else { army.instance_id = format!("area:{}:army:{index}", area.id); }
    }
}

fn insert_area_transition(
    area_id: u32,
    before: Option<CanonicalScenarioArea>,
    mut after: Option<CanonicalScenarioArea>,
    before_areas: &mut BTreeMap<u32, Option<CanonicalScenarioArea>>,
    after_areas: &mut BTreeMap<u32, Option<CanonicalScenarioArea>>,
    xml_replacements: &mut BTreeMap<u32, Option<CanonicalScenarioArea>>,
) {
    if before == after {
        return;
    }
    if let Some(area) = &mut after {
        normalize_scenario_area_for_xml(area);
    }
    before_areas.insert(area_id, before);
    after_areas.insert(area_id, after.clone());
    xml_replacements.insert(area_id, after);
}

fn batch_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_SCENARIO_AREA_BATCH", message, false)
}
