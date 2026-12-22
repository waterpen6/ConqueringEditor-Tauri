use super::*;

pub(super) fn collect_map_assets(
    map_id: u32,
    map: &Map<String, Value>,
    entries: &BTreeSet<String>,
    referenced: &mut BTreeSet<String>,
    assets: &mut Vec<Wc2AssetReference>,
) -> Result<(), CommandError> {
    if let Some(value) = map.get("legacyPackage") {
        let source = object(value, "legacyPackage")?;
        if !matches!(source.get("version").and_then(Value::as_u64), Some(1..=3)) {
            return Err(invalid_schema("旧地图兼容源版本无效"));
        }
        let files = source.get("files").and_then(Value::as_array)
            .ok_or_else(|| invalid_schema("旧地图兼容源缺少文件清单"))?;
        let mut names = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for value in files {
            let entry = object(value, "legacyPackage.files")?;
            let name = entry.get("name").and_then(Value::as_str)
                .ok_or_else(|| invalid_schema("旧地图兼容源缺少原始名称"))?;
            let file = entry.get("file").and_then(Value::as_str)
                .ok_or_else(|| invalid_schema("旧地图兼容源缺少归档路径"))?;
            validate_archive_path(name)?;
            validate_archive_path(file)?;
            require_entry(entries, file)?;
            if !names.insert(name.to_ascii_lowercase()) || !paths.insert(file.to_ascii_lowercase()) {
                return Err(invalid_schema("旧地图兼容源文件重复"));
            }
            referenced.insert(file.to_owned());
        }
    }
    for key in [
        "background",
        "sourceMask",
        "sourceColorGrid",
        "areaTexture",
        "oceanTexture",
    ] {
        if let Some(value) = map.get(key) {
            collect_asset(map_id, key, value, entries, referenced, assets)?;
        }
    }
    for (key, list) in [
        ("textureLibrary", map.get("textureLibrary")),
        ("annotationAssets", map.get("annotationAssets")),
    ] {
        if let Some(list) = list.and_then(Value::as_array) {
            for (index, value) in list.iter().enumerate() {
                collect_asset(
                    map_id,
                    &format!("{key}[{index}]"),
                    value,
                    entries,
                    referenced,
                    assets,
                )?;
            }
        }
    }
    if let Some(layers) = map.get("visualLayers").and_then(Value::as_array) {
        for (index, layer) in layers.iter().enumerate() {
            if layer.get("kind").and_then(Value::as_str) == Some("image") {
                let asset = layer.get("asset").ok_or_else(|| {
                    invalid_schema(format!("地图 {map_id} 图片图层 {index} 缺少 asset"))
                })?;
                collect_asset(
                    map_id,
                    &format!("visualLayers[{index}].asset"),
                    asset,
                    entries,
                    referenced,
                    assets,
                )?;
            }
        }
    }
    assets.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.mime_type.cmp(&right.mime_type))
    });
    assets.dedup();
    Ok(())
}

pub(super) fn collect_asset(
    map_id: u32,
    label: &str,
    value: &Value,
    entries: &BTreeSet<String>,
    referenced: &mut BTreeSet<String>,
    assets: &mut Vec<Wc2AssetReference>,
) -> Result<(), CommandError> {
    if value.is_null() {
        return Ok(());
    }
    let node = object(value, &format!("地图 {map_id} {label}"))?;
    let file = node
        .get("file")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_schema(format!("地图 {map_id} {label} 缺少 file")))?
        .to_owned();
    validate_archive_path(&file)?;
    require_entry(entries, &file)?;
    let mime_type = normalize_mime(node.get("mimeType").and_then(Value::as_str))?;
    referenced.insert(file.clone());
    assets.push(Wc2AssetReference { file, mime_type });
    Ok(())
}

