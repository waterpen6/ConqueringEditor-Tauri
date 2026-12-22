use super::*;

impl WorkspaceService {
    pub(crate) fn delete_scenario(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        confirm: bool,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        if !confirm {
            return Err(lifecycle_error("删除场景必须携带明确确认").field("confirm"));
        }
        let project_root = self.project_root()?.to_path_buf();
        let assets_root = project_root.join("app/src/main/assets");
        let working_copy_root = self.working_copy_root()?.to_path_buf();
        let identity_report = self.fresh_scenario_identity_report(&project_root)?;
        let scenario_before = self
            .imported_scenarios
            .get(&import_id)
            .cloned()
            .ok_or_else(|| {
                lifecycle_error("删除场景前必须先载入对应受控工作副本").field("importId")
            })?;
        if scenario_before.scenario.id != scenario_id {
            return Err(lifecycle_error("scenarioId 与受控工作副本身份不一致").field("scenarioId"));
        }
        let identity = ScenarioLifecycleIdentity::from_scenario(&scenario_before.scenario)?;
        ensure_listed_scenario_ready(&identity_report, &identity.file_name)?;
        ensure_scenario_source_owned_by_project(&assets_root, &scenario_before, &identity)?;
        verify_scenario_source_baseline(&assets_root, &scenario_before, &identity)?;
        let verified_before = adapters::load_verified_scenario_xml_inspection(
            &scenario_before.working_copy_path,
            &scenario_before.contract,
        )?;
        if verified_before.scenario != scenario_before.scenario
            || verified_before.world_wrap_eligibility != scenario_before.world_wrap_eligibility
            || verified_before.area_enable_state != scenario_before.area_enable_state
        {
            return Err(working_copy_error(
                "场景删除前磁盘工作副本与注册领域状态不一致",
            ));
        }

        let (list_mutation, string_mutation, battle_entry_mutation) =
            self.prepare_scenario_deletion(&identity_report, &identity)?;
        let event_removal = self.prepare_event_removal(&assets_root, &identity.file_name)?;
        let gameplay = self.prepare_scenario_gameplay_change(&identity.file_name, None)?;
        let transactions_root = working_copy_root.join("transactions");
        let mut sources = vec![("scenario", scenario_before.working_copy_path.as_path())];
        if let Some(change) = &gameplay { sources.push(("gameplay-rules", change.before.working_copy_path.as_path())); }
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
        if let Some(events) = &event_removal {
            sources.push(("events", events.before.working_copy_path.as_path()));
        }
        if let Some(atlases) = &battle_entry_mutation {
            sources.push((
                "battle-entry-atlases",
                atlases.before().working_copy_path.as_path(),
            ));
        }
        let transaction =
            prepare_derived_working_copy_batch(&sources, &transactions_root, &operation_id)?;
        let scenario_staging = transaction.staging_member("scenario")?;
        crate::gameplay_rules::stage_related_gameplay(&transaction, gameplay.as_ref())?;
        replace_scenario_with_tombstone(
            &scenario_staging,
            &import_id,
            &identity,
            &scenario_before,
        )?;
        materialize_list_mutation(&transaction, &list_mutation)?;
        if let Some(strings) = &string_mutation {
            write_string_changes(
                &transaction.staging_member("string-tables")?,
                &strings.encoded,
            )?;
        }
        let event_after = event_removal
            .as_ref()
            .map(|events| materialize_event_removal(&transaction, events, &identity.file_name))
            .transpose()?;
        let battle_entry_after = battle_entry_mutation
            .as_ref()
            .map(|mutation| materialize_battle_entry_mutation(&transaction, mutation))
            .transpose()?;
        self.verify_lifecycle_sources_unchanged(
            &list_mutation,
            string_mutation.as_ref(),
            event_removal.as_ref(),
        )?;
        self.verify_battle_entry_mutation_sources(battle_entry_mutation.as_ref())?;

        let next_revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let after_path = committed.member("scenario")?.to_path_buf();
        let after_tombstone = ImportedScenarioTombstone {
            source_path: scenario_before.source_path.clone(),
            working_copy_path: after_path.clone(),
            saved_working_copy_path: scenario_before.saved_working_copy_path.clone(),
            deployed_working_copy_path: scenario_before.deployed_working_copy_path.clone(),
            source_baseline_sha256: scenario_before.source_baseline_sha256.clone(),
            identity: identity.clone(),
        };
        self.verify_committed_lifecycle_batch(
            &committed,
            &list_mutation,
            string_mutation.as_ref(),
            event_removal.as_ref(),
        )?;
        self.verify_committed_battle_entry_mutation(
            &committed,
            battle_entry_mutation.as_ref(),
            battle_entry_after.as_ref(),
        )?;
        let projected_resources = self
            .scenario_resources
            .iter()
            .filter(|resource| !resource.file_name.eq_ignore_ascii_case(&identity.file_name))
            .cloned()
            .collect::<Vec<_>>();
        let next_identity_report = self.projected_scenario_identity_report(
            &project_root,
            &projected_resources,
            &list_mutation,
        )?;
        let (related_conquest_list, related_battle_presentation) =
            self.commit_list_mutation(&committed, list_mutation)?;
        let related_battle_entry_atlases = self.commit_battle_entry_mutation(
            &committed,
            battle_entry_mutation,
            battle_entry_after,
        )?;
        let related_string_tables = self.commit_string_mutation(&committed, string_mutation)?;
        let related_events = self.commit_event_removal(&committed, event_removal, event_after)?;
        let related_gameplay = self.commit_related_gameplay(&committed, gameplay)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioLifecycle {
                identity: identity.clone(),
                before: ScenarioLifecycleVersion::Present(Box::new(scenario_before.clone())),
                after: ScenarioLifecycleVersion::Absent(Box::new(after_tombstone.clone())),
                related_conquest_list,
                related_battle_presentation,
                related_battle_entry_atlases,
                related_campaign_card_atlases: None,
                related_string_tables,
                related_events,
                related_gameplay,
            },
            before_working_copy_path: scenario_before.working_copy_path,
            after_working_copy_path: after_path,
        };
        self.imported_scenarios.remove(&import_id);
        self.scenario_tombstones
            .insert(import_id.clone(), after_tombstone);
        self.scenario_resources
            .retain(|resource| !resource.file_name.eq_ignore_ascii_case(&identity.file_name));
        self.scenario_runtime_identity = Some(next_identity_report.clone());
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, next_revision);
        self.update_summary_after_scenario_delete(&mut next, &scenario_id);
        self.summary = Some(next.clone());
        self.pending_batch_adoptions
            .insert(operation_id.clone(), committed);
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: lifecycle_change_set(&next, &edit, true, next_identity_report),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_DELETED",
                format!(
                    "已将 {} 转换为受控 tombstone；{}已在同一事务中更新",
                    identity.file_name,
                    if identity.mode == CanonicalScenarioMode::Battle {
                        "列表、七套战役入口与事件引用"
                    } else {
                        "列表、本地化与事件引用"
                    }
                ),
            )],
        })
    }

    pub(crate) fn reset_scenario_to_imported_snapshot(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        confirm: bool,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        if !confirm {
            return Err(lifecycle_error("恢复导入快照必须携带明确确认").field("confirm"));
        }
        let project_root = self.project_root()?.to_path_buf();
        let assets_root = project_root.join("app/src/main/assets");
        let working_copy_root = self.working_copy_root()?.to_path_buf();
        let identity_report = self.fresh_scenario_identity_report(&project_root)?;
        let scenario_before = self
            .imported_scenarios
            .get(&import_id)
            .cloned()
            .ok_or_else(|| {
                lifecycle_error("恢复场景前必须先载入对应受控工作副本").field("importId")
            })?;
        if scenario_before.scenario.id != scenario_id {
            return Err(lifecycle_error("scenarioId 与受控工作副本身份不一致").field("scenarioId"));
        }
        let snapshot = self
            .scenario_import_snapshots
            .get(&import_id)
            .cloned()
            .ok_or_else(|| lifecycle_error("当前会话没有该场景的导入快照").field("importId"))?;
        let identity = ScenarioLifecycleIdentity::from_scenario(&scenario_before.scenario)?;
        ensure_listed_scenario_ready(&identity_report, &identity.file_name)?;
        if !snapshot.scenario.identity.same_resource(&identity)
            || snapshot.scenario.source_path != scenario_before.source_path
        {
            return Err(lifecycle_error("导入快照与当前场景资源身份不一致"));
        }
        let verified_before = adapters::load_verified_scenario_xml_inspection(
            &scenario_before.working_copy_path,
            &scenario_before.contract,
        )?;
        let verified_snapshot = adapters::load_verified_scenario_xml_inspection(
            &snapshot.scenario.working_copy_path,
            &snapshot.scenario.contract,
        )?;
        if verified_before.scenario != scenario_before.scenario
            || verified_before.world_wrap_eligibility != scenario_before.world_wrap_eligibility
            || verified_before.area_enable_state != scenario_before.area_enable_state
        {
            return Err(working_copy_error(
                "场景恢复前的当前版本或导入快照没有通过冻结语义复检",
            ));
        }
        let runtime = identity_report
            .entries
            .iter()
            .find(|entry| {
                entry
                    .scenario_file_name
                    .eq_ignore_ascii_case(&identity.file_name)
            })
            .ok_or_else(|| lifecycle_error("运行时身份报告不包含待恢复场景"))?;
        let scenario_changed = verified_before != verified_snapshot;
        let gameplay = self.prepare_scenario_gameplay_change(&identity.file_name, snapshot.gameplay.clone())?;
        let list_mutation = self.prepare_battle_snapshot_reset(&identity, runtime, &snapshot)?;
        let string_mutation = self.prepare_conquest_title_snapshot_reset(runtime, &snapshot)?;
        let campaign_mutation = self.prepare_conquest_button_snapshot_reset(runtime, &snapshot)?;
        let event_mutation =
            self.prepare_event_snapshot_reset(&assets_root, &identity.file_name, &snapshot)?;

        if !scenario_changed
            && gameplay.is_none()
            && list_mutation.is_none()
            && string_mutation.is_none()
            && campaign_mutation.is_none()
            && event_mutation.is_none()
        {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates::default(),
                ),
                warnings: vec![ValidationIssue::info(
                    "SCENARIO_ALREADY_AT_IMPORT_SNAPSHOT",
                    format!("{} 已与本次会话的导入快照一致", identity.file_name),
                )],
            });
        }

        let mut sources = vec![("scenario", scenario_before.working_copy_path.as_path())];
        if let Some(change) = &gameplay { sources.push(("gameplay-rules", change.before.working_copy_path.as_path())); }
        if let Some(ListMutation::Battle { before, .. }) = &list_mutation {
            sources.push(("battle-presentation", before.working_copy_path.as_path()));
        }
        if let Some(strings) = &string_mutation {
            sources.push(("string-tables", strings.before.working_copy_path.as_path()));
        }
        if let Some(campaign) = &campaign_mutation {
            sources.push((
                "campaign-card-atlases",
                campaign.before.working_copy_path.as_path(),
            ));
        }
        if let Some(events) = &event_mutation {
            sources.push(("events", events.before.working_copy_path.as_path()));
        }
        let transaction = prepare_derived_working_copy_batch(
            &sources,
            &working_copy_root.join("transactions"),
            &operation_id,
        )?;
        let scenario_staging = transaction.staging_member("scenario")?;
        crate::gameplay_rules::stage_related_gameplay(&transaction, gameplay.as_ref())?;
        if scenario_changed {
            materialize_scenario_snapshot(&scenario_staging, &snapshot.scenario)?;
        }
        let scenario_after = inspect_scenario_xml(&scenario_staging.join(&identity.file_name))?;
        if scenario_after != verified_snapshot {
            return Err(working_copy_error(
                "场景导入快照没有在事务暂存区形成完全一致的 XML 与运行证据",
            ));
        }
        if let Some(mutation) = &list_mutation {
            materialize_list_mutation(&transaction, mutation)?;
        }
        if let Some(strings) = &string_mutation {
            write_string_changes(
                &transaction.staging_member("string-tables")?,
                &strings.encoded,
            )?;
        }
        let campaign_after = campaign_mutation
            .as_ref()
            .map(|mutation| materialize_campaign_card_mutation(&transaction, mutation))
            .transpose()?;
        let event_after = event_mutation
            .as_ref()
            .map(|mutation| materialize_event_reset(&transaction, mutation, &identity.file_name))
            .transpose()?;
        self.verify_snapshot_reset_sources_unchanged(
            &scenario_before,
            list_mutation.as_ref(),
            string_mutation.as_ref(),
            campaign_mutation.as_ref(),
            event_mutation.as_ref(),
        )?;

        let next_revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let after_path = committed.member("scenario")?.to_path_buf();
        if inspect_scenario_xml(&after_path.join(&identity.file_name))? != scenario_after {
            return Err(working_copy_error(
                "已提交的场景恢复版本与事务暂存复检结果不一致",
            ));
        }
        if let Some(ListMutation::Battle { generated, .. }) = &list_mutation {
            if inspect_battle_presentation(committed.member("battle-presentation")?)?
                != generated.project
            {
                return Err(working_copy_error(
                    "已提交的战役列表与恢复事务暂存复检结果不一致",
                ));
            }
        }
        if let Some(strings) = &string_mutation {
            if inspect_string_tables(committed.member("string-tables")?)?
                != strings.encoded.inspection
            {
                return Err(working_copy_error(
                    "已提交的字符串表与恢复事务暂存复检结果不一致",
                ));
            }
        }
        if let Some(expected) = &campaign_after {
            if inspect_campaign_card_atlases(committed.member("campaign-card-atlases")?)?
                != *expected
            {
                return Err(working_copy_error(
                    "已提交的征服入口 Atlas 与恢复事务暂存复检结果不一致",
                ));
            }
        }
        if let Some(expected) = &event_after {
            let actual = load_verified_scenario_events_xml_inspection(
                committed.member("events")?,
                &expected.contract,
            )?;
            if actual != *expected {
                return Err(working_copy_error(
                    "已提交的事件文档与恢复事务暂存复检结果不一致",
                ));
            }
        }
        let after_scenario = ImportedScenario {
            source_path: scenario_before.source_path.clone(),
            working_copy_path: after_path.clone(),
            saved_working_copy_path: scenario_before.saved_working_copy_path.clone(),
            deployed_working_copy_path: scenario_before.deployed_working_copy_path.clone(),
            source_baseline_sha256: scenario_before.source_baseline_sha256.clone(),
            contract: scenario_after.contract.clone(),
            scenario: scenario_after.scenario.clone(),
            world_wrap_eligibility: scenario_after.world_wrap_eligibility.clone(),
            area_enable_state: scenario_after.area_enable_state.clone(),
        };
        let (related_conquest_list, related_battle_presentation) = match list_mutation {
            Some(mutation) => self.commit_list_mutation(&committed, mutation)?,
            None => (None, None),
        };
        let related_string_tables = self.commit_string_mutation(&committed, string_mutation)?;
        let related_campaign_card_atlases =
            self.commit_campaign_card_mutation(&committed, campaign_mutation, campaign_after)?;
        let related_events = self.commit_event_reset(&committed, event_mutation, event_after)?;
        let related_gameplay = self.commit_related_gameplay(&committed, gameplay)?;
        self.imported_scenarios
            .insert(import_id.clone(), after_scenario.clone());
        self.scenario_resources
            .retain(|resource| !resource.file_name.eq_ignore_ascii_case(&identity.file_name));
        self.register_scenario_resource(&identity, &after_path);
        let next_identity_report = identity_report;
        self.scenario_runtime_identity = Some(next_identity_report.clone());
        let before_working_copy_path = scenario_before.working_copy_path.clone();
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioLifecycle {
                identity: identity.clone(),
                before: ScenarioLifecycleVersion::Present(Box::new(scenario_before)),
                after: ScenarioLifecycleVersion::Present(Box::new(after_scenario)),
                related_conquest_list,
                related_battle_presentation,
                related_battle_entry_atlases: None,
                related_campaign_card_atlases,
                related_string_tables,
                related_events,
                related_gameplay,
            },
            before_working_copy_path,
            after_working_copy_path: after_path,
        };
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
                "SCENARIO_RESET_TO_IMPORT_SNAPSHOT",
                format!(
                    "已将 {} 及其关联标题、入口图、战役条目和事件绑定原子恢复到本次会话的导入快照",
                    identity.file_name
                ),
            )],
        })
    }

    pub(super) fn prepare_battle_snapshot_reset(
        &self,
        identity: &ScenarioLifecycleIdentity,
        runtime: &domain::ScenarioRuntimeIdentityEntry,
        snapshot: &ScenarioImportSnapshot,
    ) -> Result<Option<ListMutation>, CommandError> {
        if identity.mode != CanonicalScenarioMode::Battle {
            return Ok(None);
        }
        let battle_identity = BattlePresentationIdentity {
            series: runtime
                .series
                .clone()
                .ok_or_else(|| lifecycle_error("待恢复战役缺少已验证的系列"))?,
            level: runtime
                .level
                .ok_or_else(|| lifecycle_error("待恢复战役缺少已验证的关卡编号"))?,
        };
        let baseline = snapshot
            .battle_presentation
            .as_ref()
            .ok_or_else(|| lifecycle_error("场景导入时没有捕获战役列表快照"))?;
        let snapshot_project = inspect_battle_presentation(&baseline.working_copy_path)?;
        if ScenarioBattlePresentationIdentity::from_project(&snapshot_project) != baseline.identity
        {
            return Err(working_copy_error("战役列表导入快照的磁盘内容与冻结身份不一致"));
        }
        let replacement = snapshot_project
            .battles
            .iter()
            .find(|battle| {
                battle.series == battle_identity.series && battle.level == battle_identity.level
            })
            .cloned()
            .ok_or_else(|| lifecycle_error("导入快照的 battlelist.xml 缺少目标战役条目"))?;
        let before = self
            .managed_resources
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("战役列表受管资源不存在或已失效"))?;
        let before_project =
            crate::battle_presentation::verify_imported_battle_presentation(&before)?;
        let generated = generate_battle_presentation_update(
            &before.working_copy_path,
            &before_project,
            &replacement,
        )?;
        if !generated.changed {
            return Ok(None);
        }
        Ok(Some(ListMutation::Battle {
            before,
            generated: GeneratedBattleListMutation {
                bytes: generated.bytes,
                project: generated.project,
                changed: generated.changed,
            },
        }))
    }

    pub(super) fn prepare_conquest_title_snapshot_reset(
        &self,
        runtime: &domain::ScenarioRuntimeIdentityEntry,
        snapshot: &ScenarioImportSnapshot,
    ) -> Result<Option<StringMutation>, CommandError> {
        if snapshot.scenario.identity.mode != CanonicalScenarioMode::Conquest {
            return Ok(None);
        }
        let display_index = runtime
            .display_index
            .ok_or_else(|| lifecycle_error("待恢复征服缺少已验证的显示编号"))?;
        let key = format!("conquest name {display_index}");
        let baseline = snapshot
            .string_tables
            .as_ref()
            .ok_or_else(|| lifecycle_error("场景导入时没有捕获字符串表快照"))?;
        let baseline_inspection = inspect_string_tables(&baseline.working_copy_path)?;
        if ScenarioStringTablesIdentity::from_project(&baseline_inspection.project)
            != baseline.identity
        {
            return Err(working_copy_error("字符串表导入快照的磁盘内容与冻结身份不一致"));
        }
        let before = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("字符串表受管资源不存在或已失效"))?;
        let before_inspection = crate::string_tables::verify_imported_string_tables(&before)?;
        if !baseline_inspection.project.complete || !before_inspection.project.complete {
            return Err(lifecycle_error(
                "恢复征服标题需要当前版本和导入快照都具备完整的 12 份字符串表",
            ));
        }
        let baseline_values = conquest_title_values(&baseline_inspection.project, &key)?;
        let current_values = conquest_title_values(&before_inspection.project, &key)?;
        if current_values == baseline_values {
            return Ok(None);
        }
        let present_count = baseline_values
            .iter()
            .filter(|value| value.is_some())
            .count();
        let encoded = if present_count == STRING_TABLE_FILE_IDENTITIES.len() {
            let updates = STRING_TABLE_FILE_IDENTITIES
                .into_iter()
                .zip(baseline_values.iter())
                .map(|(identity, value)| StringTableValuePatch {
                    locale: identity.locale,
                    device: identity.device,
                    key: key.clone(),
                    value: value.clone().expect("完整征服标题快照的每个值都必须存在"),
                })
                .collect::<Vec<_>>();
            encode_string_table_updates(
                &before.working_copy_path,
                &before_inspection.contract,
                &updates,
            )?
        } else if present_count == 0 {
            encode_string_table_removals(
                &before.working_copy_path,
                &before_inspection.contract,
                std::slice::from_ref(&key),
            )?
        } else {
            return Err(lifecycle_error(format!(
                "导入快照中的 {key} 只存在于部分字符串表，禁止生成静默混合恢复"
            )));
        };
        if conquest_title_values(&encoded.inspection.project, &key)? != baseline_values {
            return Err(working_copy_error(
                "征服标题恢复结果与导入快照的 12 文件值不一致",
            ));
        }
        Ok(Some(StringMutation { before, encoded }))
    }

    pub(super) fn prepare_conquest_button_snapshot_reset(
        &self,
        runtime: &domain::ScenarioRuntimeIdentityEntry,
        snapshot: &ScenarioImportSnapshot,
    ) -> Result<Option<CampaignCardLifecycleMutation>, CommandError> {
        if snapshot.scenario.identity.mode != CanonicalScenarioMode::Conquest {
            return Ok(None);
        }
        if let Some(message) = &snapshot.conquest_button_error {
            return Err(lifecycle_error(format!(
                "场景导入时未能冻结征服入口图：{message}"
            )));
        }
        let Some(bytes) = &snapshot.conquest_button_png else {
            return Ok(None);
        };
        let display_index = runtime
            .display_index
            .ok_or_else(|| lifecycle_error("待恢复征服缺少已验证的显示编号"))?;
        let before = self
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("征服入口 Atlas 受管资源不存在或已失效"))?;
        let inspection = crate::verify_imported_campaign_card_atlases(&before)?;
        let temporary = tempfile::tempdir().map_err(|error| {
            CommandError::new(
                "TEMPORARY_FILE_FAILED",
                format!("无法创建征服入口图恢复临时目录：{error}"),
                true,
            )
        })?;
        let source_path = temporary.path().join("conquest-button-snapshot.png");
        write_atomic(&source_path, bytes)?;
        let generated = generate_conquest_button_visual_files(
            &source_path,
            display_index,
            &before.working_copy_path,
            &inspection,
        )?;
        if generated.is_empty() {
            return Ok(None);
        }
        let strings = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(crate::string_tables::verify_imported_string_tables)
            .transpose()?;
        let metadata = metadata_state_from_project(
            &inspection.project,
            strings.as_ref().map(|inspection| &inspection.project),
        );
        Ok(Some(CampaignCardLifecycleMutation {
            before,
            generated,
            before_metadata: metadata.clone(),
            after_metadata: metadata,
        }))
    }

    pub(super) fn prepare_event_snapshot_reset(
        &self,
        assets_root: &Path,
        scenario_file_name: &str,
        snapshot: &ScenarioImportSnapshot,
    ) -> Result<Option<EventResetMutation>, CommandError> {
        let mut candidates = self
            .imported_event_documents
            .iter()
            .filter(|(_, imported)| event_source_matches_assets(assets_root, imported))
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| left.0.cmp(right.0));
        if candidates.len() > 1 {
            return Err(lifecycle_error(
                "当前 WC2 scenario_events.xml 被多个受控工作副本声明，无法选择唯一恢复参与者",
            ));
        }
        let Some((event_import_id, imported)) = candidates.into_iter().next() else {
            return Ok(None);
        };
        let baseline = snapshot
            .event_bindings
            .get(event_import_id)
            .cloned()
            .ok_or_else(|| lifecycle_error("导入快照没有冻结当前事件文档的场景绑定"))?;
        let inspection = load_verified_scenario_events_xml_inspection(
            &imported.working_copy_path,
            &imported.contract,
        )?;
        if inspection.document != imported.document
            || inspection.popup_layout != imported.popup_layout
        {
            return Err(working_copy_error("事件工作副本的磁盘状态与注册状态不一致"));
        }
        let indexes = event_reference_indexes(&inspection.document, scenario_file_name);
        if indexes.len() > 1 {
            return Err(lifecycle_error(
                "事件文档包含多个目标场景绑定，禁止选择不确定的恢复对象",
            ));
        }
        let current_index = indexes.first().copied();
        let current = current_index
            .and_then(|index| inspection.document.scenarios.get(index as usize))
            .cloned();
        if event_scenario_state_equal(current.as_ref(), baseline.as_ref()) {
            return Ok(None);
        }
        Ok(Some(EventResetMutation {
            import_id: event_import_id.clone(),
            before: imported.clone(),
            current_index,
            baseline,
        }))
    }

    pub(super) fn verify_snapshot_reset_sources_unchanged(
        &self,
        scenario: &ImportedScenario,
        list: Option<&ListMutation>,
        strings: Option<&StringMutation>,
        campaign: Option<&CampaignCardLifecycleMutation>,
        events: Option<&EventResetMutation>,
    ) -> Result<(), CommandError> {
        let current_scenario = self
            .imported_scenarios
            .iter()
            .find(|(_, imported)| imported.working_copy_path == scenario.working_copy_path)
            .map(|(_, imported)| imported)
            .ok_or_else(|| working_copy_error("场景在恢复事务准备期间意外丢失"))?;
        if current_scenario.contract != scenario.contract
            || adapters::load_verified_scenario_xml_inspection(
                &current_scenario.working_copy_path,
                &current_scenario.contract,
            )? != adapters::load_verified_scenario_xml_inspection(
                &scenario.working_copy_path,
                &scenario.contract,
            )?
        {
            return Err(working_copy_error("场景在恢复事务准备期间发生变化"));
        }
        if let Some(ListMutation::Battle { before, .. }) = list {
            let registered = self
                .managed_resources
                .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                .ok_or_else(|| working_copy_error("战役列表在提交前意外丢失"))?;
            if registered.working_copy_path != before.working_copy_path
                || crate::battle_presentation::verify_imported_battle_presentation(registered)?
                    != before.project
            {
                return Err(working_copy_error("战役列表在恢复事务准备期间发生变化"));
            }
        }
        if let Some(strings) = strings {
            let registered = self
                .managed_resources
                .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                .ok_or_else(|| working_copy_error("字符串表在提交前意外丢失"))?;
            if registered.working_copy_path != strings.before.working_copy_path
                || crate::string_tables::verify_imported_string_tables(registered)?
                    != strings.before.inspection
            {
                return Err(working_copy_error("字符串表在恢复事务准备期间发生变化"));
            }
        }
        self.verify_campaign_card_mutation_source_unchanged(campaign)?;
        if let Some(events) = events {
            let registered = self
                .imported_event_documents
                .get(&events.import_id)
                .ok_or_else(|| working_copy_error("事件文档在提交前意外丢失"))?;
            let inspection = load_verified_scenario_events_xml_inspection(
                &registered.working_copy_path,
                &registered.contract,
            )?;
            if registered.working_copy_path != events.before.working_copy_path
                || inspection.document != events.before.document
                || inspection.popup_layout != events.before.popup_layout
            {
                return Err(working_copy_error("事件文档在恢复事务准备期间发生变化"));
            }
        }
        Ok(())
    }

    pub(super) fn commit_campaign_card_mutation(
        &mut self,
        committed: &WorkingCopyBatch,
        mutation: Option<CampaignCardLifecycleMutation>,
        inspection: Option<CampaignCardAtlasInspection>,
    ) -> Result<Option<Box<RelatedCampaignCardAtlasLifecycleEdit>>, CommandError> {
        let (mutation, inspection) = match (mutation, inspection) {
            (None, None) => return Ok(None),
            (Some(mutation), Some(inspection)) => (mutation, inspection),
            _ => {
                return Err(working_copy_error(
                    "征服入口 Atlas 修改状态缺少事务参与者或复检结果",
                ))
            }
        };
        let after_path = committed.member("campaign-card-atlases")?.to_path_buf();
        if inspect_campaign_card_atlases(&after_path)? != inspection {
            return Err(working_copy_error(
                "已提交的征服入口 Atlas 与暂存复检结果不一致",
            ));
        }
        let after = ImportedCampaignCardAtlases {
            source_assets_root: mutation.before.source_assets_root.clone(),
            working_copy_path: after_path.clone(),
            saved_working_copy_path: mutation.before.saved_working_copy_path.clone(),
            inspection,
        };
        let registered = self
            .managed_resources
            .get_typed_mut::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .ok_or_else(|| working_copy_error("征服入口 Atlas 提交时意外丢失"))?;
        registered.working_copy_path = after_path;
        registered.inspection = after.inspection.clone();
        Ok(Some(Box::new(RelatedCampaignCardAtlasLifecycleEdit {
            before: Box::new(mutation.before),
            after: Box::new(after),
            before_metadata: mutation.before_metadata,
            after_metadata: mutation.after_metadata,
        })))
    }

    pub(super) fn commit_event_reset(
        &mut self,
        committed: &WorkingCopyBatch,
        mutation: Option<EventResetMutation>,
        inspection: Option<adapters::ScenarioEventsXmlInspection>,
    ) -> Result<Option<Box<RelatedScenarioEventLifecycleEdit>>, CommandError> {
        let (mutation, inspection) = match (mutation, inspection) {
            (None, None) => return Ok(None),
            (Some(mutation), Some(inspection)) => (mutation, inspection),
            _ => {
                return Err(working_copy_error(
                    "事件绑定恢复状态缺少事务参与者或复检结果",
                ))
            }
        };
        let after_path = committed.member("events")?.to_path_buf();
        let after = ImportedEventDocument {
            source_path: mutation.before.source_path.clone(),
            working_copy_path: after_path.clone(),
            saved_working_copy_path: mutation.before.saved_working_copy_path.clone(),
            deployed_working_copy_path: mutation.before.deployed_working_copy_path.clone(),
            source_baseline_sha256: mutation.before.source_baseline_sha256.clone(),
            contract: inspection.contract,
            document: inspection.document,
            popup_layout: inspection.popup_layout,
        };
        let registered = self
            .imported_event_documents
            .get_mut(&mutation.import_id)
            .ok_or_else(|| working_copy_error("事件文档提交时意外丢失"))?;
        registered.working_copy_path = after_path;
        registered.contract = after.contract.clone();
        registered.document = after.document.clone();
        registered.popup_layout = after.popup_layout.clone();
        Ok(Some(Box::new(RelatedScenarioEventLifecycleEdit {
            import_id: mutation.import_id,
            before: Box::new(mutation.before),
            after: Box::new(after),
        })))
    }
}
