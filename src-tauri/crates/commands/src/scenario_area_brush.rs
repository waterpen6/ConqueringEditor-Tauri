use std::collections::BTreeMap;

use domain::{
    CanonicalConstruction, CanonicalConstructionKind, CanonicalInstallation,
    CanonicalScenarioArea, ChangeSet, CommandError, CommandResult, ProjectSummary,
    ValidationIssue, MAX_NATIVE_AREA_COUNT,
};
use storage::{prepare_derived_working_copy, write_atomic};

use super::{
    change_set, change_set_with_updates, encode_scenario_area_enable_states,
    encode_scenario_areas_state, increment_revision, load_verified_scenario_xml_inspection,
    normalize_scenario_area_for_xml, refresh_scenario_xml_contract, validate_import_id,
    validate_scenario_id, ChangeSetUpdates, SemanticEdit, SemanticEditTarget, WorkspaceService,
};

const MAX_SCENARIO_AREA_BRUSH_AREAS: usize = MAX_NATIVE_AREA_COUNT as usize;
const NEUTRAL_TARGET: &str = "__neutral__";
const CLOSED_TARGET: &str = "__closed__";

impl WorkspaceService {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_scenario_areas(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        area_ids: Vec<u32>,
        country_id: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        validate_brush_area_ids(&area_ids)?;
        if country_id.is_empty() {
            return Err(CommandError::new(
                "INVALID_SCENARIO_AREA_BRUSH",
                "快速填色必须指定目标国家",
                false,
            )
            .field("countryId"));
        }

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
        let special_target = matches!(country_id.as_str(), NEUTRAL_TARGET | CLOSED_TARGET);
        if !special_target
            && !imported
            .scenario
            .countries
            .iter()
            .any(|country| country.id == country_id)
        {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO_COUNTRY",
                format!("场景中不存在国家 {country_id}"),
                false,
            )
            .field("countryId"));
        }

        let verified =
            load_verified_scenario_xml_inspection(&imported.working_copy_path, &imported.contract)?;
        if verified.scenario != imported.scenario
            || verified.world_wrap_eligibility != imported.world_wrap_eligibility
            || verified.area_enable_state != imported.area_enable_state
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "场景快速填色基线与受控工作副本不一致",
                false,
            ));
        }
        let before_area_enable = verified.area_enable_state.clone().ok_or_else(|| {
            CommandError::new(
                "SCENARIO_AREA_BRUSH_UNAVAILABLE",
                "场景缺少与地图地块数量一致的受控 areasenable 运行证据",
                false,
            )
        })?;

        let mut before_areas = BTreeMap::new();
        let mut after_areas = BTreeMap::new();
        let mut xml_replacements = BTreeMap::new();
        let mut enable_updates = BTreeMap::new();
        let mut changed_area_ids = Vec::new();
        for &area_id in &area_ids {
            let enabled = before_area_enable.is_enabled(area_id).ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_SCENARIO_AREA",
                    format!(
                        "地块 {area_id} 超出地块启用表 0..{} 的有效范围",
                        before_area_enable.area_count - 1
                    ),
                    false,
                )
                .field("areaIds")
            })?;
            let before = verified.scenario.areas.get(&area_id).cloned();
            let after = if country_id == CLOSED_TARGET {
                before.clone()
            } else {
                let mut area = before
                    .clone()
                    .unwrap_or_else(|| empty_scenario_area(area_id));
                if country_id == NEUTRAL_TARGET {
                    if !area.armies.is_empty() {
                        return Err(CommandError::new(
                            "SCENARIO_AREA_BRUSH_OCCUPIED",
                            format!("地块 {area_id} 存在兵模，不能直接改为中立；请先移动或删除兵模"),
                            false,
                        )
                        .field("areaIds"));
                    }
                    area.country_id.clear();
                } else {
                    area.country_id.clone_from(&country_id);
                }
                (!scenario_area_is_empty(&area)).then_some(area)
            };
            let area_changed = before != after;
            if area_changed {
                xml_replacements.insert(area_id, after.clone());
            }
            let target_enabled = country_id != CLOSED_TARGET;
            if enabled != target_enabled {
                enable_updates.insert(area_id, target_enabled);
            }
            if area_changed || enable_updates.contains_key(&area_id) {
                before_areas.insert(area_id, before);
                after_areas.insert(area_id, after);
                changed_area_ids.push(area_id);
            }
        }

        if changed_area_ids.is_empty() {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        for (&area_id, replacement) in &mut xml_replacements {
            if let Some(area) = replacement {
                normalize_scenario_area_for_xml(area);
            }
            after_areas.insert(area_id, replacement.clone());
        }
        let mut expected_scenario = verified.scenario.clone();
        for (&area_id, replacement) in &xml_replacements {
            if let Some(area) = replacement {
                expected_scenario.areas.insert(area_id, area.clone());
            } else {
                expected_scenario.areas.remove(&area_id);
            }
        }
        let mut after_area_enable = before_area_enable.clone();
        for (&area_id, &enabled) in &enable_updates {
            after_area_enable.enabled_areas[area_id as usize] = enabled;
        }
        after_area_enable.enabled_area_count = after_area_enable
            .enabled_areas
            .iter()
            .filter(|enabled| **enabled)
            .count()
            .try_into()
            .map_err(|_| CommandError::internal("地块启用数量超出 u32 范围"))?;

        let scenario_file = (!xml_replacements.is_empty())
            .then(|| {
                encode_scenario_areas_state(
                    &imported.working_copy_path,
                    &imported.contract,
                    &xml_replacements,
                )
            })
            .transpose()?;
        let runtime_file = (!enable_updates.is_empty())
            .then(|| {
                encode_scenario_area_enable_states(
                    &imported.working_copy_path,
                    &imported.contract.runtime_evidence,
                    &enable_updates,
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
        let transaction = prepare_derived_working_copy(
            &imported.working_copy_path,
            &versions_root,
            &operation_id,
        )?;
        if let Some(file) = scenario_file {
            write_atomic(
                &transaction.staging_root().join(&file.relative_path),
                &file.bytes,
            )?;
        }
        if let Some(file) = runtime_file {
            write_atomic(
                &transaction.staging_root().join(&file.relative_path),
                &file.bytes,
            )?;
        }
        let after_contract =
            refresh_scenario_xml_contract(transaction.staging_root(), &imported.contract)?;
        let inspection =
            load_verified_scenario_xml_inspection(transaction.staging_root(), &after_contract)?;
        if inspection.scenario != expected_scenario
            || inspection.area_enable_state.as_ref() != Some(&after_area_enable)
            || after_contract.file_name != imported.contract.file_name
            || after_contract.runtime_evidence.map_areas
                != imported.contract.runtime_evidence.map_areas
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本除目标地块归属与启用字节外发生了意外变化",
                false,
            ));
        }

        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let before_eligibility = imported.world_wrap_eligibility.clone();
        let after_path = transaction.commit()?;
        let after_eligibility = inspection.world_wrap_eligibility.clone();
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioAreaBrush {
                scenario_id: scenario_id.clone(),
                country_id,
                area_ids: changed_area_ids.into_boxed_slice(),
                before_contract,
                after_contract: after_contract.clone(),
                before_areas,
                after_areas,
                before_area_enable: Box::new(before_area_enable),
                after_area_enable: Box::new(after_area_enable),
                before_eligibility,
                after_eligibility: after_eligibility.clone(),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let (active_map_id, country_count, army_count) = {
            let imported = self
                .imported_scenarios
                .get_mut(&import_id)
                .ok_or_else(|| CommandError::internal("快速填色提交时场景注册信息意外丢失"))?;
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
            SemanticEditTarget::ScenarioAreaBrush { area_ids, .. } => area_ids.len(),
            _ => unreachable!("快速填色必须生成对应语义编辑"),
        };
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    scenario_area_updates: edit.scenario_area_update(true),
                    scenario_area_removals: edit.scenario_area_removal(true),
                    scenario_area_enable_updates: edit.scenario_area_enable_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_AREA_BRUSH_APPLIED",
                format!(
                    "一次快速填色笔划已原子更新 {changed_count} 个地块；场景对象、未知 XML 扩展与其它运行证据保持不变"
                ),
            )],
        })
    }
}