pub(super) fn collect_compatibility_notes(
    map_id: u32,
    map: &Map<String, Value>,
    notes: &mut BTreeSet<String>,
) -> Result<(), CommandError> {
    if map.get("wrapX").and_then(Value::as_bool).is_none() {
        notes.insert(format!(
            "地图 {map_id} 缺少 wrapX，按 WC2 v1-v8 规则迁移为 true"
        ));
    }
    if map.get("gridSize").is_none() {
        notes.insert(format!("地图 {map_id} 缺少 gridSize，按 WC2 规则迁移为 8"));
    }
    let adjacency = map
        .get("adjacency")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_schema(format!("地图 {map_id} adjacency 必须是对象")))?;
    for (area_id, values) in adjacency {
        let values = values.as_array().ok_or_else(|| {
            invalid_schema(format!("地图 {map_id} 地块 {area_id} 邻接必须是数组"))
        })?;
        let integers = values.iter().filter_map(Value::as_u64).collect::<Vec<_>>();
        let unique = integers.iter().copied().collect::<BTreeSet<_>>();
        if integers.len() != values.len() || unique.len() != integers.len() {
            notes.insert(format!(
                "地图 {map_id} 的邻接包含非整数或重复项，预览按 WC2 规则规范化"
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_area_keys(map_id: u32, areas: &Map<String, Value>) -> Result<Vec<u32>, CommandError> {
    let mut ids = Vec::with_capacity(areas.len());
    for key in areas.keys() {
        let id = key
            .parse::<u32>()
            .map_err(|_| invalid_schema(format!("地图 {map_id} 包含非法地块键 {key}")))?;
        if id > MAX_AREA_ID || key != &id.to_string() {
            return Err(invalid_schema(format!(
                "地图 {map_id} 包含非法地块 ID {key}"
            )));
        }
        ids.push(id);
    }
    ids.sort_unstable();
    if ids
        .iter()
        .enumerate()
        .any(|(index, id)| usize::try_from(*id).ok() != Some(index))
    {
        return Err(invalid_schema(format!(
            "地图 {map_id} 的地块 ID 必须从 0 连续排列"
        )));
    }
    Ok(ids)
}

pub(super) fn area_metadata_is_complete(area: &Map<String, Value>) -> bool {
    area.get("name").is_some_and(Value::is_string)
        && area
            .get("color")
            .and_then(Value::as_str)
            .is_some_and(is_canonical_hex_color)
        && area.get("usesGlobalColor").is_some_and(Value::is_boolean)
        && matches!(
            area.get("terrain").and_then(Value::as_str),
            Some("land" | "sea")
        )
        && matches!(
            area.get("type").and_then(Value::as_str),
            Some("normal" | "capital" | "port" | "large city" | "normal city")
        )
        && area.get("tax").and_then(Value::as_i64).is_some_and(|tax| (-9_999..=9_999).contains(&tax))
        && exact_integer(area.get("industry"), 0, 9_999)
        && exact_rect(area.get("bounds"))
        && exact_anchors(area.get("anchors"))
        && area.get("tags").is_some_and(|value| {
            value
                .as_array()
                .is_some_and(|values| values.len() <= 32 && values.iter().all(Value::is_string))
        })
        && exact_effects(area.get("effects"))
}

pub(super) fn exact_rect(value: Option<&Value>) -> bool {
    value.and_then(Value::as_object).is_some_and(|node| {
        ["x", "y", "width", "height"]
            .iter()
            .all(|key| node.get(*key).is_some_and(is_finite_number))
    })
}

pub(super) fn exact_anchors(value: Option<&Value>) -> bool {
    value.and_then(Value::as_object).is_some_and(|node| {
        ["army", "construction", "installation"]
            .iter()
            .all(|key| exact_point(node.get(*key)))
    })
}

pub(super) fn exact_point(value: Option<&Value>) -> bool {
    value.and_then(Value::as_object).is_some_and(|node| {
        node.get("x").is_some_and(is_finite_number) && node.get("y").is_some_and(is_finite_number)
    })
}

pub(super) fn exact_effects(value: Option<&Value>) -> bool {
    let Some(node) = value.and_then(Value::as_object) else {
        return false;
    };
    [
        ("opacity", 0.0, 1.0),
        ("contrast", 0.25, 3.0),
        ("exposure", -3.0, 3.0),
        ("gaussianBlur", 0.0, 24.0),
        ("sharpen", 0.0, 2.0),
        ("noise", 0.0, 1.0),
        ("dustAndScratches", 0.0, 1.0),
        ("emboss", 0.0, 1.0),
        ("pointillize", 0.0, 1.0),
        ("highPass", 0.0, 1.0),
        ("stylize", 0.0, 1.0),
        ("extrude", 0.0, 1.0),
        ("wave", 0.0, 1.0),
        ("ripple", 0.0, 1.0),
        ("squeeze", -1.0, 1.0),
        ("distort", 0.0, 1.0),
        ("stretch", -1.0, 1.0),
    ]
    .iter()
    .all(|(key, minimum, maximum)| {
        node.get(*key)
            .and_then(Value::as_f64)
            .is_some_and(|value| value.is_finite() && value >= *minimum && value <= *maximum)
    })
}

pub(super) fn validate_area_id_bytes(
    map: &Wc2ProjectMapDescriptor,
    bytes: &[u8],
    areas: Option<&BTreeMap<u32, CanonicalArea>>,
) -> Result<Vec<i16>, CommandError> {
    let expected_cells = usize::try_from(map.width / u32::from(map.grid_size))
        .ok()
        .and_then(|width| {
            usize::try_from(map.height / u32::from(map.grid_size))
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| invalid_schema(format!("地图 {} 网格数量溢出", map.map_id)))?;
    if bytes.len() != expected_cells * 2 {
        return Err(invalid_archive(format!(
            "地图 {} 的 {} 长度应为 {} 字节，实际为 {} 字节",
            map.map_id,
            map.area_ids_file,
            expected_cells * 2,
            bytes.len()
        )));
    }
    let mut values = Vec::with_capacity(expected_cells);
    let mut used = BTreeSet::new();
    for chunk in bytes.chunks_exact(2) {
        let value = i16::from_le_bytes([chunk[0], chunk[1]]);
        if value < -1 || value > MAX_AREA_ID as i16 {
            return Err(invalid_archive(format!(
                "地图 {} 的网格包含非法地块 ID {value}",
                map.map_id
            )));
        }
        if value >= 0 {
            let id = value as u32;
            if id >= map.area_count || areas.is_some_and(|areas| !areas.contains_key(&id)) {
                return Err(invalid_archive(format!(
                    "地图 {} 的网格引用了不存在的地块 {id}",
                    map.map_id
                )));
            }
            used.insert(id);
        }
        values.push(value);
    }
    if used.len() != map.area_count as usize {
        return Err(invalid_archive(format!(
            "地图 {} 存在没有任何网格单元的地块",
            map.map_id
        )));
    }
    Ok(values)
}

pub(super) fn validate_asset_files(root: &Path, assets: &[Wc2AssetReference]) -> Result<(), CommandError> {
    for asset in assets {
        let bytes = read_regular_file(root, &asset.file, map_entry_byte_limit(&asset.file))?;
        validate_image_signature(&asset.file, &asset.mime_type, &bytes)?;
    }
    Ok(())
}

pub(super) fn validate_image_signature(file: &str, mime_type: &str, bytes: &[u8]) -> Result<(), CommandError> {
    let valid = match mime_type {
        "image/png" | "image/apng" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "image/webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "image/gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "image/bmp" => bytes.starts_with(b"BM"),
        "image/avif" => {
            bytes.len() >= 12
                && &bytes[4..8] == b"ftyp"
                && matches!(&bytes[8..12], b"avif" | b"avis")
        }
        _ => false,
    };
    if !valid {
        return Err(invalid_archive(format!(
            "图片资源 {file} 的文件头与声明 MIME {mime_type} 不一致"
        )));
    }
    Ok(())
}

pub(super) fn ensure_contract_identity(
    expected: &Wc2ProjectContract,
    actual: &Wc2ProjectContract,
) -> Result<(), CommandError> {
    if expected != actual {
        return Err(invalid_archive(
            "WC2 工程工作副本的 project.json、资源引用或文件指纹已偏离导入契约",
        ));
    }
    Ok(())
}

