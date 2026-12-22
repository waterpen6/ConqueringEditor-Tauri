use super::*;

pub(super) fn open_archive(path: &Path) -> Result<zip::ZipArchive<fs::File>, CommandError> {
    let metadata = fs::metadata(path)
        .map_err(|error| invalid_archive(format!("无法读取 .wc2map：{error}")))?;
    if !metadata.is_file() {
        return Err(invalid_archive(".wc2map 路径不是文件"));
    }
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(archive_limit(".wc2map 超过 2 GiB 安全上限"));
    }
    let file = fs::File::open(path)
        .map_err(|error| invalid_archive(format!("无法打开 .wc2map：{error}")))?;
    zip::ZipArchive::new(file)
        .map_err(|error| invalid_archive(format!(".wc2map ZIP 目录无效：{error}")))
}

pub(super) fn scan_archive(
    archive: &mut zip::ZipArchive<fs::File>,
) -> Result<Wc2ProjectArchiveInspection, CommandError> {
    let file_count = archive.file_names().filter(|name| !name.ends_with('/')).count();
    if file_count > MAX_ENTRY_COUNT {
        return Err(archive_limit(format!(
            ".wc2map 文件数量超过 {}", MAX_ENTRY_COUNT
        )));
    }
    let mut entry_hashes = BTreeMap::new();
    let mut project_json = None;
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| invalid_archive(format!("无法读取 ZIP 条目：{error}")))?;
        validate_entry_type(&entry)?;
        let name = entry.name().to_owned();
        if entry.is_dir() {
            validate_archive_directory_path(&name)?;
            continue;
        }
        validate_archive_path(&name)?;
        if entry_hashes.contains_key(&name) {
            return Err(invalid_archive(format!(".wc2map 包含重复文件 {name}")));
        }
        let limit = if name == "project.json" {
            MAX_PROJECT_JSON_BYTES
        } else {
            map_entry_byte_limit(&name)
        };
        if entry.size() > limit {
            return Err(archive_limit(format!(".wc2map 文件 {name} 解压后超过限制")));
        }
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| invalid_archive(format!("无法校验 .wc2map 文件 {name}：{error}")))?;
        if bytes.len() as u64 > limit {
            return Err(archive_limit(format!(".wc2map 文件 {name} 解压后超过限制")));
        }
        total = total
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| archive_limit(".wc2map 解压体积计算溢出"))?;
        if total > MAX_TOTAL_UNCOMPRESSED_BYTES {
            return Err(archive_limit(".wc2map 解压后总体积超过 8 GiB"));
        }
        if name == "project.json" {
            project_json = Some(bytes.clone());
        }
        entry_hashes.insert(name, sha256(&bytes));
    }
    let project_json = project_json.ok_or_else(|| invalid_archive(".wc2map 缺少 project.json"))?;
    let value: Value = serde_json::from_slice(&project_json)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))?;
    let contract = parse_project_contract(&value, entry_hashes)?;
    geometry_storage::validate_payloads(&value, |name| {
        let mut entry = archive.by_name(name)
            .map_err(|error| invalid_archive(format!("无法读取坐标分块 {name}：{error}")))?;
        let mut bytes = Vec::new();
        entry.by_ref().take(MAX_ENTRY_BYTES + 1).read_to_end(&mut bytes)
            .map_err(|error| invalid_archive(format!("无法读取坐标分块 {name}：{error}")))?;
        Ok(bytes)
    })?;
    validate_archive_payloads(archive, &contract)?;
    native_visuals::validate_native_visual_payloads(&value, |name| {
        let mut entry = archive.by_name(name)
            .map_err(|error| invalid_archive(format!("无法读取原生视觉源 {name}：{error}")))?;
        let mut bytes = Vec::new();
        let limit = map_entry_byte_limit(name);
        entry.by_ref().take(limit + 1).read_to_end(&mut bytes)
            .map_err(|error| invalid_archive(format!("无法读取原生视觉源 {name}：{error}")))?;
        if bytes.len() as u64 > limit {
            return Err(archive_limit(format!("原生视觉源 {name} 超过文件大小限制")));
        }
        Ok(bytes)
    })?;
    Ok(Wc2ProjectArchiveInspection {
        entry_count: contract.entry_hashes.len(),
        total_uncompressed_bytes: total,
        contract,
    })
}

