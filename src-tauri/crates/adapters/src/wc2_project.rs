use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};

use domain::{
    is_canonical_hex_color, CanonicalAnnotation, CanonicalAnnotationAsset, CanonicalArea,
    CanonicalAreaAnchors, CanonicalAreaEffects, CanonicalAreaType, CanonicalAssetReference,
    CanonicalBlockedEdge, CanonicalBoundaryPlacement, CanonicalGlobalBoundaryPlacement,
    CanonicalImageImportMode, CanonicalImageImportRecipe, CanonicalLabel, CanonicalLayerState,
    CanonicalLineStyle, CanonicalLineworkStroke, CanonicalMap, CanonicalMapPresentation,
    CanonicalMapStyle, CanonicalObjectGroup, CanonicalPoint, CanonicalRect, CanonicalTerrain,
    CanonicalTextAlign, CanonicalTextureKind, CanonicalTextureLibraryEntry,
    CanonicalVectorAreaShape, CanonicalVectorBoundary, CanonicalVisualLayer,
    CanonicalVisualLayerContent, CommandError, MAX_NATIVE_AREA_COUNT, MAX_NATIVE_AREA_ID,
    MAX_NATIVE_MAP_ID,
};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::native_package::{
    extract_archive_entries, validate_archive_directory_path, validate_archive_path,
    validate_entry_type, validate_extraction_destination, validate_working_copy_inventory,
    write_archive_entries, NativePackageWriteSummary,
};

const MIN_VERSION: u8 = 1;
const MAX_VERSION: u8 = 8;
const GRID_SIZE: u8 = 8;
const MAX_ARCHIVE_BYTES: u64 = crate::native_package::MAX_ARCHIVE_BYTES;
const MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = crate::native_package::MAX_UNCOMPRESSED_BYTES;
use crate::native_package::{map_entry_byte_limit, MAX_ENTRY_BYTES};
const MAX_PROJECT_JSON_BYTES: u64 = 128 * 1024 * 1024;
const MAX_ENTRY_COUNT: usize = crate::native_package::MAX_ENTRY_COUNT;
const MAX_NATIVE_SOURCE_ENTRIES: usize = crate::native_package::MAX_ENTRY_COUNT;
const MAX_MAPS: usize = 32;
const MAX_WIDTH: u32 = i32::MAX as u32;
const MAX_HEIGHT: u32 = i32::MAX as u32;
const MAX_MAP_ID: u32 = MAX_NATIVE_MAP_ID;
const MAX_AREA_ID: u32 = MAX_NATIVE_AREA_ID;
const MAX_BLOCKED_EDGES: usize = 200_000;
const MAX_NAME_LENGTH: usize = 200;
const MAX_LABEL_LENGTH: usize = 500;
const MAX_OBJECT_GROUPS: usize = 256;
const MIN_OBJECT_SCALE: f64 = 0.001;

type ExactTopologyMetadata = (BTreeMap<u32, Vec<u32>>, Vec<CanonicalBlockedEdge>);

const AREA_COLORS: [&str; 8] = [
    "#c8b79b", "#cab99d", "#c5b395", "#cebda1", "#c3b092", "#d0c0a5", "#c7b598", "#ccbaa0",
];

const IMAGE_MIME_TYPES: [&str; 7] = [
    "image/png",
    "image/apng",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/bmp",
    "image/avif",
];

pub(crate) fn read_wc2_project_json(root: &Path) -> Result<Value, CommandError> {
    let bytes = read_regular_file(root, "project.json", MAX_PROJECT_JSON_BYTES)?;
    serde_json::from_slice(&bytes)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))
}

