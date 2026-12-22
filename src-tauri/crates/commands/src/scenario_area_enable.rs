use domain::{
    ChangeSet, CommandError, CommandResult, ProjectSummary, ScenarioAreaEnableUpdate,
    ValidationIssue,
};
use storage::{prepare_derived_working_copy, write_atomic};

use super::{
    change_set, change_set_with_updates, encode_scenario_area_enable_state, increment_revision,
    load_verified_scenario_xml_inspection, refresh_scenario_xml_contract, validate_import_id,
    validate_scenario_id, ChangeSetUpdates, SemanticEdit, SemanticEditTarget, WorkspaceService,
};

impl WorkspaceService {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_scenario_area_enabled(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        area_id: u32,
        enabled: bool,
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
                "场景地块启用状态与受控工作副本不一致",
                false,
            ));
        }
        let before = verified.area_enable_state.ok_or_else(|| {
            CommandError::new(
                "SCENARIO_AREA_ENABLE_UNAVAILABLE",
                "场景缺少与地图地块数量一致的受控 areasenable 运行证据",
                false,
            )
        })?;
        let before_enabled = before.is_enabled(area_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_SCENARIO_AREA",
                format!(
                    "地块 {area_id} 超出地块启用表 0..{} 的有效范围",
                    before.area_count - 1
                ),
                false,
            )
            .field("areaId")
        })?;
        if before_enabled == enabled {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_scenario_area_enable_state(
            &imported.working_copy_path,
            &imported.contract.runtime_evidence,
            area_id,
            enabled,
        )?;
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
        write_atomic(
            &transaction.staging_root().join(&state_file.relative_path),
            &state_file.bytes,
        )?;
        let after_contract =
            refresh_scenario_xml_contract(transaction.staging_root(), &imported.contract)?;
        let inspection =
            load_verified_scenario_xml_inspection(transaction.staging_root(), &after_contract)?;
        let mut expected_after = before.clone();
        expected_after.enabled_areas[area_id as usize] = enabled;
        expected_after.enabled_area_count = if enabled {
            expected_after.enabled_area_count + 1
        } else {
            expected_after.enabled_area_count - 1
        };
        if inspection.scenario != imported.scenario
            || after_contract.file_name != imported.contract.file_name
            || after_contract.sha256 != imported.contract.sha256
            || after_contract.runtime_evidence.map_areas
                != imported.contract.runtime_evidence.map_areas
            || inspection.area_enable_state.as_ref() != Some(&expected_after)
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本除目标地块启用字节外发生了意外变化",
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
            target: SemanticEditTarget::ScenarioAreaEnable {
                scenario_id: scenario_id.clone(),
                area_id,
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before),
                after: Box::new(expected_after.clone()),
                before_eligibility,
                after_eligibility: after_eligibility.clone(),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("地块启用状态提交时注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.scenario = inspection.scenario;
        imported.world_wrap_eligibility = after_eligibility.clone();
        imported.area_enable_state = Some(expected_after.clone());
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = scenario_id.clone();
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    scenario_area_enable_updates: vec![ScenarioAreaEnableUpdate {
                        import_id,
                        scenario_id,
                        area_id,
                        enabled,
                        enabled_area_count: expected_after.enabled_area_count,
                        eligibility: after_eligibility,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_AREA_ENABLE_UPDATED",
                if enabled {
                    "目标地块已开放；场景 XML、其它运行证据与地块内容保持不变"
                } else {
                    "目标地块已关闭；场景 XML、其它运行证据与地块内容保持不变"
                },
            )],
        })
    }
}