pub(super) fn parse_project_contract(
    value: &Value,
    entry_hashes: BTreeMap<String, [u8; 32]>,
) -> Result<Wc2ProjectContract, CommandError> {
    let root = object(value, "project.json")?;
    let source_version =
        required_u32(root.get("formatVersion"), "formatVersion").and_then(|version| {
            u8::try_from(version).map_err(|_| invalid_schema("formatVersion 必须是 1 到 8 的整数"))
        })?;
    if !(MIN_VERSION..=MAX_VERSION).contains(&source_version) {
        return Err(invalid_schema(format!(
            "不支持 .wc2map v{source_version}；当前只接受 v1-v8"
        )));
    }
    let maps_value = root
        .get("maps")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_schema("project.json maps 必须是数组"))?;
    if maps_value.is_empty() || maps_value.len() > MAX_MAPS {
        return Err(invalid_schema(format!(
            "工程地图数量必须在 1 到 {MAX_MAPS} 之间"
        )));
    }
    let entry_names = entry_hashes.keys().cloned().collect::<BTreeSet<_>>();
    let mut notes = BTreeSet::new();
    let mut referenced_files = BTreeSet::new();
    let mut native_files = BTreeSet::new();
    let mut native_backgrounds = BTreeMap::new();
    let mut map_asset_groups = Vec::with_capacity(maps_value.len());
    referenced_files.insert("project.json".into());
    let mut assets = Vec::new();
    let mut maps = Vec::with_capacity(maps_value.len());
    let mut map_ids = BTreeSet::new();
    for (index, map_value) in maps_value.iter().enumerate() {
        let map = object(map_value, &format!("maps[{index}]"))?;
        let map_id = required_u32(map.get("mapId"), &format!("maps[{index}].mapId"))?;
        if !(1..=MAX_MAP_ID).contains(&map_id) {
            return Err(invalid_schema(format!(
                "地图 ID {map_id} 必须位于 1..={MAX_MAP_ID}"
            )));
        }
        if !map_ids.insert(map_id) {
            return Err(invalid_schema(format!("地图 ID {map_id} 重复")));
        }
        let width = required_u32(map.get("width"), &format!("地图 {map_id}.width"))?;
        let height = required_u32(map.get("height"), &format!("地图 {map_id}.height"))?;
        validate_dimensions(map_id, width, height)?;
        if map
            .get("gridSize")
            .is_some_and(|value| value.as_u64() != Some(u64::from(GRID_SIZE)))
        {
            return Err(invalid_schema(format!("地图 {map_id} 只允许 8 网格")));
        }
        let name = compatible_text(
            map.get("name"),
            &format!("地图 {map_id}"),
            MAX_NAME_LENGTH,
            &mut notes,
            &format!("地图 {map_id} 名称"),
        );
        let area_ids_file = map
            .get("areaIdsFile")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid_schema(format!("地图 {map_id} 缺少 areaIdsFile")))?
            .to_owned();
        validate_archive_path(&area_ids_file)?;
        require_entry(&entry_names, &area_ids_file)?;
        let mut map_referenced_files = BTreeSet::from([area_ids_file.clone()]);
        map_referenced_files.extend(geometry_storage::collect_files(map, &entry_names)?);
        let areas = map
            .get("areas")
            .and_then(Value::as_object)
            .ok_or_else(|| invalid_schema(format!("地图 {map_id} areas 必须是对象")))?;
        let area_ids = validate_area_keys(map_id, areas)?;
        let area_metadata_complete = area_ids.iter().all(|area_id| {
            areas
                .get(&area_id.to_string())
                .and_then(Value::as_object)
                .is_some_and(area_metadata_is_complete)
        });
        if !area_metadata_complete {
            notes.insert(format!(
                "地图 {map_id} 的部分地块依赖 WC2 兼容默认值，字段编辑保持阻断"
            ));
        }
        let topology_metadata_complete = exact_topology_metadata(map, &area_ids).is_some();
        if !topology_metadata_complete {
            notes.insert(format!(
                "地图 {map_id} 的邻接或阻断边依赖 WC2 兼容规范化，拓扑编辑保持阻断"
            ));
        }
        collect_map_assets(
            map_id,
            map,
            &entry_names,
            &mut map_referenced_files,
            &mut assets,
        )?;
        let prefix = format!("maps/{map_id}/");
        map_asset_groups.push(
            map_referenced_files.iter().filter(|name| name.starts_with(&prefix))
                .cloned().collect::<BTreeSet<_>>(),
        );
        referenced_files.extend(map_referenced_files);
        collect_compatibility_notes(map_id, map, &mut notes)?;
        if let Some(source) = map.get("nativeVisuals") {
            let files = native_visuals::collect_native_visual_files(map_id, source, &entry_names)?;
            referenced_files.extend(files.iter().cloned());
            native_files.extend(files);
            if source.get("editable").and_then(Value::as_bool) != Some(true) {
                native_backgrounds.insert(map_id,
                    native_visuals::freeze_native_visual_background(map_id, map, source, &entry_hashes)?);
            }
            notes.insert(format!("地图 {map_id} 的原生视觉源按原档保留；兼容预览不代表完整原版画面"));
        }
        maps.push(Wc2ProjectMapDescriptor {
            map_id,
            name,
            width,
            height,
            grid_size: GRID_SIZE,
            area_count: area_ids.len() as u32,
            area_ids_file,
            area_metadata_complete,
            topology_metadata_complete,
        });
    }
    
    let ordinary_files = entry_names.difference(&native_files).cloned().collect::<BTreeSet<_>>();
    let map_assets = map_asset_groups.iter().flatten().cloned().collect::<BTreeSet<_>>();
    let unassigned_count = ordinary_files.difference(&map_assets).count();
    let largest_map_count = map_asset_groups.iter()
        .map(|assets| ordinary_files.intersection(assets).count()).max().unwrap_or(0);
    if native_files.len() > MAX_NATIVE_SOURCE_ENTRIES
        || unassigned_count + largest_map_count > MAX_ENTRY_COUNT
    {
        return Err(archive_limit(format!(
            ".wc2map 每张地图的普通文件及未归属文件合计不得超过 {MAX_ENTRY_COUNT}，原生视觉源文件不得超过 {MAX_NATIVE_SOURCE_ENTRIES}"
        )));
    }
    if source_version > 6 {
        notes.insert(
            ".wc2map v7-v8 新增表现字段按原档保留；当前仅投影兼容子集，完整表现层编辑保持阻断"
                .into(),
        );
    }
    let fallback_active = maps[0].map_id;
    let active_map_id = match root.get("activeMapId").and_then(Value::as_u64) {
        Some(value) => {
            u32::try_from(value).map_err(|_| invalid_schema("activeMapId 超出 u32 范围"))?
        }
        None => {
            notes.insert("工程缺少 activeMapId，兼容预览按首张地图激活".into());
            fallback_active
        }
    };
    if !map_ids.contains(&active_map_id) {
        return Err(invalid_schema(format!(
            "activeMapId {active_map_id} 不对应任何地图"
        )));
    }
    let project_id = compatible_text(
        root.get("id"),
        "imported-project",
        100,
        &mut notes,
        "工程 ID",
    );
    let project_name = compatible_text(
        root.get("name"),
        "导入工程",
        MAX_NAME_LENGTH,
        &mut notes,
        "工程名称",
    );
    Ok(Wc2ProjectContract {
        source_version,
        project_id,
        project_name,
        active_map_id,
        maps,
        entry_hashes,
        referenced_files,
        assets,
        native_backgrounds,
        compatibility_notes: notes.into_iter().collect(),
    })
}

