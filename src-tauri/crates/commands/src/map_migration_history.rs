use super::*;

pub(super) struct MapHistoryStaging {
    pub files: BTreeMap<String, Vec<u8>>,
    pub retained_objects: BTreeSet<String>,
    pub created_objects: BTreeSet<String>,
    pub map_ids: Vec<u32>,
}

pub(super) fn prepare_map_history(
    assets: &Path, staged: &Path, maps: &[NativePackageMapManifestV3], inventory: &MapReplacementInventory,
) -> Result<MapHistoryStaging, CommandError> {
    let mut result = MapHistoryStaging { files: BTreeMap::new(), retained_objects: BTreeSet::new(), created_objects: BTreeSet::new(), map_ids: Vec::new() };
    let staged_inventory = collect_map_replacement_inventory(staged)?;
    for map in maps {
        let map_id = map.map_id;
        if !assets.join(format!("area{map_id}.bin")).exists() { continue; }
        let current = core_fingerprint(staged, map_id, &staged_inventory)?;
        let previous = adapters::read_map_history(assets, map_id)?;
        if core_fingerprint(assets, map_id, inventory)? == current {
            if let Some(manifest) = previous {
                result.retained_objects.extend(manifest.revisions.iter().flat_map(|revision| revision.files.iter().map(|file| file.path.clone())));
                result.files.insert(format!("mapversions{map_id}.xml"), adapters::encode_map_history(&manifest)?);
                result.map_ids.push(map_id);
            }
            continue;
        }
        let mut manifest = previous.unwrap_or(adapters::MapHistoryManifest {
            version: 1, map_id, current: "legacy".into(), revisions: Vec::new(),
        });
        let previous_id = manifest.current.clone();
        if !manifest.revisions.iter().any(|revision| revision.id == previous_id) {
            ensure_history_directory(staged, map_id)?;
            let names = snapshot_names(assets, inventory, map_id)?;
            let mut files = Vec::new();
            for name in names {
                let bytes = history_file_bytes(assets, &name, map_id)?;
                let sha256 = format!("{:x}", Sha256::digest(&bytes));
                let basename = Path::new(&name).file_name().and_then(|value| value.to_str())
                    .ok_or_else(|| CommandError::internal("历史地图文件名无效"))?;
                let path = format!("maphistory/{map_id}/objects/{sha256}-{basename}");
                let target = staged.join(&path);
                if target.exists() {
                    let metadata = fs::symlink_metadata(&target).map_err(|error| CommandError::internal(error.to_string()))?;
                    if source_entry_is_link_like(&metadata) || !metadata.is_file() {
                        return Err(CommandError::new("MAP_HISTORY_INVALID", "历史资源对象不是普通文件", false));
                    }
                    if read_working_copy_file(staged, &target)? != bytes {
                        return Err(CommandError::new("MAP_HISTORY_INVALID", format!("历史资源摘要与内容不一致：{path}"), false));
                    }
                } else {
                    fs::write(&target, bytes).map_err(|error| CommandError::internal(error.to_string()))?;
                    result.created_objects.insert(path.clone());
                }
                files.push(adapters::MapHistoryFile { name, path, sha256 });
            }
            manifest.revisions.push(adapters::MapHistoryRevision { id: previous_id, files });
        }
        manifest.current = current;
        result.retained_objects.extend(manifest.revisions.iter().flat_map(|revision| revision.files.iter().map(|file| file.path.clone())));
        result.files.insert(format!("mapversions{map_id}.xml"), adapters::encode_map_history(&manifest)?);
        result.map_ids.push(map_id);
    }
    Ok(result)
}

pub(super) fn clean_unreferenced_history_objects(staged: &Path, history: &MapHistoryStaging) -> Result<(), CommandError> {
    for id in &history.map_ids {
        let directory = staged.join(format!("maphistory/{id}/objects"));
        if !directory.exists() { continue; }
        verify_history_directory(staged, *id)?;
        let directory = fs::canonicalize(directory).map_err(|error| CommandError::internal(error.to_string()))?;
        let root = fs::canonicalize(staged).map_err(|error| CommandError::internal(error.to_string()))?;
        if !directory.starts_with(&root) || directory == root { return Err(CommandError::internal("历史资源清理路径越界")); }
        for entry in fs::read_dir(&directory).map_err(|error| CommandError::internal(error.to_string()))? {
            let entry = entry.map_err(|error| CommandError::internal(error.to_string()))?;
            let relative = format!("maphistory/{id}/objects/{}", entry.file_name().to_string_lossy());
            if !history.created_objects.contains(&relative) || history.retained_objects.contains(&relative) { continue; }
            let metadata = fs::symlink_metadata(entry.path()).map_err(|error| CommandError::internal(error.to_string()))?;
            if source_entry_is_link_like(&metadata) || !metadata.is_file() { return Err(CommandError::internal("历史资源目录包含非普通文件，停止清理")); }
            fs::remove_file(entry.path()).map_err(|error| CommandError::internal(format!("无法清理无引用历史资源：{error}")))?;
        }
    }
    Ok(())
}

