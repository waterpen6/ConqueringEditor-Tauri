use super::*;
#[path = "project_map_catalog_cache.rs"]
mod catalog_cache;
#[path = "project_map_delete.rs"]
mod deletion;
#[path = "project_map_append.rs"]
mod append;
#[path = "project_map_cleanup.rs"]
mod cleanup;
#[path = "project_map_country_cleanup.rs"]
mod country_cleanup;
#[path = "project_map_country_preservation.rs"]
mod country_preservation;
#[path = "project_map_tuning.rs"]
mod tuning;
pub(crate) use cleanup::ensure_sparse_selection_runtime;
#[cfg(test)]
#[path = "project_map_management_tests.rs"]
mod tests;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMapCatalogEntry {
    pub map_id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub area_count: u32,
    pub scenario_files: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMapCatalog {
    pub root_path: String,
    pub maps: Vec<ProjectMapCatalogEntry>,
    pub fingerprint: String,
    pub missing_scenario_lists: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManageProjectMapPayload {
    pub root_path: String,
    pub action: String,
    pub map_id: u32,
    pub fingerprint: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub expected_name: Option<String>,
    #[serde(default)]
    pub import_id: Option<String>,
    #[serde(default)]
    pub source_map_id: Option<u32>,
    #[serde(default)]
    pub source_map_ids: Vec<u32>,
    #[serde(default)]
    pub remove_map_ids: Vec<u32>,
    #[serde(default)]
    pub remove_bindings: bool,
    #[serde(default)]
    pub remove_country_profiles: bool,
    pub confirm: bool,
}

fn temporary_snapshot() -> Result<tempfile::TempDir, CommandError> {
    tempfile::Builder::new()
        .prefix("map-management-")
        .tempdir()
        .map_err(|error| CommandError::internal(format!("无法建立地图管理副本：{error}")))
}

fn assets_fingerprint(assets: &Path) -> Result<String, CommandError> {
    directory_tree_sha256(assets, "地图管理目标资源", "MAP_MANAGEMENT_SOURCE_CHANGED")
}

fn trace_delete_phase(phase: &str, started: std::time::Instant) {
    if let Some(path) = std::env::var_os("WC2_MAP_TRANSFER_TRACE") {
        use std::io::Write;
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "[map-delete] {phase} {}ms", started.elapsed().as_millis());
        }
    }
}

impl WorkspaceService {
    fn verified_map_descriptors(&self, root: &Path, assets: &Path) -> Result<Vec<NativePackageMapManifestV3>, CommandError> {
        self.verified_map_snapshot(root, assets).map(|(maps, _)| maps)
    }

    fn verified_map_snapshot(&self, root: &Path, assets: &Path) -> Result<(Vec<NativePackageMapManifestV3>, Option<String>), CommandError> {
        for (id, imported) in &self.imported_packages {
            if (imported.source_path == root || imported.source_path == assets)
                && imported.working_copy_path == imported.deployed_working_copy_path {
                if let (Some(report), Some(contract)) = (&imported.migration_report, imported.contract.native_contract()) {
                    if adapters::native_source_matches_migration_report(&imported.source_path, report)? {
                        return Ok((contract.maps().to_vec(), Some(id.clone())));
                    }
                }
            }
        }
        let snapshot = temporary_snapshot()?;
        Ok((extract_native_source(assets, snapshot.path())?.contract.maps().to_vec(), None))
    }

    pub fn check_map_import_prerequisites(
        &self,
        revision: u64,
        import_id: Option<&str>,
        source_map_ids: &[u32],
    ) -> Result<ProjectMapCatalog, CommandError> {
        self.check_revision(Some(revision))?;
        self.ensure_no_deployment_recovery_attention()?;
        self.ensure_map_management_drafts_saved(import_id)?;
        if let Some(id) = import_id {
            self.ensure_map_import_source_supported(id, source_map_ids)?;
        }
        let catalog = self.list_project_maps()?;
        
        Ok(catalog)
    }

    fn ensure_map_import_source_supported(&self, import_id: &str, source_ids: &[u32]) -> Result<(), CommandError> {
        let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let imported = self.imported_packages.get(import_id)
            .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "请选择已导入的地图来源", false))?;
        ensure_map_import_source_supported(root, imported, source_ids)
    }

}

