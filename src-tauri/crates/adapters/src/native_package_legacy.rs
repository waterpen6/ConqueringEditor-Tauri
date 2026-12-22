use std::collections::{BTreeMap, BTreeSet};

use domain::CommandError;
use serde_json::{Map, Value};

use crate::native_package::{
    NativePackageFileInventoryV3, NativePackageMapManifestV3, MAX_AREA_COUNT, MAX_MAP_ID,
};

const LEGACY_MAX_WIDTH: u32 = 12_800;
const LEGACY_MAX_HEIGHT: u32 = 5_608;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePackageLegacyManifest {
    pub version: u8,
    pub raw: Value,
    pub map_ids: Vec<u32>,
    pub maps: Vec<NativePackageMapManifestV3>,
    editor_metadata_map_ids: BTreeSet<u32>,
}

impl NativePackageLegacyManifest {
    pub fn has_complete_editor_metadata(&self, map_id: u32) -> bool {
        self.editor_metadata_map_ids.contains(&map_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LegacyFileKind {
    Native,
    Runtime,
    Metadata,
    EditorAsset,
    Source,
    Preserved,
}

pub(crate) fn parse_native_package_manifest_legacy(
    bytes: &[u8],
    entry_names: &BTreeSet<String>,
) -> Result<NativePackageLegacyManifest, CommandError> {
    let raw: Value = serde_json::from_slice(bytes)
        .map_err(|error| manifest_invalid(format!("manifest.json 无法解析：{error}")))?;
    let root = object(&raw, "manifest.json")?;
    if string(root, "format")? != "wc2-map-package" {
        return Err(manifest_invalid("不是受支持的 WC2 地图包"));
    }
    let version = integer(root, "version")?;
    if !matches!(version, 1 | 2) {
        return Err(manifest_invalid("不是受支持的 WC2 地图包 v1/v2 清单"));
    }
    if version >= 2
        && (string(root, "contentScope")? != "map-only" || !boolean(root, "tiledExport")?)
    {
        return Err(manifest_invalid(format!(
            "WC2 地图包 v{version} 清单不完整"
        )));
    }
    let core_complete = optional_boolean(root, "mapCoreComplete")?.unwrap_or(false)
        || optional_boolean(root, "nativeCoreComplete")?.unwrap_or(false);
    if !core_complete || string(root, "runtimeTextures")? != "remake-webp-fallback" {
        return Err(manifest_invalid("地图包缺少完整的 WC2 运行时能力声明"));
    }

    let map_id_values = array(root, "mapIds")?;
    if map_id_values.is_empty() {
        return Err(manifest_invalid("地图包没有地图清单"));
    }
    let map_ids = map_id_values
        .iter()
        .map(|value| value_integer(value, "mapIds"))
        .collect::<Result<Vec<_>, _>>()?;
    let map_id_set = unique_map_ids(&map_ids, "地图 ID")?;

    let raw_maps = array(root, "maps")?;
    if raw_maps.len() != map_ids.len() {
        return Err(manifest_invalid("地图 ID 清单与地图元数据数量不一致"));
    }
    let mut map_metadata = BTreeMap::new();
    for raw_map in raw_maps {
        let map = object(raw_map, "地图元数据")?;
        let map_id = value_integer(
            map.get("mapId")
                .ok_or_else(|| manifest_invalid("地图元数据缺少 mapId"))?,
            "mapId",
        )?;
        if !map_id_set.contains(&map_id) || map_metadata.contains_key(&map_id) {
            return Err(manifest_invalid("地图 ID 清单与地图元数据不一致"));
        }
        let name = map
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| manifest_invalid(format!("地图 {map_id} 缺少名称")))?;
        if name.chars().count() > 200 {
            return Err(manifest_invalid(format!(
                "地图 {map_id} 的名称超过 200 个字符"
            )));
        }
        let width = field_integer(map, "width", map_id)?;
        let height = field_integer(map, "height", map_id)?;
        let area_count = field_integer(map, "areaCount", map_id)?;
        if width < 8
            || height < 8
            || width > LEGACY_MAX_WIDTH
            || height > LEGACY_MAX_HEIGHT
            || !width.is_multiple_of(8)
            || !height.is_multiple_of(8)
        {
            return Err(manifest_invalid(format!("地图 {map_id} 的尺寸或网格无效")));
        }
        if !(1..=MAX_AREA_COUNT).contains(&area_count) {
            return Err(manifest_invalid(format!("地图 {map_id} 的地块数量无效")));
        }
        let _ = u64::from(width / 8)
            .checked_mul(u64::from(height / 8))
            .ok_or_else(|| manifest_invalid(format!("地图 {map_id} 的网格数量溢出")))?;
        map_metadata.insert(map_id, (name.to_owned(), width, height, area_count));
    }

    let mut files_by_map = map_ids
        .iter()
        .map(|map_id| (*map_id, LegacyMapFiles::default()))
        .collect::<BTreeMap<_, _>>();
    for name in entry_names {
        if matches!(name.as_str(), "manifest.json" | "maplist.xml") {
            continue;
        }
        let (map_id, kind) = classify_legacy_file(name)
            .ok_or_else(|| archive_invalid(format!("旧版地图包包含未授权文件 {name}")))?;
        let files = files_by_map
            .get_mut(&map_id)
            .ok_or_else(|| archive_invalid(format!("文件 {name} 不属于清单内地图")))?;
        match kind {
            LegacyFileKind::Native => files.native.push(name.clone()),
            LegacyFileKind::Runtime => files.runtime.push(name.clone()),
            LegacyFileKind::Metadata => files.metadata.push(name.clone()),
            LegacyFileKind::EditorAsset => files.editor_assets.push(name.clone()),
            LegacyFileKind::Source => {
                if files.source.replace(name.clone()).is_some() {
                    return Err(archive_invalid(format!("地图 {map_id} 重复声明源图")));
                }
            }
            LegacyFileKind::Preserved => {}
        }
    }

    let mut maps = Vec::with_capacity(map_ids.len());
    let mut editor_metadata_map_ids = BTreeSet::new();
    for map_id in &map_ids {
        let (name, width, height, area_count) = map_metadata
            .remove(map_id)
            .expect("地图 ID 集合已经交叉校验");
        let mut files = files_by_map.remove(map_id).expect("地图文件桶已经创建");
        files.sort();
        validate_legacy_required_files(*map_id, &files)?;
        let required_metadata = required_metadata(*map_id);
        let metadata_set = files.metadata.iter().cloned().collect::<BTreeSet<_>>();
        if required_metadata.iter().all(|path| metadata_set.contains(path)) {
            editor_metadata_map_ids.insert(*map_id);
        }
        maps.push(NativePackageMapManifestV3 {
            map_id: *map_id,
            name,
            width,
            height,
            grid_size: 8,
            area_count,
            source_map_included: files.source.is_some(),
            compatibility: None,
            files: NativePackageFileInventoryV3 {
                native: files.native,
                runtime: files.runtime,
                metadata: files.metadata,
                editor_assets: files.editor_assets,
                source: files.source,
            },
        });
    }

    Ok(NativePackageLegacyManifest {
        version: version as u8,
        raw,
        map_ids,
        maps,
        editor_metadata_map_ids,
    })
}

#[derive(Default)]
struct LegacyMapFiles {
    native: Vec<String>,
    runtime: Vec<String>,
    metadata: Vec<String>,
    editor_assets: Vec<String>,
    source: Option<String>,
}

impl LegacyMapFiles {
    fn sort(&mut self) {
        self.native.sort();
        self.runtime.sort();
        self.metadata.sort();
        self.editor_assets.sort();
    }
}

fn validate_legacy_required_files(map_id: u32, files: &LegacyMapFiles) -> Result<(), CommandError> {
    for required in [
        format!("area{map_id}.bin"),
        format!("adjion{map_id}.bin"),
        format!("areamark{map_id}.raw"),
        format!("areatax{map_id}.xml"),
        format!("map{map_id}_1.webp"),
    ] {
        if !files.native.contains(&required) && !files.runtime.contains(&required) {
            return Err(archive_invalid(format!(
                "地图 {map_id} 缺少运行文件 {required}"
            )));
        }
    }
    let zone_xml = files
        .runtime
        .iter()
        .filter(|name| name.starts_with(&format!("m{map_id}_zone")) && name.ends_with(".xml"))
        .map(|name| name.trim_end_matches(".xml").to_owned())
        .collect::<BTreeSet<_>>();
    let zone_webp = files
        .runtime
        .iter()
        .filter(|name| name.starts_with(&format!("m{map_id}_zone")) && name.ends_with(".webp"))
        .map(|name| name.trim_end_matches(".webp").to_owned())
        .collect::<BTreeSet<_>>();
    if zone_xml.is_empty() || zone_xml != zone_webp {
        return Err(archive_invalid(format!("地图 {map_id} 的地块图集不完整")));
    }
    Ok(())
}

fn required_metadata(map_id: u32) -> Vec<String> {
    [
        "areas.json",
        "adjacency.json",
        "labels.json",
        "annotations.json",
        "annotation-assets.json",
    ]
    .into_iter()
    .map(|name| format!("maps/{map_id}/{name}"))
    .collect()
}

fn classify_legacy_file(name: &str) -> Option<(u32, LegacyFileKind)> {
    for (prefix, suffix) in [
        ("area", ".bin"),
        ("adjion", ".bin"),
        ("areamark", ".raw"),
        ("areatax", ".xml"),
    ] {
        if let Some(map_id) = numeric_middle(name, prefix, suffix) {
            return Some((map_id, LegacyFileKind::Native));
        }
    }
    if let Some(map_id) = background_map_id(name) {
        return Some((map_id, LegacyFileKind::Runtime));
    }
    if let Some(map_id) = atlas_map_id(name) {
        return Some((map_id, LegacyFileKind::Runtime));
    }
    if let Some(map_id) = numeric_middle(name, "mapannotations", ".xml") {
        return Some((map_id, LegacyFileKind::Runtime));
    }
    if let Some((map_id, kind)) = auxiliary_map_id(name) {
        return Some((map_id, kind));
    }
    if let Some(map_id) = numeric_middle(name, "mapmeta", ".xml") {
        return Some((map_id, LegacyFileKind::Preserved));
    }
    for suffix in ["_blank.bin", "_blank.xml"] {
        if let Some(map_id) = numeric_middle(name, "map", suffix) {
            return Some((map_id, LegacyFileKind::Preserved));
        }
    }
    None
}

pub(crate) fn legacy_file_map_id(name: &str) -> Option<u32> {
    classify_legacy_file(name).map(|(id, _)| id)
}

fn background_map_id(name: &str) -> Option<u32> {
    let value = name.strip_prefix("map")?.strip_suffix(".webp")?;
    let (map_id, tile) = value.split_once('_')?;
    let map_id = decimal(map_id)?;
    (decimal(tile)? > 0).then_some(map_id)
}

fn atlas_map_id(name: &str) -> Option<u32> {
    let value = name.strip_prefix('m')?;
    let (map_id, value) = value.split_once("_zone")?;
    let map_id = decimal(map_id)?;
    let (value, extension) = value.rsplit_once('.')?;
    if !matches!(extension, "xml" | "webp") {
        return None;
    }
    let (zone, page) = value.split_once('_')?;
    (decimal(zone)? > 0 && matches!(page, "1" | "2")).then_some(map_id)
}

fn auxiliary_map_id(name: &str) -> Option<(u32, LegacyFileKind)> {
    let parts = name.split('/').collect::<Vec<_>>();
    match parts.as_slice() {
        ["maps", map_id, file]
            if matches!(
                *file,
                "areas.json"
                    | "adjacency.json"
                    | "labels.json"
                    | "annotations.json"
                    | "annotation-assets.json"
                    | "native-visuals.json"
            ) =>
        {
            Some((decimal(map_id)?, LegacyFileKind::Metadata))
        }
        ["maps", map_id, "symbols.json"] => Some((decimal(map_id)?, LegacyFileKind::Preserved)),
        ["maps", map_id, "assets", file] if !file.is_empty() => {
            Some((decimal(map_id)?, LegacyFileKind::EditorAsset))
        }
        ["maps", map_id, "native-source", tail @ ..] if !tail.is_empty()
            && tail.iter().all(|part| !part.is_empty() && *part != "." && *part != "..") => {
            Some((decimal(map_id)?, LegacyFileKind::EditorAsset))
        }
        ["sources", file] => Some((numeric_middle(file, "map", ".png")?, LegacyFileKind::Source)),
        _ => None,
    }
}

fn numeric_middle(value: &str, prefix: &str, suffix: &str) -> Option<u32> {
    decimal(value.strip_prefix(prefix)?.strip_suffix(suffix)?)
}

fn decimal(value: &str) -> Option<u32> {
    (!value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| value.parse().ok())
        .flatten()
}

fn object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>, CommandError> {
    value
        .as_object()
        .ok_or_else(|| manifest_invalid(format!("{label} 必须是对象")))
}

fn array<'a>(object: &'a Map<String, Value>, field: &str) -> Result<&'a [Value], CommandError> {
    object
        .get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| manifest_invalid(format!("manifest.json 字段 {field} 必须是数组")))
}