pub(super) fn validate_archive_payloads(
    archive: &mut zip::ZipArchive<fs::File>,
    contract: &Wc2ProjectContract,
) -> Result<(), CommandError> {
    for map in &contract.maps {
        let mut entry = archive
            .by_name(&map.area_ids_file)
            .map_err(|_| invalid_archive(format!("缺少 {}", map.area_ids_file)))?;
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(map_entry_byte_limit(&map.area_ids_file) + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| invalid_archive(format!("无法读取 {}：{error}", map.area_ids_file)))?;
        validate_area_id_bytes(map, &bytes, None)?;
    }
    for asset in &contract.assets {
        let mut entry = archive
            .by_name(&asset.file)
            .map_err(|_| invalid_archive(format!("缺少图片资源 {}", asset.file)))?;
        let mut prefix = [0u8; 32];
        let length = entry.read(&mut prefix).map_err(|error| {
            invalid_archive(format!("无法读取图片资源 {}：{error}", asset.file))
        })?;
        validate_image_signature(&asset.file, &asset.mime_type, &prefix[..length])?;
    }
    Ok(())
}

pub(super) fn parse_canonical_maps(
    root: &Path,
    project: &Value,
    descriptors: &[Wc2ProjectMapDescriptor],
) -> Result<Vec<CanonicalMap>, CommandError> {
    let maps = project
        .get("maps")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_schema("project.json maps 必须是数组"))?;
    descriptors
        .iter()
        .map(|descriptor| {
            let map = maps
                .iter()
                .find(|map| {
                    map.get("mapId").and_then(Value::as_u64) == Some(u64::from(descriptor.map_id))
                })
                .and_then(Value::as_object)
                .ok_or_else(|| invalid_schema(format!("缺少地图 {}", descriptor.map_id)))?;
            parse_canonical_map(root, map, descriptor)
        })
        .collect()
}
