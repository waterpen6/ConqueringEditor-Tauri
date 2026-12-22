use super::*;

pub(super) fn restore_package(
    root: &Path,
    resource: &ProjectSessionResource,
    revision: u64,
) -> Result<ImportedPackage, CommandError> {
    let restore_started = std::time::Instant::now();
    let profile = |stage: &str| {
        if let Some(path) = std::env::var_os("CE_OPEN_PROFILE") {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(file, "[package-profile] {stage} {}ms", restore_started.elapsed().as_millis());
            }
        }
    };
    let current = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved = resolve_working_copy_locator(root, &resource.saved_version)?;
    let (contract, maps) = inspect_project_artifact_working_copy(&current, &resource.format)?;
    profile("parsed");
    let saved_contract = if current == saved {
        contract.clone()
    } else {
        inspect_project_artifact_working_copy(&saved, &resource.format)?.0
    };
    if !contract.same_project_identity(&saved_contract) {
        let mut upgrades = adapters::map_visual_compatibility_versions(&current, &contract)?;
        upgrades.extend(adapters::map_visual_compatibility_versions(&saved, &saved_contract)?);
        if upgrades.is_empty() || !contract.same_project_identity_after_visual_compatibility(&saved_contract, &upgrades) {
            return Err(invalid_history());
        }
    }
    let maps = maps
        .into_iter()
        .map(|map| (map.map_id, map))
        .collect::<BTreeMap<_, _>>();
    let viewport_indexes = maps
        .iter()
        .map(|(&map_id, map)| Ok((map_id, ViewportIndex::build(map, revision)?)))
        .collect::<Result<_, CommandError>>()?;
    profile("indexed");
    Ok(ImportedPackage {
        source_path: required_source_path(resource)?,
        source_artifact_sha256: resource.source_artifact_sha256.clone(),
        working_copy_path: current,
        verified_working_copy_identity: None,
        saved_working_copy_path: saved,
        deployed_working_copy_path: resolve_deployed_working_copy_path(root, resource)?,
        native_source_cache_verified: resource.migration_report.is_some(),
        contract,
        maps,
        viewport_indexes,
        migration_report: resource.migration_report.clone(),
    })
}