pub(crate) fn encode_wc2_project_json(value: &Value) -> Result<Vec<u8>, CommandError> {
    let mut bytes = serde_json::to_vec(value)
        .map_err(|error| invalid_schema(format!("无法编码 project.json：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_PROJECT_JSON_BYTES {
        return Err(archive_limit("编辑后的 project.json 超过 128 MiB 安全上限"));
    }
    Ok(bytes)
}

pub(crate) fn parse_wc2_map_presentation(
    root: &Path,
    project: &Value,
    map_id: u32,
) -> Result<CanonicalMapPresentation, CommandError> {
    let map = project
        .get("maps")
        .and_then(Value::as_array)
        .and_then(|maps| {
            maps.iter()
                .find(|map| map.get("mapId").and_then(Value::as_u64) == Some(u64::from(map_id)))
        })
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {map_id}")))?;
    parse_map_presentation(
        root,
        map,
        parse_object_groups(map.get("labelGroups")),
        parse_object_groups(map.get("annotationGroups")),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2ProjectContract {
    source_version: u8,
    project_id: String,
    project_name: String,
    active_map_id: u32,
    maps: Vec<Wc2ProjectMapDescriptor>,
    entry_hashes: BTreeMap<String, [u8; 32]>,
    referenced_files: BTreeSet<String>,
    assets: Vec<Wc2AssetReference>,
    native_backgrounds: BTreeMap<u32, Wc2NativeVisualBackground>,
    compatibility_notes: Vec<String>,
}

impl Wc2ProjectContract {
    pub fn version(&self) -> u8 {
        self.source_version
    }

    pub fn format_name(&self) -> String {
        format!("wc2map-v{}", self.source_version)
    }

    pub fn project_name(&self) -> &str {
        &self.project_name
    }

    pub fn active_map_id(&self) -> u32 {
        self.active_map_id
    }

    pub fn maps(&self) -> &[Wc2ProjectMapDescriptor] {
        &self.maps
    }

    pub fn supports_area_edit(&self, map_id: u32) -> bool {
        self.maps
            .iter()
            .find(|map| map.map_id == map_id)
            .is_some_and(|map| map.area_metadata_complete)
    }

    pub fn supports_topology_edit(&self, map_id: u32) -> bool {
        self.maps
            .iter()
            .find(|map| map.map_id == map_id)
            .is_some_and(|map| map.topology_metadata_complete)
    }

    pub fn compatibility_notes(&self) -> &[String] {
        &self.compatibility_notes
    }

    pub fn prepare_native_visual_background(
        &self,
        map: &CanonicalMap,
    ) -> Result<Option<Wc2NativeVisualBackground>, CommandError> {
        self.native_backgrounds.get(&map.map_id).map(|source| {
            source.validate_target(map)?;
            Ok(source.clone())
        }).transpose()
    }

    fn same_native_sources(&self, other: &Self) -> bool {
        self.native_backgrounds.len() == other.native_backgrounds.len()
            && self.native_backgrounds.iter().all(|(id, source)| {
                other.native_backgrounds.get(id).is_some_and(|other| source.same_source(other))
            })
    }

    pub(crate) fn entry_names(&self) -> BTreeSet<String> {
        self.entry_hashes.keys().cloned().collect()
    }

    pub(crate) fn entry_sha256(&self, name: &str) -> Option<[u8; 32]> {
        self.entry_hashes.get(name).copied()
    }

    pub(crate) fn changed_files(&self, other: &Self) -> Option<BTreeSet<String>> {
        if !self.same_deployment_identity(other) {
            return None;
        }
        Some(
            self.entry_hashes
                .iter()
                .filter(|(name, digest)| other.entry_hashes.get(*name) != Some(*digest))
                .map(|(name, _)| name.clone())
                .collect(),
        )
    }

    pub(crate) fn same_project_identity(&self, other: &Self) -> bool {
        self.same_native_sources(other)
            && self.source_version == other.source_version
            && self.project_id == other.project_id
            && self.active_map_id == other.active_map_id
            && self.maps == other.maps
            && self.entry_names() == other.entry_names()
            && self.referenced_files == other.referenced_files
            && self.assets == other.assets
    }

    pub(crate) fn same_project_identity_after_visual_compatibility(&self, other: &Self, map_ids: &BTreeSet<u32>) -> bool {
        let normalize = |source: &Self| {
            let mut source = source.clone();
            source.native_backgrounds.retain(|id, _| !map_ids.contains(id));
            source.entry_hashes.retain(|name, _| !crate::map_visual_compatibility::compatibility_asset_path(name, map_ids));
            source.referenced_files.retain(|name| !crate::map_visual_compatibility::compatibility_asset_path(name, map_ids));
            source.assets.retain(|asset| !crate::map_visual_compatibility::compatibility_asset_path(&asset.file, map_ids));
            source
        };
        normalize(self).same_project_identity(&normalize(other))
    }

    fn same_deployment_identity(&self, other: &Self) -> bool {
        self.same_native_sources(other)
            && self.source_version == other.source_version
            && self.project_id == other.project_id
            && self.active_map_id == other.active_map_id
            && self.maps.len() == other.maps.len()
            && self.maps.iter().zip(&other.maps).all(|(left, right)| {
                left.map_id == right.map_id
                    && left.name == right.name
                    && left.grid_size == right.grid_size
                    && left.area_count == right.area_count
                    && left.area_ids_file == right.area_ids_file
                    && left.area_metadata_complete == right.area_metadata_complete
                    && left.topology_metadata_complete == right.topology_metadata_complete
            })
            && self.entry_names() == other.entry_names()
            && self.referenced_files == other.referenced_files
            && self.assets == other.assets
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2ProjectMapDescriptor {
    pub map_id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub grid_size: u8,
    pub area_count: u32,
    pub area_ids_file: String,
    pub area_metadata_complete: bool,
    pub topology_metadata_complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Wc2AssetReference {
    file: String,
    mime_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2ProjectArchiveInspection {
    pub contract: Wc2ProjectContract,
    pub entry_count: usize,
    pub total_uncompressed_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2AreaStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2RasterStateFiles {
    pub project_relative_path: String,
    pub project_json: Vec<u8>,
    pub area_ids_relative_path: String,
    pub area_ids_binary: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2TopologyStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2MapWrapXStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

pub fn inspect_wc2_project_archive(
    path: &Path,
) -> Result<Wc2ProjectArchiveInspection, CommandError> {
    let mut archive = open_archive(path)?;
    scan_archive(&mut archive)
}

pub(crate) fn inspect_wc2_project_working_copy(
    root: &Path,
) -> Result<Wc2ProjectContract, CommandError> {
    let entry_names = crate::native_package::working_copy_inventory(root)?;
    let project_bytes = read_regular_file(root, "project.json", MAX_PROJECT_JSON_BYTES)?;
    let value: Value = serde_json::from_slice(&project_bytes)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))?;
    let mut hashes = BTreeMap::new();
    for name in &entry_names {
        let bytes = read_regular_file(root, name, map_entry_byte_limit(name))?;
        hashes.insert(name.clone(), sha256(&bytes));
    }
    let contract = parse_project_contract(&value, hashes)?;
    if contract.entry_names() != entry_names {
        return Err(invalid_archive(
            "WC2 工作副本文件库存与 project.json 引用不一致",
        ));
    }
    load_wc2_project_working_copy(root, &contract)?;
    Ok(contract)
}

pub fn extract_wc2_project_archive(
    path: &Path,
    destination: &Path,
) -> Result<Wc2ProjectArchiveInspection, CommandError> {
    validate_extraction_destination(destination)?;
    let mut archive = open_archive(path)?;
    let inspection = scan_archive(&mut archive)?;
    extract_archive_entries(path, &mut archive, destination)?;
    load_verified_wc2_project_working_copy(destination, &inspection.contract)?;
    Ok(inspection)
}

pub fn load_wc2_project_working_copy(
    root: &Path,
    contract: &Wc2ProjectContract,
) -> Result<Vec<CanonicalMap>, CommandError> {
    let project_bytes = read_regular_file(root, "project.json", MAX_PROJECT_JSON_BYTES)?;
    let value: Value = serde_json::from_slice(&project_bytes)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))?;
    let reparsed = parse_project_contract(&value, contract.entry_hashes.clone())?;
    ensure_contract_identity(contract, &reparsed)?;
    validate_asset_files(root, &reparsed.assets)?;
    native_visuals::validate_native_visual_payloads(&value, |name| {
        read_regular_file(root, name, map_entry_byte_limit(name))
    })?;
    geometry_storage::validate_payloads(&value, |name| read_regular_file(root, name, map_entry_byte_limit(name)))?;
    parse_canonical_maps(root, &value, &reparsed.maps)
}

pub fn load_verified_wc2_project_working_copy(
    root: &Path,
    contract: &Wc2ProjectContract,
) -> Result<Vec<CanonicalMap>, CommandError> {
    validate_wc2_project_working_copy(root, contract)?;
    load_wc2_project_working_copy(root, contract)
}

pub fn validate_wc2_project_working_copy(
    root: &Path,
    contract: &Wc2ProjectContract,
) -> Result<(), CommandError> {
    let expected_names = contract.entry_names();
    validate_working_copy_inventory(root, &expected_names)?;
    for (name, expected_hash) in &contract.entry_hashes {
        let bytes = read_regular_file(root, name, map_entry_byte_limit(name))?;
        if sha256(&bytes) != *expected_hash {
            return Err(invalid_archive(format!(
                "WC2 工程工作副本文件 {name} 与导入时 SHA-256 不一致"
            )));
        }
    }
    Ok(())
}

pub fn write_wc2_project_archive(
    source_root: &Path,
    contract: &Wc2ProjectContract,
    target: &Path,
) -> Result<NativePackageWriteSummary, CommandError> {
    load_verified_wc2_project_working_copy(source_root, contract)?;
    let summary = write_archive_entries(source_root, &contract.entry_names(), target)?;
    if summary.archive_bytes > MAX_ARCHIVE_BYTES {
        return Err(archive_limit("导出的 .wc2map 超过 2 GiB 安全上限"));
    }
    Ok(summary)
}

pub fn encode_wc2_area_state(
    root: &Path,
    map_id: u32,
    area: &CanonicalArea,
) -> Result<Wc2AreaStateFile, CommandError> {
    let project_bytes = read_regular_file(root, "project.json", MAX_PROJECT_JSON_BYTES)?;
    let mut value: Value = serde_json::from_slice(&project_bytes)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))?;
    let maps = value
        .get_mut("maps")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_schema("project.json maps 必须是数组"))?;
    let map = maps
        .iter_mut()
        .find(|candidate| candidate.get("mapId").and_then(Value::as_u64) == Some(u64::from(map_id)))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {map_id}")))?;
    let areas = map
        .get_mut("areas")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("地图 {map_id} areas 必须是对象")))?;
    let target = areas
        .get_mut(&area.id.to_string())
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("地图 {map_id} 不包含地块 {}", area.id)))?;
    target.insert("name".into(), Value::String(area.name.clone()));
    target.insert("color".into(), Value::String(area.color.clone()));
    if let Some(terrain) = area.visual_terrain {
        target.insert("visualTerrain".into(), serde_json::to_value(terrain)
            .map_err(|error| invalid_schema(error.to_string()))?);
    } else {
        target.remove("visualTerrain");
    }
    target.insert("movementCost".into(), Value::from(area.movement_cost));
    target.insert("entryCosts".into(), serde_json::to_value(&area.entry_costs).map_err(|error| invalid_schema(error.to_string()))?);
    target.insert("unitCapacity".into(), Value::from(area.unit_capacity));
    for (key, value) in [("attackBonus", area.attack_bonus), ("defenseBonus", area.defense_bonus)] {
        if let Some(value) = value { target.insert(key.into(), Value::from(value)); }
        else { target.remove(key); }
    }
    target.insert(
        "usesGlobalColor".into(),
        Value::Bool(area.uses_global_color),
    );
    target.insert(
        "terrain".into(),
        Value::String(
            match area.terrain {
                CanonicalTerrain::Land => "land",
                CanonicalTerrain::Sea => "sea",
            }
            .into(),
        ),
    );
    target.insert(
        "type".into(),
        Value::String(area.area_type.as_native_str().into()),
    );
    target.insert("tax".into(), Value::from(area.tax));
    target.insert("industry".into(), Value::from(area.industry));
    write_rect(target, "bounds", &area.bounds)?;
    let anchors = mutable_object_field(target, "anchors", "地块 anchors")?;
    write_point(anchors, "army", &area.anchors.army)?;
    write_point(anchors, "construction", &area.anchors.construction)?;
    write_point(anchors, "installation", &area.anchors.installation)?;
    let mut bytes = serde_json::to_vec(&value)
        .map_err(|error| invalid_schema(format!("无法编码 project.json：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_PROJECT_JSON_BYTES {
        return Err(archive_limit("编辑后的 project.json 超过 128 MiB 安全上限"));
    }
    Ok(Wc2AreaStateFile {
        relative_path: "project.json".into(),
        bytes,
    })
}

pub fn wc2_raster_edit_blocker(map: &CanonicalMap) -> Option<&'static str> {
    let presentation = map.presentation.as_ref()?;
    if presentation.area_texture.is_some() {
        return Some("地图包含派生地块纹理；重绘栅格前必须先实现纹理再生成");
    }
    if presentation.visual_layers.iter().any(|layer| {
        matches!(
            &layer.content,
            CanonicalVisualLayerContent::Map {
                vector_boundaries,
                vector_area_shapes,
            } if !vector_boundaries.is_empty() || !vector_area_shapes.is_empty()
        )
    }) {
        return Some("地图包含非空矢量地图层；重绘栅格前必须同步矢量边界与地块形状");
    }
    None
}

