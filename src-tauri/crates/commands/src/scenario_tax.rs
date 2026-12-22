use domain::{
    CanonicalScenarioTaxMode, CanonicalScenarioTaxRules, ChangeSet, CommandError, CommandResult,
    ProjectSummary, ScenarioTaxUpdate, ValidationIssue,
};
use storage::{prepare_derived_working_copy, write_atomic};

use super::{
    change_set, change_set_with_updates, encode_scenario_tax_state, increment_revision,
    load_verified_scenario_xml_inspection, refresh_scenario_xml_contract, validate_import_id,
    validate_scenario_id, validate_scenario_tax_rules, ChangeSetUpdates, SemanticEdit,
    SemanticEditTarget, WorkspaceService,
};

impl WorkspaceService {
    pub(super) fn set_scenario_tax_rules(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        tax_rules: CanonicalScenarioTaxRules,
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
        if tax_rules.mode == CanonicalScenarioTaxMode::Shared
            && !tax_rules.overrides.is_empty()
        {
            return Err(CommandError::new(
                "INVALID_SCENARIO_TAX",
                "共享税收模式不能保留场景覆盖；请先清空 taxRules.overrides",
                false,
            )
            .field("taxRules.overrides"));
        }
        for (&area_id, target) in &tax_rules.overrides {
            let source = imported.scenario.tax_rules.overrides.get(&area_id);
            let target_is_empty = target.area_type.is_none()
                && target.tax.is_none()
                && target.industry.is_none()
                && target.source_attributes.is_empty();
            let source_is_empty = source.is_some_and(|source| {
                source.area_type.is_none()
                    && source.tax.is_none()
                    && source.industry.is_none()
                    && source.source_attributes.is_empty()
            });
            if target_is_empty && !source_is_empty {
                return Err(CommandError::new(
                    "SCENARIO_TAX_EMPTY_OVERRIDE",
                    format!(
                        "场景税收覆盖地块 {area_id} 没有任何有效字段；请删除该覆盖或至少设置一个字段"
                    ),
                    false,
                )
                .field(format!("taxRules.overrides.{area_id}")));
            }
            let source_attributes_changed = source
                .is_some_and(|source| source.source_attributes != target.source_attributes);
            let source_attributes_injected =
                source.is_none() && !target.source_attributes.is_empty();
            if source_attributes_changed || source_attributes_injected {
                return Err(CommandError::new(
                    "SCENARIO_TAX_EXTENSION_READ_ONLY",
                    format!(
                        "场景税收覆盖地块 {area_id} 的未知 XML 属性只允许原样保留，不能由编辑命令修改"
                    ),
                    false,
                )
                .field(format!(
                    "taxRules.overrides.{area_id}.sourceAttributes"
                )));
            }
        }
        let area_count = imported.world_wrap_eligibility.area_count;
        validate_scenario_tax_rules(&tax_rules, area_count)?;
        let verified =
            load_verified_scenario_xml_inspection(&imported.working_copy_path, &imported.contract)?;
        if verified.scenario != imported.scenario
            || verified.world_wrap_eligibility != imported.world_wrap_eligibility
            || verified.area_enable_state != imported.area_enable_state
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "场景税收规则或运行证据与受控工作副本不一致",
                false,
            ));
        }
        let before = imported.scenario.tax_rules.clone();
        if before == tax_rules {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }
        if tax_rules.mode == CanonicalScenarioTaxMode::Independent && area_count.is_none() {
            return Err(CommandError::new(
                "SCENARIO_TAX_MAP_EVIDENCE_UNAVAILABLE",
                "缺少锁定的地图地块数量证据，不能启用或修改场景独立收入",
                false,
            )
            .field("taxRules"));
        }

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_scenario_tax_state(
            &imported.working_copy_path,
            &imported.contract,
            &tax_rules,
            area_count,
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
        let mut expected = imported.scenario.clone();
        expected.tax_rules.clone_from(&tax_rules);
        if inspection.scenario != expected
            || inspection.world_wrap_eligibility != imported.world_wrap_eligibility
            || inspection.area_enable_state != imported.area_enable_state
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本除税收模式与 tax 列表外发生了意外变化",
                false,
            ));
        }

        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioTax {
                scenario_id: scenario_id.clone(),
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before),
                after: Box::new(tax_rules.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("税收规则提交时场景注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.scenario = inspection.scenario;
        imported.world_wrap_eligibility = inspection.world_wrap_eligibility;
        imported.area_enable_state = inspection.area_enable_state;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = scenario_id.clone();
        self.summary = Some(next.clone());
        let mode = tax_rules.mode;
        let override_count = tax_rules.overrides.len();
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    scenario_tax_updates: vec![ScenarioTaxUpdate {
                        import_id,
                        scenario_id,
                        tax_rules,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_TAX_UPDATED",
                if mode == CanonicalScenarioTaxMode::Independent {
                    format!(
                        "场景已使用独立税收，共 {override_count} 个稀疏覆盖；共享 areatax 文件保持不变"
                    )
                } else {
                    "场景已恢复共享税收；taxMode 与 tax 列表已移除，共享 areatax 文件保持不变"
                        .into()
                },
            )],
        })
    }
}