pub(super) fn restore_scenario(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedScenario, CommandError> {
    let current = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved = resolve_working_copy_locator(root, &resource.saved_version)?;
    let inspection = inspect_scenario_xml_from_root(&current)?;
    match project_session_resource_version_presence(root, resource, &resource.saved_version)? {
        ProjectSessionResourceVersionPresence::Present => {
            let saved_inspection = inspect_scenario_xml_from_root(&saved)?;
            if inspection.scenario.id != saved_inspection.scenario.id
                || inspection.scenario.mode != saved_inspection.scenario.mode
                || inspection.scenario.areas_enable != saved_inspection.scenario.areas_enable
                || if inspection.scenario.map_id == saved_inspection.scenario.map_id {
                    inspection.contract.runtime_evidence.map_areas
                        != saved_inspection.contract.runtime_evidence.map_areas
                        || !scenario_area_enable_identity_matches(&inspection, &saved_inspection)
                } else {
                    !scenario_map_evidence_valid(&inspection) || !scenario_map_evidence_valid(&saved_inspection)
                }
            {
                return Err(invalid_history());
            }
        }
        ProjectSessionResourceVersionPresence::Absent => {
            let tombstone = read_project_session_resource_tombstone(
                root,
                resource,
                &resource.saved_version,
            )?
            .ok_or_else(invalid_history)?;
            let identity = scenario_identity_from_metadata(&tombstone.metadata)?;
            if !scenario_identity_matches(&identity, &inspection.scenario)
                || (identity.map_id != inspection.scenario.map_id && !scenario_map_evidence_valid(&inspection)) {
                return Err(invalid_history());
            }
        }
    }
    let source_path = required_source_path(resource)?;
    let deployed_working_copy_path = resolve_deployed_working_copy_path(root, resource)?;
    let source_baseline_sha256 = match (&resource.source_baseline_sha256, inspection.scenario.areas_enable.as_deref()) {
        (Some(value), _) => Some(value.clone()),
        (None, Some(enable)) => crate::scenario_source_baseline::recover_legacy_baseline(
            source_path.parent().ok_or_else(invalid_history)?, &deployed_working_copy_path,
            &inspection.contract.file_name, enable,
        )?,
        (None, None) => None,
    };
    Ok(ImportedScenario {
        source_path,
        working_copy_path: current,
        saved_working_copy_path: saved,
        deployed_working_copy_path,
        source_baseline_sha256,
        contract: inspection.contract,
        scenario: inspection.scenario,
        world_wrap_eligibility: inspection.world_wrap_eligibility,
        area_enable_state: inspection.area_enable_state,
    })
}

pub(super) fn restore_scenario_tombstone(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedScenarioTombstone, CommandError> {
    let current = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved = resolve_working_copy_locator(root, &resource.saved_version)?;
    let current_tombstone =
        read_project_session_resource_tombstone(root, resource, &resource.current_version)?
            .ok_or_else(invalid_history)?;
    let identity = scenario_identity_from_metadata(&current_tombstone.metadata)?;
    match project_session_resource_version_presence(root, resource, &resource.saved_version)? {
        ProjectSessionResourceVersionPresence::Present => {
            let saved_inspection = inspect_scenario_xml_from_root(&saved)?;
            if !scenario_identity_matches(&identity, &saved_inspection.scenario)
                || (identity.map_id != saved_inspection.scenario.map_id && !scenario_map_evidence_valid(&saved_inspection)) {
                return Err(invalid_history());
            }
        }
        ProjectSessionResourceVersionPresence::Absent => {
            let saved_tombstone =
                read_project_session_resource_tombstone(root, resource, &resource.saved_version)?
                    .ok_or_else(invalid_history)?;
            if !scenario_identity_from_metadata(&saved_tombstone.metadata)?.same_resource(&identity) {
                return Err(invalid_history());
            }
        }
    }
    Ok(ImportedScenarioTombstone {
        source_path: required_source_path(resource)?,
        working_copy_path: current,
        saved_working_copy_path: saved,
        deployed_working_copy_path: resolve_deployed_working_copy_path(root, resource)?,
        source_baseline_sha256: resource.source_baseline_sha256.clone(),
        identity,
    })
}

pub(super) fn scenario_identity_from_metadata(
    metadata: &BTreeMap<String, String>,
) -> Result<ScenarioLifecycleIdentity, CommandError> {
    let required = |key: &str| metadata.get(key).cloned().ok_or_else(invalid_history);
    if required("scenarioLifecycleVersion")? != "1" {
        return Err(invalid_history());
    }
    let scenario_id = required("scenarioId")?;
    let file_name = required("fileName")?;
    let mode = match required("mode")?.as_str() {
        "conquest" => CanonicalScenarioMode::Conquest,
        "battle" => CanonicalScenarioMode::Battle,
        _ => return Err(invalid_history()),
    };
    let map_id = required("mapId")?
        .parse::<u32>()
        .ok()
        .filter(|map_id| (1..=MAX_NATIVE_MAP_ID).contains(map_id))
        .ok_or_else(invalid_history)?;
    let areas_enable = required("areasEnable")?;
    let expected_id = file_name
        .strip_suffix(".xml")
        .filter(|_| is_scenario_xml_file_name(&file_name))
        .ok_or_else(invalid_history)?;
    let expected_mode = if file_name.starts_with("conquest_") {
        CanonicalScenarioMode::Conquest
    } else {
        CanonicalScenarioMode::Battle
    };
    if scenario_id != expected_id
        || mode != expected_mode
        || areas_enable != format!("{expected_id}.bin")
    {
        return Err(invalid_history());
    }
    Ok(ScenarioLifecycleIdentity {
        scenario_id,
        file_name,
        mode,
        map_id,
        areas_enable,
    })
}

pub(super) fn scenario_identity_matches(
    identity: &ScenarioLifecycleIdentity,
    scenario: &domain::CanonicalScenario,
) -> bool {
    
    identity.scenario_id == scenario.id
        && identity.file_name == scenario.file_name
        && identity.mode == scenario.mode
        && (1..=MAX_NATIVE_MAP_ID).contains(&scenario.map_id)
        && scenario.areas_enable.as_deref() == Some(identity.areas_enable.as_str())
}

fn scenario_map_evidence_valid(inspection: &adapters::ScenarioXmlInspection) -> bool {
    let Some(map) = &inspection.contract.runtime_evidence.map_areas else { return false; };
    let Some(state) = &inspection.area_enable_state else { return false; };
    (1..=MAX_NATIVE_MAP_ID).contains(&inspection.scenario.map_id)
        && map.file_name == format!("area{}.bin", inspection.scenario.map_id)
        && inspection.scenario.areas_enable.as_deref() == Some(state.file_name.as_str())
        && inspection.world_wrap_eligibility.area_count == Some(state.area_count)
        && state.enabled_areas.len() == state.area_count as usize
}

pub(super) fn scenario_area_enable_identity_matches(
    current: &adapters::ScenarioXmlInspection,
    saved: &adapters::ScenarioXmlInspection,
) -> bool {
    match (&current.area_enable_state, &saved.area_enable_state) {
        (Some(left), Some(right)) => {
            left.file_name == right.file_name && left.area_count == right.area_count
        }
        (None, None) => {
            current.contract.runtime_evidence.areas_enable
                == saved.contract.runtime_evidence.areas_enable
        }
        _ => false,
    }
}

pub(super) fn restore_events(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<ImportedEventDocument, CommandError> {
    let current = resolve_working_copy_locator(root, &resource.current_version)?;
    let saved = resolve_working_copy_locator(root, &resource.saved_version)?;
    let inspection = inspect_scenario_events_xml(&current.join("scenario_events.xml"))?;
    inspect_scenario_events_xml(&saved.join("scenario_events.xml"))?;
    Ok(ImportedEventDocument {
        source_path: required_source_path(resource)?,
        working_copy_path: current,
        saved_working_copy_path: saved,
        deployed_working_copy_path: resolve_deployed_working_copy_path(root, resource)?,
        source_baseline_sha256: resource.source_baseline_sha256.clone(),
        contract: inspection.contract,
        document: inspection.document,
        popup_layout: inspection.popup_layout,
    })
}

pub(super) fn resolve_deployed_working_copy_path(
    root: &Path,
    resource: &ProjectSessionResource,
) -> Result<PathBuf, CommandError> {
    resolve_working_copy_locator(
        root,
        resource
            .deployed_version
            .as_deref()
            .unwrap_or(&resource.saved_version),
    )
}

pub(crate) fn package_preview(import_id: &str, imported: &ImportedPackage) -> ImportPreview {
    let capability_report = project_artifact_capability_report(
        &imported.working_copy_path,
        &imported.contract,
        &imported.maps,
    );
    package_preview_with_report(import_id, imported, &capability_report)
}

pub(crate) fn package_preview_with_report(
    import_id: &str,
    imported: &ImportedPackage,
    capability_report: &ProjectArtifactCapabilityReport,
) -> ImportPreview {
    let maps = imported
        .maps
        .values()
        .map(|map| ImportedMapSummary {
            movement_rules: map.movement_rules(),
            map_id: map.map_id,
            name: map.name.clone(),
            width: map.width,
            height: map.height,
            grid_size: map.grid_size,
            area_count: map.area_count(),
            adjacency: map.adjacency.clone(),
            blocked_edges: map.blocked_edges.clone(),
            one_way_edges: map.one_way_edges.clone(),
            wrap_x: map.wrap_x,
            presentation: map.presentation.clone(),
            annotations: map.annotations.clone(),
            annotation_assets: map.annotation_assets.clone(),
            capabilities: capability_report.capabilities_by_map[&map.map_id].clone(),
        })
        .collect::<Vec<_>>();
    let grid_sizes = imported
        .maps
        .values()
        .map(|map| map.grid_size)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    ImportPreview {
        import_id: import_id.into(),
        artifact_path: imported.source_path.to_string_lossy().into_owned(),
        artifact_kind: imported.contract.artifact_kind_name(),
        working_copy_path: imported.working_copy_path.to_string_lossy().into_owned(),
        map_ids: imported.maps.keys().copied().collect(),
        grid_sizes,
        map_count: maps.len(),
        maps,
        scenario: None,
        scenario_world_wrap_eligibility: None,
        scenario_area_enable_state: None,
        scenario_events: None,
        event_assets: Vec::new(),
        event_popup_layout: None,
        migration_report: imported.migration_report.clone(),
        capabilities: capability_report.capabilities.clone(),
    }
}

pub(crate) fn scenario_preview(import_id: &str, imported: &ImportedScenario) -> ImportPreview {
    ImportPreview {
        import_id: import_id.into(),
        artifact_path: imported.source_path.to_string_lossy().into_owned(),
        artifact_kind: "remake-scenario-xml".into(),
        working_copy_path: imported.working_copy_path.to_string_lossy().into_owned(),
        map_ids: vec![imported.scenario.map_id],
        grid_sizes: Vec::new(),
        map_count: 0,
        maps: Vec::new(),
        scenario: Some(imported.scenario.clone()),
        scenario_world_wrap_eligibility: Some(imported.world_wrap_eligibility.clone()),
        scenario_area_enable_state: imported.area_enable_state.clone(),
        scenario_events: None,
        event_assets: Vec::new(),
        event_popup_layout: None,
        migration_report: None,
        capabilities: scenario_capabilities(
            imported.scenario.mode,
            &imported.world_wrap_eligibility,
            imported.area_enable_state.as_ref(),
        ),
    }
}

pub(crate) fn event_preview(import_id: &str, imported: &ImportedEventDocument) -> ImportPreview {
    ImportPreview {
        import_id: import_id.into(),
        artifact_path: imported.source_path.to_string_lossy().into_owned(),
        artifact_kind: "remake-scenario-events-xml".into(),
        working_copy_path: imported.working_copy_path.to_string_lossy().into_owned(),
        map_ids: Vec::new(),
        grid_sizes: Vec::new(),
        map_count: 0,
        maps: Vec::new(),
        scenario: None,
        scenario_world_wrap_eligibility: None,
        scenario_area_enable_state: None,
        scenario_events: Some(imported.document.clone()),
        event_assets: imported.contract.assets.clone(),
        event_popup_layout: imported.popup_layout.clone(),
        migration_report: None,
        capabilities: event_capabilities(),
    }
}

pub(super) fn verify_terminal_state(
    checkpoint: &ProjectSessionCheckpoint,
    scan: &SemanticHistoryScan,
) -> Result<(), CommandError> {
    if !checkpoint.pending_adoptions.is_empty() {
        return Err(CommandError::new(
            "SESSION_PENDING_ADOPTION",
            "会话仍引用未确认接管的批事务，必须先在恢复中心处理",
            false,
        ));
    }
    if !scan.issues.is_empty() {
        return Err(invalid_history());
    }
    if scan.manifest.project_root != checkpoint.project_root
        || scan.manifest.working_copy_root != checkpoint.working_copy_root
    {
        return Err(invalid_history());
    }
    let Some(last) = scan.events.last() else {
        return Err(invalid_history());
    };
    if last.payload.revision_after != checkpoint.revision {
        return Err(invalid_history());
    }
    let mut resources = BTreeMap::new();
    for event in &scan.events {
        for change in &event.payload.resource_changes {
            match &change.after {
                Some(after) => {
                    resources.insert(change.resource_id.clone(), after.clone());
                }
                None => {
                    resources.remove(&change.resource_id);
                }
            }
        }
    }
    let checkpoint_resources = checkpoint
        .resources
        .iter()
        .cloned()
        .map(|resource| (resource.resource_id.clone(), resource))
        .collect::<BTreeMap<_, _>>();
    if resources != checkpoint_resources {
        return Err(invalid_history());
    }
    Ok(())
}

pub(super) fn session_scan_issues(scan: &SemanticHistoryScan) -> Vec<ValidationIssue> {
    scan.issues
        .iter()
        .map(|issue| session_issue(format!("{}：{}", issue.path.display(), issue.message)))
        .collect()
}

pub(super) fn session_issue(message: impl Into<String>) -> ValidationIssue {
    ValidationIssue::warning("SESSION_NOT_RESTORABLE", message)
}

pub(super) fn inspect_scenario_xml_from_root(
    root: &Path,
) -> Result<adapters::ScenarioXmlInspection, CommandError> {
    let mut candidates = std::fs::read_dir(root)
        .map_err(|error| CommandError::new("SESSION_RESOURCE_INVALID", error.to_string(), false))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| CommandError::new("SESSION_RESOURCE_INVALID", error.to_string(), false))?;
    candidates.sort_by_key(|entry| entry.file_name());
    let candidates = candidates
        .into_iter()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(adapters::is_scenario_xml_file_name)
        })
        .collect::<Vec<_>>();
    if candidates.len() != 1 {
        return Err(CommandError::new(
            "SESSION_RESOURCE_INVALID",
            "场景工作副本必须且只能包含一个受支持的场景 XML 主文件",
            false,
        ));
    }
    inspect_scenario_xml(&candidates[0].path())
}