pub fn encode_wc2_raster_state(
    root: &Path,
    contract: &Wc2ProjectContract,
    map: &CanonicalMap,
    affected_area_ids: &[u32],
) -> Result<Wc2RasterStateFiles, CommandError> {
    let descriptor = contract
        .maps()
        .iter()
        .find(|candidate| candidate.map_id == map.map_id)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {}", map.map_id)))?;
    if !contract.supports_area_edit(map.map_id) {
        return Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            "地图缺少完整地块元数据，不能同步栅格包围盒",
            false,
        ));
    }
    if let Some(message) = wc2_raster_edit_blocker(map) {
        return Err(CommandError::new("LOSSY_EDIT_BLOCKED", message, false));
    }
    if descriptor.width != map.width
        || descriptor.height != map.height
        || descriptor.grid_size != map.grid_size
        || descriptor.area_count != map.area_count()
    {
        return Err(invalid_schema(format!(
            "地图 {} 的规范几何与工程契约不一致",
            map.map_id
        )));
    }

    let mut area_ids_binary = Vec::with_capacity(map.area_ids.len() * 2);
    for area_id in &map.area_ids {
        area_ids_binary.extend_from_slice(&area_id.to_le_bytes());
    }
    validate_area_id_bytes(descriptor, &area_ids_binary, Some(&map.areas))?;

    let affected = affected_area_ids.iter().copied().collect::<BTreeSet<_>>();
    if affected.is_empty() || affected.len() != affected_area_ids.len() {
        return Err(invalid_schema(
            "栅格 writer 必须接收非空且不重复的受影响地块列表",
        ));
    }
    let project_bytes = read_regular_file(root, "project.json", MAX_PROJECT_JSON_BYTES)?;
    let mut value: Value = serde_json::from_slice(&project_bytes)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))?;
    let maps = value
        .get_mut("maps")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_schema("project.json maps 必须是数组"))?;
    let target_map = maps
        .iter_mut()
        .find(|candidate| {
            candidate.get("mapId").and_then(Value::as_u64) == Some(u64::from(map.map_id))
        })
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {}", map.map_id)))?;
    if target_map.get("areaIdsFile").and_then(Value::as_str)
        != Some(descriptor.area_ids_file.as_str())
    {
        return Err(invalid_schema(format!(
            "地图 {} 的 areaIdsFile 与导入契约不一致",
            map.map_id
        )));
    }
    let areas = target_map
        .get_mut("areas")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("地图 {} areas 必须是对象", map.map_id)))?;
    for area_id in affected {
        let area = map
            .areas
            .get(&area_id)
            .ok_or_else(|| invalid_schema(format!("地图 {} 不包含地块 {area_id}", map.map_id)))?;
        let target = areas
            .get_mut(&area_id.to_string())
            .and_then(Value::as_object_mut)
            .ok_or_else(|| invalid_schema(format!("地图 {} 不包含地块 {area_id}", map.map_id)))?;
        write_rect(target, "bounds", &area.bounds)?;
    }

    let mut project_json = serde_json::to_vec(&value)
        .map_err(|error| invalid_schema(format!("无法编码 project.json：{error}")))?;
    project_json.push(b'\n');
    if project_json.len() as u64 > MAX_PROJECT_JSON_BYTES {
        return Err(archive_limit("编辑后的 project.json 超过 128 MiB 安全上限"));
    }
    Ok(Wc2RasterStateFiles {
        project_relative_path: "project.json".into(),
        project_json,
        area_ids_relative_path: descriptor.area_ids_file.clone(),
        area_ids_binary,
    })
}