fn validate_brush_area_ids(area_ids: &[u32]) -> Result<(), CommandError> {
    if area_ids.is_empty() || area_ids.len() > MAX_SCENARIO_AREA_BRUSH_AREAS {
        return Err(CommandError::new(
            "INVALID_SCENARIO_AREA_BRUSH",
            format!(
                "快速填色地块数量必须在 1 到 {MAX_SCENARIO_AREA_BRUSH_AREAS} 之间"
            ),
            false,
        )
        .field("areaIds"));
    }
    if area_ids.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(CommandError::new(
            "INVALID_SCENARIO_AREA_BRUSH",
            "快速填色地块 ID 必须严格递增且不能重复",
            false,
        )
        .field("areaIds"));
    }
    Ok(())
}

fn empty_scenario_area(area_id: u32) -> CanonicalScenarioArea {
    CanonicalScenarioArea {
        id: area_id,
        country_id: String::new(),
        construction: CanonicalConstruction {
            kind: CanonicalConstructionKind::None,
            level: 0,
        },
        installation: CanonicalInstallation::None,
        armies: Vec::new(),
    }
}

fn scenario_area_is_empty(area: &CanonicalScenarioArea) -> bool {
    area.country_id.is_empty()
        && area.construction.kind == CanonicalConstructionKind::None
        && area.installation == CanonicalInstallation::None
        && area.armies.is_empty()
}
