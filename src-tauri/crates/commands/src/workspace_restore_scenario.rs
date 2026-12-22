use super::*;

impl WorkspaceService {
    pub(super) fn restore_scenario_edit_version(
        &mut self,
        edit: &SemanticEdit,
        direction: EditDirection,
    ) -> Result<(), CommandError> {
        match &edit.target {
            SemanticEditTarget::ScenarioLifecycle { .. } => {
                self.restore_scenario_lifecycle_edit(edit, direction)
            }
            SemanticEditTarget::ScenarioArea {
                related_gameplay,
                scenario_id,
                before_contract,
                after_contract,
                before,
                after,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_area,
                    target_path,
                    target_contract,
                    expected_target_area,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的场景工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || imported.scenario.areas.get(&expected_current_area.id)
                        != Some(expected_current_area)
                {
                    return Err(history_conflict("当前场景工作副本与语义历史记录不一致"));
                }
                let scenario =
                    load_verified_scenario_xml_working_copy(target_path, target_contract)?;
                if scenario.id != *scenario_id
                    || scenario.areas.get(&expected_target_area.id) != Some(expected_target_area)
                {
                    return Err(history_conflict("场景历史版本与语义反向差异不一致"));
                }
                self.verify_related_gameplay_restore(related_gameplay.as_deref(), direction)?;
                self.restore_related_gameplay(related_gameplay.as_deref(), direction);
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时场景注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = scenario;
                Ok(())
            }
            SemanticEditTarget::ScenarioAreaEnable {
                scenario_id,
                area_id,
                before_contract,
                after_contract,
                before,
                after,
                before_eligibility,
                after_eligibility,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_state,
                    expected_current_eligibility,
                    target_path,
                    target_contract,
                    expected_target_state,
                    expected_target_eligibility,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        after_eligibility,
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        before_eligibility,
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        before_eligibility,
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        after_eligibility,
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的地块启用表工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || imported.area_enable_state.as_ref() != Some(expected_current_state)
                    || &imported.world_wrap_eligibility != expected_current_eligibility
                {
                    return Err(history_conflict("当前地块启用表与语义历史记录不一致"));
                }
                let inspection =
                    load_verified_scenario_xml_inspection(target_path, target_contract)?;
                if inspection.scenario != imported.scenario
                    || inspection.scenario.id != *scenario_id
                    || inspection.area_enable_state.as_ref() != Some(expected_target_state)
                    || &inspection.world_wrap_eligibility != expected_target_eligibility
                    || expected_target_state.is_enabled(*area_id).is_none()
                {
                    return Err(history_conflict("地块启用表历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时地块启用表注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = inspection.scenario;
                imported.world_wrap_eligibility = inspection.world_wrap_eligibility;
                imported.area_enable_state = inspection.area_enable_state;
                Ok(())
            }
            SemanticEditTarget::ScenarioAreaBrush {
                scenario_id,
                before_contract,
                after_contract,
                before_areas,
                after_areas,
                before_area_enable,
                after_area_enable,
                before_eligibility,
                after_eligibility,
                ..
            }
            | SemanticEditTarget::ScenarioAreaBatch {
                scenario_id,
                before_contract,
                after_contract,
                before_areas,
                after_areas,
                before_area_enable,
                after_area_enable,
                before_eligibility,
                after_eligibility,
                ..
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_areas,
                    expected_current_area_enable,
                    expected_current_eligibility,
                    target_path,
                    target_contract,
                    expected_target_areas,
                    expected_target_area_enable,
                    expected_target_eligibility,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after_areas,
                        after_area_enable.as_ref(),
                        after_eligibility,
                        &edit.before_working_copy_path,
                        before_contract,
                        before_areas,
                        before_area_enable.as_ref(),
                        before_eligibility,
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before_areas,
                        before_area_enable.as_ref(),
                        before_eligibility,
                        &edit.after_working_copy_path,
                        after_contract,
                        after_areas,
                        after_area_enable.as_ref(),
                        after_eligibility,
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的批量地块工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || imported.area_enable_state.as_ref() != Some(expected_current_area_enable)
                    || &imported.world_wrap_eligibility != expected_current_eligibility
                    || !scenario_area_snapshots_match(&imported.scenario, expected_current_areas)
                {
                    return Err(history_conflict("当前场景与批量地块语义历史记录不一致"));
                }
                let inspection =
                    load_verified_scenario_xml_inspection(target_path, target_contract)?;
                if inspection.scenario.id != *scenario_id
                    || inspection.area_enable_state.as_ref() != Some(expected_target_area_enable)
                    || &inspection.world_wrap_eligibility != expected_target_eligibility
                    || !scenario_area_snapshots_match(&inspection.scenario, expected_target_areas)
                {
                    return Err(history_conflict("批量地块历史版本与语义反向差异不一致"));
                }
                if let SemanticEditTarget::ScenarioAreaBatch { related_gameplay, .. } = &edit.target {
                    self.verify_related_gameplay_restore(related_gameplay.as_deref(), direction)?;
                    self.restore_related_gameplay(related_gameplay.as_deref(), direction);
                }
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时批量地块注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = inspection.scenario;
                imported.world_wrap_eligibility = inspection.world_wrap_eligibility;
                imported.area_enable_state = inspection.area_enable_state;
                Ok(())
            }
            SemanticEditTarget::ScenarioDialogues {
                scenario_id,
                before_contract,
                after_contract,
                before,
                after,
                related_string_tables,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_dialogues,
                    target_path,
                    target_contract,
                    expected_target_dialogues,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的对话工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || imported.scenario.dialogues.as_slice() != expected_current_dialogues
                {
                    return Err(history_conflict("当前对话工作副本与语义历史记录不一致"));
                }
                let scenario =
                    load_verified_scenario_xml_working_copy(target_path, target_contract)?;
                if scenario.id != *scenario_id
                    || scenario.dialogues.as_slice() != expected_target_dialogues
                {
                    return Err(history_conflict("对话历史版本与语义反向差异不一致"));
                }
                let restored_string_tables = related_string_tables
                    .as_ref()
                    .map(|related| {
                        let (
                            expected_string_current_path,
                            expected_string_current,
                            string_target_path,
                            expected_string_target,
                        ) = match direction {
                            EditDirection::Undo => (
                                &related.after_working_copy_path,
                                related.after.as_ref(),
                                &related.before_working_copy_path,
                                related.before.as_ref(),
                            ),
                            EditDirection::Redo => (
                                &related.before_working_copy_path,
                                related.before.as_ref(),
                                &related.after_working_copy_path,
                                related.after.as_ref(),
                            ),
                        };
                        let imported = self
                            .managed_resources
                            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                            .ok_or_else(|| {
                                history_conflict("历史记录对应的对话字符串表工作副本已失效")
                            })?;
                        let actual_current = verify_imported_string_tables(imported).map_err(|_| {
                            history_conflict("当前对话字符串表工作副本无法通过资源复检")
                        })?;
                        if &imported.working_copy_path != expected_string_current_path
                            || &actual_current != expected_string_current
                        {
                            return Err(history_conflict(
                                "当前对话字符串表与语义历史记录不一致",
                            ));
                        }
                        let actual_target = adapters::inspect_string_tables(string_target_path)
                            .map_err(|_| {
                                history_conflict("对话字符串表历史版本无法通过资源复检")
                            })?;
                        if &actual_target != expected_string_target {
                            return Err(history_conflict(
                                "对话字符串表历史版本与语义反向差异不一致",
                            ));
                        }
                        Ok((string_target_path.clone(), actual_target))
                    })
                    .transpose()?;
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时对话注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = scenario;
                if let Some((string_target_path, actual_target)) = restored_string_tables {
                    let imported = self
                        .managed_resources
                        .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                        .ok_or_else(|| {
                            history_conflict(
                                "历史恢复时对话字符串表工作副本注册信息意外丢失",
                            )
                        })?;
                    imported.working_copy_path = string_target_path;
                    imported.inspection = actual_target;
                }
                Ok(())
            }
            SemanticEditTarget::ScenarioDiplomacy {
                scenario_id,
                before_contract,
                after_contract,
                before,
                after,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_diplomacy,
                    target_path,
                    target_contract,
                    expected_target_diplomacy,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_deref(),
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_deref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_deref(),
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_deref(),
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的外交工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || imported.scenario.diplomacy.as_ref() != expected_current_diplomacy
                {
                    return Err(history_conflict("当前外交工作副本与语义历史记录不一致"));
                }
                let scenario =
                    load_verified_scenario_xml_working_copy(target_path, target_contract)?;
                if scenario.id != *scenario_id
                    || scenario.diplomacy.as_ref() != expected_target_diplomacy
                {
                    return Err(history_conflict("外交历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时外交注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = scenario;
                Ok(())
            }
            SemanticEditTarget::ScenarioMaintenance {
                scenario_id,
                before_contract,
                after_contract,
                before,
                after,
                before_inheritance,
                after_inheritance,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_maintenance,
                    expected_current_inheritance,
                    target_path,
                    target_contract,
                    expected_target_maintenance,
                    expected_target_inheritance,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after,
                        after_inheritance,
                        &edit.before_working_copy_path,
                        before_contract,
                        before,
                        before_inheritance,
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before,
                        before_inheritance,
                        &edit.after_working_copy_path,
                        after_contract,
                        after,
                        after_inheritance,
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的维护费工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || &imported.scenario.maintenance != expected_current_maintenance
                    || &imported.scenario.rule_inheritance != expected_current_inheritance
                {
                    return Err(history_conflict("当前维护费工作副本与语义历史记录不一致"));
                }
                let inspection =
                    load_verified_scenario_xml_inspection(target_path, target_contract)?;
                if inspection.scenario.id != *scenario_id
                    || &inspection.scenario.maintenance != expected_target_maintenance
                    || &inspection.scenario.rule_inheritance != expected_target_inheritance
                {
                    return Err(history_conflict("维护费历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时维护费注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = inspection.scenario;
                imported.world_wrap_eligibility = inspection.world_wrap_eligibility;
                Ok(())
            }
            SemanticEditTarget::ScenarioTax {
                scenario_id,
                before_contract,
                after_contract,
                before,
                after,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_tax,
                    target_path,
                    target_contract,
                    expected_target_tax,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的场景税收工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || &imported.scenario.tax_rules != expected_current_tax
                {
                    return Err(history_conflict("当前场景税收工作副本与语义历史记录不一致"));
                }
                let inspection =
                    load_verified_scenario_xml_inspection(target_path, target_contract)?;
                if inspection.scenario.id != *scenario_id
                    || &inspection.scenario.tax_rules != expected_target_tax
                {
                    return Err(history_conflict("场景税收历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时场景税收注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = inspection.scenario;
                imported.world_wrap_eligibility = inspection.world_wrap_eligibility;
                imported.area_enable_state = inspection.area_enable_state;
                Ok(())
            }
            SemanticEditTarget::ScenarioWorldWrap {
                scenario_id,
                before_contract,
                after_contract,
                before,
                after,
                before_inheritance,
                after_inheritance,
                eligibility,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_value,
                    expected_current_inheritance,
                    target_path,
                    target_contract,
                    expected_target_value,
                    expected_target_inheritance,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        *after,
                        after_inheritance,
                        &edit.before_working_copy_path,
                        before_contract,
                        *before,
                        before_inheritance,
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        *before,
                        before_inheritance,
                        &edit.after_working_copy_path,
                        after_contract,
                        *after,
                        after_inheritance,
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的地图循环工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || imported.scenario.world_wrap != expected_current_value
                    || &imported.scenario.rule_inheritance != expected_current_inheritance
                    || imported.world_wrap_eligibility != *eligibility
                {
                    return Err(history_conflict("当前地图循环工作副本与语义历史记录不一致"));
                }
                let inspection =
                    load_verified_scenario_xml_inspection(target_path, target_contract)?;
                if inspection.scenario.id != *scenario_id
                    || inspection.scenario.world_wrap != expected_target_value
                    || &inspection.scenario.rule_inheritance != expected_target_inheritance
                    || inspection.world_wrap_eligibility != *eligibility
                {
                    return Err(history_conflict("地图循环历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时地图循环注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = inspection.scenario;
                imported.world_wrap_eligibility = inspection.world_wrap_eligibility;
                Ok(())
            }
            SemanticEditTarget::ScenarioCountries {
                scenario_id,
                before_contract,
                after_contract,
                before,
                after,
                before_areas,
                after_areas,
                related_event,
                related_definitions,
                related_visuals,
                related_profiles,
                related_gameplay,
                ..
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_countries,
                    expected_current_areas,
                    target_path,
                    target_contract,
                    expected_target_countries,
                    expected_target_areas,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        after_areas.as_ref(),
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        before_areas.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        before_areas.as_ref(),
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        after_areas.as_ref(),
                    ),
                };
                let imported = self
                    .imported_scenarios
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的国家工作副本已失效"))?;
                if imported.scenario.id != *scenario_id
                    || &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract
                    || imported.scenario.countries.as_slice() != expected_current_countries
                    || !expected_current_areas
                        .iter()
                        .all(|area| imported.scenario.areas.get(&area.id) == Some(area))
                {
                    return Err(history_conflict("当前国家工作副本与语义历史记录不一致"));
                }
                let scenario =
                    load_verified_scenario_xml_working_copy(target_path, target_contract)?;
                if scenario.id != *scenario_id
                    || scenario.countries.as_slice() != expected_target_countries
                    || !expected_target_areas
                        .iter()
                        .all(|area| scenario.areas.get(&area.id) == Some(area))
                {
                    return Err(history_conflict("国家历史版本与语义反向差异不一致"));
                }
                let related_restore = related_event
                    .as_deref()
                    .map(|related| {
                        let (
                            expected_current_path,
                            expected_current_contract,
                            expected_current_document,
                            target_path,
                            target_contract,
                            expected_target_document,
                        ) = match direction {
                            EditDirection::Undo => (
                                &related.after_working_copy_path,
                                &related.after_contract,
                                related.after.as_ref(),
                                &related.before_working_copy_path,
                                &related.before_contract,
                                related.before.as_ref(),
                            ),
                            EditDirection::Redo => (
                                &related.before_working_copy_path,
                                &related.before_contract,
                                related.before.as_ref(),
                                &related.after_working_copy_path,
                                &related.after_contract,
                                related.after.as_ref(),
                            ),
                        };
                        let imported = self
                            .imported_event_documents
                            .get(&related.import_id)
                            .ok_or_else(|| history_conflict("历史记录关联的事件工作副本已失效"))?;
                        if &imported.working_copy_path != expected_current_path
                            || &imported.contract != expected_current_contract
                            || &imported.document != expected_current_document
                            || imported.popup_layout.as_ref() != related.popup_layout.as_deref()
                        {
                            return Err(history_conflict(
                                "当前事件工作副本与国家结构历史记录不一致",
                            ));
                        }
                        let inspection = load_verified_scenario_events_xml_inspection(
                            target_path,
                            target_contract,
                        )?;
                        if &inspection.document != expected_target_document
                            || inspection.popup_layout.as_ref() != related.popup_layout.as_deref()
                        {
                            return Err(history_conflict("事件历史版本与国家结构反向差异不一致"));
                        }
                        Ok(PreparedRelatedEventRestore {
                            import_id: related.import_id.clone(),
                            target_path: target_path.clone(),
                            target_contract: target_contract.clone(),
                            inspection,
                        })
                    })
                    .transpose()?;
                let related_definition_restore = related_definitions
                    .as_deref()
                    .map(|related| {
                        let (
                            expected_current_path,
                            expected_current_contracts,
                            target_path,
                            target_contracts,
                        ) = match direction {
                            EditDirection::Undo => (
                                &related.after_working_copy_path,
                                &related.after_contracts,
                                &related.before_working_copy_path,
                                &related.before_contracts,
                            ),
                            EditDirection::Redo => (
                                &related.before_working_copy_path,
                                &related.before_contracts,
                                &related.after_working_copy_path,
                                &related.after_contracts,
                            ),
                        };
                        let imported = self
                            .managed_resources
                            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                            .ok_or_else(|| {
                                history_conflict("历史记录关联的项目级国家定义工作副本已失效")
                            })?;
                        if &imported.working_copy_path != expected_current_path
                            || &imported.contracts != expected_current_contracts
                            || verify_imported_country_definitions(imported).is_err()
                        {
                            return Err(history_conflict(
                                "当前国家定义工作副本与国家结构历史记录不一致",
                            ));
                        }
                        let actual_target = inspect_country_definition_contracts(target_path)?;
                        if &actual_target != target_contracts {
                            return Err(history_conflict(
                                "国家定义历史版本与国家结构反向差异不一致",
                            ));
                        }
                        Ok(PreparedRelatedCountryDefinitionRestore {
                            target_path: target_path.clone(),
                            target_contracts: actual_target,
                        })
                    })
                    .transpose()?;
                let related_visual_restore = related_visuals
                    .as_deref()
                    .map(|related| {
                        let (
                            expected_current_path,
                            expected_current_contract,
                            target_path,
                            target_contract,
                        ) = match direction {
                            EditDirection::Undo => (
                                &related.after_working_copy_path,
                                &related.after_contract,
                                &related.before_working_copy_path,
                                &related.before_contract,
                            ),
                            EditDirection::Redo => (
                                &related.before_working_copy_path,
                                &related.before_contract,
                                &related.after_working_copy_path,
                                &related.after_contract,
                            ),
                        };
                        let imported = self
                            .managed_resources
                            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                            .ok_or_else(|| {
                                history_conflict("历史记录关联的项目级国家视觉工作副本已失效")
                            })?;
                        if &imported.working_copy_path != expected_current_path
                            || &imported.contract != expected_current_contract
                            || verify_imported_country_visuals(imported).is_err()
                        {
                            return Err(history_conflict(
                                "当前国家视觉工作副本与国家结构历史记录不一致",
                            ));
                        }
                        let actual_target = inspect_country_visual_resources(target_path)?;
                        if &actual_target != target_contract {
                            return Err(history_conflict(
                                "国家视觉历史版本与国家结构反向差异不一致",
                            ));
                        }
                        Ok(PreparedRelatedCountryVisualRestore {
                            target_path: target_path.clone(),
                            target_contract: actual_target,
                        })
                    })
                    .transpose()?;
                let profile_restore = related_profiles.as_deref()
                    .map(|related| self.prepare_country_profile_history_restore(related, direction))
                    .transpose()?;
                self.verify_related_gameplay_restore(related_gameplay.as_deref(), direction)?;
                self.restore_related_gameplay(related_gameplay.as_deref(), direction);
                let imported = self
                    .imported_scenarios
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时国家注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.clone();
                imported.scenario = scenario;
                if let Some(related) = related_restore {
                    let imported = self
                        .imported_event_documents
                        .get_mut(&related.import_id)
                        .expect("国家结构历史复检后关联事件工作副本必须仍存在");
                    imported.working_copy_path = related.target_path;
                    imported.contract = related.target_contract;
                    imported.document = related.inspection.document;
                    imported.popup_layout = related.inspection.popup_layout;
                }
                if let Some(related) = related_definition_restore {
                    let imported = self
                        .managed_resources
                        .get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                        .expect("国家结构历史复检后项目级国家定义工作副本必须仍存在");
                    imported.working_copy_path = related.target_path;
                    imported.contracts = related.target_contracts;
                }
                if let Some(related) = related_visual_restore {
                    let imported = self
                        .managed_resources
                        .get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                        .expect("国家结构历史复检后项目级国家视觉工作副本必须仍存在");
                    imported.working_copy_path = related.target_path;
                    imported.contract = related.target_contract;
                }
                if let Some((target_path, project)) = profile_restore {
                    let imported = self.managed_resources
                        .get_typed_mut::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
                        .expect("国家结构历史提交前已经复检关联档案资源");
                    imported.working_copy_path = target_path;
                    imported.project = project;
                }
                Ok(())
            }
            _ => Err(CommandError::internal("历史恢复分派与语义编辑类型不一致")),
        }
    }
}