pub fn encode_wc2_map_resize_state(
    root: &Path,
    contract: &Wc2ProjectContract,
    before: &CanonicalMap,
    after: &CanonicalMap,
) -> Result<Wc2RasterStateFiles, CommandError> {
    crate::wc2_presentation::validate_wc2_presentation_edit_support(root, contract, before)?;
    if !contract.supports_area_edit(before.map_id) {
        return Err(CommandError::new(
            "MAP_RESIZE_UNSUPPORTED",
            "当前地图缺少完整地块结构，无法重新生成实际尺寸",
            false,
        ));
    }
    if before.map_id != after.map_id
        || before.name != after.name
        || before.grid_size != after.grid_size
        || before.area_count() != after.area_count()
        || before.adjacency != after.adjacency
        || before.blocked_edges != after.blocked_edges
        || before.one_way_edges != after.one_way_edges
        || before.wrap_x != after.wrap_x
        || before.annotation_assets != after.annotation_assets
    {
        return Err(invalid_schema("地图尺寸事务改变了不属于尺寸重生成的结构"));
    }
    validate_dimensions(after.map_id, after.width, after.height)?;
    let expected_cells = usize::try_from(after.width / u32::from(after.grid_size))
        .ok()
        .and_then(|width| {
            usize::try_from(after.height / u32::from(after.grid_size))
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| invalid_schema("目标地图网格数量溢出"))?;
    if after.area_ids.len() != expected_cells
        || after.area_ids.iter().any(|area_id| {
            *area_id < -1
                || (*area_id >= 0
                    && u32::try_from(*area_id).ok().is_none_or(|id| id >= after.area_count()))
        })
    {
        return Err(invalid_schema("目标地图网格与地块集合不一致"));
    }
    crate::wc2_presentation::validate_map_presentation(
        after,
        after
            .presentation
            .as_ref()
            .ok_or_else(|| invalid_schema("目标地图缺少完整外观结构"))?,
    )?;

    let descriptor = contract
        .maps()
        .iter()
        .find(|candidate| candidate.map_id == before.map_id)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {}", before.map_id)))?;
    let mut area_ids_binary = Vec::with_capacity(after.area_ids.len() * 2);
    for area_id in &after.area_ids {
        area_ids_binary.extend_from_slice(&area_id.to_le_bytes());
    }

    let mut project = read_wc2_project_json(root)?;
    let target = project
        .get_mut("maps")
        .and_then(Value::as_array_mut)
        .and_then(|maps| {
            maps.iter_mut().find(|map| {
                map.get("mapId").and_then(Value::as_u64) == Some(u64::from(before.map_id))
            })
        })
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {}", before.map_id)))?;
    target.insert("width".into(), Value::from(after.width));
    target.insert("height".into(), Value::from(after.height));
    let sx = f64::from(after.width) / f64::from(before.width);
    let sy = f64::from(after.height) / f64::from(before.height);
    if let Some(roundtrip) = target.get_mut("roundtrip") {
        crate::map_resize_assets::scale_roundtrip_transform(roundtrip, sx, sy)?;
    }
    for key in ["background", "sourceMask", "sourceColorGrid", "areaTexture", "oceanTexture"] {
        if let Some(asset) = target.get_mut(key) {
            crate::map_resize_assets::scale_optional_bounds(asset, "bounds", sx, sy)?;
        }
    }
    if let Some(assets) = target.get_mut("textureLibrary").and_then(Value::as_array_mut) {
        for asset in assets { crate::map_resize_assets::scale_optional_bounds(asset, "bounds", sx, sy)?; }
    }
    if let Some(native) = target.get_mut("nativeVisuals") {
        crate::map_resize_assets::scale_optional_bounds(native, "canvasBounds", sx, sy)?;
    }
    if let Some(layers) = target.get_mut("visualLayers").and_then(Value::as_array_mut) {
        for layer in layers.iter_mut().filter(|layer| layer.get("kind").and_then(Value::as_str) == Some("image")) {
            crate::map_resize_assets::scale_optional_bounds(layer, "bounds", sx, sy)?;
            if let Some(asset) = layer.get_mut("asset") {
                crate::map_resize_assets::scale_optional_bounds(asset, "bounds", sx, sy)?;
            }
        }
    }

    let areas = target
        .get_mut("areas")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("地图 {} areas 必须是对象", before.map_id)))?;
    for area in after.areas.values() {
        let node = areas
            .get_mut(&area.id.to_string())
            .and_then(Value::as_object_mut)
            .ok_or_else(|| invalid_schema(format!("地图 {} 缺少地块 {}", before.map_id, area.id)))?;
        write_rect(node, "bounds", &area.bounds)?;
        let anchors = mutable_object_field(node, "anchors", "地块 anchors")?;
        write_point(anchors, "army", &area.anchors.army)?;
        write_point(anchors, "construction", &area.anchors.construction)?;
        write_point(anchors, "installation", &area.anchors.installation)?;
    }
    write_resized_label_positions(target, &before.labels, &after.labels)?;
    write_resized_annotation_positions(target, &before.annotations, &after.annotations)?;
    crate::wc2_presentation::merge_presentation(
        root,
        target,
        before
            .presentation
            .as_ref()
            .ok_or_else(|| invalid_schema("来源地图缺少完整外观结构"))?,
        after
            .presentation
            .as_ref()
            .ok_or_else(|| invalid_schema("目标地图缺少完整外观结构"))?,
    )?;

    Ok(Wc2RasterStateFiles {
        project_relative_path: "project.json".into(),
        project_json: encode_wc2_project_json(&project)?,
        area_ids_relative_path: descriptor.area_ids_file.clone(),
        area_ids_binary,
    })
}

