use super::*;

#[derive(Default)]
pub(super) struct MapCleanup {
    pub removals: BTreeSet<String>,
    pub scenario_files: BTreeSet<String>,
    preserved_scenario_files: BTreeSet<String>,
    expected_music: Option<domain::CanonicalBattleMusicProject>,
    pub map_file_count: usize,
    pub scenario_file_count: usize,
    pub event_file_count: usize,
    pub related_file_count: usize,
    pub written: usize,
}



pub(super) fn stage_map_cleanup_batch(
    root: &Path, assets: &Path, staged: &Path, inventory: &MapReplacementInventory,
    removed_ids: &BTreeSet<u32>,
) -> Result<(MapCleanup, BTreeMap<String, Vec<u8>>), CommandError> {
    let metadata = ["conquestlist.xml", "battlelist.xml", CONQUEST_COUNTRY_BINDINGS_FILE,
        MAP_DISPLAY_FILE, "bgmconfig.xml", "scenario_events.xml"];
    let mut originals = BTreeMap::new();
    for name in metadata {
        match fs::read(assets.join(name)) {
            Ok(bytes) => {
                write_atomic(&staged.join(name), &bytes)?;
                originals.insert(name.to_owned(), bytes);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Err(error) => return Err(cleanup_error(format!("无法读取清理元数据 {name}：{error}"))),
        }
    }
    let mut readback_assets = BTreeSet::new();
    for battle in adapters::inspect_battle_presentation(assets)?.battles {
        if let Some(cover) = battle.cover_asset.filter(|cover| cover.managed) {
            match fs::symlink_metadata(assets.join(&cover.path)) {
                Ok(metadata) if metadata.is_file() && !source_entry_is_link_like(&metadata) => {
                    readback_assets.insert(cover.path);
                }
                Ok(metadata) if metadata.is_dir() && !source_entry_is_link_like(&metadata) => {
                    fs::create_dir_all(staged.join(cover.path)).map_err(|error| cleanup_error(error.to_string()))?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                _ => return Err(cleanup_error("战役封面文件身份在清理准备期间变化")),
            }
        }
    }
    if originals.contains_key("bgmconfig.xml") {
        
        
        let music = adapters::inspect_battle_music(assets)?;
        readback_assets.extend(music.files.into_keys().filter(|path| path != "bgmconfig.xml"));
    }
    for path in readback_assets {
        let target = staged.join(&path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| cleanup_error(error.to_string()))?;
        }
        if fs::hard_link(assets.join(&path), &target).is_err() {
            fs::copy(assets.join(&path), &target).map_err(|error| cleanup_error(error.to_string()))?;
        }
    }
    let cleanup = stage_map_cleanup(root, assets, staged, inventory, removed_ids)?;
    let mut writes = BTreeMap::new();
    for name in metadata {
        if cleanup.removals.contains(name) { continue; }
        match fs::read(staged.join(name)) {
            Ok(bytes) if originals.get(name) != Some(&bytes) => { writes.insert(name.to_owned(), bytes); }
            Ok(_) => {},
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !originals.contains_key(name) => {},
            Err(error) => return Err(cleanup_error(format!("无法回读清理元数据 {name}：{error}"))),
        }
    }
    let path_key = |path: &str| {
        let path = path.replace('\\', "/");
        if cfg!(windows) { path.to_lowercase() } else { path }
    };
    let changed_paths = cleanup.removals.iter().chain(writes.keys())
        .map(|path| path_key(path)).collect::<BTreeSet<_>>();
    if cleanup.preserved_scenario_files.iter().any(|path| changed_paths.contains(&path_key(path))) {
        return Err(cleanup_error("清理事务包含保留剧本资源，已取消操作"));
    }
    if let Some(expected) = &cleanup.expected_music {
        for path in &cleanup.removals {
            
            match fs::remove_file(staged.join(path)) {
                Ok(()) => {},
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                Err(error) => return Err(cleanup_error(error.to_string())),
            }
        }
        if &adapters::inspect_battle_music(staged)?.project != expected {
            return Err(cleanup_error("清理剧本音乐后保留配置发生变化，已取消操作"));
        }
    }
    Ok((cleanup, writes))
}

fn cleanup_error(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_CLEANUP_BLOCKED", message, false)
}


pub(super) fn stage_map_cleanup(
    root: &Path, assets: &Path, staged: &Path, inventory: &MapReplacementInventory,
    removed_ids: &BTreeSet<u32>,
) -> Result<MapCleanup, CommandError> {
    let mut cleanup = MapCleanup::default();
    if removed_ids.is_empty() { return Ok(cleanup); }
    cleanup.removals.extend(inventory.selected_cleanup_files(removed_ids));
    cleanup.map_file_count = cleanup.removals.len();
    let resources = discover_scenario_resources(root)?;
    let mut enable_owners = BTreeMap::<String, BTreeSet<String>>::new();
    let mut all_scenarios = BTreeSet::new();
    for resource in &resources {
        let inspection = inspect_scenario_xml(Path::new(&resource.artifact_path))?;
        all_scenarios.insert(resource.file_name.clone());
        if let Some(file) = inspection.scenario.areas_enable {
            enable_owners.entry(file).or_default().insert(resource.file_name.clone());
        }
        if removed_ids.contains(&inspection.scenario.map_id) {
            cleanup.scenario_files.insert(resource.file_name.clone());
        }
    }
    for name in ["conquest.xml", "tutorails.xml"] {
        if !assets.join(name).is_file() { continue; }
        let inspection = inspect_legacy_map_scenario_xml(&assets.join(name))?;
        all_scenarios.insert(name.into());
        if let Some(file) = inspection.areas_enable {
            enable_owners.entry(file).or_default().insert(name.into());
        }
        if removed_ids.contains(&inspection.map_id) { cleanup.scenario_files.insert(name.into()); }
    }
    for file in &cleanup.scenario_files {
        cleanup.removals.insert(file.clone());
        let conventional = Path::new(file).with_extension("bin").to_string_lossy().into_owned();
        if assets.join(&conventional).is_file()
            && enable_owners.get(&conventional).is_none_or(|owners| owners.is_subset(&cleanup.scenario_files)) {
            cleanup.removals.insert(conventional);
        }
    }
    
    for (file, owners) in &enable_owners {
        if owners.is_subset(&cleanup.scenario_files) && assets.join(file).is_file() {
            cleanup.removals.insert(file.clone());
        }
        if !owners.is_subset(&cleanup.scenario_files) && assets.join(file).is_file() {
            cleanup.preserved_scenario_files.insert(file.clone());
        }
    }
    for file in all_scenarios.difference(&cleanup.scenario_files) {
        cleanup.preserved_scenario_files.insert(file.clone());
        let enable = Path::new(file).with_extension("bin").to_string_lossy().into_owned();
        if assets.join(&enable).is_file() { cleanup.preserved_scenario_files.insert(enable); }
    }
    cleanup.scenario_file_count = cleanup.removals.len() - cleanup.map_file_count;
    if cleanup.scenario_files.contains("tutorails.xml") {
        cleanup.removals.extend(inventory.related_files.iter()
            .filter(|path| is_legacy_tutorial_script_file_name(path)).cloned());
    }
    cleanup.related_file_count = cleanup.removals.len() - cleanup.map_file_count - cleanup.scenario_file_count;

    let conquest_before = adapters::inspect_conquest_list(assets)?;
    let battle_before = adapters::inspect_battle_presentation(assets)?;
    let identity = inspect_scenario_runtime_identity(root, &resources, &conquest_before, &battle_before)?;
    let removed_entries = identity.entries.iter()
        .filter(|entry| cleanup.scenario_files.contains(&entry.scenario_file_name)).collect::<Vec<_>>();
    let conquest_names = removed_entries.iter().filter(|entry| entry.mode == domain::CanonicalScenarioMode::Conquest)
        .map(|entry| entry.display_name.clone()).collect::<BTreeSet<_>>();
    let battle_names = removed_entries.iter().filter(|entry| entry.mode == domain::CanonicalScenarioMode::Battle)
        .map(|entry| entry.display_name.clone()).collect::<BTreeSet<_>>();
    if !conquest_names.is_empty() && identity.conquest_resource_offset.is_none() {
        return Err(cleanup_error("无法确定征服清单与物理剧本的编号关系，请先修复工程运行身份"));
    }
    for (file, names) in [("conquestlist.xml", &conquest_names), ("battlelist.xml", &battle_names)] {
        cleanup.written += prune_entries(staged, file, "battlelist", "battle", "name", names)?;
    }
    let mut conquest_expected = conquest_before.clone();
    conquest_expected.entries.retain(|entry| !conquest_names.contains(&entry.name));
    let conquest_after = adapters::inspect_conquest_list(staged)?;
    conquest_expected.file = conquest_after.file.clone();
    for entry in &mut conquest_expected.entries {
        if let Some(actual) = conquest_after.entries.iter().find(|actual| actual.display_index == entry.display_index) {
            entry.source_ordinal = actual.source_ordinal;
        }
    }
    if conquest_expected != conquest_after { return Err(cleanup_error("清理征服后保留条目发生变化")); }
    let mut battle_expected = battle_before.clone();
    battle_expected.battles.retain(|entry| !battle_names.contains(&entry.name));
    let battle_after = adapters::inspect_battle_presentation(staged)?;
    battle_expected.file = battle_after.file.clone();
    if battle_expected != battle_after { return Err(cleanup_error("清理战役后保留条目发生变化")); }
    if !removed_entries.is_empty() {
        ensure_sparse_selection_runtime(root, &conquest_after, &battle_after)?;
    }

    if assets.join(CONQUEST_COUNTRY_BINDINGS_FILE).is_file() {
        let before = inspect_conquest_country_bindings_xml(&assets.join(CONQUEST_COUNTRY_BINDINGS_FILE))?;
        let ids = cleanup.scenario_files.iter().filter_map(|file| file.strip_prefix("conquest_")?.strip_suffix(".xml"))
            .map(str::to_owned).collect::<BTreeSet<_>>();
        cleanup.written += prune_entries(staged, CONQUEST_COUNTRY_BINDINGS_FILE,
            "ew3_conquest_country", "conquest", "id", &ids)?;
        let expected = before.into_iter().filter(|id| !ids.contains(&id.to_string())).collect::<BTreeSet<_>>();
        if inspect_conquest_country_bindings_xml(&staged.join(CONQUEST_COUNTRY_BINDINGS_FILE))? != expected {
            return Err(cleanup_error("清理征服国家绑定结果不一致"));
        }
    }
    let mut display = inspect_map_display(assets)?;
    if display.initialized {
        let before = display.clone();
        display.scenario_overrides.retain(|entry| !cleanup.scenario_files.contains(&entry.scenario_id));
        display.fog_overrides.retain(|entry| !cleanup.scenario_files.contains(&entry.scenario_id));
        if display != before {
            let generated = adapters::generate_map_display(display.global_scale_percent,
                &display.scenario_overrides, &display.fog_overrides)?;
            write_atomic(&staged.join(MAP_DISPLAY_FILE), &generated.bytes)?;
            if inspect_map_display(staged)? != generated.project { return Err(cleanup_error("地图显示设置清理结果不一致")); }
            cleanup.written += 1;
        }
    }
    cleanup_music(assets, staged, &mut cleanup)?;
    cleanup.related_file_count = cleanup.removals.len() - cleanup.map_file_count - cleanup.scenario_file_count;
    cleanup_events(assets, staged, inventory, &all_scenarios, &mut cleanup)?;
    Ok(cleanup)
}

pub(super) fn verify_retained_scenarios(assets: &Path, staged: &Path, cleanup: &MapCleanup) -> Result<(), CommandError> {
    for file in &cleanup.preserved_scenario_files {
        let before = fs::read(assets.join(file)).map_err(|error| cleanup_error(error.to_string()))?;
        let after = fs::read(staged.join(file)).map_err(|error| cleanup_error(format!("保留剧本资源 {file} 无法读取：{error}")))?;
        if before != after { return Err(cleanup_error(format!("保留剧本资源 {file} 发生变化，已取消操作"))); }
    }
    if let Some(expected) = &cleanup.expected_music {
        if &adapters::inspect_battle_music(staged)?.project != expected {
            return Err(cleanup_error("清理剧本音乐后保留配置发生变化，已取消操作"));
        }
    }
    Ok(())
}

fn cleanup_music(assets: &Path, staged: &Path, cleanup: &mut MapCleanup) -> Result<(), CommandError> {
    if !assets.join("bgmconfig.xml").is_file() || cleanup.scenario_files.is_empty() { return Ok(()); }
    let before = adapters::inspect_battle_music(assets)?.project;
    let mut expected = before.clone();
    expected.assignments.retain(|entry| {
        let removed = match entry.scope_kind {
            domain::BattleMusicScopeKind::Scenario => cleanup.scenario_files.contains(&entry.scope_id),
            domain::BattleMusicScopeKind::Conquest => cleanup.scenario_files.contains(&format!("conquest_{}.xml", entry.scope_id)),
            domain::BattleMusicScopeKind::Campaign => false,
        };
        if removed { cleanup.removals.insert(entry.path.clone()); }
        !removed
    });
    if expected.assignments == before.assignments { return Ok(()); }
    if expected.assignments.is_empty() {
        cleanup.removals.insert("bgmconfig.xml".into());
    } else {
        let config = adapters::encode_battle_music_config(&expected.assignments)?;
        write_atomic(&staged.join("bgmconfig.xml"), &config)?;
        cleanup.written += 1;
    }
    expected.initialized = !expected.tracks.is_empty() || !expected.assignments.is_empty();
    cleanup.expected_music = Some(expected);
    Ok(())
}

fn prune_entries(staged: &Path, file: &str, root: &str, child: &str, attr: &str, values: &BTreeSet<String>) -> Result<usize, CommandError> {
    if values.is_empty() || !staged.join(file).is_file() { return Ok(0); }
    let source = fs::read(staged.join(file)).map_err(|error| CommandError::internal(error.to_string()))?;
    let bytes = adapters::remove_xml_resource_entries(&source, root, child, attr, values)?;
    if bytes == source { return Ok(0); }
    write_atomic(&staged.join(file), &bytes)?;
    Ok(1)
}

fn cleanup_events(assets: &Path, staged: &Path, inventory: &MapReplacementInventory,
    all_scenarios: &BTreeSet<String>, cleanup: &mut MapCleanup) -> Result<(), CommandError> {
    let event_path = assets.join("scenario_events.xml");
    if event_path.is_file() {
        let before = adapters::inspect_scenario_events_xml(&event_path)?;
        let mut indexes = BTreeSet::new();
        for (index, binding) in before.document.scenarios.iter().enumerate() {
            let matched = all_scenarios.iter().filter(|file| event_binding_matches_scenario_file(binding, file))
                .collect::<Vec<_>>();
            if !matched.iter().any(|file| cleanup.scenario_files.contains(*file)) { continue; }
            if matched.iter().any(|file| !cleanup.scenario_files.contains(*file)) {
                return Err(cleanup_error(format!("事件绑定 {} 同时指向待删除和保留剧本，请先修复冲突", binding.display_key())));
            }
            indexes.insert(index as u32);
        }
        if !indexes.is_empty() {
            let state = adapters::encode_event_scenario_removal_batch(assets, &before.contract, &indexes)?;
            write_atomic(&staged.join(&state.relative_path), &state.bytes)?;
            cleanup.written += 1;
            let after = adapters::parse_scenario_events_xml(&fs::read(staged.join(&state.relative_path))
                .map_err(|error| cleanup_error(error.to_string()))?)?;
            let previous_refs = crate::event_materialization::referenced_event_asset_paths(&before.document, before.popup_layout.as_ref());
            let remaining_refs = crate::event_materialization::referenced_event_asset_paths(&after, before.popup_layout.as_ref());
            
            let media_ownership_known = !before.root_extensions_present
                && !after.scenarios.iter().any(|binding| binding.extensions_present
                    || binding.events.iter().any(|event| event.extension_locked))
                && !assets.join("conquest_events.xml").is_file();
            if media_ownership_known {
                cleanup.removals.extend(previous_refs.difference(&remaining_refs)
                    .filter(|path| inventory.event_files.contains(path)).cloned());
            }
        }
    }
    if all_scenarios.is_subset(&cleanup.scenario_files) && assets.join("conquest_events.xml").is_file() {
        cleanup.removals.insert("conquest_events.xml".into());
    }
    cleanup.event_file_count = cleanup.removals.len() - cleanup.map_file_count
        - cleanup.scenario_file_count - cleanup.related_file_count;
    Ok(())
}

pub(crate) fn ensure_sparse_selection_runtime(root: &Path, conquest: &domain::CanonicalConquestListProject,
    battle: &domain::CanonicalBattlePresentationProject) -> Result<(), CommandError> {
    let conquest_sparse = conquest.entries.iter().enumerate().any(|(index, entry)| entry.display_index as usize != index + 1);
    let mut series = BTreeMap::<String, Vec<u32>>::new();
    for entry in &battle.battles {
        if matches!(entry.series.as_str(), "axis" | "allies" | "wto" | "nato") {
            series.entry(entry.series.clone()).or_default().push(entry.level);
        }
    }
    let battle_sparse = series.values_mut().any(|levels| {
        levels.sort_unstable();
        levels.iter().enumerate().any(|(index, level)| *level as usize != index + 1)
    });
    for (required, file, marker) in [
        (conquest_sparse, "ConquestPaging.cpp", "#define WC2_SPARSE_CONQUEST_INDEX_VERSION 1"),
        (battle_sparse, "CampaignSize.cpp", "#define WC2_SPARSE_BATTLE_INDEX_VERSION 1"),
    ] {
        if !required { continue; }
        let path = root.join("app/src/main/cpp/code").join(file);
        let source = fs::read_to_string(path).map_err(|_| cleanup_error("目标游戏工程不支持删除中间剧本，请先更换最新游戏工程并迁移当前数据"))?;
        let cmake = fs::read_to_string(root.join("app/src/main/cpp/CMakeLists.txt"))
            .map_err(|error| cleanup_error(format!("无法读取游戏编译清单：{error}")))?;
        let compiled = format!("code/{file}");
        if !source.lines().any(|line| line.trim() == marker)
            || !cmake.lines().any(|line| line.trim() == compiled)
            || (file == "CampaignSize.cpp" && (!source.contains("return CountListedBattles(SeriesID);")
                || !cmake.lines().any(|line| line.trim() == "code/BattleEntryFallback.cpp")))
            || (file == "ConquestPaging.cpp" && !source.contains("g_conquestDisplayOrder.size()")) {
            return Err(cleanup_error("目标游戏工程不支持删除中间剧本，请先更换最新游戏工程并迁移当前数据"));
        }
    }
    Ok(())
}
