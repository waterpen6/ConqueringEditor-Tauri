use super::*;

impl WorkspaceService {
    pub(crate) fn capture_scenario_import_snapshot(&mut self, import_id: &str) {
        let Some(imported) = self.imported_scenarios.get(import_id) else {
            return;
        };
        let Ok(identity) = ScenarioLifecycleIdentity::from_scenario(&imported.scenario) else {
            return;
        };
        let scenario = ScenarioImportBaseline {
            source_path: imported.source_path.clone(),
            working_copy_path: imported.working_copy_path.clone(),
            contract: imported.contract.clone(),
            identity,
        };
        let runtime = self.scenario_runtime_identity.as_ref().and_then(|report| {
            report.entries.iter().find(|entry| {
                entry
                    .scenario_file_name
                    .eq_ignore_ascii_case(&scenario.identity.file_name)
            })
        });
        let string_tables =
            (scenario.identity.mode == CanonicalScenarioMode::Conquest)
            .then(|| {
                self.managed_resources
                    .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                    .map(|imported| ScenarioStringTablesBaseline {
                        working_copy_path: imported.working_copy_path.clone(),
                        identity: ScenarioStringTablesIdentity::from_project(
                            &imported.inspection.project,
                        ),
                    })
            })
            .flatten();
        let battle_presentation =
            (scenario.identity.mode == CanonicalScenarioMode::Battle)
            .then(|| {
                self.managed_resources
                    .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .map(|imported| ScenarioBattlePresentationBaseline {
                        working_copy_path: imported.working_copy_path.clone(),
                        identity: ScenarioBattlePresentationIdentity::from_project(
                            &imported.project,
                        ),
                    })
            })
            .flatten();
        let (conquest_button_png, conquest_button_error) = if scenario.identity.mode
            == CanonicalScenarioMode::Conquest
        {
            match (
                runtime.and_then(|entry| entry.display_index),
                self.managed_resources
                    .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID),
            ) {
                (Some(index), Some(atlases)) => match crate::verify_imported_campaign_card_atlases(
                    atlases,
                )
                .and_then(|inspection| {
                    render_conquest_button_preview(&atlases.working_copy_path, &inspection, index)
                }) {
                    Ok(bytes) => (Some(bytes), None),
                    Err(error) if error.code == "MANAGED_RESOURCE_PREVIEW_UNAVAILABLE" => {
                        (None, None)
                    }
                    Err(error) => (None, Some(error.message)),
                },
                (None, _) => (None, Some("场景导入时缺少已验证的征服显示编号".into())),
                (_, None) => (None, Some("场景导入时缺少征服入口 Atlas 受管资源".into())),
            }
        } else {
            (None, None)
        };
        let event_bindings = self
            .root
            .as_ref()
            .map(|root| root.join("app/src/main/assets"))
            .into_iter()
            .flat_map(|assets_root| {
                self.imported_event_documents
                    .iter()
                    .filter(move |(_, imported)| {
                        event_source_matches_assets(&assets_root, imported)
                    })
            })
            .filter_map(|(event_import_id, imported)| {
                let indexes =
                    event_reference_indexes(&imported.document, &scenario.identity.file_name);
                (indexes.len() <= 1).then(|| {
                    (
                        event_import_id.clone(),
                        indexes
                            .first()
                            .and_then(|index| imported.document.scenarios.get(*index as usize))
                            .cloned(),
                    )
                })
            })
            .collect();
        self.scenario_import_snapshots.insert(
            import_id.into(),
            ScenarioImportSnapshot {
                gameplay: self.managed_resources.get_typed::<crate::gameplay_rules::ImportedGameplayRules>(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID).and_then(|r| r.project.scenarios.iter().find(|s| s.file == scenario.identity.file_name)).cloned(),
                scenario,
                string_tables,
                battle_presentation,
                conquest_button_png,
                conquest_button_error,
                event_bindings,
            },
        );
    }

    pub(crate) fn capture_imported_event_reset_baselines(&mut self, import_id: &str) {
        let Some(imported) = self.imported_event_documents.get(import_id) else {
            return;
        };
        let Some(assets_root) = self
            .root
            .as_ref()
            .map(|root| root.join("app/src/main/assets"))
        else {
            return;
        };
        if !event_source_matches_assets(&assets_root, imported) {
            return;
        }
        for snapshot in self.scenario_import_snapshots.values_mut() {
            let indexes =
                event_reference_indexes(&imported.document, &snapshot.scenario.identity.file_name);
            if indexes.len() <= 1 {
                snapshot.event_bindings.insert(
                    import_id.into(),
                    indexes
                        .first()
                        .and_then(|index| imported.document.scenarios.get(*index as usize))
                        .cloned(),
                );
            }
        }
    }

    pub(crate) fn rebuild_scenario_import_snapshots(&mut self) {
        self.scenario_import_snapshots.clear();
        let import_ids = self.imported_scenarios.keys().cloned().collect::<Vec<_>>();
        for import_id in import_ids {
            self.capture_scenario_import_snapshot(&import_id);
        }
    }

    pub(crate) fn restore_scenario_lifecycle_edit(
        &mut self,
        edit: &SemanticEdit,
        direction: EditDirection,
    ) -> Result<(), CommandError> {
        let SemanticEditTarget::ScenarioLifecycle {
            identity,
            before,
            after,
            related_conquest_list,
            related_battle_presentation,
            related_battle_entry_atlases,
            related_campaign_card_atlases,
            related_string_tables,
            related_events,
            related_gameplay,
        } = &edit.target
        else {
            return Err(CommandError::internal(
                "非场景生命周期编辑进入了生命周期恢复器",
            ));
        };
        let (expected_current, target) = match direction {
            EditDirection::Undo => (after, before),
            EditDirection::Redo => (before, after),
        };
        let (current_identity, target_identity) = match (expected_current, target) {
            (ScenarioLifecycleVersion::Present(current), ScenarioLifecycleVersion::Present(next)) => {
                let current = ScenarioLifecycleIdentity::from_scenario(&current.scenario)?;
                let next = ScenarioLifecycleIdentity::from_scenario(&next.scenario)?;
                if !identity.same_resource(&current) || !identity.same_resource(&next) {
                    return Err(history_conflict("换图历史改变了剧本资源身份"));
                }
                (current, next)
            }
            _ => (identity.clone(), identity.clone()),
        };
        let baseline = self.verify_current_lifecycle_version(
            &edit.import_id, &current_identity, expected_current,
        )?;
        verify_target_lifecycle_version(&edit.import_id, &target_identity, target, &baseline)?;
        self.verify_related_gameplay_restore(related_gameplay.as_deref(), direction)?;

        verify_related_conquest_restore(
            &self.managed_resources,
            related_conquest_list.as_deref(),
            direction,
        )?;
        verify_related_battle_restore(
            &self.managed_resources,
            related_battle_presentation.as_deref(),
            direction,
        )?;
        verify_related_battle_entry_atlas_restore(
            &self.managed_resources,
            related_battle_entry_atlases.as_deref(),
            direction,
        )?;
        verify_related_campaign_card_atlas_restore(
            &self.managed_resources,
            related_campaign_card_atlases.as_deref(),
            direction,
        )?;
        verify_related_string_restore(
            &self.managed_resources,
            related_string_tables.as_deref(),
            direction,
        )?;
        verify_related_event_restore(
            &self.imported_event_documents,
            related_events.as_deref(),
            direction,
        )?;

        let project_root = self.project_root()?.to_path_buf();
        let mut scenario_resources = self.scenario_resources.clone();
        scenario_resources
            .retain(|resource| !resource.file_name.eq_ignore_ascii_case(&identity.file_name));
        if let ScenarioLifecycleVersion::Present(imported) = target {
            scenario_resources.push(scenario_resource_descriptor(
                identity,
                &imported.working_copy_path,
            ));
            scenario_resources.sort_by(|left, right| {
                scenario_resource_sort_key(&left.file_name)
                    .cmp(&scenario_resource_sort_key(&right.file_name))
            });
        }
        let conquest_project =
            match related_conquest_target(related_conquest_list.as_deref(), direction) {
                Some(related) => related.project.clone(),
                None => {
                    let imported = self
                        .managed_resources
                        .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                        .ok_or_else(|| history_conflict("征服列表在生命周期恢复前已失效"))?;
                    crate::conquest_list::verify_imported_conquest_list(imported)
                        .map_err(|_| history_conflict("征服列表在生命周期恢复前复检失败"))?
                }
            };
        let battle_project =
            match related_battle_target(related_battle_presentation.as_deref(), direction) {
                Some(related) => related.project.clone(),
                None => {
                    let imported = self
                        .managed_resources
                        .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                        .ok_or_else(|| history_conflict("战役列表在生命周期恢复前已失效"))?;
                    crate::battle_presentation::verify_imported_battle_presentation(imported)
                        .map_err(|_| history_conflict("战役列表在生命周期恢复前复检失败"))?
                }
            };
        let identity_report = inspect_scenario_runtime_identity(
            &project_root,
            &scenario_resources,
            &conquest_project,
            &battle_project,
        )?;
        if matches!(target, ScenarioLifecycleVersion::Present(_)) {
            ensure_listed_scenario_ready(&identity_report, &identity.file_name)?;
        } else {
            let current_report = self.fresh_scenario_identity_report(&project_root)?;
            ensure_listed_scenario_ready(&current_report, &identity.file_name)?;
        }

        self.restore_related_gameplay(related_gameplay.as_deref(), direction);
        self.imported_scenarios.remove(&edit.import_id);
        self.scenario_tombstones.remove(&edit.import_id);
        match target {
            ScenarioLifecycleVersion::Present(imported) => {
                let mut imported = imported.as_ref().clone();
                imported.source_path = baseline.source_path;
                imported.saved_working_copy_path = baseline.saved_working_copy_path;
                imported.deployed_working_copy_path = baseline.deployed_working_copy_path;
                imported.source_baseline_sha256 = baseline.source_baseline_sha256;
                self.imported_scenarios
                    .insert(edit.import_id.clone(), imported);
            }
            ScenarioLifecycleVersion::Absent(imported) => {
                let mut imported = imported.as_ref().clone();
                imported.source_path = baseline.source_path;
                imported.saved_working_copy_path = baseline.saved_working_copy_path;
                imported.deployed_working_copy_path = baseline.deployed_working_copy_path;
                imported.source_baseline_sha256 = baseline.source_baseline_sha256;
                self.scenario_tombstones
                    .insert(edit.import_id.clone(), imported);
            }
        }
        commit_related_conquest_restore(
            &mut self.managed_resources,
            related_conquest_list.as_deref(),
            direction,
        );
        commit_related_battle_restore(
            &mut self.managed_resources,
            related_battle_presentation.as_deref(),
            direction,
        );
        commit_related_battle_entry_atlas_restore(
            &mut self.managed_resources,
            related_battle_entry_atlases.as_deref(),
            direction,
        );
        commit_related_campaign_card_atlas_restore(
            &mut self.managed_resources,
            related_campaign_card_atlases.as_deref(),
            direction,
        );
        commit_related_string_restore(
            &mut self.managed_resources,
            related_string_tables.as_deref(),
            direction,
        );
        commit_related_event_restore(
            &mut self.imported_event_documents,
            related_events.as_deref(),
            direction,
        );
        self.scenario_resources = scenario_resources;
        self.scenario_runtime_identity = Some(identity_report);
        Ok(())
    }

    pub(super) fn verify_current_lifecycle_version(
        &self,
        import_id: &str,
        identity: &ScenarioLifecycleIdentity,
        expected: &ScenarioLifecycleVersion,
    ) -> Result<ScenarioLifecycleBaseline, CommandError> {
        match expected {
            ScenarioLifecycleVersion::Present(expected) => {
                if self.scenario_tombstones.contains_key(import_id) {
                    return Err(history_conflict(
                        "当前场景同时存在活动资源与 tombstone 注册",
                    ));
                }
                let actual = self
                    .imported_scenarios
                    .get(import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的活动场景已失效"))?;
                if !imported_scenario_matches_history(actual, expected)
                    || ScenarioLifecycleIdentity::from_scenario(&actual.scenario)? != *identity
                {
                    return Err(history_conflict("当前活动场景与生命周期历史记录不一致"));
                }
                verify_present_lifecycle_version(expected)?;
                Ok(ScenarioLifecycleBaseline {
                    source_path: actual.source_path.clone(),
                    saved_working_copy_path: actual.saved_working_copy_path.clone(),
                    deployed_working_copy_path: actual.deployed_working_copy_path.clone(),
                    source_baseline_sha256: actual.source_baseline_sha256.clone(),
                })
            }
            ScenarioLifecycleVersion::Absent(expected) => {
                if self.imported_scenarios.contains_key(import_id) {
                    return Err(history_conflict(
                        "当前场景同时存在活动资源与 tombstone 注册",
                    ));
                }
                let actual = self
                    .scenario_tombstones
                    .get(import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的场景 tombstone 已失效"))?;
                if !scenario_tombstone_matches_history(actual, expected)
                    || actual.identity != *identity
                {
                    return Err(history_conflict(
                        "当前场景 tombstone 与生命周期历史记录不一致",
                    ));
                }
                verify_absent_lifecycle_version(import_id, expected)?;
                Ok(ScenarioLifecycleBaseline {
                    source_path: actual.source_path.clone(),
                    saved_working_copy_path: actual.saved_working_copy_path.clone(),
                    deployed_working_copy_path: actual.deployed_working_copy_path.clone(),
                    source_baseline_sha256: actual.source_baseline_sha256.clone(),
                })
            }
        }
    }
}