fn write_resized_label_positions(
    target: &mut Map<String, Value>,
    before: &[CanonicalLabel],
    after: &[CanonicalLabel],
) -> Result<(), CommandError> {
    if before.len() != after.len()
        || before.iter().zip(after).any(|(left, right)| left.id != right.id)
    {
        return Err(invalid_schema("地图尺寸事务改变了标签身份"));
    }
    write_resized_positions(
        target,
        "labels",
        "label",
        after.iter().map(|label| (&label.id, label.position)),
    )
}

fn write_resized_annotation_positions(
    target: &mut Map<String, Value>,
    before: &[CanonicalAnnotation],
    after: &[CanonicalAnnotation],
) -> Result<(), CommandError> {
    if before.len() != after.len()
        || before.iter().zip(after).any(|(left, right)| left.id != right.id)
    {
        return Err(invalid_schema("地图尺寸事务改变了图标身份"));
    }
    write_resized_positions(
        target,
        "annotations",
        "annotation",
        after.iter().map(|annotation| (&annotation.id, annotation.position)),
    )
}

fn write_resized_positions<'a>(
    target: &mut Map<String, Value>,
    key: &str,
    fallback_id_prefix: &str,
    positions: impl Iterator<Item = (&'a String, CanonicalPoint)>,
) -> Result<(), CommandError> {
    let positions = positions.collect::<Vec<_>>();
    if positions.is_empty() {
        return Ok(());
    }
    let entries = target
        .get_mut(key)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_schema(format!("地图 {key} 必须是数组")))?;
    if entries.len() != positions.len() {
        return Err(invalid_schema(format!("地图 {key} 数量在尺寸事务中发生变化")));
    }
    for (index, (entry, (expected_id, position))) in entries.iter_mut().zip(positions).enumerate() {
        let node = entry
            .as_object_mut()
            .ok_or_else(|| invalid_schema(format!("地图 {key} 项必须是对象")))?;
        let raw_id = node.get("id").and_then(Value::as_str);
        if raw_id != Some(expected_id.as_str())
            && !(raw_id.is_none() && expected_id == &format!("{fallback_id_prefix}-{index}"))
        {
            return Err(invalid_schema(format!("地图 {key} 身份与规范投影不一致")));
        }
        let point = node
            .entry("position")
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .ok_or_else(|| invalid_schema(format!("地图 {key} position 必须是对象")))?;
        write_number(point, "x", position.x, &format!("{key}.position.x"))?;
        write_number(point, "y", position.y, &format!("{key}.position.y"))?;
    }
    Ok(())
}

