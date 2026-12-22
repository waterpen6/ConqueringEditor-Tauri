use super::*;
use storage::{scan_semantic_history_session, SemanticHistoryAction};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RefreshProjectMapsPayload {
    pub root_path: String,
    pub fingerprint: String,
    #[serde(default)]
    pub protected_import_ids: BTreeSet<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshProjectMapsResult {
    pub artifacts: Vec<ImportPreview>,
    pub geometry_map_ids: BTreeSet<u32>,
    pub visual_map_ids: BTreeSet<u32>,
    pub change_set: ChangeSet,
    pub resource_state: ProjectMapResourceState,
}

fn conflict(id: &str) -> CommandError {
    CommandError::new("MAP_REFRESH_CONFLICT",
        format!("外部地图更新涉及仍有本地修改的资源 {id}，已保留双方内容。请先保存并部署该资源，再重新载入地图。"), true)
        .field(id)
}

fn same_geometry(left: &CanonicalMap, right: &CanonicalMap) -> bool {
    left.width == right.width && left.height == right.height && left.grid_size == right.grid_size
        && left.wrap_x == right.wrap_x && left.area_ids == right.area_ids
        && left.areas.len() == right.areas.len()
        && left.areas.iter().all(|(id, area)| right.areas.get(id).is_some_and(|other|
            area.bounds == other.bounds && area.anchors == other.anchors))
}

fn same_visuals(left: &ImportedPackage, right: &ImportedPackage, map_id: u32) -> Result<bool, CommandError> {
    let inventory = |package: &ImportedPackage| package.contract.native_contract()
        .and_then(|contract| contract.maps().iter().find(|map| map.map_id == map_id))
        .map(|map| map.files.runtime.iter().chain(map.files.source.iter())
            .filter(|name| !name.starts_with("mapmeta"))
            .cloned().collect::<BTreeSet<_>>());
    let (Some(before), Some(after)) = (inventory(left), inventory(right)) else { return Ok(false); };
    if before != after { return Ok(false); }
    for name in before {
        let before = read_working_copy_file(&left.working_copy_path, &left.working_copy_path.join(&name))?;
        let after = read_working_copy_file(&right.working_copy_path, &right.working_copy_path.join(&name))?;
        if before != after { return Ok(false); }
    }
    Ok(true)
}

impl WorkspaceService {
    pub fn refresh_project_maps(&mut self, request: CommandEnvelope<RefreshProjectMapsPayload>)
        -> Result<CommandResult<RefreshProjectMapsResult>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        validate_import_id(&request.operation_id)?;
        self.ensure_no_deployment_recovery_attention()?;
        let current = self.project_summary()?;
        let root = self.root.clone().ok_or_else(|| CommandError::internal("工程根目录不存在"))?;
        if canonical_directory(&request.payload.root_path)? != root {
            return Err(CommandError::new("PROJECT_CHANGED", "地图刷新请求已不属于当前工程", true));
        }
        let state = inspect_project_map_resources(&request.payload.root_path)?;
        if state.fingerprint != request.payload.fingerprint || state.issue.is_some() {
            return Err(CommandError::new("MAP_RESOURCES_CHANGED", "地图资源仍在变化，请等待本次写入完成", true));
        }
        let result = self.refresh_project_maps_from_state(request, root.clone(), current, &state);
        if result.is_err() {
            
            
            let latest = inspect_project_map_resource_state(&root)?;
            if latest.fingerprint != state.fingerprint || latest.issue.is_some() {
                return Err(CommandError::new("MAP_RESOURCES_CHANGED", "地图刷新期间来源发生变化，原工作副本已保留", true));
            }
        }
        result
    }

    fn refresh_project_maps_from_state(&mut self, request: CommandEnvelope<RefreshProjectMapsPayload>,
        root: PathBuf, current: ProjectSummary, state: &ProjectMapResourceState)
        -> Result<CommandResult<RefreshProjectMapsResult>, CommandError> {
        let revision = increment_revision(current.revision)?;
        let assets = fs::canonicalize(root.join("app/src/main/assets"))
            .map_err(|e| CommandError::internal(e.to_string()))?;
        let workspace_root = self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录不存在"))?;
        let refresh_root = workspace_root.join("external-refresh").join(&request.operation_id);
        let mut prepared = WorkspaceService::new(refresh_root.clone());
        prepared.root = Some(root.clone());
        let mut prepared_summary = current.clone();
        prepared_summary.revision = revision;
        prepared.summary = Some(prepared_summary);
        let mut artifacts = Vec::new();
        let mut affected = BTreeSet::new();
        let mut geometry_map_ids = BTreeSet::new();
        let mut visual_map_ids = BTreeSet::new();
        let mut warnings = Vec::new();
        let envelope = |id: &str, path: &Path, hint: &str| CommandEnvelope {
            api_version: domain::API_VERSION, operation_id: id.into(), expected_revision: Some(revision),
            payload: ImportArtifactPayload { artifact_path: path.to_string_lossy().into_owned(), format_hint: Some(hint.into()) },
        };
        let mut control = TransactionalOperationControl { total: IMPORT_TOTAL_STEPS,
            is_canceled: &|| false, begin_commit: &|| true, on_progress: &mut |_| {} };
        for (id, previous) in &self.imported_packages {
            let source = if previous.source_path == root || previous.source_path == assets {
                previous.source_path.clone()
            } else if let Ok(path) = fs::canonicalize(&previous.source_path) {
                if path != root && path != assets { continue; }
                path
            } else { continue; };
            
            
            if let Some(report) = &previous.migration_report {
                if adapters::native_source_matches_migration_report(&source, report)? { continue; }
            }
            if request.payload.protected_import_ids.contains(id)
                || (previous.working_copy_path != previous.deployed_working_copy_path
                    && !crate::map_visual_compatibility::only_automatic_visual_changes(&workspace_root, id, previous)?) {
                return Err(conflict(id));
            }
            let mut result = if let Some(snapshot) = self.prepare_external_exchange_snapshot(&root, previous,
                &refresh_root, id, revision, state)? {
                let artifact = crate::session_restore::package_preview(id, &snapshot);
                prepared.imported_packages.insert(id.clone(), snapshot);
                CommandResult { operation_id: id.clone(), revision, value: artifact, warnings: Vec::new() }
            } else { prepared.import_artifact_inner(envelope(id, &source, "native-source"), None, &mut control)? };
            let loaded = prepared.imported_packages.get_mut(id).ok_or_else(|| CommandError::internal("刷新地图工作副本不存在"))?;
            
            
            loaded.source_path.clone_from(&previous.source_path);
            result.value.artifact_path = previous.source_path.to_string_lossy().into_owned();
            for (&map_id, map) in &loaded.maps {
                if previous.maps.get(&map_id).is_none_or(|old| !same_geometry(old, map)) { geometry_map_ids.insert(map_id); }
                if geometry_map_ids.contains(&map_id) || !same_visuals(previous, loaded, map_id)?
                    || previous.maps.get(&map_id).is_none_or(|old| old.presentation != map.presentation
                        || old.labels != map.labels || old.annotations != map.annotations) {
                    visual_map_ids.insert(map_id);
                }
            }
            geometry_map_ids.extend(previous.maps.keys().filter(|id| !loaded.maps.contains_key(id)).copied());
            artifacts.push(result.value);
            warnings.extend(result.warnings);
            affected.insert(id.clone());
        }
        for (id, previous) in &self.imported_scenarios {
            if previous.source_path.parent() != Some(assets.as_path()) { continue; }
            if matches!(fs::symlink_metadata(&previous.source_path), Err(error) if error.kind() == std::io::ErrorKind::NotFound) {
                
                
                if let (Some(expected), Some(enabled)) = (&previous.source_baseline_sha256, &previous.scenario.areas_enable) {
                    if adapters::scenario_owned_source_fingerprint(&assets, &previous.contract.file_name, enabled)? == *expected {
                        adapters::load_verified_scenario_xml_working_copy(&previous.working_copy_path, &previous.contract)?;
                        continue;
                    }
                }
                return Err(conflict(id));
            }
            let inspection = inspect_scenario_xml(&previous.source_path)?;
            let baseline = inspect_scenario_xml(&previous.deployed_working_copy_path.join(&previous.contract.file_name))?;
            if inspection.scenario == baseline.scenario && inspection.contract == baseline.contract
                && inspection.area_enable_state == baseline.area_enable_state { continue; }
            if previous.working_copy_path != previous.deployed_working_copy_path
                || request.payload.protected_import_ids.contains(id) { return Err(conflict(id)); }
            let mut result = prepared.import_artifact_inner(envelope(id, &previous.source_path, "scenario-xml"), None, &mut control)?;
            prepared.imported_scenarios.get_mut(id).ok_or_else(|| CommandError::internal("刷新剧本工作副本不存在"))?
                .source_path.clone_from(&previous.source_path);
            result.value.artifact_path = previous.source_path.to_string_lossy().into_owned();
            artifacts.push(result.value);
            warnings.extend(result.warnings);
            affected.insert(id.clone());
        }
        for (id, previous) in &self.imported_event_documents {
            if previous.source_path.parent() != Some(assets.as_path()) { continue; }
            if matches!(fs::symlink_metadata(&previous.source_path), Err(error) if error.kind() == std::io::ErrorKind::NotFound) {
                
                
                if previous.source_baseline_sha256.is_none() {
                    adapters::load_verified_scenario_events_xml_inspection(&previous.working_copy_path, &previous.contract)?;
                    continue;
                }
                return Err(conflict(id));
            }
            let inspection = inspect_scenario_events_xml(&previous.source_path)?;
            if previous.source_baseline_sha256.as_deref() == Some(scenario_events_source_fingerprint(&inspection.contract).as_str()) { continue; }
            if previous.working_copy_path != previous.deployed_working_copy_path
                || request.payload.protected_import_ids.contains(id) { return Err(conflict(id)); }
            let mut result = prepared.import_artifact_inner(envelope(id, &previous.source_path, "scenario-events-xml"), None, &mut control)?;
            prepared.imported_event_documents.get_mut(id).ok_or_else(|| CommandError::internal("刷新事件工作副本不存在"))?
                .source_path.clone_from(&previous.source_path);
            result.value.artifact_path = previous.source_path.to_string_lossy().into_owned();
            artifacts.push(result.value);
            warnings.extend(result.warnings);
            affected.insert(id.clone());
        }
        let gameplay_id = gameplay_rules::GAMEPLAY_RULES_IMPORT_ID;
        let mut gameplay_updates = Vec::new();
        let mut managed = self.managed_resources.clone();
        if let Some(previous) = self.managed_resources.get_typed::<gameplay_rules::ImportedGameplayRules>(gameplay_id) {
            let baseline_path = self.managed_resources.deployed_working_copy_path(gameplay_id)
                .ok_or_else(|| CommandError::internal("玩法规则缺少部署基线"))?;
            let source = adapters::inspect_gameplay_rules(&assets)?;
            if source != adapters::inspect_gameplay_rules(baseline_path)? {
                if previous.working_copy_path != baseline_path || request.payload.protected_import_ids.contains(gameplay_id) { return Err(conflict(gameplay_id)); }
                let resource = gameplay_rules::prepare(&refresh_root, &assets, &request.operation_id)?.resource
                    .ok_or_else(|| CommandError::internal("玩法规则刷新没有生成工作副本"))?;
                let deployed = resource.session_state().working_copy_path;
                managed.exclude_deployed_snapshot_resources(&BTreeSet::from([gameplay_id.into()]));
                managed.insert_restored(gameplay_id, resource, deployed)?;
                gameplay_updates.push(source);
                affected.insert(gameplay_id.into());
            }
        }
        let mut retired_edits = BTreeSet::new();
        if !affected.is_empty() && self.history.entries().next().is_some() {
            let session = self.session_id.as_deref().ok_or_else(|| CommandError::internal("当前工程缺少会话 ID"))?;
            let scan = scan_semantic_history_session(&workspace_root, session)?;
            if !scan.issues.is_empty() || self.semantic_history_interruption.is_some() {
                return Err(CommandError::new("SESSION_HISTORY_INVALID", "本地历史尚未完整落盘，地图刷新已保留原状态", true));
            }
            for event in scan.events {
                if event.payload.action == SemanticHistoryAction::Record
                    && event.payload.resource_changes.iter().any(|change| affected.contains(&change.resource_id)) {
                    if let Some(id) = event.payload.edit_id { retired_edits.insert(id); }
                }
            }
        }
        let latest = inspect_project_map_resources(&request.payload.root_path)?;
        if latest.fingerprint != state.fingerprint || latest.issue.is_some() {
            return Err(CommandError::new("MAP_RESOURCES_CHANGED", "地图刷新期间来源发生变化，原工作副本已保留", true));
        }
        for imported in prepared.imported_scenarios.values() {
            let inspection = inspect_scenario_xml(&imported.source_path)?;
            if inspection.scenario != imported.scenario || inspection.area_enable_state != imported.area_enable_state {
                return Err(CommandError::new("MAP_RESOURCES_CHANGED", "剧本在地图刷新期间发生变化，原工作副本已保留", true));
            }
        }
        for imported in prepared.imported_event_documents.values() {
            if scenario_events_source_fingerprint(&inspect_scenario_events_xml(&imported.source_path)?.contract)
                != imported.source_baseline_sha256.as_deref().unwrap_or_default() {
                return Err(CommandError::new("MAP_RESOURCES_CHANGED", "事件在地图刷新期间发生变化，原工作副本已保留", true));
            }
        }
        if let Some(gameplay) = gameplay_updates.first() {
            if &adapters::inspect_gameplay_rules(&assets)? != gameplay {
                return Err(CommandError::new("MAP_RESOURCES_CHANGED", "玩法规则在地图刷新期间发生变化，原工作副本已保留", true));
            }
        }
        let source_catalog = discover_scenario_resources(&root)?;
        let mut catalog = self.scenario_resources.clone();
        for descriptor in source_catalog {
            if self.scenario_tombstones.values().any(|entry|
                entry.identity.file_name.eq_ignore_ascii_case(&descriptor.file_name)) { continue; }
            if let Some(previous) = catalog.iter_mut().find(|entry| entry.resource_id == descriptor.resource_id) {
                if !self.imported_scenarios.iter().any(|(id, imported)| !affected.contains(id)
                    && imported.scenario.file_name == descriptor.file_name
                    && imported.working_copy_path != imported.deployed_working_copy_path) {
                    *previous = descriptor;
                }
            } else { catalog.push(descriptor); }
        }
        let mut catalog_scenarios = self.imported_scenarios.clone();
        catalog_scenarios.extend(prepared.imported_scenarios.clone());
        let reference_index = commander_references::build(&root, &mut catalog, &catalog_scenarios, &managed);
        if affected.is_empty() && catalog == self.scenario_resources {
            return Ok(CommandResult { operation_id: request.operation_id, revision: current.revision,
                value: RefreshProjectMapsResult { artifacts, geometry_map_ids, visual_map_ids,
                    change_set: change_set_with_updates(&current, Vec::new(), Vec::new(), ChangeSetUpdates::default()),
                    resource_state: latest }, warnings });
        }
        let changed_scenarios: Vec<_> = prepared.imported_scenarios.keys().cloned().collect();
        let changed_events: Vec<_> = prepared.imported_event_documents.keys().cloned().collect();
        self.imported_packages.extend(prepared.imported_packages);
        self.imported_scenarios.extend(prepared.imported_scenarios);
        self.imported_event_documents.extend(prepared.imported_event_documents);
        for id in changed_scenarios { self.capture_scenario_import_snapshot(&id); }
        for id in changed_events { self.capture_imported_event_reset_baselines(&id); }
        self.managed_resources = managed;
        self.scenario_resources = catalog;
        self.commander_reference_index = Some(reference_index.clone());
        self.history.retain(|entry| !retired_edits.contains(&entry.edit_id));
        let mut next = self.next_summary(current, revision);
        if let Some(artifact) = artifacts.iter().find(|artifact| !artifact.maps.is_empty()) {
            next.map_count = artifact.map_count;
        }
        if let Some(scenario) = self.imported_scenarios.values().find(|entry| entry.scenario.id == next.active_scenario) {
            next.country_count = scenario.scenario.countries.len();
            next.army_count = scenario.scenario.army_count();
            next.active_map_id = scenario.scenario.map_id;
        }
        self.summary = Some(next.clone());
        let mut change_set = change_set_with_updates(&next, Vec::new(), Vec::new(), ChangeSetUpdates {
            gameplay_rules_updates: gameplay_updates, ..Default::default()
        });
        change_set.scenario_resource_catalog = Some(self.scenario_resources.clone());
        change_set.commander_reference_index_updates.push(commander_references::update(reference_index));
        change_set.managed_resources = self.managed_resources.descriptors();
        let result = CommandResult { operation_id: request.operation_id, revision,
            value: RefreshProjectMapsResult { artifacts, geometry_map_ids, visual_map_ids, change_set, resource_state: latest }, warnings };
        Ok(self.finish_persisted_result(result, SemanticHistoryOperation::ExternalRefresh))
    }
}
