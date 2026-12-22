use super::*;

impl WorkspaceService {
    pub(crate) fn switch_scenario_map(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        map_id: u32,
        confirm: bool,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        if !confirm {
            return Err(lifecycle_error("替换剧本地图必须确认重建地块配置").field("confirm"));
        }
        validate_map_id(map_id)?;
        let root = self.project_root()?.to_path_buf();
        let assets = root.join("app/src/main/assets");
        let before = self.imported_scenarios.get(&import_id).cloned()
            .ok_or_else(|| lifecycle_error("待换图剧本尚未载入或已失效"))?;
        if before.scenario.id != scenario_id {
            return Err(lifecycle_error("剧本身份已改变，请重新选择地图"));
        }
        let identity = ScenarioLifecycleIdentity::from_scenario(&before.scenario)?;
        ensure_scenario_source_owned_by_project(&assets, &before, &identity)?;
        verify_present_lifecycle_version(&before)?;
        if before.scenario.map_id == map_id {
            return Ok(CommandResult {
                operation_id, revision: current.revision,
                value: change_set_with_updates(&current, Vec::new(), Vec::new(), ChangeSetUpdates::default()),
                warnings: Vec::new(),
            });
        }
        let report = self.fresh_scenario_identity_report(&root)?;
        ensure_listed_scenario_ready(&report, &identity.file_name)?;
        if before.area_enable_state.is_none() || before.contract.runtime_evidence.map_areas.is_none() {
            return Err(lifecycle_error("原剧本缺少有效的地图运行证据，不能建立可撤销的换图记录"));
        }
        if identity.areas_enable != format!("{scenario_id}.bin") {
            return Err(lifecycle_error("换图要求剧本使用独立的同名地块启用表，请先解除共享引用"));
        }
        for (package_id, package) in self.imported_packages.iter().filter(|(_, package)| {
            (package.source_path == root || package.source_path == assets)
                && package.maps.contains_key(&map_id)
        }) {
            
            
            let automatic_only = self.working_copy_root.as_ref().is_some_and(|workspace|
                crate::map_visual_compatibility::only_automatic_visual_changes(workspace, package_id, package).unwrap_or(false));
            if !automatic_only && crate::map_deployment_baseline::changed_map_ids(package)?.contains(&map_id) {
                return Err(lifecycle_error("目标地图还有未应用的资源编辑，请在地图管理中点击“应用地图修改”后再用于当前剧本"));
            }
        }
        for resource in &self.scenario_resources {
            if resource.file_name.eq_ignore_ascii_case(&identity.file_name) { continue; }
            let other = inspect_scenario_xml(Path::new(&resource.artifact_path))?;
            if other.scenario.areas_enable.as_ref().is_some_and(|name| name.eq_ignore_ascii_case(&identity.areas_enable)) {
                return Err(lifecycle_error("地块启用表被其它剧本共享，换图前必须解除共享引用"));
            }
        }
        let files = adapters::encode_scenario_map_switch(
            &before.working_copy_path, &before.contract, &assets, map_id,
        )?;
        
        
        let events = self.prepare_event_removal(&assets, &identity.file_name)?;
        if events.as_ref().is_some_and(|events| events.indexes.len() != 1) {
            return Err(lifecycle_error("事件文档包含重复剧本绑定，无法安全换图"));
        }
        if let Some(events) = &events {
            let inspection = load_verified_scenario_events_xml_inspection(
                &events.before.working_copy_path, &events.before.contract,
            )?;
            if inspection.root_extensions_present || !crate::workspace_map_resources::map_event_binding_supported(
                &events.before.document.scenarios[events.indexes[0] as usize],
            ) {
                return Err(lifecycle_error("关联事件包含未建模的扩展引用，请先处理扩展后再换图"));
            }
        }
        let event_mutation = events.map(|events| {
            let index = events.indexes[0];
            EventResetMutation {
                import_id: events.import_id, before: events.before,
                current_index: Some(index), baseline: None,
            }
        });
        let mut sources = vec![("scenario", before.working_copy_path.as_path())];
        let retained_llm = self.managed_resources.get_typed::<crate::gameplay_rules::ImportedGameplayRules>(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID)
            .and_then(|rules| rules.project.scenarios.iter().find(|s| s.file == identity.file_name))
            .filter(|s| s.llm.is_some()).cloned().map(|mut rules| {
                rules.map_id = map_id; rules.enabled_resources.clear(); rules.stocks.clear(); rules.yields.clear();
                rules.buildings.clear(); rules.victory = None; rules.great_victory = None; rules
            });
        let gameplay = self.prepare_scenario_gameplay_change(&identity.file_name, retained_llm)?;
        if let Some(change) = &gameplay { sources.push(("gameplay-rules", change.before.working_copy_path.as_path())); }
        if let Some(events) = &event_mutation {
            sources.push(("events", events.before.working_copy_path.as_path()));
        }
        let transaction = prepare_derived_working_copy_batch(
            &sources, &self.working_copy_root()?.join("transactions"), &operation_id,
        )?;
        let staging = transaction.staging_member("scenario")?;
        crate::gameplay_rules::stage_related_gameplay(&transaction, gameplay.as_ref())?;
        for file in &files {
            write_atomic(&staging.join(&file.relative_path), &file.bytes)?;
        }
        let inspection = inspect_scenario_xml(&staging.join(&identity.file_name))?;
        if inspection.scenario.map_id != map_id || inspection.area_enable_state.is_none() {
            return Err(working_copy_error("新地图与剧本地块启用表未形成一致运行状态"));
        }
        let event_after = event_mutation.as_ref().map(|mutation| {
            materialize_event_reset(&transaction, mutation, &identity.file_name)
        }).transpose()?;
        self.verify_snapshot_reset_sources_unchanged(&before, None, None, None, event_mutation.as_ref())?;
        
        if adapters::encode_scenario_map_switch(&before.working_copy_path, &before.contract, &assets, map_id)? != files {
            return Err(working_copy_error("目标地图在换图准备期间发生变化，请重试"));
        }
        let revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let after_path = committed.member("scenario")?.to_path_buf();
        let after = ImportedScenario {
            working_copy_path: after_path.clone(),
            contract: inspection.contract.clone(),
            scenario: inspection.scenario.clone(),
            world_wrap_eligibility: inspection.world_wrap_eligibility.clone(),
            area_enable_state: inspection.area_enable_state.clone(),
            ..before.clone()
        };
        let related_events = self.commit_event_reset(&committed, event_mutation, event_after)?;
        let related_gameplay = self.commit_related_gameplay(&committed, gameplay)?;
        self.imported_scenarios.insert(import_id.clone(), after.clone());
        self.scenario_resources.retain(|resource| !resource.file_name.eq_ignore_ascii_case(&identity.file_name));
        self.register_scenario_resource(&identity, &after_path);
        let edit = SemanticEdit {
            edit_id: operation_id.clone(), import_id,
            before_working_copy_path: before.working_copy_path.clone(),
            after_working_copy_path: after_path,
            target: SemanticEditTarget::ScenarioLifecycle {
                identity, before: ScenarioLifecycleVersion::Present(Box::new(before)),
                after: ScenarioLifecycleVersion::Present(Box::new(after)),
                related_conquest_list: None, related_battle_presentation: None,
                related_battle_entry_atlases: None, related_campaign_card_atlases: None,
                related_string_tables: None, related_events,
                related_gameplay,
            },
        };
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, revision);
        update_summary_for_present_scenario(&mut next, &inspection);
        self.summary = Some(next.clone());
        self.pending_batch_adoptions.insert(operation_id.clone(), committed);
        Ok(CommandResult {
            operation_id, revision,
            value: lifecycle_change_set(&next, &edit, true, report),
            warnings: vec![ValidationIssue::info("SCENARIO_MAP_SWITCHED",
                "已替换剧本地图，清空原国家、外交、对话、地块配置、当前剧本资源／胜利规则及事件，重建地块启用表；标题、共享素材及其他剧本保留，原配置可撤销恢复。需要继承原配置时应使用地图包往返替换。")],
        })
    }
}