pub fn encode_wc2_topology_state(
    root: &Path,
    source_map: &CanonicalMap,
    adjacency: &BTreeMap<u32, Vec<u32>>,
    blocked_edges: &[CanonicalBlockedEdge],
    one_way_edges: &[domain::CanonicalDirectedEdge],
) -> Result<Wc2TopologyStateFile, CommandError> {
    let project_bytes = read_regular_file(root, "project.json", MAX_PROJECT_JSON_BYTES)?;
    let mut value: Value = serde_json::from_slice(&project_bytes)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))?;
    let maps = value
        .get_mut("maps")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_schema("project.json maps 必须是数组"))?;
    let target = maps
        .iter_mut()
        .find(|candidate| {
            candidate.get("mapId").and_then(Value::as_u64) == Some(u64::from(source_map.map_id))
        })
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {}", source_map.map_id)))?;
    let area_ids = source_map.areas.keys().copied().collect::<Vec<_>>();
    let Some((source_adjacency, source_blocked_edges)) = exact_topology_metadata(target, &area_ids)
    else {
        return Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            format!(
                "地图 {} 的邻接或阻断边依赖 WC2 兼容规范化，禁止把预览结果写回",
                source_map.map_id
            ),
            false,
        )
        .field("mapId"));
    };
    if canonical::parse_one_way_edges(target, &source_adjacency)? != source_map.one_way_edges
        || source_adjacency != source_map.adjacency || source_blocked_edges != source_map.blocked_edges
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!(
                "地图 {} 的 project.json 拓扑与规范模型不一致",
                source_map.map_id
            ),
            false,
        ));
    }
    domain::validate_one_way_edges(adjacency, one_way_edges)?;
    target.insert("oneWayEdges".into(), serde_json::to_value(one_way_edges)
        .map_err(|error| invalid_schema(format!("无法编码 oneWayEdges：{error}")))?);
    let blocked =
        validate_topology_state_for_write(source_map.map_id, &area_ids, adjacency, blocked_edges)?;
    target.insert(
        "adjacency".into(),
        Value::Object(
            adjacency
                .iter()
                .map(|(&area_id, neighbors)| {
                    (
                        area_id.to_string(),
                        Value::Array(neighbors.iter().copied().map(Value::from).collect()),
                    )
                })
                .collect(),
        ),
    );
    target.insert(
        "blockedEdges".into(),
        Value::Array(
            blocked
                .iter()
                .map(|edge| Value::String(format!("{}:{}", edge.left, edge.right)))
                .collect(),
        ),
    );
    let mut bytes = serde_json::to_vec(&value)
        .map_err(|error| invalid_schema(format!("无法编码 project.json：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_PROJECT_JSON_BYTES {
        return Err(archive_limit("编辑后的 project.json 超过 128 MiB 安全上限"));
    }
    Ok(Wc2TopologyStateFile {
        relative_path: "project.json".into(),
        bytes,
    })
}

pub fn encode_wc2_map_wrap_x_state(
    root: &Path,
    source_map: &CanonicalMap,
    wrap_x: bool,
) -> Result<Wc2MapWrapXStateFile, CommandError> {
    let mut value = read_wc2_project_json(root)?;
    let maps = value
        .get_mut("maps")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid_schema("project.json maps 必须是数组"))?;
    let target = maps
        .iter_mut()
        .find(|candidate| {
            candidate.get("mapId").and_then(Value::as_u64) == Some(u64::from(source_map.map_id))
        })
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("工程不包含地图 {}", source_map.map_id)))?;
    let source_wrap_x = target.get("wrapX").and_then(Value::as_bool).unwrap_or(true);
    if source_map.wrap_x != Some(source_wrap_x) {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!(
                "地图 {} 的 project.json wrapX 与规范模型不一致",
                source_map.map_id
            ),
            false,
        )
        .field("wrapX"));
    }
    target.insert("wrapX".into(), Value::Bool(wrap_x));
    Ok(Wc2MapWrapXStateFile {
        relative_path: "project.json".into(),
        bytes: encode_wc2_project_json(&value)?,
    })
}