fn ensure_map_import_source_supported(root: &Path, imported: &ImportedPackage, source_ids: &[u32]) -> Result<(), CommandError> {
        if source_ids.is_empty() || source_ids.iter().copied().collect::<BTreeSet<_>>().len() != source_ids.len() {
            return Err(CommandError::new("UNKNOWN_MAP", "须选择至少一张地图，且编号不能重复", false));
        }
        if map_deployment_baseline::changed_map_ids(imported)?.iter().any(|id| !source_ids.contains(id)) {
            return Err(CommandError::new("MAP_MANAGEMENT_PENDING_EDITS",
                "来源包中的其它地图仍有未部署编辑，请先应用或导出这些编辑再追加单张地图", false));
        }
        let verified = load_verified_project_artifact_working_copy(&imported.working_copy_path, &imported.contract)?;
        for source_id in source_ids {
            let descriptor = imported.contract.native_map(*source_id)
                .ok_or_else(|| CommandError::new("UNKNOWN_MAP", "来源不是可部署的原生地图", false))?;
            if descriptor.grid_size != 8 || !descriptor.runtime_visuals_complete()
                || (descriptor.uses_area_mask_visuals() && !project_supports_area_mask_visuals(root)?) {
                return Err(CommandError::new("MAP_MANAGEMENT_UNSUPPORTED",
                    "来源地图运行资源不完整或目标工程不支持该地图，请另存地图包或更换来源", false));
            }
            if let Some(reason) = map_visual_scale_deployment_blocker(root, &imported.working_copy_path, descriptor)? {
                return Err(CommandError::new("MAP_MANAGEMENT_UNSUPPORTED", reason, false));
            }
            let map = verified.iter().find(|map| map.map_id == *source_id)
                .ok_or_else(|| CommandError::internal("来源地图清单与模型不一致"))?;
            if let Some(reason) = map_adjacency_deployment_blocker(root, map)? {
                return Err(CommandError::new("MAP_MANAGEMENT_UNSUPPORTED", reason, false));
            }
            if let Some(reason) = map_economy_deployment_blocker(root, map)? {
                return Err(CommandError::new("MAP_MANAGEMENT_UNSUPPORTED", reason, false));
            }
            
            for mapping in deploy_file_mappings(descriptor, *source_id)? {
                if mapping.source_path.ends_with(".xml") {
                    read_map_deployment_file(&imported.working_copy_path, descriptor, *source_id, &mapping)?;
                }
            }
        }
        Ok(())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapManagementBlocker {
    pub import_id: String,
    
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub map_ids: Vec<u32>,
}

impl WorkspaceService {
    
    pub fn map_management_blockers(&self, allowed_import: Option<&str>) -> Result<Vec<MapManagementBlocker>, CommandError> {
        let current = self.project_summary()?;
        let root = self.root.clone();
        let file_label = |path: &Path| path.file_name().map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| native_path_string(path));
        let mut blockers = Vec::new();
        for id in &current.dirty_import_ids {
            blockers.push(MapManagementBlocker { import_id: id.clone(), kind: "unsaved".into(),
                label: self.map_management_resource_label(id, &file_label), map_ids: Vec::new() });
        }
        for id in &current.pending_deployment_import_ids {
            if Some(id.as_str()) == allowed_import || current.dirty_import_ids.contains(id)
                || self.map_operation_draft_is_saved(id) { continue; }
            if let Some(package) = self.imported_packages.get(id) {
                
                
                
                if let Some(workspace) = self.working_copy_root.as_ref() {
                    if crate::map_visual_compatibility::only_automatic_visual_changes(workspace, id, package).unwrap_or(false) {
                        continue;
                    }
                }
                let project_map = root.as_ref().is_some_and(|root|
                    package.source_path == *root || package.source_path == root.join("app/src/main/assets"));
                let map_ids: Vec<u32> = map_deployment_baseline::changed_map_ids(package)
                    .map(|ids| ids.into_iter().collect()).unwrap_or_default();
                let names = package.maps.iter()
                    .filter(|(map_id, _)| map_ids.is_empty() || map_ids.contains(map_id))
                    .map(|(map_id, map)| format!("{} #{map_id}", map.name))
                    .collect::<Vec<_>>().join("、");
                blockers.push(MapManagementBlocker { import_id: id.clone(),
                    kind: if project_map { "project-map" } else { "imported-map" }.into(),
                    label: if names.is_empty() { file_label(&package.source_path) } else { names }, map_ids });
                continue;
            }
            let kind = if self.imported_scenarios.contains_key(id) || self.scenario_tombstones.contains_key(id) { "scenario" }
                else if self.imported_event_documents.contains_key(id) { "event" } else { "resource" };
            blockers.push(MapManagementBlocker { import_id: id.clone(), kind: kind.into(),
                label: self.map_management_resource_label(id, &file_label), map_ids: Vec::new() });
        }
        Ok(blockers)
    }

    fn map_management_resource_label(&self, id: &str, file_label: &dyn Fn(&Path) -> String) -> String {
        if let Some(package) = self.imported_packages.get(id) {
            let names = package.maps.values().map(|map| map.name.clone()).collect::<Vec<_>>().join("、");
            return if names.is_empty() { file_label(&package.source_path) } else { names };
        }
        if let Some(scenario) = self.imported_scenarios.get(id) {
            return format!("剧本 {}", scenario.scenario.file_name);
        }
        if let Some(scenario) = self.scenario_tombstones.get(id) { return format!("已删除剧本 {}", file_label(&scenario.source_path)); }
        if let Some(event) = self.imported_event_documents.get(id) { return format!("事件 {}", file_label(&event.source_path)); }
        id.to_owned()
    }

    fn ensure_map_management_drafts_saved(&self, allowed_import: Option<&str>) -> Result<(), CommandError> {
        let blockers = self.map_management_blockers(allowed_import)?;
        let Some(first) = blockers.first() else { return Ok(()); };
        let describe = |blocker: &MapManagementBlocker| match blocker.kind.as_str() {
            "unsaved" => format!("{} 仍有未保存的编辑", blocker.label),
            "project-map" => format!("工程地图 {} 有已保存但尚未应用到游戏工程的修改", blocker.label),
            "imported-map" => format!("已导入的地图 {} 有尚未追加到工程的修改", blocker.label),
            _ => format!("{} 有尚未应用的修改", blocker.label),
        };
        let hint = match first.kind.as_str() {
            "unsaved" => "请等待自动保存完成后重试",
            "project-map" => "请在地图管理中点击“应用地图修改”后重试",
            "imported-map" => "请先将其“追加至工程”或导出保存，避免重载工程时丢失",
            _ => "请先应用待部署资源后重试",
        };
        let summary = blockers.iter().take(3).map(describe).collect::<Vec<_>>().join("；");
        Err(CommandError::new("MAP_MANAGEMENT_PENDING_EDITS", format!("{summary}。{hint}"), false)
            .details(serde_json::json!({ "blockers": blockers })))
    }

    pub fn list_project_maps(&self) -> Result<ProjectMapCatalog, CommandError> {
        self.project_map_catalog(false)
    }

    pub fn list_project_map_summaries(&self) -> Result<ProjectMapCatalog, CommandError> {
        self.project_map_catalog(true)
    }

    fn project_map_catalog(&self, summary_only: bool) -> Result<ProjectMapCatalog, CommandError> {
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets = root.join("app/src/main/assets");
        let descriptors = summary_only.then(|| self.imported_packages.values().find_map(|imported| {
            ((imported.source_path == *root || imported.source_path == assets)
                && imported.working_copy_path == imported.deployed_working_copy_path)
                .then(|| imported.contract.native_contract().map(|contract| contract.maps().to_vec())).flatten()
        })).flatten();
        if summary_only && descriptors.is_none() { return self.list_project_maps(); }
        let metadata_before = summary_only.then(|| inspect_project_map_resource_state(root)).transpose()?;
        let fingerprint = if summary_only { String::new() } else { assets_fingerprint(&assets)? };
        let root_path = native_path_string(root);
        if let Some(catalog) = self.working_copy_root.as_ref()
            .and_then(|cache_root| catalog_cache::load(cache_root, &root_path, &fingerprint))
        {
            return Ok(catalog);
        }
        let descriptors = match descriptors {
            Some(descriptors) => descriptors,
            None => self.verified_map_descriptors(root, &assets)?,
        };
        let names = adapters::read_native_map_names(&assets)?;
        let mut references = BTreeMap::<u32, Vec<String>>::new();
        for resource in discover_scenario_resources(root)? {
            let scenario = inspect_scenario_xml(Path::new(&resource.artifact_path))?;
            references
                .entry(scenario.scenario.map_id)
                .or_default()
                .push(resource.file_name);
        }
        for name in ["conquest.xml", "tutorails.xml"] {
            if assets.join(name).is_file() {
                let scenario = inspect_legacy_map_scenario_xml(&assets.join(name))?;
                references.entry(scenario.map_id).or_default().push(name.into());
            }
        }
        let maps = descriptors
            .iter()
            .map(|map| ProjectMapCatalogEntry {
                map_id: map.map_id,
                name: names.get(&map.map_id).cloned().unwrap_or_else(|| map.name.clone()),
                width: map.width,
                height: map.height,
                area_count: map.area_count,
                scenario_files: references.remove(&map.map_id).unwrap_or_default(),
            })
            .collect();
        if if let Some(before) = metadata_before {
            inspect_project_map_resource_state(root)? != before
        } else { assets_fingerprint(&assets)? != fingerprint } {
            return Err(CommandError::new(
                "MAP_MANAGEMENT_SOURCE_CHANGED",
                "地图目录读取期间发生变化，请刷新",
                true,
            ));
        }
        let catalog = ProjectMapCatalog {
            root_path,
            maps,
            fingerprint,
            missing_scenario_lists: !assets.join("battlelist.xml").is_file()
                || !assets.join("conquestlist.xml").is_file(),
        };
        if let Some(cache_root) = self.working_copy_root.as_ref().filter(|_| !summary_only) {
            if let Err(error) = catalog_cache::save(cache_root, &catalog) {
                #[cfg(debug_assertions)]
                eprintln!("[project-cache] map-catalog write failed: {}", error.message);
                let _ = error;
            }
        }
        Ok(catalog)
    }

    pub fn manage_project_map(
        &mut self,
        request: CommandEnvelope<ManageProjectMapPayload>,
    ) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        let started = std::time::Instant::now();
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        self.ensure_no_deployment_recovery_attention()?;
        let payload = &request.payload;
        if (!payload.remove_map_ids.is_empty() || payload.remove_bindings)
            && !matches!(payload.action.as_str(), "import" | "delete") {
            return Err(CommandError::new("INVALID_MAP_MANAGEMENT_ACTION", "仅导入或删除地图可以清理旧地图绑定", false));
        }
        if payload.remove_country_profiles
            && (payload.action != "import" || payload.remove_map_ids.is_empty() || !payload.remove_bindings) {
            return Err(CommandError::new("INVALID_MAP_MANAGEMENT_ACTION",
                "只有导入地图并明确清理旧地图时，才能删除国家静态资料", false));
        }
        if !payload.confirm {
            return Err(CommandError::new(
                "MAP_MANAGEMENT_CONFIRMATION_REQUIRED",
                "请确认地图管理操作",
                false,
            ));
        }
        let allowed_import = if matches!(payload.action.as_str(), "add" | "import") {
            payload.import_id.as_deref()
        } else {
            None
        };
        if payload.action != "rename" { self.ensure_map_management_drafts_saved(allowed_import)?; }
        if !matches!(
            payload.action.as_str(),
            "add" | "import" | "rename" | "delete" | "initialize"
        ) {
            return Err(CommandError::new(
                "INVALID_MAP_MANAGEMENT_ACTION",
                "未知地图管理操作",
                false,
            ));
        }
        let root = self
            .root
            .clone()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets = root.join("app/src/main/assets");
        if payload.root_path != native_path_string(&root) {
            return Err(CommandError::new("MAP_MANAGEMENT_PROJECT_CHANGED", "当前工程已经切换，请重新打开地图管理", true));
        }
        if payload.fingerprint.is_empty() && !(payload.action == "rename" && payload.expected_name.is_some()) {
            return Err(CommandError::new(
                "MAP_MANAGEMENT_SOURCE_CHANGED",
                "工程资源已变化，请刷新地图管理后重试",
                true,
            ));
        }
        if payload.action == "rename" {
            if payload.expected_name.is_none() && assets_fingerprint(&assets)? != payload.fingerprint {
                return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "工程资源已变化，请刷新地图管理后重试", true));
            }
            return self.rename_project_map_metadata(request);
        }
        let ((mut maps, verified_import), prepared_source) = std::thread::scope(|scope| {
            let target = scope.spawn(|| assets_fingerprint(&assets));
            let source = if matches!(payload.action.as_str(), "add" | "import") {
                let imported = payload.import_id.as_ref().and_then(|id| self.imported_packages.get(id))
                    .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "请选择已导入的地图来源", false))?;
                let ids = if payload.action == "import" { payload.source_map_ids.clone() }
                    else { vec![payload.source_map_id.ok_or_else(|| CommandError::new("UNKNOWN_MAP", "缺少来源地图编号", false))?] };
                let root = &root;
                Some(scope.spawn(move || {
                    let fingerprint = assets_fingerprint(&imported.working_copy_path)?;
                    ensure_map_import_source_supported(root, imported, &ids)?;
                    Ok::<_, CommandError>(fingerprint)
                }))
            } else { None };
            let snapshot = self.verified_map_snapshot(&root, &assets);
            let fingerprint = target.join().map_err(|_| CommandError::internal("工程地图校验线程异常退出"))??;
            if fingerprint != payload.fingerprint {
                return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "工程资源已变化，请刷新地图管理后重试", true));
            }
            let source = source.map(|job| job.join().map_err(|_| CommandError::internal("来源地图校验线程异常退出"))?).transpose()?;
            Ok((snapshot?, source))
        })?;
        let inventory = collect_map_replacement_inventory(&assets)?;
        if payload.action == "delete" { trace_delete_phase("source-verified", started); }
        let mut removed_ids = payload.remove_map_ids.iter().copied().collect::<BTreeSet<_>>();
        if removed_ids.len() != payload.remove_map_ids.len() {
            return Err(CommandError::new("UNKNOWN_MAP", "待清理地图编号不能重复", false));
        }
        if payload.action == "delete" { removed_ids.insert(payload.map_id); }
        if removed_ids.iter().any(|id| !maps.iter().any(|map| map.map_id == *id)) {
            return Err(CommandError::new("UNKNOWN_MAP", "待清理地图已不存在，请刷新", true));
        }
        if !removed_ids.is_empty() && !payload.remove_bindings && payload.action == "import" {
            return Err(CommandError::new("MAP_MANAGEMENT_CONFIRMATION_REQUIRED", "清理旧地图须明确确认同时删除关联剧本和专属事件", false));
        }
        if payload.action == "delete" && removed_ids.len() == maps.len() {
            return Err(CommandError::new("LAST_PROJECT_MAP", "工程须保留一张地图；可在导入新地图时删除全部旧地图", false));
        }
        let removes_all_maps = removed_ids.len() == maps.len();
        maps.retain(|map| !removed_ids.contains(&map.map_id));
        let mut source = None;
        let mut source_fingerprint = None;
        let mut additions = Vec::new();
        let mut deletion_has_no_bindings = false;
        match payload.action.as_str() {
            "add" | "import" => {
                if payload.action == "add" && (payload.map_id == 0
                    || payload.map_id > domain::MAX_NATIVE_MAP_ID
                    || maps.iter().any(|map| map.map_id == payload.map_id))
                {
                    return Err(CommandError::new(
                        "MAP_ID_CONFLICT",
                        "目标地图编号无效或已经存在，不会覆盖原地图",
                        false,
                    ));
                }
                let imported = payload
                    .import_id
                    .as_ref()
                    .and_then(|id| self.imported_packages.get(id))
                    .ok_or_else(|| {
                        CommandError::new("UNKNOWN_IMPORT", "请选择已导入的地图来源", false)
                    })?
                    .clone();
                let source_ids = if payload.action == "import" {
                    payload.source_map_ids.clone()
                } else {
                    vec![payload.source_map_id.ok_or_else(|| CommandError::new("UNKNOWN_MAP", "缺少来源地图编号", false))?]
                };
                source_fingerprint = prepared_source;
                for source_id in source_ids {
                    let mut descriptor = imported
                        .contract
                        .native_map(source_id)
                        .cloned()
                        .ok_or_else(|| CommandError::new("UNKNOWN_MAP", "来源不是可部署的原生地图", false))?;
                    preserve_project_map_name(&root, &imported.source_path, &mut descriptor)?;
                    if let Some(name) = &payload.name {
                        descriptor.name = validate_map_name(name)?;
                    }
                    let mut target = descriptor.clone();
                    target.map_id = if payload.action == "import" {
                        (1..=domain::MAX_NATIVE_MAP_ID).find(|id| {
                            !maps.iter().any(|map| map.map_id == *id)
                                && (removed_ids.contains(id) || !inventory.map_files.iter().any(|path| managed_map_file_id(path) == Some(*id)))
                        }).ok_or_else(|| CommandError::new("MAP_ID_CONFLICT", "没有可用的地图编号", false))?
                    } else { payload.map_id };
                    additions.push((descriptor, target.map_id));
                    maps.push(target);
                }
                source = Some(imported);
            }
            "delete" => {
                if payload.remove_bindings {
                    
                    
                    
                    deletion_has_no_bindings = false;
                } else {
                let conflicts =
                    inspect_preserved_related_conflicts(&root, &assets, &inventory, &maps, true);
                deletion_has_no_bindings = conflicts.scenario_count == 0 && conflicts.event_count == 0;
                if !payload.remove_bindings && !deletion_has_no_bindings {
                    return Err(CommandError::new(
                        "MAP_IN_USE",
                        format!(
                            "地图仍被剧本或事件引用，不能删除：{}",
                            conflicts.samples.join("；")
                        ),
                        false,
                    ));
                }
                }
            }
            "initialize" => {
                if !inventory.scenario_files.is_empty() {
                    return Err(CommandError::new(
                        "SCENARIO_LIST_REPAIR_BLOCKED",
                        "存在剧本文件时不能推测重建列表，请先处理运行身份报告中的冲突",
                        false,
                    ));
                }
            }
            _ => unreachable!(),
        }
        maps.sort_by_key(|map| map.map_id);
        let tuning_files = self.prepare_map_management_tuning(&assets, &removed_ids, source.as_ref(), &additions)?;
        if payload.action == "delete" { trace_delete_phase("references-checked", started); }
        if matches!(payload.action.as_str(), "add" | "import") && removed_ids.is_empty() && tuning_files.is_empty() {
            return self.append_project_map_files(&request, &root, &assets, &maps,
                source.as_ref().unwrap(), &additions, source_fingerprint.as_deref().unwrap(), verified_import.as_deref());
        }
        if payload.action == "delete" && tuning_files.is_empty() {
            return self.delete_project_map_files(&request, &root, &assets, &maps, &inventory,
                &removed_ids, verified_import.as_deref(), !deletion_has_no_bindings);
        }
        let exchange = prepare_directory_exchange_cancellable(
            &assets,
            &deployment_transaction_root(&root, DeployTargetScope::Assets),
            &request.operation_id,
            &|| false,
        )?;
        if assets_fingerprint(exchange.staging_root())? != payload.fingerprint {
            return Err(CommandError::new(
                "MAP_MANAGEMENT_SOURCE_CHANGED",
                "工程资源在事务准备期间变化，请刷新",
                true,
            ));
        }
        let cleanup = cleanup::stage_map_cleanup(&root, &assets, exchange.staging_root(), &inventory, &removed_ids)?;
        let country_cleanup = if payload.remove_country_profiles {
            self.stage_map_country_cleanup(&root, &assets, exchange.staging_root(), &cleanup.scenario_files, removes_all_maps)?
        } else {
            self.stage_map_country_preservation(&root, &assets, exchange.staging_root(), &cleanup.scenario_files)?
        };
        for path in &cleanup.removals {
            if !exchange.remove_staged_file(Path::new(path))? {
                return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "待清理资源已变化，请刷新后重试", true));
            }
        }
        let mut written = cleanup.written + country_cleanup.written;
        match payload.action.as_str() {
            "add" | "import" => {
                let imported = source.as_ref().unwrap();
                for (map, target_id) in &additions {
                    for mapping in deploy_file_mappings(map, *target_id)? {
                        if exchange.staging_root().join(&mapping.target_path).exists() {
                            return Err(CommandError::new(
                                "MAP_RESOURCE_CONFLICT",
                                format!("追加地图资源 {} 已存在", mapping.target_path),
                                false,
                            ));
                        }
                        let bytes = read_map_deployment_file(
                            &imported.working_copy_path, map, *target_id, &mapping,
                        )?;
                        exchange.stage_file(Path::new(&mapping.target_path), &bytes)?;
                        written += 1;
                    }
                }
            }
            _ => {}
        }
        if payload.action != "initialize" {
            exchange.stage_file(
                Path::new(MAP_LIST_FILE),
                &adapters::encode_native_map_list_update(&assets, &maps,
                    &removed_ids.iter().copied().chain(additions.iter().map(|(_, id)| *id)).collect())?,
            )?;
            written += 1;
            if !removed_ids.is_empty() || !matches!(payload.action.as_str(), "add" | "import") {
                let ids = maps.iter().map(|map| map.map_id).collect::<Vec<_>>();
                let (runtime, _) = select_runtime_map_id(&assets, &ids)?;
                exchange.stage_file(
                    Path::new(MAP_RUNTIME_SELECTION_FILE),
                    format!("{runtime}\n").as_bytes(),
                )?;
                written += 1;
            }
        }
        for name in ["battlelist.xml", "conquestlist.xml"] {
            if payload.action == "initialize" && !exchange.staging_root().join(name).exists() && inventory.scenario_files.is_empty() {
                exchange.stage_file(Path::new(name), b"<battlelist>\n</battlelist>\n")?;
                written += 1;
            }
        }
        for (path, bytes) in &tuning_files { exchange.stage_file(Path::new(path), bytes)?; written += 1; }
        cleanup::verify_retained_scenarios(&assets, exchange.staging_root(), &cleanup)?;
        let verified_snapshot = temporary_snapshot()?;
        
        let anchor = maps
            .first()
            .ok_or_else(|| CommandError::internal("地图管理结果没有地图"))?;
        let verified = extract_native_source(
            &exchange
                .staging_root()
                .join(format!("area{}.bin", anchor.map_id)),
            verified_snapshot.path(),
        )?;
        if payload.action != "initialize"
            && verified
                .contract
                .maps()
                .iter()
                .map(|map| (map.map_id, &map.name))
                .collect::<Vec<_>>()
                != maps
                    .iter()
                    .map(|map| (map.map_id, &map.name))
                    .collect::<Vec<_>>()
        {
            return Err(CommandError::internal("地图管理暂存结果与请求不一致"));
        }
        if assets_fingerprint(&assets)? != payload.fingerprint {
            return Err(CommandError::new(
                "MAP_MANAGEMENT_SOURCE_CHANGED",
                "工程资源在写入前变化，请刷新",
                true,
            ));
        }
        if let Some(imported) = &source {
            if Some(assets_fingerprint(&imported.working_copy_path)?) != source_fingerprint {
                return Err(CommandError::new(
                    "MAP_MANAGEMENT_SOURCE_CHANGED",
                    "来源地图在暂存期间变化，请重新导入",
                    true,
                ));
            }
        }
        let mut consumed_drafts = country_cleanup.consumed_drafts.clone();
        if tuning_files.contains_key(adapters::MAP_OBJECT_SCALE_FILE) { consumed_drafts.insert(MAP_OBJECT_SCALE_IMPORT_ID.into()); }
        let preserved_drafts = self.preserve_map_migration_drafts(&assets, exchange.staging_root(), &consumed_drafts)?;
        let committed = exchange.commit()?;
        let mut result = self.finish_map_management(&request, &root, &maps, committed.backup_path,
            written, cleanup.map_file_count, preserved_drafts)?;
        result.value.removed_scenario_file_count = cleanup.scenario_file_count;
        result.value.removed_event_file_count = cleanup.event_file_count;
        result.value.removed_related_file_count = cleanup.related_file_count;
        if !country_cleanup.removed_ids.is_empty() {
            result.warnings.push(ValidationIssue::info("MAP_IMPORT_COUNTRY_PROFILES_REMOVED",
                format!("已按导入选择清理国家静态资料：{}；原资料保留在事务备份与会话检查点中。",
                    country_cleanup.removed_ids.iter().cloned().collect::<Vec<_>>().join("、"))));
        }
        Ok(result)
    }

    fn finish_map_management(
        &mut self,
        request: &CommandEnvelope<ManageProjectMapPayload>,
        root: &Path,
        maps: &[NativePackageMapManifestV3],
        backup_path: PathBuf,
        written: usize,
        removed: usize,
        preserved_drafts: crate::map_operation_drafts::MapOperationDrafts,
    ) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        let payload = &request.payload;
        self.clear_project_session();
        let root_path = native_path_string(&root);
        let reloaded = self.open_project_preserving_map_drafts(CommandEnvelope {
            api_version: domain::API_VERSION,
            operation_id: format!("{}-reload", request.operation_id),
            expected_revision: None,
            payload: OpenProjectPayload {
                root_path: root_path.clone(),
                fresh: false,
            },
        }, preserved_drafts);
        let (reloaded_project, reload_error, revision, mut warnings) = match reloaded {
            Ok(project) => {
                let revision = project.summary.revision;
                let warnings = project.warnings.clone();
                (Some(Box::new(project)), None, revision, warnings)
            }
            Err(error) => (
                None,
                Some(DeploymentRecoveryReloadError {
                    code: error.code,
                    message: error.message,
                    retryable: error.retryable,
                }),
                0,
                Vec::new(),
            ),
        };
        warnings.push(ValidationIssue::info(
            "MAP_MANAGEMENT_BACKUP_CREATED",
            format!(
                "地图管理已完成，原资源备份：{}",
                backup_path.display()
            ),
        ));
        Ok(CommandResult {
            operation_id: request.operation_id.clone(),
            revision,
            warnings,
            value: ProjectMapReplacementResult {
                metadata_update: None,
                import_id: payload.import_id.clone().unwrap_or_default(),
                root_path,
                backup_path: native_path_string(&backup_path),
                map_ids: maps.iter().map(|map| map.map_id).collect(),
                replaced_file_count: written,
                removed_map_file_count: removed,
                removed_scenario_file_count: 0,
                removed_event_file_count: 0,
                removed_related_file_count: 0,
                reloaded_project,
                reload_error,
            },
        })
    }

    fn rename_project_map_metadata(
        &mut self,
        request: CommandEnvelope<ManageProjectMapPayload>,
    ) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        let payload = &request.payload;
        let name = validate_map_name(payload.name.as_deref().unwrap_or(""))?;
        let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?.clone();
        let assets = root.join("app/src/main/assets");
        let area = fs::symlink_metadata(assets.join(format!("area{}.bin", payload.map_id)))
            .map_err(|error| CommandError::new("UNKNOWN_MAP", format!("无法读取目标地图：{error}"), true))?;
        if source_entry_is_link_like(&area) || !area.is_file() {
            return Err(CommandError::new("UNKNOWN_MAP", "目标地图不是普通文件", false));
        }
        let metadata_paths = ["maplist.xml".to_owned(), adapters::editor_map_sidecar_name(payload.map_id)];
        let mut baselines = Vec::new();
        for path in &metadata_paths {
            let hash = match fs::symlink_metadata(assets.join(path)) {
                Ok(metadata) if metadata.is_file() && !source_entry_is_link_like(&metadata) => {
                    let bytes = fs::read(assets.join(path)).map_err(|error| CommandError::internal(error.to_string()))?;
                    Some(format!("{:x}", Sha256::digest(&bytes)))
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                _ => return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "地图名称资源不是可读取的普通文件", false)),
            };
            baselines.push(hash);
        }
        if let Some(expected) = &payload.expected_name {
            let current = adapters::read_native_map_names(&assets)?.remove(&payload.map_id)
                .or(adapters::inspect_editor_map_descriptor(&assets, payload.map_id)?.map(|map| map.name));
            if current.as_ref().is_some_and(|current| current != expected) {
                return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "地图名称已被其它操作修改，请刷新后重试", true));
            }
        }
        let list = adapters::encode_native_map_name_update(&assets, payload.map_id, &name)?;
        let sidecar = adapters::encode_editor_map_name_update(&assets, payload.map_id, &name)?;
        let (app, transactions) = deployment_recovery_roots(&root)?;
        let mut exchange = prepare_file_batch_exchange(&app, &transactions, &request.operation_id)?;
        exchange.expect_target_sha256(Path::new("src/main/assets/maplist.xml"), baselines[0].as_deref())?;
        exchange.stage_file(Path::new("src/main/assets/maplist.xml"), &list)?;
        let mut written = 1;
        if let Some(bytes) = sidecar {
            exchange.expect_target_sha256(&Path::new("src/main/assets").join(&metadata_paths[1]), baselines[1].as_deref())?;
            exchange.stage_file(&Path::new("src/main/assets").join(adapters::editor_map_sidecar_name(payload.map_id)), &bytes)?;
            written += 1;
        }
        if payload.expected_name.is_none() && assets_fingerprint(&assets)? != payload.fingerprint {
            return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "工程资源在改名前变化，请刷新后重试", true));
        }
        if baselines[1].is_none() && assets.join(&metadata_paths[1]).try_exists().map_err(|error| CommandError::internal(error.to_string()))? {
            return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "地图编辑元数据在改名期间发生变化，请重试", true));
        }
        let revision = increment_revision(self.project_summary()?.revision)?;
        let committed = exchange.commit()?;
        self.summary.as_mut().ok_or_else(|| CommandError::internal("地图改名后工程会话丢失"))?.revision = revision;
        let mut warnings = Vec::new();
        if let Err(error) = self.persist_semantic_history_operation(
            &request.operation_id, revision, SemanticHistoryOperation::ExternalRefresh,
        ) {
            warnings.push(semantic_history_warning(&request.operation_id, error));
        }
        let summary = self.project_summary()?;
        
        
        let fingerprint = if payload.expected_name.is_some() { String::new() } else { assets_fingerprint(&assets)? };
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision,
            warnings,
            value: ProjectMapReplacementResult {
                metadata_update: Some(domain::ProjectMapMetadataUpdate { change_set: None, artifact: None, retired_import_ids: Vec::new(), resource_state: inspect_project_map_resource_state(&root)?, summary, map_id: payload.map_id, name: Some(name), fingerprint }),
                import_id: String::new(), root_path: native_path_string(&root),
                backup_path: native_path_string(&committed.backup_path), map_ids: vec![payload.map_id],
                replaced_file_count: written, removed_map_file_count: 0, removed_scenario_file_count: 0,
                removed_event_file_count: 0, removed_related_file_count: 0, reloaded_project: None, reload_error: None,
            },
        })
    }
}

fn validate_map_name(name: &str) -> Result<String, CommandError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 200 || name.chars().any(char::is_control) {
        return Err(CommandError::new(
            "INVALID_MAP_NAME",
            "地图名称须为 1 到 200 个字符，不能包含控制字符",
            false,
        ));
    }
    Ok(name.to_owned())
}