fn string<'a>(object: &'a Map<String, Value>, field: &str) -> Result<&'a str, CommandError> {
    object
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| manifest_invalid(format!("manifest.json 字段 {field} 必须是字符串")))
}

fn boolean(object: &Map<String, Value>, field: &str) -> Result<bool, CommandError> {
    object
        .get(field)
        .and_then(Value::as_bool)
        .ok_or_else(|| manifest_invalid(format!("manifest.json 字段 {field} 必须是布尔值")))
}

fn optional_boolean(
    object: &Map<String, Value>,
    field: &str,
) -> Result<Option<bool>, CommandError> {
    object
        .get(field)
        .map(|value| {
            value
                .as_bool()
                .ok_or_else(|| manifest_invalid(format!("manifest.json 字段 {field} 必须是布尔值")))
        })
        .transpose()
}

fn integer(object: &Map<String, Value>, field: &str) -> Result<u32, CommandError> {
    value_integer(
        object
            .get(field)
            .ok_or_else(|| manifest_invalid(format!("manifest.json 缺少字段 {field}")))?,
        field,
    )
}

fn field_integer(
    object: &Map<String, Value>,
    field: &str,
    map_id: u32,
) -> Result<u32, CommandError> {
    value_integer(
        object
            .get(field)
            .ok_or_else(|| manifest_invalid(format!("地图 {map_id} 缺少字段 {field}")))?,
        field,
    )
}

fn value_integer(value: &Value, field: &str) -> Result<u32, CommandError> {
    let parsed = value
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
        .or_else(|| value.as_str().and_then(decimal));
    parsed.ok_or_else(|| manifest_invalid(format!("字段 {field} 必须是非负整数")))
}

fn unique_map_ids(values: &[u32], label: &str) -> Result<BTreeSet<u32>, CommandError> {
    let ids = values.iter().copied().collect::<BTreeSet<_>>();
    if ids.len() != values.len() || values.iter().any(|id| *id > MAX_MAP_ID) {
        return Err(manifest_invalid(format!("{label} 无效或包含重复项")));
    }
    Ok(ids)
}

fn manifest_invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE_MANIFEST", message, false)
}

fn archive_invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE", message, false)
}