fn write_rect(
    target: &mut Map<String, Value>,
    key: &str,
    rect: &CanonicalRect,
) -> Result<(), CommandError> {
    let node = mutable_object_field(target, key, "地块 bounds")?;
    write_number(node, "x", rect.x, "bounds.x")?;
    write_number(node, "y", rect.y, "bounds.y")?;
    write_number(node, "width", rect.width, "bounds.width")?;
    write_number(node, "height", rect.height, "bounds.height")
}

fn write_point(
    target: &mut Map<String, Value>,
    key: &str,
    point: &CanonicalPoint,
) -> Result<(), CommandError> {
    let node = mutable_object_field(target, key, &format!("地块 anchors.{key}"))?;
    write_number(node, "x", point.x, &format!("anchors.{key}.x"))?;
    write_number(node, "y", point.y, &format!("anchors.{key}.y"))
}

fn mutable_object_field<'a>(
    target: &'a mut Map<String, Value>,
    key: &str,
    label: &str,
) -> Result<&'a mut Map<String, Value>, CommandError> {
    target
        .get_mut(key)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_schema(format!("{label} 必须是对象")))
}

fn write_number(
    target: &mut Map<String, Value>,
    key: &str,
    value: f64,
    label: &str,
) -> Result<(), CommandError> {
    let number = serde_json::Number::from_f64(value)
        .ok_or_else(|| invalid_schema(format!("{label} 必须是有限数")))?;
    target.insert(key.into(), Value::Number(number));
    Ok(())
}

pub fn refresh_wc2_project_contract(
    root: &Path,
    previous: &Wc2ProjectContract,
    allowed_changed_files: &BTreeSet<String>,
) -> Result<Wc2ProjectContract, CommandError> {
    refresh_wc2_project_contract_inner(root, previous, allowed_changed_files, None)
}

pub fn refresh_wc2_project_contract_for_map_resize(
    root: &Path,
    previous: &Wc2ProjectContract,
    allowed_changed_files: &BTreeSet<String>,
    resized_map_id: u32,
) -> Result<Wc2ProjectContract, CommandError> {
    refresh_wc2_project_contract_inner(
        root,
        previous,
        allowed_changed_files,
        Some(resized_map_id),
    )
}

fn refresh_wc2_project_contract_inner(
    root: &Path,
    previous: &Wc2ProjectContract,
    allowed_changed_files: &BTreeSet<String>,
    resized_map_id: Option<u32>,
) -> Result<Wc2ProjectContract, CommandError> {
    let entry_names = previous.entry_names();
    if allowed_changed_files
        .iter()
        .any(|name| !entry_names.contains(name))
    {
        return Err(invalid_archive(
            "编辑事务声明了不属于 WC2 工程契约的可变文件",
        ));
    }
    validate_working_copy_inventory(root, &entry_names)?;
    let mut hashes = BTreeMap::new();
    for name in &entry_names {
        let bytes = read_regular_file(root, name, map_entry_byte_limit(name))?;
        let digest = sha256(&bytes);
        if !allowed_changed_files.contains(name)
            && previous
                .entry_hashes
                .get(name)
                .is_none_or(|expected| *expected != digest)
        {
            return Err(invalid_archive(format!("编辑事务修改了未授权文件：{name}")));
        }
        hashes.insert(name.clone(), digest);
    }
    let project_bytes = read_regular_file(root, "project.json", MAX_PROJECT_JSON_BYTES)?;
    let value: Value = serde_json::from_slice(&project_bytes)
        .map_err(|error| invalid_schema(format!("project.json 无法解析：{error}")))?;
    let refreshed = parse_project_contract(&value, hashes)?;
    if !previous.same_native_sources(&refreshed)
        || previous.source_version != refreshed.source_version
        || previous.project_id != refreshed.project_id
        || previous.active_map_id != refreshed.active_map_id
        || previous.referenced_files != refreshed.referenced_files
        || previous.maps.len() != refreshed.maps.len()
        || previous
            .maps
            .iter()
            .zip(&refreshed.maps)
            .any(|(before, after)| {
                before.map_id != after.map_id
                    || (resized_map_id != Some(before.map_id)
                        && (before.width != after.width || before.height != after.height))
                    || before.grid_size != after.grid_size
                    || before.area_count != after.area_count
                    || before.area_ids_file != after.area_ids_file
            })
    {
        return Err(invalid_archive("编辑事务意外改变了 WC2 工程身份或资源契约"));
    }
    load_wc2_project_working_copy(root, &refreshed)?;
    Ok(refreshed)
}


mod archive;
mod canonical;
mod presentation;
pub(crate) mod geometry_storage;
mod assets;
mod native_visuals;
pub use native_visuals::Wc2NativeVisualBackground;

use archive::*;
use canonical::*;
use presentation::*;
use assets::*;

pub(crate) fn read_regular_file(
    root: &Path,
    relative: &str,
    maximum: u64,
) -> Result<Vec<u8>, CommandError> {
    validate_archive_path(relative)?;
    let root_metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid_archive(format!("无法读取工作副本目录：{error}")))?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err(invalid_archive("工作副本根目录必须是非符号链接目录"));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| invalid_archive(format!("无法解析工作副本目录：{error}")))?;
    let path = root.join(Path::new(relative));
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid_archive(format!("无法读取 {relative}：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > maximum {
        return Err(invalid_archive(format!(
            "{relative} 不是受允许的普通文件或超过大小限制"
        )));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid_archive(format!("无法解析 {relative}：{error}")))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(invalid_archive(format!("{relative} 越过工作副本根目录")));
    }
    fs::read(canonical).map_err(|error| invalid_archive(format!("无法读取 {relative}：{error}")))
}

