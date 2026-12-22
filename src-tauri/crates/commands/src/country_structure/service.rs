use super::*;

impl WorkspaceService {
    pub(crate) fn plan_scenario_country_structure(
        &self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        change: ScenarioCountryStructureChange,
        staged_visuals: Option<&ImportedCountryVisuals>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;

        let target_import = self.imported_scenarios.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let target = verified_imported_scenario(target_import)?;
        if target.id != scenario_id {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO",
                "计划目标工作副本不包含所选场景",
                false,
            )
            .field("scenarioId"));
        }

        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets_root = root.join("app/src/main/assets");
        
        
        let adding = matches!(&change, ScenarioCountryStructureChange::Add { .. });
        let resources = self.scenario_resources.iter().filter(|resource| {
            !adding || target_import.source_path.file_name().and_then(|name| name.to_str())
                == Some(resource.file_name.as_str())
        }).cloned().collect::<Vec<_>>();
        let scenarios = collect_scenario_snapshots(
            &assets_root,
            &resources,
            &self.imported_scenarios,
            &import_id,
            &target_import.source_path,
        )?;
        let events = if adding { None } else {
            collect_event_snapshot(&assets_root, &self.imported_event_documents)?
        };
        let definitions = self
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "COUNTRY_DEFINITION_WORKING_COPY_REQUIRED",
                    "国家结构计划需要完整的 armydef.xml 与 carddef.xml 受控工作副本",
                    false,
                )
            })?;
        verify_imported_country_definitions(definitions)?;
        let visuals = match staged_visuals {
            Some(visuals) => visuals,
            None => self.managed_resources
                .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                .ok_or_else(|| {
                CommandError::new(
                    "COUNTRY_VISUAL_WORKING_COPY_REQUIRED",
                    "国家结构计划需要完整的项目级国家视觉受控工作副本",
                    false,
                )
                })?,
        };
        verify_imported_country_visuals(visuals)?;
        let inventory = inspect_country_resource_inventory_with_definitions(
            &definitions.working_copy_path,
            &visuals.working_copy_path,
        )?;
        let plan = build_country_structure_plan(CountryStructurePlanInput {
            import_id,
            scenario_id,
            revision: current.revision,
            target: &target,
            scenarios: &scenarios,
            events: events.as_ref().map(|snapshot| &snapshot.document),
            event_writable: events
                .as_ref()
                .is_some_and(|snapshot| snapshot.import_id.is_some()),
            inventory: &inventory,
            change,
        })?;
        let mut value = change_set(&current, Vec::new(), Vec::new());
        value.country_structure_plans.push(plan);

        Ok(CommandResult {
            operation_id,
            revision: current.revision,
            value,
            warnings: Vec::new(),
        })
    }

    pub(crate) fn apply_scenario_country_structure(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        change: ScenarioCountryStructureChange,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let event_preview = if matches!(&change, ScenarioCountryStructureChange::Remove { clear_owned_areas: true, .. }) {
            self.prepare_country_removal_event_import(&operation_id, &current)?
        } else { None };
        let planned = self.plan_scenario_country_structure(
            format!("{operation_id}-preflight"),
            current.clone(),
            import_id.clone(),
            scenario_id.clone(),
            change.clone(),
            None,
        )?;
        let plan = planned
            .value
            .country_structure_plans
            .into_iter()
            .next()
            .ok_or_else(|| CommandError::internal("国家结构预检未返回计划"))?;
        if plan.blocked {
            let blockers = plan
                .issues
                .iter()
                .filter(|issue| issue.level == IssueLevel::Error)
                .map(|issue| issue.message.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(CommandError::new(
                "COUNTRY_STRUCTURE_PLAN_BLOCKED",
                if blockers.is_empty() {
                    "国家结构计划包含不可应用的资源影响".to_string()
                } else {
                    format!("国家结构计划被以下门禁阻断：{blockers}")
                },
                false,
            )
            .field("change"));
        }

        let next_revision = increment_revision(current.revision)?;
        let scenario_before = self
            .imported_scenarios
            .get(&import_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let verified_before = verified_imported_scenario(&scenario_before)?;
        if verified_before.id != scenario_id {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO",
                "应用目标工作副本不包含所选场景",
                false,
            )
            .field("scenarioId"));
        }
        let scenario_state = encode_country_structure_scenario(&scenario_before, &change)?;
        let event_mutation = if plan_requires_event_write(&plan) {
            Some(self.prepare_country_event_mutation(&verified_before, &change)?)
        } else {
            None
        };
        let definitions_before = self
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "COUNTRY_DEFINITION_WORKING_COPY_REQUIRED",
                    "国家结构事务需要完整的项目级国家定义工作副本",
                    false,
                )
            })?;
        let visuals_before = self
            .managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "COUNTRY_VISUAL_WORKING_COPY_REQUIRED",
                    "国家结构事务需要完整的项目级国家视觉工作副本",
                    false,
                )
            })?;
        let inventory = inspect_country_resource_inventory_with_definitions(
            &definitions_before.working_copy_path,
            &visuals_before.working_copy_path,
        )?;
        let (source_country, destination_country) = validate_change(&verified_before, &change)?;
        let definition_decisions =
            country_definition_decisions(&inventory, &change, source_country, destination_country);
        let definition_states =
            encode_country_definition_decisions(&definitions_before, &definition_decisions)?;
        let definition_mutation =
            (!definition_states.is_empty()).then_some(PreparedCountryDefinitionMutation {
                before: definitions_before,
                decisions: definition_decisions.to_vec(),
                state_files: definition_states,
            });
        let visual_alias_mutations =
            atlas_visual_migrations(&inventory, &change, source_country, destination_country)
                .into_iter()
                .filter(|migration| !migration.target_exists)
                .map(|migration| CountryVisualAliasMutation {
                    descriptor_file: migration.atlas.to_owned(),
                    source_sprite: migration.source,
                    target_sprite: migration.destination,
                })
                .collect::<Vec<_>>();
        let visual_clone_mutations =
            animation_visual_migrations(&inventory, &change, source_country, destination_country)
                .into_iter()
                .filter(AnimationVisualMigration::can_clone)
                .map(|migration| CountryVisualAnimationCloneMutation {
                    source_stem: migration.source_stem,
                    target_stem: migration.target_stem,
                })
                .collect::<Vec<_>>();
        let mut visual_states =
            encode_country_visual_alias_mutations(&visuals_before, &visual_alias_mutations)?;
        visual_states.extend(encode_country_visual_animation_clone_mutations(
            &visuals_before,
            &visual_clone_mutations,
        )?);
        let visual_mutation =
            (!visual_states.is_empty()).then_some(PreparedCountryVisualMutation {
                before: visuals_before,
                alias_mutations: visual_alias_mutations,
                clone_mutations: visual_clone_mutations,
                state_files: visual_states,
            });

        let transactions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("transactions");
        let mut sources = vec![("scenario", scenario_before.working_copy_path.as_path())];
        let gameplay = self.prepare_country_gameplay_change(&scenario_before.scenario, &change)?;
        if let Some(change) = &gameplay { sources.push(("gameplay-rules", change.before.working_copy_path.as_path())); }
        if let Some(event) = &event_mutation {
            sources.push(("events", event.before.working_copy_path.as_path()));
        }
        if let Some(definitions) = &definition_mutation {
            sources.push((
                "country-definitions",
                definitions.before.working_copy_path.as_path(),
            ));
        }
        if let Some(visuals) = &visual_mutation {
            sources.push((
                "country-visuals",
                visuals.before.working_copy_path.as_path(),
            ));
        }
        let transaction =
            prepare_derived_working_copy_batch(&sources, &transactions_root, &operation_id)?;
        let scenario_staging = transaction.staging_member("scenario")?;
        crate::gameplay_rules::stage_related_gameplay(&transaction, gameplay.as_ref())?;
        write_atomic(
            &scenario_staging.join(&scenario_state.relative_path),
            &scenario_state.bytes,
        )?;
        let scenario_after_contract =
            refresh_scenario_xml_contract(&scenario_staging, &scenario_before.contract)?;
        let scenario_after =
            load_scenario_xml_working_copy(&scenario_staging, &scenario_after_contract)?;
        verify_country_structure_scenario(&verified_before, &scenario_after, &change)?;

        let materialized_event = event_mutation
            .map(|event| {
                let event_staging = transaction.staging_member("events")?;
                write_atomic(
                    &event_staging.join(&event.state_file.relative_path),
                    &event.state_file.bytes,
                )?;
                let after_contract =
                    refresh_scenario_events_xml_contract(&event_staging, &event.before.contract)?;
                let inspection =
                    load_verified_scenario_events_xml_inspection(&event_staging, &after_contract)?;
                if inspection.popup_layout != event.before.popup_layout
                    || after_contract.assets != event.before.contract.assets
                {
                    return Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "国家结构事务意外改变了事件媒体或弹窗布局",
                        false,
                    ));
                }
                Ok(MaterializedCountryEvent {
                    import_id: event.import_id,
                    before: event.before,
                    after_contract,
                    after_document: inspection.document,
                    popup_layout: inspection.popup_layout,
                })
            })
            .transpose()?;

        let materialized_definitions = definition_mutation
            .map(|definitions| {
                let staging = transaction.staging_member("country-definitions")?;
                for state in definitions.state_files {
                    write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
                }
                let after_contracts = inspect_country_definition_contracts(&staging)?;
                verify_definition_decisions(
                    &definitions.before.contracts,
                    &after_contracts,
                    &definitions.decisions,
                )?;
                Ok(MaterializedCountryDefinitions {
                    before: definitions.before,
                    after_contracts,
                })
            })
            .transpose()?;

        let materialized_visuals = visual_mutation
            .map(|visuals| {
                let staging = transaction.staging_member("country-visuals")?;
                for state in visuals.state_files {
                    write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
                }
                let after_contract = inspect_country_visual_resources(&staging)?;
                verify_country_visual_structure_contract(
                    &visuals.before.contract,
                    &after_contract,
                    &visuals.alias_mutations,
                    &visuals.clone_mutations,
                )?;
                Ok(MaterializedCountryVisuals {
                    before: visuals.before,
                    after_contract,
                })
            })
            .transpose()?;

        verify_registered_scenario_unchanged(self, &import_id, &scenario_before)?;
        if let Some(event) = &materialized_event {
            verify_registered_event_unchanged(self, event)?;
        }
        if let Some(definitions) = &materialized_definitions {
            verify_registered_country_definitions_unchanged(self, definitions)?;
        }
        if let Some(visuals) = &materialized_visuals {
            verify_registered_country_visuals_unchanged(self, visuals)?;
        }

        let (before_areas, after_areas) =
            changed_scenario_areas(&verified_before, &scenario_after)?;
        let affected_country_ids = affected_country_ids(&change);
        let committed = transaction.commit()?;
        let related_gameplay = self.commit_related_gameplay(&committed, gameplay)?;
        let scenario_after_path = committed.member("scenario")?.to_path_buf();
        let related_event = materialized_event.map(|event| {
            let event_after_path = committed
                .member("events")
                .expect("包含事件变更的批事务必须提交 events 成员")
                .to_path_buf();
            Box::new(RelatedEventEdit {
                import_id: event.import_id,
                before_working_copy_path: event.before.working_copy_path,
                after_working_copy_path: event_after_path,
                before_contract: event.before.contract,
                after_contract: event.after_contract,
                before: Box::new(event.before.document),
                after: Box::new(event.after_document),
                popup_layout: event.popup_layout.map(Box::new),
            })
        });
        let related_definitions = materialized_definitions.map(|definitions| -> Result<_, CommandError> {
            let after_path = committed
                .member("country-definitions")
                .expect("包含国家定义变更的批事务必须提交 country-definitions 成员")
                .to_path_buf();
            let before_armies = inspect_army_definitions(&definitions.before.working_copy_path)?;
            let before_cards = inspect_card_definitions(&definitions.before.working_copy_path)?;
            let after_armies = inspect_army_definitions(&after_path)?;
            let after_cards = inspect_card_definitions(&after_path)?;
            Ok(Box::new(RelatedCountryDefinitionEdit {
                before_working_copy_path: definitions.before.working_copy_path,
                after_working_copy_path: after_path,
                before_contracts: definitions.before.contracts,
                after_contracts: definitions.after_contracts,
                before_armies,
                after_armies,
                before_cards,
                after_cards,
            }))
        }).transpose()?;
        let related_visuals = materialized_visuals.map(|visuals| -> Result<_, CommandError> {
            let after_path = committed
                .member("country-visuals")
                .expect("包含国家视觉变更的批事务必须提交 country-visuals 成员")
                .to_path_buf();
            let before_project = adapters::canonical_country_visual_project(
                &visuals.before.working_copy_path,
                &visuals.before.contract,
            )?;
            let after_project = adapters::canonical_country_visual_project(
                &after_path,
                &visuals.after_contract,
            )?;
            Ok(Box::new(RelatedCountryVisualEdit {
                before_working_copy_path: visuals.before.working_copy_path,
                after_working_copy_path: after_path,
                before_contract: visuals.before.contract,
                after_contract: visuals.after_contract,
                before_project,
                after_project,
            }))
        }).transpose()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioCountries {
                related_diplomacy: (verified_before.diplomacy != scenario_after.diplomacy)
                    .then(|| Box::new((verified_before.diplomacy.clone(), scenario_after.diplomacy.clone()))),
                related_gameplay,
                scenario_id: scenario_id.clone(),
                before_contract: scenario_before.contract.clone(),
                after_contract: scenario_after_contract.clone(),
                before: verified_before.countries.clone().into_boxed_slice(),
                after: scenario_after.countries.clone().into_boxed_slice(),
                before_areas: before_areas.into_boxed_slice(),
                after_areas: after_areas.clone().into_boxed_slice(),
                affected_country_ids: affected_country_ids.into_boxed_slice(),
                related_event,
                related_definitions,
                related_visuals,
                related_profiles: None,
            },
            before_working_copy_path: scenario_before.working_copy_path,
            after_working_copy_path: scenario_after_path.clone(),
        };

        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .expect("国家结构事务提交前已复检的场景工作副本必须仍存在");
        imported.working_copy_path = scenario_after_path;
        imported.contract = scenario_after_contract;
        imported.scenario = scenario_after.clone();
        if let SemanticEditTarget::ScenarioCountries {
            related_event: Some(related),
            ..
        } = &edit.target
        {
            let imported = self
                .imported_event_documents
                .get_mut(&related.import_id)
                .expect("国家结构事务提交前已复检的事件工作副本必须仍存在");
            imported.working_copy_path = related.after_working_copy_path.clone();
            imported.contract = related.after_contract.clone();
            imported.document = related.after.as_ref().clone();
            imported.popup_layout = related.popup_layout.as_deref().cloned();
        }
        if let SemanticEditTarget::ScenarioCountries {
            related_definitions: Some(related),
            ..
        } = &edit.target
        {
            let imported = self
                .managed_resources
                .get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                .expect("国家结构事务提交前已复检的国家定义工作副本必须仍存在");
            imported.working_copy_path = related.after_working_copy_path.clone();
            imported.contracts = related.after_contracts.clone();
        }
        if let SemanticEditTarget::ScenarioCountries {
            related_visuals: Some(related),
            ..
        } = &edit.target
        {
            let imported = self
                .managed_resources
                .get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                .expect("国家结构事务提交前已复检的国家视觉工作副本必须仍存在");
            imported.working_copy_path = related.after_working_copy_path.clone();
            imported.contract = related.after_contract.clone();
        }

        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = scenario_id.clone();
        next.active_map_id = scenario_after.map_id;
        next.country_count = scenario_after.countries.len();
        next.army_count = scenario_after.army_count();
        self.summary = Some(next.clone());
        self.pending_batch_adoptions
            .insert(operation_id.clone(), committed);

        let mut value = change_set_with_updates(
            &next,
            edit.affected_entities(),
            Vec::new(),
            ChangeSetUpdates {
                gameplay_rules_updates: edit.gameplay_rules_update(true),
                scenario_diplomacy_updates: edit.scenario_diplomacy_update(true),
                scenario_area_updates: after_areas
                    .into_iter()
                    .map(|area| ScenarioAreaUpdate {
                        import_id: import_id.clone(),
                        scenario_id: scenario_id.clone(),
                        area,
                    })
                    .collect(),
                scenario_country_updates: vec![ScenarioCountryRosterUpdate {
                    import_id,
                    scenario_id,
                    countries: scenario_after.countries,
                }],
                event_document_updates: edit.event_document_update(true),
                army_definition_updates: edit.army_definition_update(true),
                card_definition_updates: edit.card_definition_update(true),
                country_visual_updates: edit.country_visual_update(true),
                ..ChangeSetUpdates::default()
            },
        );
        if let Some(mut preview) = event_preview {
            if let Some(event) = self.imported_event_documents.get(&preview.import_id) {
                preview.scenario_events = Some(event.document.clone());
                preview.working_copy_path = crate::native_path_string(&event.working_copy_path);
            }
            value.event_artifact_updates.push(preview);
        }
        value.country_structure_plans.push(plan.clone());
        let mut warnings = plan.issues;
        warnings.push(ValidationIssue::info(
            "COUNTRY_STRUCTURE_APPLIED",
            "国家结构变更已通过受控工作副本批事务提交，可作为单一历史操作撤销或重做",
        ));
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value,
            warnings,
        })
    }

    pub(super) fn prepare_country_event_mutation(
        &self,
        scenario: &CanonicalScenario,
        change: &ScenarioCountryStructureChange,
    ) -> Result<PreparedCountryEventMutation, CommandError> {
        let (country_id, replacement_country_id) = match change {
            ScenarioCountryStructureChange::Rename {
                country_id,
                country,
            } => (country_id.as_str(), country.id.as_str()),
            ScenarioCountryStructureChange::RemoveAndReassign {
                country_id,
                replacement_country_id,
            } => (country_id.as_str(), replacement_country_id.as_str()),
            ScenarioCountryStructureChange::Remove { country_id, clear_owned_areas: true } => (country_id.as_str(), ""),
            _ => {
                return Err(CommandError::internal(
                    "当前国家结构变更不包含可自动改写的事件引用",
                ));
            }
        };
        let assets_root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?
            .join("app/src/main/assets");
        let source_path = assets_root.join("scenario_events.xml");
        let matching = self
            .imported_event_documents
            .iter()
            .filter(|(_, imported)| imported.source_path == source_path)
            .collect::<Vec<_>>();
        let [(import_id, imported)] = matching.as_slice() else {
            return Err(CommandError::new(
                "COUNTRY_EVENT_WORKING_COPY_REQUIRED",
                "必须先唯一导入工程内的 scenario_events.xml，再应用国家引用变更",
                false,
            ));
        };
        let before = (*imported).clone();
        let scenario_indexes = before
            .document
            .scenarios
            .iter()
            .filter(|binding| event_binding_matches(binding, &scenario.file_name))
            .map(|binding| binding.source_index)
            .collect::<Vec<_>>();
        let state_file = if matches!(change, ScenarioCountryStructureChange::Remove { clear_owned_areas: true, .. }) {
            adapters::encode_event_removal_batch(&before.working_copy_path, &before.contract,
                &super::removal::event_removals(&before.document, scenario, country_id))?
        } else { encode_event_country_reference_rename(
            &before.working_copy_path,
            &before.contract,
            &scenario_indexes,
            country_id,
            replacement_country_id,
        )? };
        Ok(PreparedCountryEventMutation {
            import_id: (*import_id).clone(),
            before,
            state_file,
        })
    }
}