pub(super) fn map_by_id(
    maps: &[domain::CanonicalMap],
    map_id: u32,
) -> Result<domain::CanonicalMap, CommandError> {
    maps.iter()
        .find(|map| map.map_id == map_id)
        .cloned()
        .ok_or_else(invalid_history)
}

pub(super) fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

pub(super) fn selected_areas(
    areas: &BTreeMap<u32, CanonicalArea>,
    ids: &BTreeSet<u32>,
) -> Result<BTreeMap<u32, CanonicalArea>, CommandError> {
    ids.iter()
        .map(|id| {
            areas
                .get(id)
                .cloned()
                .map(|area| (*id, area))
                .ok_or_else(invalid_history)
        })
        .collect()
}

pub(super) fn changed_event_asset(
    before: &adapters::ScenarioEventsXmlContract,
    after: &adapters::ScenarioEventsXmlContract,
) -> Result<Option<String>, CommandError> {
    let changes = before
        .assets
        .iter()
        .map(|asset| asset.relative_path.as_str())
        .chain(
            after
                .assets
                .iter()
                .map(|asset| asset.relative_path.as_str()),
        )
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|path| {
            before
                .assets
                .iter()
                .find(|asset| asset.relative_path == **path)
                != after
                    .assets
                    .iter()
                    .find(|asset| asset.relative_path == **path)
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if changes.len() > 1 {
        return Err(invalid_history());
    }
    Ok(changes.into_iter().next())
}

pub(super) fn required_source_path(resource: &ProjectSessionResource) -> Result<PathBuf, CommandError> {
    resource
        .source_path
        .as_ref()
        .map(PathBuf::from)
        .ok_or_else(|| {
            CommandError::new(
                "SESSION_RESOURCE_INVALID",
                format!("会话资源 {} 缺少来源路径", resource.resource_id),
                false,
            )
        })
}

pub(super) fn canonical_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| {
        CommandError::new(
            "SESSION_RESOURCE_INVALID",
            format!("无法读取{label}：{error}"),
            false,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "SESSION_RESOURCE_INVALID",
            format!("{label}必须是非符号链接目录"),
            false,
        ));
    }
    std::fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "SESSION_RESOURCE_INVALID",
            format!("无法解析{label}：{error}"),
            false,
        )
    })
}

pub(super) fn invalid_history() -> CommandError {
    CommandError::new(
        "SESSION_HISTORY_INVALID",
        "语义历史状态机、资源迁移或领域差异不一致",
        false,
    )
}
