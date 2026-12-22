use super::*;

impl WorkspaceService {
    pub(crate) fn create_scenario(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        spec: ScenarioCreationSpec,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        self.create_scenario_transaction(operation_id, current, spec)
    }

    pub(crate) fn create_battle_scenario(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        map_id: u32,
        title: String,
        series: String,
        entry_asset_import_id: Option<String>,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        self.create_scenario_transaction(
            operation_id,
            current,
            ScenarioCreationSpec {
                mode: CanonicalScenarioMode::Battle,
                map_id,
                title,
                series: Some(series),
                entry_asset_import_id,
                thumbnail_source_path: None,
            },
        )
    }

    pub(super) fn create_scenario_transaction(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        spec: ScenarioCreationSpec,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        let ScenarioCreationSpec {
            mode,
            map_id,
            title,
            series,
            entry_asset_import_id,
            thumbnail_source_path,
        } = spec;
        let title = validate_title(&title)?;
        validate_map_id(map_id)?;
        self.ensure_lifecycle_import_id_available(&operation_id)?;
        let project_root = self.project_root()?.to_path_buf();
        let assets_root = project_root.join("app/src/main/assets");
        let working_copy_root = self.working_copy_root()?.to_path_buf();
        let identity_report = self.fresh_scenario_identity_report(&project_root)?;
        ensure_creation_ready(&identity_report)?;

        let (
            identity,
            list_mutation,
            string_mutation,
            battle_entry_mutation,
            campaign_card_mutation,
        ) = match mode {
            CanonicalScenarioMode::Conquest => {
                if series
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty())
                {
                    return Err(lifecycle_error("征服场景不接受战役系列参数").field("series"));
                }
                if entry_asset_import_id.is_some() {
                    return Err(lifecycle_error("征服场景不接受战役入口候选资源")
                        .field("entryAssetImportId"));
                }
                let thumbnail_source_path = thumbnail_source_path
                    .as_deref()
                    .filter(|path| !path.as_os_str().is_empty())
                    .ok_or_else(|| {
                        lifecycle_error("新建征服剧本必须上传剧本缩略图")
                            .field("thumbnailSourcePath")
                    })?;
                let (identity, list, strings, display_index) =
                    self.prepare_conquest_creation(&identity_report, &assets_root, map_id, &title)?;
                let campaign =
                    self.prepare_conquest_button_creation(thumbnail_source_path, display_index)?;
                (identity, list, strings, None, campaign)
            }
            CanonicalScenarioMode::Battle => {
                if thumbnail_source_path.is_some() {
                    return Err(lifecycle_error("战役场景不接受征服缩略图参数")
                        .field("thumbnailSourcePath"));
                }
                let series = validate_battle_series(series.as_deref())?;
                let (identity, list, atlases) = self.prepare_battle_creation(
                    &identity_report,
                    map_id,
                    &title,
                    &series,
                    entry_asset_import_id.as_deref(),
                )?;
                (identity, list, None, atlases, None)
            }
        };
        self.ensure_scenario_identity_available(&identity)?;
        ensure_owned_source_files_absent(&assets_root, &identity)?;
        let source_baseline_sha256 = scenario_owned_source_fingerprint(
            &assets_root,
            &identity.file_name,
            &identity.areas_enable,
        )?;
        let template = generate_scenario_template_v1(
            &assets_root,
            &identity.file_name,
            identity.mode,
            identity.map_id,
        )?;
        if ScenarioLifecycleIdentity::from_scenario(&template.scenario)? != identity {
            return Err(working_copy_error(
                "版本化场景模板没有生成请求的生命周期身份",
            ));
        }

        let tombstone_seed_root = working_copy_root.join("scenario-lifecycle-seeds");
        let tombstone_seed = prepare_working_copy(&tombstone_seed_root, &operation_id)?;
        write_tombstone(tombstone_seed.staging_root(), &operation_id, &identity)?;

        let transactions_root = working_copy_root.join("transactions");
        let mut sources = vec![
            ("scenario-before", tombstone_seed.staging_root()),
            ("scenario", tombstone_seed.staging_root()),
        ];
        match &list_mutation {
            ListMutation::Conquest { before, .. } => {
                sources.push(("conquest-list", before.working_copy_path.as_path()));
            }
            ListMutation::Battle { before, .. } => {
                sources.push(("battle-presentation", before.working_copy_path.as_path()));
            }
        }
        if let Some(strings) = &string_mutation {
            sources.push(("string-tables", strings.before.working_copy_path.as_path()));
        }
        if let Some(atlases) = &battle_entry_mutation {
            sources.push((
                "battle-entry-atlases",
                atlases.before().working_copy_path.as_path(),
            ));
        }
        if let Some(campaign) = &campaign_card_mutation {
            sources.push((
                "campaign-card-atlases",
                campaign.before.working_copy_path.as_path(),
            ));
        }
        let transaction =
            prepare_derived_working_copy_batch(&sources, &transactions_root, &operation_id)?;
        let scenario_staging = transaction.staging_member("scenario")?;
        remove_tombstone_marker(&scenario_staging)?;
        write_atomic(
            &scenario_staging.join(&template.xml.relative_path),
            &template.xml.bytes,
        )?;
        for state in &template.runtime_files {
            write_atomic(&scenario_staging.join(&state.relative_path), &state.bytes)?;
        }
        let scenario_after = inspect_scenario_xml(&scenario_staging.join(&identity.file_name))?;
        verify_created_scenario(&template, &scenario_after)?;