fn ensure_history_directory(staged: &Path, id: u32) -> Result<(), CommandError> {
    let mut path = staged.to_path_buf();
    for part in ["maphistory".to_owned(), id.to_string(), "objects".to_owned()] {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() && !source_entry_is_link_like(&metadata) => {},
            Ok(_) => return Err(CommandError::new("MAP_HISTORY_INVALID", "历史地图目录含链接或非目录对象", false)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&path).map_err(|error| CommandError::internal(error.to_string()))?;
            },
            Err(error) => return Err(CommandError::internal(error.to_string())),
        }
    }
    Ok(())
}

fn verify_history_directory(staged: &Path, id: u32) -> Result<(), CommandError> {
    let mut path = staged.to_path_buf();
    for part in ["maphistory".to_owned(), id.to_string(), "objects".to_owned()] {
        path.push(part);
        let metadata = fs::symlink_metadata(&path).map_err(|error| CommandError::internal(error.to_string()))?;
        if source_entry_is_link_like(&metadata) || !metadata.is_dir() {
            return Err(CommandError::new("MAP_HISTORY_INVALID", "历史地图目录包含链接或非目录对象", false));
        }
    }
    Ok(())
}

fn core_fingerprint(root: &Path, map_id: u32, inventory: &MapReplacementInventory) -> Result<String, CommandError> {
    let mut hash = Sha256::new();
    for name in snapshot_names(root, inventory, map_id)? {
        let extension = Path::new(&name).extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase();
        if matches!(extension.as_str(), "png" | "webp" | "jpg" | "jpeg" | "pkm" | "pvr" | "ccz" | "mp3" | "ogg" | "wav") { continue; }
        let bytes = history_file_bytes(root, &name, map_id)?;
        hash.update((name.len() as u64).to_le_bytes()); hash.update(name.as_bytes());
        hash.update((bytes.len() as u64).to_le_bytes()); hash.update(bytes);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn snapshot_names(root: &Path, inventory: &MapReplacementInventory, map_id: u32) -> Result<BTreeSet<String>, CommandError> {
    let mut names = inventory.map_files.iter().filter(|name|
        (managed_map_file_id(name) == Some(map_id) || name.as_str() == MAP_LIST_FILE)
            && !name.starts_with("mapversions") && !name.starts_with("mapmigration") && !name.starts_with("mapeditor"))
        .cloned().collect::<BTreeSet<_>>();
    names.extend(inventory.scenario_files.iter().cloned());
    names.extend(inventory.event_files.iter().cloned());
    names.extend(inventory.related_files.iter().cloned());
    names.insert(format!("areatax{map_id}.xml"));
    if root.join(domain::GAMEPLAY_RULES_FILE).exists() {
        let rules = adapters::inspect_gameplay_rules(root)?;
        names.insert(domain::GAMEPLAY_RULES_FILE.into());
        names.extend(adapters::gameplay_icon_names(&rules));
    }
    for name in inventory.scenario_files.iter().filter(|name| name.ends_with(".xml")) {
        let enable = if is_scenario_xml_file_name(name) || name.eq_ignore_ascii_case("tutorails.xml") {
            inspect_scenario_xml(&root.join(name))?.scenario.areas_enable
        } else if is_legacy_map_scenario_file_name(name) {
            inspect_legacy_map_scenario_xml(&root.join(name))?.areas_enable
        } else { None };
        if let Some(path) = enable { names.insert(path); }
    }
    Ok(names)
}

fn history_file_bytes(root: &Path, name: &str, map_id: u32) -> Result<Vec<u8>, CommandError> {
    if name == format!("areatax{map_id}.xml") {
        match fs::symlink_metadata(root.join(name)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let area = read_working_copy_file(root, &root.join(format!("area{map_id}.bin")))?;
                let count = area.get(..4).and_then(|value| value.try_into().ok()).map(i32::from_le_bytes)
                    .filter(|value| (1..=32767).contains(value)).ok_or_else(|| CommandError::internal("旧地图地块文件头无效"))?;
                return adapters::encode_zero_native_area_tax(map_id, count as u32);
            },
            Err(error) => return Err(CommandError::internal(error.to_string())),
            Ok(_) => {}
        }
    }
    read_working_copy_file(root, &root.join(name))
}
