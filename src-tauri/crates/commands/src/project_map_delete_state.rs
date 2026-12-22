use super::*;

impl WorkspaceService {
    pub(super) fn refresh_deleted_map_bindings(
        &mut self, operation: &str, root: &Path, assets: &Path,
        changed_paths: &BTreeSet<String>, removed_scenarios: &BTreeSet<String>,
    ) -> Result<(ChangeSet, Vec<ValidationIssue>), CommandError> {
        let changed = changed_paths.iter().map(|path| path.to_lowercase()).collect::<BTreeSet<_>>();
        let removed = removed_scenarios.iter().map(|path| path.to_lowercase()).collect::<BTreeSet<_>>();
        let affected = self.managed_resources.iter()
            .filter(|(_, resource)| resource.target_scope() == DeployTargetScope::Assets)
            .map(|(_, resource)| resource.descriptor())
            .filter(|resource| resource.file_names.iter().any(|file| changed.contains(&file.to_lowercase())))
            .map(|resource| resource.resource_id).collect::<BTreeSet<_>>();
        let providers = managed_resource_providers().into_iter()
            .filter(|provider| affected.contains(provider.resource_id)).collect::<Vec<_>>();
        let working = self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
        let prepared = managed_resources::prepare_registered_resources_with_control(
            &providers, &working, assets, operation, &mut |_, _, _| Ok(()))?;
        let mut warnings = prepared.warnings;
        let mut managed = self.managed_resources.clone();
        managed.exclude_deployed_snapshot_resources(&affected);
        managed.restore_pending_snapshot(prepared.registry);

        let mut events = self.imported_event_documents.clone();
        let mut event_updates = Vec::new();
        for (index, (id, previous)) in self.imported_event_documents.iter().enumerate() {
            let Some(relative) = previous.source_path.strip_prefix(assets).ok() else { continue; };
            if !changed.contains(&relative.to_string_lossy().replace('\\', "/").to_lowercase()) { continue; }
            let mut prepared = WorkspaceService::new(working.clone());
            prepared.root = Some(root.to_path_buf());
            prepared.summary = self.summary.clone();
            let mut control = TransactionalOperationControl { total: IMPORT_TOTAL_STEPS,
                is_canceled: &|| false, begin_commit: &|| true, on_progress: &mut |_| {} };
            let result = prepared.import_artifact_inner(CommandEnvelope {
                api_version: domain::API_VERSION, operation_id: format!("{operation}-event-{index}"),
                expected_revision: Some(self.project_summary()?.revision),
                payload: ImportArtifactPayload { artifact_path: native_path_string(&previous.source_path),
                    format_hint: Some("scenario-events-xml".into()) },
            }, None, &mut control)?;
            let mut event = prepared.imported_event_documents.remove(&result.value.import_id)
                .ok_or_else(|| CommandError::internal("删除地图后事件工作副本缺失"))?;
            event.source_path = previous.source_path.clone();
            events.insert(id.clone(), event);
            let mut preview = result.value;
            warnings.extend(result.warnings);
            preview.import_id = id.clone();
            event_updates.push(preview);
        }
        let mut scenarios = self.imported_scenarios.clone();
        let mut lifecycle = Vec::new();
        scenarios.retain(|id, imported| {
            if !imported.source_path.parent().is_some_and(|parent| parent == assets)
                || !removed.contains(&imported.scenario.file_name.to_lowercase()) { return true; }
            let scenario = &imported.scenario;
            lifecycle.push(domain::ScenarioLifecycleUpdate {
                action: domain::ScenarioLifecycleAction::Deleted, import_id: id.clone(),
                scenario_id: scenario.id.clone(), file_name: scenario.file_name.clone(),
                mode: scenario.mode, map_id: scenario.map_id, present: false,
                source_path: None, working_copy_path: None, resource: None, capabilities: Vec::new(),
                scenario: None, world_wrap_eligibility: None, area_enable_state: None,
            });
            false
        });
        let mut catalog = self.scenario_resources.clone();
        catalog.retain(|entry| !removed.contains(&entry.file_name.to_lowercase()));
        let conquest = match managed.get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID) {
            Some(resource) => resource.project.clone(), None => adapters::inspect_conquest_list(assets)?,
        };
        let battle = match managed.get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID) {
            Some(resource) => resource.project.clone(), None => adapters::inspect_battle_presentation(assets)?,
        };
        let identity = inspect_scenario_runtime_identity(root, &catalog, &conquest, &battle)?;
        let reference_index = commander_references::build(root, &mut catalog, &scenarios, &managed);
        self.managed_resources = managed;
        self.managed_resource_checkpoint_cache = None;
        self.imported_scenarios = scenarios;
        self.scenario_import_snapshots.retain(|id, _| self.imported_scenarios.contains_key(id));
        self.scenario_tombstones.retain(|_, entry| entry.source_path.parent() != Some(assets)
            || !removed.contains(&entry.identity.file_name.to_lowercase()));
        self.imported_event_documents = events;
        for preview in &event_updates { self.capture_imported_event_reset_baselines(&preview.import_id); }
        self.scenario_resources = catalog;
        self.scenario_runtime_identity = Some(identity.clone());
        self.commander_reference_index = Some(reference_index.clone());
        let mut summary = self.project_summary()?;
        for update in &lifecycle { self.update_summary_after_scenario_delete(&mut summary, &update.scenario_id); }
        self.summary = Some(summary.clone());
        let mut change = change_set_with_updates(&summary, Vec::new(), Vec::new(), ChangeSetUpdates::default());
        change.scenario_lifecycle_updates = lifecycle;
        change.event_artifact_updates = event_updates;
        change.scenario_resource_catalog = Some(self.scenario_resources.clone());
        change.scenario_runtime_identity_updates.push(domain::ScenarioRuntimeIdentityUpdate { report: identity });
        change.commander_reference_index_updates.push(commander_references::update(reference_index));
        change.managed_resources = self.managed_resources.descriptors();
        change.conquest_list_updates.push(domain::ConquestListProjectUpdate { import_id: CONQUEST_LIST_IMPORT_ID.into(), project: conquest });
        change.battle_presentation_updates.push(domain::BattlePresentationProjectUpdate { import_id: BATTLE_PRESENTATION_IMPORT_ID.into(), project: battle });
        if let Some(resource) = self.managed_resources.get_typed::<ImportedMapDisplay>(MAP_DISPLAY_IMPORT_ID) {
            change.map_display_updates.push(domain::MapDisplayProjectUpdate { import_id: MAP_DISPLAY_IMPORT_ID.into(), project: resource.project.clone() });
        }
        if let Some(resource) = self.managed_resources.get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID) {
            change.battle_music_updates.push(domain::BattleMusicProjectUpdate { import_id: BATTLE_MUSIC_IMPORT_ID.into(), project: resource.inspection.project.clone() });
        }
        Ok((change, warnings))
    }
}