        match &list_mutation {
            ListMutation::Conquest { generated, .. } => {
                let staging = transaction.staging_member("conquest-list")?;
                write_atomic(&staging.join(CONQUEST_LIST_FILE), &generated.bytes)?;
                if inspect_conquest_list(&staging)? != generated.project {
                    return Err(working_copy_error(
                        "征服创建事务中的 conquestlist.xml 与确定性改写结果不一致",
                    ));
                }
            }
            ListMutation::Battle { generated, .. } => {
                let staging = transaction.staging_member("battle-presentation")?;
                write_atomic(&staging.join(BATTLE_PRESENTATION_FILE), &generated.bytes)?;
                if inspect_battle_presentation(&staging)? != generated.project {
                    return Err(working_copy_error(
                        "战役创建事务中的 battlelist.xml 与确定性改写结果不一致",
                    ));
                }
            }
        }
        if let Some(strings) = &string_mutation {
            let staging = transaction.staging_member("string-tables")?;
            write_string_changes(&staging, &strings.encoded)?;
        }
        let battle_entry_after = battle_entry_mutation
            .as_ref()
            .map(|mutation| materialize_battle_entry_mutation(&transaction, mutation))
            .transpose()?;
        let campaign_card_after = campaign_card_mutation
            .as_ref()
            .map(|mutation| materialize_campaign_card_mutation(&transaction, mutation))
            .transpose()?;
        self.verify_lifecycle_sources_unchanged(&list_mutation, string_mutation.as_ref(), None)?;
        self.verify_battle_entry_mutation_sources(battle_entry_mutation.as_ref())?;
        self.verify_campaign_card_mutation_source_unchanged(campaign_card_mutation.as_ref())?;

        let next_revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let before_path = committed.member("scenario-before")?.to_path_buf();
        let after_path = committed.member("scenario")?.to_path_buf();
        let source_path = assets_root.join(&identity.file_name);
        let before_tombstone = ImportedScenarioTombstone {
            source_path: source_path.clone(),
            working_copy_path: before_path.clone(),
            saved_working_copy_path: before_path.clone(),
            deployed_working_copy_path: before_path.clone(),
            source_baseline_sha256: Some(source_baseline_sha256.clone()),
            identity: identity.clone(),
        };
        let after_scenario = ImportedScenario {
            source_path,
            working_copy_path: after_path.clone(),
            saved_working_copy_path: before_path.clone(),
            deployed_working_copy_path: before_path.clone(),
            source_baseline_sha256: Some(source_baseline_sha256),
            contract: scenario_after.contract.clone(),
            scenario: scenario_after.scenario.clone(),
            world_wrap_eligibility: scenario_after.world_wrap_eligibility.clone(),
            area_enable_state: scenario_after.area_enable_state.clone(),
        };
        self.verify_committed_lifecycle_batch(
            &committed,
            &list_mutation,
            string_mutation.as_ref(),
            None,
        )?;
        self.verify_committed_battle_entry_mutation(
            &committed,
            battle_entry_mutation.as_ref(),
            battle_entry_after.as_ref(),
        )?;
        let history_baseline =
            self.prepare_lifecycle_history_baseline(&operation_id, &before_tombstone)?;
        let mut projected_resources = self.scenario_resources.clone();
        projected_resources.push(scenario_resource_descriptor(&identity, &after_path));
        projected_resources.sort_by(|left, right| {
            scenario_resource_sort_key(&left.file_name)
                .cmp(&scenario_resource_sort_key(&right.file_name))
        });
        let next_identity_report = self.projected_scenario_identity_report(
            &project_root,
            &projected_resources,
            &list_mutation,
        )?;
        ensure_creation_ready(&next_identity_report)?;
        ensure_listed_scenario_ready(&next_identity_report, &identity.file_name)?;
        let (related_conquest_list, related_battle_presentation) =
            self.commit_list_mutation(&committed, list_mutation)?;
        let related_battle_entry_atlases = self.commit_battle_entry_mutation(
            &committed,
            battle_entry_mutation,
            battle_entry_after,
        )?;
        let related_campaign_card_atlases = self.commit_campaign_card_mutation(
            &committed,
            campaign_card_mutation,
            campaign_card_after,
        )?;
        let related_string_tables = self.commit_string_mutation(&committed, string_mutation)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: operation_id.clone(),
            target: SemanticEditTarget::ScenarioLifecycle {
                identity: identity.clone(),
                before: ScenarioLifecycleVersion::Absent(Box::new(before_tombstone.clone())),
                after: ScenarioLifecycleVersion::Present(Box::new(after_scenario.clone())),
                related_conquest_list,
                related_battle_presentation,
                related_battle_entry_atlases,
                related_campaign_card_atlases,
                related_string_tables,
                related_events: None,
                related_gameplay: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path,
        };

        let replaced_history_baseline = self
            .semantic_history_resources
            .insert(operation_id.clone(), history_baseline);
        debug_assert!(replaced_history_baseline.is_none());
        self.imported_scenarios
            .insert(operation_id.clone(), after_scenario);
        self.register_scenario_resource(&identity, edit.after_working_copy_path.as_path());
        self.scenario_runtime_identity = Some(next_identity_report.clone());
        self.capture_scenario_import_snapshot(&operation_id);
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, next_revision);
        update_summary_for_present_scenario(&mut next, &scenario_after);
        self.summary = Some(next.clone());
        self.pending_batch_adoptions
            .insert(operation_id.clone(), committed);
        
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: lifecycle_change_set(&next, &edit, true, next_identity_report),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_CREATED",
                format!(
                    "已创建 {}，场景 XML、地块启用 BIN、列表、标题与入口图已作为单一语义事务提交",
                    identity.file_name
                ),
            )],
        })
    }
}
