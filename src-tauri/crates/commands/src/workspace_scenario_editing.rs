use super::*;

pub(crate) struct ScenarioMaintenanceMutationRequest {
    pub(crate) import_id: String,
    pub(crate) scenario_id: String,
    pub(crate) maintenance: CanonicalScenarioMaintenanceRules,
    pub(crate) inherit_money: bool,
    pub(crate) inherit_industry: bool,
}

impl WorkspaceService {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn commit_scenario_area_edit(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        before: CanonicalScenarioArea,
        after: CanonicalScenarioArea,
        warning: ValidationIssue,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let gameplay = if before.construction != after.construction {
            self.prepare_building_selection(&import_id, before.id, &domain::ScenarioResourceBuildingSelection { building: String::new(), level: 0 })?
        } else { None };
        self.commit_scenario_area_edit_with_gameplay(operation_id, current, import_id, scenario_id, before, after, warning, gameplay)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn commit_scenario_area_edit_with_gameplay(
        &mut self, operation_id: String, current: ProjectSummary, import_id: String, scenario_id: String,
        before: CanonicalScenarioArea, after: CanonicalScenarioArea, warning: ValidationIssue,
        gameplay: Option<crate::gameplay_rules::RelatedGameplayEdit>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        if before.id != after.id {
            return Err(CommandError::internal(
                "场景地块事务不能在一次编辑中改变地块 ID",
            ));
        }
        let area_id = before.id;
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
        if imported.scenario.areas.get(&before.id) != Some(&before) {
            return Err(CommandError::new(
                "STALE_SCENARIO_AREA",
                "场景地块已在操作执行前发生变化，请刷新后重试",
                true,
            )
            .field("areaId"));
        }
        validate_scenario_area(&after)?;
        if after == before && gameplay.is_none() {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let state_file =
            encode_scenario_area_state(&imported.working_copy_path, &imported.contract, &after)?;
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(&import_id);
        let mut sources = vec![("scenario", imported.working_copy_path.as_path())];
        if let Some(change) = &gameplay { sources.push(("gameplay-rules", change.before.working_copy_path.as_path())); }
        let transaction = storage::prepare_derived_working_copy_batch(&sources, &versions_root, &operation_id)?;
        let staging = transaction.staging_member("scenario")?;
        crate::gameplay_rules::stage_related_gameplay(&transaction, gameplay.as_ref())?;
        write_atomic(
            &staging.join(&state_file.relative_path),
            &state_file.bytes,
        )?;
        let after_contract =
            refresh_scenario_xml_contract(&staging, &imported.contract)?;
        let scenario = load_scenario_xml_working_copy(&staging, &after_contract)?;
        let after = scenario.areas.get(&area_id).cloned().ok_or_else(|| {
            CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本缺少目标地块",
                false,
            )
        })?;
        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let committed = transaction.commit()?;
        let after_path = committed.member("scenario")?.to_path_buf();
        let related_gameplay = self.commit_related_gameplay(&committed, gameplay)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioArea {
                related_gameplay,
                scenario_id: scenario_id.clone(),
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before),
                after: Box::new(after.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let (active_map_id, country_count, army_count) = {
            let imported = self
                .imported_scenarios
                .get_mut(&import_id)
                .ok_or_else(|| CommandError::internal("场景提交时工作副本注册信息意外丢失"))?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.scenario = scenario;
            (
                imported.scenario.map_id,
                imported.scenario.countries.len(),
                imported.scenario.army_count(),
            )
        };
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = scenario_id.clone();
        next.active_map_id = active_map_id;
        next.country_count = country_count;
        next.army_count = army_count;
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates { gameplay_rules_updates: edit.gameplay_rules_update(true), scenario_area_updates: vec![ScenarioAreaUpdate {
                    import_id,
                    scenario_id,
                    area: after,
                }], ..Default::default() },
            ),
            warnings: vec![warning],
        })
    }

    pub(super) fn replace_scenario_dialogues(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        dialogues: Vec<CanonicalBattleDialogue>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        validate_battle_dialogues(&dialogues)?;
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
        let before = imported.scenario.dialogues.clone();
        if dialogues == before {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_scenario_dialogues_state(
            &imported.working_copy_path,
            &imported.contract,
            &dialogues,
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
        let scenario = load_scenario_xml_working_copy(transaction.staging_root(), &after_contract)?;
        if scenario.dialogues != dialogues {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本的对话与目标状态不一致",
                false,
            ));
        }
        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioDialogues {
                scenario_id: scenario_id.clone(),
                before_contract,
                after_contract: after_contract.clone(),
                before: before.into_boxed_slice(),
                after: dialogues.clone().into_boxed_slice(),
                related_string_tables: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("对话提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.scenario = scenario;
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
                    scenario_dialogue_updates: vec![ScenarioDialogueUpdate {
                        import_id,
                        scenario_id,
                        dialogues,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_DIALOGUES_UPDATED",
                "场景对话已更新；国家、地块、其他列表和 dialogue 列表外的 XML 扩展保持不变",
            )],
        })
    }

    pub(super) fn replace_scenario_diplomacy(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        diplomacy: Option<CanonicalDiplomacyRules>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        validate_scenario_diplomacy(diplomacy.as_ref())?;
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
        let before = imported.scenario.diplomacy.clone();
        if diplomacy == before {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_scenario_diplomacy_state(
            &imported.working_copy_path,
            &imported.contract,
            diplomacy.as_ref(),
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
        let scenario = load_scenario_xml_working_copy(transaction.staging_root(), &after_contract)?;
        if scenario.diplomacy != diplomacy {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本的外交规则与目标状态不一致",
                false,
            ));
        }
        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioDiplomacy {
                scenario_id: scenario_id.clone(),
                before_contract,
                after_contract: after_contract.clone(),
                before: before.map(Box::new),
                after: diplomacy.clone().map(Box::new),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("外交提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.scenario = scenario;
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
                    scenario_diplomacy_updates: vec![ScenarioDiplomacyUpdate {
                        import_id,
                        scenario_id,
                        diplomacy,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_DIPLOMACY_UPDATED",
                "外交规则已更新；国家、地块、对话、其他列表和 diplomacy 列表外的 XML 扩展保持不变",
            )],
        })
    }

    pub(super) fn set_scenario_maintenance(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        update: ScenarioMaintenanceMutationRequest,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let ScenarioMaintenanceMutationRequest {
            import_id,
            scenario_id,
            mut maintenance,
            inherit_money,
            inherit_industry,
        } = update;
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        if inherit_money {
            maintenance.money_enabled = false;
            maintenance.money_rate = 10;
        }
        if inherit_industry {
            maintenance.industry_enabled = false;
            maintenance.industry_rate = 10;
        }
        validate_scenario_maintenance(&maintenance)?;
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
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "场景维护费规则或运行证据与受控工作副本不一致",
                false,
            ));
        }
        let before = imported.scenario.maintenance.clone();
        let before_inheritance = imported.scenario.rule_inheritance;
        let after_inheritance = CanonicalScenarioRuleInheritance {
            maintenance_money: inherit_money,
            maintenance_industry: inherit_industry,
            ..before_inheritance
        };
        if before == maintenance && before_inheritance == after_inheritance {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_scenario_maintenance_state(
            &imported.working_copy_path,
            &imported.contract,
            &maintenance,
            after_inheritance,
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
        if inspection.scenario.maintenance != maintenance
            || inspection.scenario.rule_inheritance != after_inheritance
            || inspection.world_wrap_eligibility != imported.world_wrap_eligibility
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本的维护费规则或运行证据发生意外变化",
                false,
            ));
        }
        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioMaintenance {
                scenario_id: scenario_id.clone(),
                before_contract,
                after_contract: after_contract.clone(),
                before,
                after: maintenance.clone(),
                before_inheritance,
                after_inheritance,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("维护费提交时场景注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.scenario = inspection.scenario;
        imported.world_wrap_eligibility = inspection.world_wrap_eligibility;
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
                    scenario_maintenance_updates: vec![ScenarioMaintenanceUpdate {
                        import_id,
                        scenario_id,
                        maintenance,
                        rule_inheritance: after_inheritance,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_MAINTENANCE_UPDATED",
                "场景维护费规则已更新；其它根属性、列表和 XML 扩展保持不变",
            )],
        })
    }

    pub(super) fn set_scenario_world_wrap(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        enabled: bool,
        inherit: bool,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        let enabled = enabled && !inherit;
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
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "场景地图循环状态或资格报告与受控工作副本不一致",
                false,
            ));
        }
        if enabled && !verified.world_wrap_eligibility.eligible {
            return Err(CommandError::new(
                "SCENARIO_WORLD_WRAP_INELIGIBLE",
                world_wrap_blocked_message(&verified.world_wrap_eligibility),
                false,
            )
            .field("enabled")
            .details(serde_json::json!({
                "eligibility": verified.world_wrap_eligibility,
            })));
        }
        let before = imported.scenario.world_wrap;
        let before_inheritance = imported.scenario.rule_inheritance;
        let after_inheritance = CanonicalScenarioRuleInheritance {
            world_wrap: inherit,
            ..before_inheritance
        };
        if before == enabled && before_inheritance == after_inheritance {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_scenario_world_wrap_state(
            &imported.working_copy_path,
            &imported.contract,
            enabled,
            inherit,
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
        if inspection.scenario.world_wrap != enabled
            || inspection.scenario.rule_inheritance != after_inheritance
            || inspection.world_wrap_eligibility != imported.world_wrap_eligibility
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本的地图循环状态或运行证据发生意外变化",
                false,
            ));
        }
        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let after_path = transaction.commit()?;
        let eligibility = inspection.world_wrap_eligibility.clone();
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioWorldWrap {
                scenario_id: scenario_id.clone(),
                before_contract,
                after_contract: after_contract.clone(),
                before,
                after: enabled,
                before_inheritance,
                after_inheritance,
                eligibility: eligibility.clone(),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("地图循环提交时场景注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.scenario = inspection.scenario;
        imported.world_wrap_eligibility = eligibility.clone();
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
                    scenario_world_wrap_updates: vec![ScenarioWorldWrapUpdate {
                        import_id,
                        scenario_id,
                        enabled,
                        rule_inheritance: after_inheritance,
                        eligibility,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_WORLD_WRAP_UPDATED",
                if enabled {
                    "已为剧本绑定的地图启用循环边界"
                } else {
                    "地图循环已关闭；其他根属性、列表与运行证据保持不变"
                },
            )],
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn put_scenario_country(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        original_id: Option<String>,
        country: CanonicalScenarioCountry,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        let original_id = original_id.ok_or_else(|| {
            CommandError::new(
                "UNSUPPORTED_CAPABILITY",
                "新增国家必须同时更新兵种、卡片和国家资源组；跨资源事务完成前禁止单文件新增",
                false,
            )
            .field("originalId")
        })?;
        if original_id != country.id {
            return Err(CommandError::new(
                "LOSSY_EDIT_BLOCKED",
                "国家 ID 变更会影响地块、事件、兵种、卡片和图片引用；跨资源引用事务完成前禁止重命名",
                false,
            )
            .field("country.id"));
        }
        let next_revision = increment_revision(current.revision)?;
        let (state_file, before_path, before_contract) = {
            let imported = self.imported_scenarios.get(&import_id).ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                    .field("importId")
            })?;
            if imported.scenario.id != scenario_id {
                return Err(CommandError::new(
                    "UNKNOWN_SCENARIO",
                    "编辑工作副本不包含所选场景",
                    false,
                )
                .field("scenarioId"));
            }
            (
                encode_scenario_country_state(
                    &imported.working_copy_path,
                    &imported.contract,
                    Some(&original_id),
                    &country,
                )?,
                imported.working_copy_path.clone(),
                imported.contract.clone(),
            )
        };
        self.commit_scenario_country_mutation(
            operation_id,
            current,
            next_revision,
            import_id,
            scenario_id,
            before_path,
            before_contract,
            state_file,
            vec![original_id],
            ValidationIssue::info(
                "SCENARIO_COUNTRY_UPDATED",
                "国家属性已更新；国家 ID、未知 XML 扩展与非目标资源保持不变",
            ),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_scenario_countries_alliance(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        country_ids: Vec<String>,
        alliance: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        validate_scenario_alliance_assignment(&alliance)?;
        if country_ids.is_empty() || country_ids.len() > 1_000 {
            return Err(CommandError::new(
                "INVALID_SCENARIO_ALLIANCE_ASSIGNMENT",
                "阵营成员变更必须包含 1 到 1000 个国家",
                false,
            )
            .field("countryIds"));
        }

        let mut requested = BTreeSet::new();
        for (index, country_id) in country_ids.iter().enumerate() {
            if !requested.insert(country_id.as_str()) {
                return Err(CommandError::new(
                    "DUPLICATE_SCENARIO_COUNTRY",
                    format!("阵营成员变更重复包含国家 {country_id}"),
                    false,
                )
                .field(format!("countryIds[{index}]")));
            }
        }

        let (affected_country_ids, state_file, before_path, before_contract) = {
            let imported = self.imported_scenarios.get(&import_id).ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                    .field("importId")
            })?;
            if imported.scenario.id != scenario_id {
                return Err(CommandError::new(
                    "UNKNOWN_SCENARIO",
                    "编辑工作副本不包含所选场景",
                    false,
                )
                .field("scenarioId"));
            }
            for (index, country_id) in country_ids.iter().enumerate() {
                if !imported
                    .scenario
                    .countries
                    .iter()
                    .any(|country| country.id == *country_id)
                {
                    return Err(CommandError::new(
                        "UNKNOWN_SCENARIO_COUNTRY",
                        format!("场景中不存在国家 {country_id}"),
                        false,
                    )
                    .field(format!("countryIds[{index}]")));
                }
            }
            let affected_country_ids = imported
                .scenario
                .countries
                .iter()
                .filter(|country| {
                    requested.contains(country.id.as_str()) && country.alliance != alliance
                })
                .map(|country| country.id.clone())
                .collect::<Vec<_>>();
            if affected_country_ids.is_empty() {
                return Ok(CommandResult {
                    operation_id,
                    revision: current.revision,
                    value: change_set(&current, Vec::new(), Vec::new()),
                    warnings: Vec::new(),
                });
            }
            (
                affected_country_ids.clone(),
                encode_scenario_country_alliance_state(
                    &imported.working_copy_path,
                    &imported.contract,
                    &affected_country_ids,
                    &alliance,
                )?,
                imported.working_copy_path.clone(),
                imported.contract.clone(),
            )
        };
        let next_revision = increment_revision(current.revision)?;
        let affected_count = affected_country_ids.len();
        self.commit_scenario_country_mutation(
            operation_id,
            current,
            next_revision,
            import_id,
            scenario_id,
            before_path,
            before_contract,
            state_file,
            affected_country_ids,
            ValidationIssue::info(
                "SCENARIO_ALLIANCE_MEMBERS_UPDATED",
                format!(
                    "{affected_count} 个国家的阵营归属已原子更新；领土、驻军、外交预设和未知 XML 扩展保持不变"
                ),
            ),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn remove_scenario_country(
        &mut self,
        _operation_id: String,
        _current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        country_id: String,
        _clear_owned_areas: bool,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        if country_id.is_empty() {
            return Err(
                CommandError::new("INVALID_COMMAND", "国家 ID 不能为空", false).field("countryId"),
            );
        }
        Err(CommandError::new(
            "UNSUPPORTED_CAPABILITY",
            "删除国家必须原子检查事件、兵种、卡片与图片引用；跨资源事务完成前禁止单文件删除",
            false,
        )
        .field("countryId"))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn commit_scenario_country_mutation(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        next_revision: u64,
        import_id: String,
        scenario_id: String,
        before_path: PathBuf,
        before_contract: ScenarioXmlContract,
        state_file: ScenarioXmlStateFile,
        affected_country_ids: Vec<String>,
        warning: ValidationIssue,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(&import_id);
        let transaction =
            prepare_derived_working_copy(&before_path, &versions_root, &operation_id)?;
        write_atomic(
            &transaction.staging_root().join(&state_file.relative_path),
            &state_file.bytes,
        )?;
        let after_contract =
            refresh_scenario_xml_contract(transaction.staging_root(), &before_contract)?;
        let scenario = load_scenario_xml_working_copy(transaction.staging_root(), &after_contract)?;
        if scenario.id != scenario_id {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "派生场景工作副本的场景身份发生变化",
                false,
            ));
        }

        let (before_countries, before_areas, after_areas) = {
            let imported = self.imported_scenarios.get(&import_id).ok_or_else(|| {
                CommandError::internal("国家编辑复检时场景工作副本注册信息意外丢失")
            })?;
            if imported.working_copy_path != before_path
                || imported.contract != before_contract
                || imported.scenario.id != scenario_id
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "国家编辑提交前场景工作副本已发生变化",
                    false,
                ));
            }
            let mut before_areas = Vec::new();
            let mut after_areas = Vec::new();
            for (area_id, before) in &imported.scenario.areas {
                let after = scenario.areas.get(area_id).ok_or_else(|| {
                    CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "国家编辑意外删除了场景地块",
                        false,
                    )
                })?;
                if before != after {
                    before_areas.push(before.clone());
                    after_areas.push(after.clone());
                }
            }
            if scenario.areas.len() != imported.scenario.areas.len() {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "国家编辑意外改变了场景地块数量",
                    false,
                ));
            }
            (
                imported.scenario.countries.clone(),
                before_areas,
                after_areas,
            )
        };
        let after_countries = scenario.countries.clone();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioCountries {
                related_diplomacy: (self.imported_scenarios[&import_id].scenario.diplomacy != scenario.diplomacy)
                    .then(|| Box::new((self.imported_scenarios[&import_id].scenario.diplomacy.clone(), scenario.diplomacy.clone()))),
                related_gameplay: None,
                scenario_id: scenario_id.clone(),
                before_contract,
                after_contract: after_contract.clone(),
                before: before_countries.into_boxed_slice(),
                after: after_countries.clone().into_boxed_slice(),
                before_areas: before_areas.into_boxed_slice(),
                after_areas: after_areas.clone().into_boxed_slice(),
                affected_country_ids: affected_country_ids.into_boxed_slice(),
                related_event: None,
                related_definitions: None,
                related_visuals: None,
                related_profiles: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        let (active_map_id, country_count, army_count) = {
            let imported = self.imported_scenarios.get_mut(&import_id).ok_or_else(|| {
                CommandError::internal("国家编辑提交时场景工作副本注册信息意外丢失")
            })?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.scenario = scenario;
            (
                imported.scenario.map_id,
                imported.scenario.countries.len(),
                imported.scenario.army_count(),
            )
        };
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = scenario_id.clone();
        next.active_map_id = active_map_id;
        next.country_count = country_count;
        next.army_count = army_count;
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    scenario_area_updates: after_areas
                        .into_iter()
                        .map(|area| ScenarioAreaUpdate {
                            import_id: import_id.clone(),
                            scenario_id: scenario_id.clone(),
                            area,
                        })
                        .collect(),
                    scenario_diplomacy_updates: edit.scenario_diplomacy_update(true),
                    scenario_country_updates: vec![ScenarioCountryRosterUpdate {
                        import_id,
                        scenario_id,
                        countries: after_countries,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![warning],
        })
    }

}