fn validate_dimensions(map_id: u32, width: u32, height: u32) -> Result<(), CommandError> {
    if width < u32::from(GRID_SIZE)
        || height < u32::from(GRID_SIZE)
        || width > MAX_WIDTH
        || height > MAX_HEIGHT
        || !width.is_multiple_of(u32::from(GRID_SIZE))
        || !height.is_multiple_of(u32::from(GRID_SIZE))
    {
        return Err(invalid_schema(format!(
            "地图 {map_id} 尺寸必须为 8 的倍数且不超过 {MAX_WIDTH}×{MAX_HEIGHT}"
        )));
    }
    Ok(())
}

fn require_entry(entries: &BTreeSet<String>, file: &str) -> Result<(), CommandError> {
    if !entries.contains(file) {
        return Err(invalid_archive(format!(
            "project.json 引用的文件 {file} 不存在"
        )));
    }
    Ok(())
}

fn normalize_mime(value: Option<&str>) -> Result<String, CommandError> {
    let value = value.unwrap_or_default().trim().to_ascii_lowercase();
    if !IMAGE_MIME_TYPES.contains(&value.as_str()) {
        return Err(invalid_schema(format!("不支持的工程图片 MIME：{value}")));
    }
    Ok(value)
}

fn object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>, CommandError> {
    value
        .as_object()
        .ok_or_else(|| invalid_schema(format!("{label} 必须是对象")))
}

fn required_u32(value: Option<&Value>, label: &str) -> Result<u32, CommandError> {
    value
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| invalid_schema(format!("{label} 必须是非负整数")))
}

fn compatible_text(
    value: Option<&Value>,
    fallback: &str,
    maximum: usize,
    notes: &mut BTreeSet<String>,
    label: &str,
) -> String {
    let source = value.and_then(Value::as_str).unwrap_or(fallback);
    let result = source.chars().take(maximum).collect::<String>();
    if value.and_then(Value::as_str).is_none() || result != source {
        notes.insert(format!("{label} 使用了 WC2 兼容默认或长度截断"));
    }
    result
}

fn compatible_string(value: Option<&Value>, fallback: &str, maximum: usize) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or(fallback)
        .chars()
        .take(maximum)
        .collect()
}

fn compatible_f64(value: Option<&Value>, fallback: f64) -> f64 {
    value
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .unwrap_or(fallback)
}

fn compatible_integer(value: Option<&Value>, fallback: u32, minimum: u32, maximum: u32) -> u32 {
    let value = value
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .unwrap_or(f64::from(fallback))
        .trunc();
    value.clamp(f64::from(minimum), f64::from(maximum)) as u32
}

fn compatible_signed_integer(
    value: Option<&Value>,
    fallback: i32,
    minimum: i32,
    maximum: i32,
) -> i32 {
    let value = value
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .unwrap_or(f64::from(fallback))
        .trunc();
    value.clamp(f64::from(minimum), f64::from(maximum)) as i32
}

fn bounded(value: Option<&Value>, fallback: f64, minimum: f64, maximum: f64) -> f64 {
    compatible_f64(value, fallback).clamp(minimum, maximum)
}

fn parse_point(value: Option<&Value>, fallback: CanonicalPoint) -> CanonicalPoint {
    let node = value.and_then(Value::as_object);
    CanonicalPoint {
        x: compatible_f64(node.and_then(|value| value.get("x")), fallback.x),
        y: compatible_f64(node.and_then(|value| value.get("y")), fallback.y),
    }
}

fn parse_area_type(value: Option<&Value>) -> CanonicalAreaType {
    match value.and_then(Value::as_str) {
        Some("capital") => CanonicalAreaType::Capital,
        Some("port") => CanonicalAreaType::Port,
        Some("large city") => CanonicalAreaType::LargeCity,
        Some("normal city") => CanonicalAreaType::NormalCity,
        _ => CanonicalAreaType::Normal,
    }
}

fn parse_boundary_placement(value: Option<&Value>) -> CanonicalBoundaryPlacement {
    match value.and_then(Value::as_str) {
        Some("above") => CanonicalBoundaryPlacement::Above,
        Some("below") => CanonicalBoundaryPlacement::Below,
        _ => CanonicalBoundaryPlacement::Inherit,
    }
}

fn canonical_color(value: Option<&Value>, fallback: &str) -> String {
    value
        .and_then(Value::as_str)
        .filter(|color| is_canonical_hex_color(color))
        .unwrap_or(fallback)
        .to_owned()
}

fn exact_integer(value: Option<&Value>, minimum: u32, maximum: u32) -> bool {
    value
        .and_then(Value::as_u64)
        .is_some_and(|value| value >= u64::from(minimum) && value <= u64::from(maximum))
}

fn is_finite_number(value: &Value) -> bool {
    value.as_f64().is_some_and(f64::is_finite)
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn invalid_schema(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_WC2_PROJECT_SCHEMA", message, false)
}

fn invalid_archive(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_WC2_PROJECT", message, false)
}

fn archive_limit(message: impl Into<String>) -> CommandError {
    CommandError::new("ARCHIVE_LIMIT_EXCEEDED", message, false)
}
