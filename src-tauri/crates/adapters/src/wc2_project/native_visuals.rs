use super::*;
use serde::Deserialize;

mod payloads;
mod preview;
pub(super) use payloads::validate_native_visual_payloads;
pub use preview::Wc2NativeVisualBackground;
pub(super) use preview::freeze_native_visual_background;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArchivedNativeVisualSource {
    #[serde(rename = "editable", default)]
    _editable: bool,
    version: u8,
    map_id: u32,
    width: u32,
    height: u32,
    grid_size: u8,
    #[serde(rename = "wrapX")]
    wrap_x: bool,
    appearance: String,
    area_ids_file: String,
    files: Vec<NativeVisualFile>,
    baked_labels: Vec<Value>,
    baked_annotations: Vec<Value>,
}

#[derive(Deserialize)]
struct NativeVisualFile {
    name: String,
    file: String,
}

fn positive_index(value: &str) -> bool {
    !value.starts_with('0')
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<u32>().is_ok_and(|index| index > 0)
}

fn valid_runtime_name(name: &str, source_id: u32) -> bool {
    if name == format!("mapannotations{source_id}.xml") {
        return true;
    }
    if crate::background_texture::index(name, source_id).is_some() {
        return true;
    }
    let Some(zone) = name
        .strip_prefix(&format!("m{source_id}_zone"))
        .and_then(|name| {
            name.strip_suffix(".webp")
                .or_else(|| name.strip_suffix(".xml"))
        })
    else {
        return false;
    };
    match zone.split_once('_') {
        Some((zone, page)) => positive_index(zone) && positive_index(page),
        None => positive_index(zone),
    }
}

pub(super) fn collect_native_visual_files(
    map_id: u32,
    value: &Value,
    entry_names: &BTreeSet<String>,
) -> Result<BTreeSet<String>, CommandError> {
    let mut files = collect_source_files(map_id, value, entry_names, "native-source")?;
    if let Some(original) = crate::native_visual_source::recovery_source(value)? {
        files.extend(collect_source_files(map_id, original, entry_names, "native-source/recovery")?);
    }
    Ok(files)
}

fn collect_source_files(map_id: u32, value: &Value, entry_names: &BTreeSet<String>, source_prefix: &str)
    -> Result<BTreeSet<String>, CommandError> {
    crate::native_visual_source::recovery_source(value)?;
    let source: ArchivedNativeVisualSource = serde_json::from_value(value.clone())
        .map_err(|error| invalid_schema(format!("地图 {map_id} 原生视觉源元数据无效：{error}")))?;
    if source.version != 1
        || !(1..=MAX_MAP_ID).contains(&source.map_id)
        || source.grid_size != GRID_SIZE
        || source.area_ids_file != format!("{source_prefix}/area-ids.bin")
        || source.files.is_empty()
        || source.files.len() > MAX_NATIVE_SOURCE_ENTRIES
        || source.appearance.len() as u64 > MAX_PROJECT_JSON_BYTES
    {
        return Err(invalid_schema(format!(
            "地图 {map_id} 原生视觉源版本、标识、路径或数量无效"
        )));
    }
    validate_dimensions(source.map_id, source.width, source.height)?;
    let appearance: Value = serde_json::from_str(&source.appearance)
        .map_err(|error| invalid_schema(format!("地图 {map_id} 原生视觉源样式快照无效：{error}")))?;
    if !appearance.is_object() {
        return Err(invalid_schema(format!(
            "地图 {map_id} 原生视觉源样式快照必须为对象"
        )));
    }
    let prefix = format!("maps/{map_id}/");
    let mut files = BTreeSet::from([format!("{prefix}{}", source.area_ids_file)]);
    let mut names = BTreeSet::new();
    for (index, file) in source.files.iter().enumerate() {
        if file.file != format!("{source_prefix}/{index}.bin")
            || !valid_runtime_name(&file.name, source.map_id)
            || !names.insert(file.name.as_str())
        {
            return Err(invalid_schema(format!(
                "地图 {map_id} 原生视觉源文件路径、名称或引用重复"
            )));
        }
        files.insert(format!("{prefix}{}", file.file));
    }
    let tile_prefix = format!("map{}_", source.map_id);
    let tiles = source.width.div_ceil(500) * source.height.div_ceil(500);
    if names
        .iter()
        .filter(|name| name.starts_with(&tile_prefix))
        .count()
        != tiles as usize
        || (1..=tiles).any(|index| !names.contains(format!("{tile_prefix}{index}.webp").as_str())
            && !names.contains(format!("{tile_prefix}{index}@2x.webp").as_str()))
    {
        return Err(invalid_schema(format!(
            "地图 {map_id} 原生视觉源背景瓦片不完整"
        )));
    }
    for objects in [&source.baked_labels, &source.baked_annotations] {
        if objects.len() > 100_000 {
            return Err(invalid_schema("原生视觉源烘焙对象数量过多"));
        }
        let mut ids = BTreeSet::new();
        for object in objects {
            let id = object
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid_schema("原生视觉源烘焙对象缺少标识"))?;
            if id.is_empty() || !ids.insert(id) {
                return Err(invalid_schema("原生视觉源烘焙对象标识为空或重复"));
            }
        }
    }
    for file in &files {
        validate_archive_path(file)?;
        require_entry(entry_names, file)?;
    }
    Ok(files)
}
