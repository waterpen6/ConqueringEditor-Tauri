use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::{Path, PathBuf},
};

use domain::{
    is_canonical_hex_color, CanonicalAnnotation, CanonicalAnnotationAsset, CanonicalArea,
    CanonicalAreaAnchors, CanonicalAreaEffects, CanonicalAreaType, CanonicalBlockedEdge,
    CanonicalBoundaryPlacement, CanonicalLabel, CanonicalMap, CanonicalPoint, CanonicalRect,
    CanonicalTerrain, CanonicalTextAlign, CommandError,
};
use quick_xml::{events::Event, Reader};
use serde::{
    de::{self, DeserializeOwned, MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use sha2::{Digest, Sha256};

use crate::{
    native_map::{load_native_map_files_compatible, NativeRuntimeMap},
    native_map_metadata::validate_native_map_metadata_source,
    native_package::{
        parse_native_package_contract, validate_working_copy_inventory, NativePackageContract,
        NativePackageManifestV3, NativePackageMapManifestV3,
    },
};

const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_METADATA_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ASSET_BYTES: u64 = crate::native_package::MAX_MAP_IMAGE_BYTES;
const MIN_OBJECT_SCALE: f64 = 0.001;

type CanonicalAdjacency = BTreeMap<u32, Vec<u32>>;
type AdjacencyBuildResult = (CanonicalAdjacency, Vec<CanonicalBlockedEdge>, Vec<domain::CanonicalDirectedEdge>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeAreaStateFiles {
    pub areas_relative_path: String,
    pub areas_json: Vec<u8>,
    pub tax_relative_path: String,
    pub tax_xml: Vec<u8>,
    pub area_binary_relative_path: String,
    pub area_binary: Vec<u8>,
}

impl NativeAreaStateFiles {
    pub fn preserve_source_tax(mut self, root: &Path) -> Result<Self, CommandError> {
        let root = canonical_working_copy_root(root)?;
        let original = read_regular_file(&root, &self.tax_relative_path, MAX_METADATA_BYTES)?;
        self.tax_xml = crate::native_area_tax_extensions::preserve(&original, &self.tax_xml)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeAnnotationStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeLabelStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeAreaBinaryIdentity {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeTopologyStateFiles {
    pub adjacency_relative_path: String,
    pub adjacency_json: Vec<u8>,
    pub adjacency_binary_relative_path: String,
    pub adjacency_binary: Vec<u8>,
}

pub fn load_native_package_working_copy(
    root: &Path,
    manifest: &NativePackageManifestV3,
) -> Result<Vec<CanonicalMap>, CommandError> {
    let root = canonical_working_copy_root(root)?;
    load_maps_from_descriptors(&root, &manifest.maps, |_| true)
}

pub fn load_native_package_contract_working_copy(
    root: &Path,
    contract: &NativePackageContract,
) -> Result<Vec<CanonicalMap>, CommandError> {
    let root = canonical_working_copy_root(root)?;
    load_maps_from_descriptors(&root, contract.maps(), |map_id| {
        contract.supports_area_edit(map_id)
    })
}

fn load_maps_from_descriptors(
    root: &Path,
    descriptors: &[NativePackageMapManifestV3],
    has_editor_metadata: impl Fn(u32) -> bool,
) -> Result<Vec<CanonicalMap>, CommandError> {
    load_selected_maps_from_descriptors(root, descriptors, has_editor_metadata, None)
}

fn load_selected_maps_from_descriptors(root: &Path, descriptors: &[NativePackageMapManifestV3],
    has_editor_metadata: impl Fn(u32) -> bool, selected: Option<&BTreeSet<u32>>) -> Result<Vec<CanonicalMap>, CommandError> {
    let map_list_source = read_utf8_file(root, "maplist.xml", MAX_METADATA_BYTES)?;
    let map_list: NativeMapListXml = parse_xml(&map_list_source, "maplist.xml", b"maps")?;
    let map_list = index_map_list(map_list)?;
    if map_list.len() != descriptors.len() {
        return Err(invalid(format!(
            "maplist.xml 声明 {} 张地图，但 manifest.json 声明 {} 张",
            map_list.len(),
            descriptors.len()
        )));
    }

    let mut maps = Vec::with_capacity(descriptors.len());
    for map in descriptors {
        let listed = map_list.get(&map.map_id).ok_or_else(|| {
            invalid(format!(
                "maplist.xml 缺少 manifest.json 中的地图 {}",
                map.map_id
            ))
        })?;
        if listed.name != map.name
            || listed.width != map.width
            || listed.height != map.height
            || listed.areas != map.area_count
        {
            return Err(invalid(format!(
                "地图 {} 的 maplist.xml 与 manifest.json 元数据不一致",
                map.map_id
            )));
        }
        if selected.is_some_and(|ids| !ids.contains(&map.map_id)) { continue; }
        validate_optional_map_metadata(root, map)?;
        maps.push(if has_editor_metadata(map.map_id) {
            load_canonical_map(root, map)?
        } else {
            load_runtime_canonical_map(root, map)?
        });
    }
    Ok(maps)
}

pub fn load_verified_native_package_selected_maps(root: &Path, manifest: &NativePackageManifestV3,
    selected: &BTreeSet<u32>) -> Result<(NativePackageContract, Vec<CanonicalMap>), CommandError> {
    let root = canonical_working_copy_root(root)?;
    let expected = NativePackageContract::from_v3(manifest.clone());
    validate_working_copy_inventory(&root, expected.entry_names())?;
    let bytes = read_regular_file(&root, "manifest.json", MAX_MANIFEST_BYTES)?;
    if parse_native_package_contract(&bytes, expected.entry_names())? != expected {
        return Err(invalid("工作副本 manifest.json 与已验证清单不一致"));
    }
    if selected.iter().any(|id| !expected.maps().iter().any(|map| map.map_id == *id)) {
        return Err(invalid("增量地图集合包含未声明的编号"));
    }
    let maps = load_selected_maps_from_descriptors(&root, expected.maps(), |id| expected.supports_area_edit(id), Some(selected))?;
    Ok((expected, maps))
}

fn validate_optional_map_metadata(
    root: &Path,
    map: &NativePackageMapManifestV3,
) -> Result<(), CommandError> {
    let file_name = format!("mapmeta{}.xml", map.map_id);
    if !map.files.runtime.iter().any(|file| file == &file_name) {
        return Ok(());
    }
    let bytes = read_regular_file(root, &file_name, MAX_METADATA_BYTES)?;
    validate_native_map_metadata_source(map.map_id, map.area_count, &bytes)
}

pub fn validate_native_package_working_copy(
    root: &Path,
    manifest: &NativePackageManifestV3,
) -> Result<(), CommandError> {
    load_verified_native_package_working_copy(root, manifest).map(|_| ())
}

pub fn load_verified_native_package_working_copy(
    root: &Path,
    expected_manifest: &NativePackageManifestV3,
) -> Result<Vec<CanonicalMap>, CommandError> {
    load_verified_native_package_contract_working_copy(
        root,
        &NativePackageContract::from_v3(expected_manifest.clone()),
    )
}

pub fn load_verified_native_package_contract_working_copy(
    root: &Path,
    expected_contract: &NativePackageContract,
) -> Result<Vec<CanonicalMap>, CommandError> {
    let root = canonical_working_copy_root(root)?;
    validate_working_copy_inventory(&root, expected_contract.entry_names())?;
    let manifest_bytes = read_regular_file(&root, "manifest.json", MAX_MANIFEST_BYTES)?;
    let contract = parse_native_package_contract(&manifest_bytes, expected_contract.entry_names())?;
    if &contract != expected_contract {
        return Err(invalid("工作副本 manifest.json 与导入时已验证清单不一致"));
    }
    load_native_package_contract_working_copy(&root, expected_contract)
}

pub fn encode_native_area_state(
    map: &CanonicalMap,
    updated_area: &CanonicalArea,
) -> Result<NativeAreaStateFiles, CommandError> {
    encode_native_area_state_with_override(map, Some(updated_area))
}

pub fn encode_native_area_map_state(
    map: &CanonicalMap,
) -> Result<NativeAreaStateFiles, CommandError> {
    encode_native_area_state_with_override(map, None)
}

pub fn encode_native_annotation_state(
    map: &CanonicalMap,
    annotations: &[CanonicalAnnotation],
) -> Result<NativeAnnotationStateFile, CommandError> {
    let mut bytes = serde_json::to_vec_pretty(annotations).map_err(|error| {
        invalid(format!(
            "无法编码地图 {} 的 annotations.json：{error}",
            map.map_id
        ))
    })?;
    let metadata =
        serde_json::from_slice::<Vec<NativeAnnotationMetadata>>(&bytes).map_err(|error| {
            invalid(format!(
                "地图 {} 的 annotations.json 回读失败：{error}",
                map.map_id
            ))
        })?;
    let asset_ids = map
        .annotation_assets
        .iter()
        .map(|asset| asset.id.as_str())
        .collect::<BTreeSet<_>>();
    let reparsed = build_annotations(map.map_id, metadata, &asset_ids)?;
    if reparsed.as_slice() != annotations {
        return Err(invalid(format!(
            "地图 {} 的 annotations.json 无法无损往返",
            map.map_id
        )));
    }
    bytes.push(b'\n');
    Ok(NativeAnnotationStateFile {
        relative_path: format!("maps/{}/annotations.json", map.map_id),
        bytes,
    })
}

pub fn encode_native_label_state(
    map: &CanonicalMap,
    labels: &[CanonicalLabel],
) -> Result<NativeLabelStateFile, CommandError> {
    let mut bytes = serde_json::to_vec_pretty(labels).map_err(|error| {
        invalid(format!(
            "无法编码地图 {} 的 labels.json：{error}",
            map.map_id
        ))
    })?;
    let metadata = serde_json::from_slice::<Vec<NativeLabelMetadata>>(&bytes).map_err(|error| {
        invalid(format!(
            "地图 {} 的 labels.json 回读失败：{error}",
            map.map_id
        ))
    })?;
    let reparsed = build_labels(map.map_id, metadata)?;
    if reparsed.as_slice() != labels {
        return Err(invalid(format!(
            "地图 {} 的 labels.json 无法无损往返",
            map.map_id
        )));
    }
    bytes.push(b'\n');
    Ok(NativeLabelStateFile {
        relative_path: format!("maps/{}/labels.json", map.map_id),
        bytes,
    })
}

fn encode_native_area_state_with_override(
    map: &CanonicalMap,
    updated_area: Option<&CanonicalArea>,
) -> Result<NativeAreaStateFiles, CommandError> {
    let area_binary = encode_native_area_binary(map, updated_area)?;
    let mut metadata = Vec::with_capacity(map.areas.len());
    let mut taxes = Vec::with_capacity(map.areas.len());
    for current_area in map.areas.values() {
        let area = updated_area
            .filter(|updated| updated.id == current_area.id)
            .unwrap_or(current_area);
        domain::parse_entry_costs(&domain::encode_entry_costs(&area.entry_costs), map.area_count(), area.id)?;
        metadata.push(NativeAreaMetadataOutput {
            id: area.id,
            name: &area.name,
            color: &area.color,
            uses_global_color: area.uses_global_color,
            visual_terrain: area.visual_terrain,
            movement_cost: area.movement_cost,
            entry_costs: &area.entry_costs,
            unit_capacity: area.unit_capacity,
            attack_bonus: area.attack_bonus,
            defense_bonus: area.defense_bonus,
            terrain: match area.terrain {
                CanonicalTerrain::Land => "land",
                CanonicalTerrain::Sea => "sea",
            },
            area_type: area.area_type.as_native_str(),
            tax: area.tax,
            industry: area.industry,
            bounds: &area.bounds,
            anchors: &area.anchors,
            tags: &area.tags,
            effects: &area.effects,
        });
        taxes.push(NativeAreaTaxEntryOutput {
            visual_terrain: area.visual_terrain,
            movement_cost: area.movement_cost,
            entry_costs: domain::encode_entry_costs(&area.entry_costs),
            unit_capacity: area.unit_capacity,
            attack_bonus: area.attack_bonus,
            defense_bonus: area.defense_bonus,
            id: area.id,
            area_type: area.area_type.as_native_str(),
            tax: area.tax,
            industry: area.industry,
        });
    }

    let mut areas_json = serde_json::to_vec_pretty(&metadata).map_err(|error| {
        invalid(format!(
            "无法编码地图 {} 的 areas.json：{error}",
            map.map_id
        ))
    })?;
    areas_json.push(b'\n');
    let tax_body =
        quick_xml::se::to_string(&NativeAreaTaxOutput { areas: taxes }).map_err(|error| {
            invalid(format!(
                "无法编码地图 {} 的 areatax XML：{error}",
                map.map_id
            ))
        })?;
    let tax_xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{tax_body}\n").into_bytes();

    Ok(NativeAreaStateFiles {
        areas_relative_path: format!("maps/{}/areas.json", map.map_id),
        areas_json,
        tax_relative_path: format!("areatax{}.xml", map.map_id),
        tax_xml,
        area_binary_relative_path: format!("area{}.bin", map.map_id),
        area_binary,
    })
}

pub fn native_area_binary_identity(
    map: &CanonicalMap,
) -> Result<NativeAreaBinaryIdentity, CommandError> {
    let area_binary = encode_native_area_binary(map, None)?;
    Ok(NativeAreaBinaryIdentity {
        relative_path: format!("area{}.bin", map.map_id),
        sha256: format!("{:x}", Sha256::digest(&area_binary)),
        byte_length: area_binary.len() as u64,
    })
}

pub fn native_area_binary_matches_geometry(
    map: &CanonicalMap,
    evidence: &[u8],
) -> Result<bool, CommandError> {
    let current = encode_native_area_binary(map, None)?;
    Ok(native_area_binaries_match_geometry(evidence, &current))
}

pub fn native_area_binaries_match_geometry(left: &[u8], right: &[u8]) -> bool {
    let Some(header) = left.get(..4) else {
        return false;
    };
    let count = i32::from_le_bytes(header.try_into().expect("four-byte area count"));
    if count <= 0
        || count as u32 > domain::MAX_NATIVE_AREA_COUNT
        || left.len() != 4 + count as usize * 44
        || left.len() != right.len()
        || right.get(..4) != Some(header)
    {
        return false;
    }
    
    left[4..]
        .chunks_exact(44)
        .zip(right[4..].chunks_exact(44))
        .all(|(original, candidate)| {
            original[..40] == candidate[..40]
                && matches!(&original[40..], [0, 0, 0, 0] | [1, 0, 0, 0])
                && matches!(&candidate[40..], [0, 0, 0, 0] | [1, 0, 0, 0])
        })
}

fn encode_native_area_binary(
    map: &CanonicalMap,
    updated_area: Option<&CanonicalArea>,
) -> Result<Vec<u8>, CommandError> {
    if let Some(area) = updated_area {
        if !map.areas.contains_key(&area.id) {
            return Err(invalid(format!(
                "地图 {} 不包含待写入地块 {}",
                map.map_id, area.id
            )));
        }
    }
    let area_count = i32::try_from(map.areas.len())
        .map_err(|_| invalid(format!("地图 {} 的地块数量超出原生 i32 范围", map.map_id)))?;
    let mut area_binary = Vec::with_capacity(4 + map.areas.len() * 44);
    area_binary.extend_from_slice(&area_count.to_le_bytes());
    for (expected_id, current_area) in map.areas.values().enumerate() {
        let area = updated_area
            .filter(|updated| updated.id == current_area.id)
            .unwrap_or(current_area);
        if area.id != expected_id as u32 {
            return Err(invalid(format!(
                "地图 {} 的规范地块 ID 必须从 0 连续排列",
                map.map_id
            )));
        }
        validate_native_area_fields(map.map_id, area)?;
        encode_native_area_record(&mut area_binary, map.map_id, area)?;
    }
    Ok(area_binary)
}

pub fn encode_native_topology_state(
    map: &CanonicalMap,
    blocked_edges: &[CanonicalBlockedEdge],
) -> Result<NativeTopologyStateFiles, CommandError> {
    let area_count = u32::try_from(map.areas.len())
        .map_err(|_| invalid(format!("地图 {} 的地块数量超出 u32 范围", map.map_id)))?;
    if map.adjacency.len() != map.areas.len() {
        return Err(invalid(format!(
            "地图 {} 的物理邻接数量与地块数量不一致",
            map.map_id
        )));
    }

    let mut physical_sets = BTreeMap::new();
    for area_id in 0..area_count {
        let neighbors = map
            .adjacency
            .get(&area_id)
            .ok_or_else(|| invalid(format!("地图 {} 的物理邻接缺少地块 {area_id}", map.map_id)))?;
        let mut unique = BTreeSet::new();
        for &neighbor in neighbors {
            if neighbor >= area_count || neighbor == area_id || !unique.insert(neighbor) {
                return Err(invalid(format!(
                    "地图 {} 地块 {area_id} 的物理邻接包含越界、自环或重复项",
                    map.map_id
                )));
            }
        }
        physical_sets.insert(area_id, unique);
    }
    for (&area_id, neighbors) in &physical_sets {
        for &neighbor in neighbors {
            if !physical_sets
                .get(&neighbor)
                .is_some_and(|reverse| reverse.contains(&area_id))
            {
                return Err(invalid(format!(
                    "地图 {} 的物理邻接 {area_id}:{neighbor} 不对称",
                    map.map_id
                )));
            }
        }
    }

    let mut blocked = BTreeSet::new();
    for &edge in blocked_edges {
        if edge.left >= edge.right
            || !physical_sets
                .get(&edge.left)
                .is_some_and(|neighbors| neighbors.contains(&edge.right))
        {
            return Err(invalid(format!(
                "地图 {} 的阻断边 {}:{} 不是规范物理邻接",
                map.map_id, edge.left, edge.right
            )));
        }
        if !blocked.insert(edge) {
            return Err(invalid(format!(
                "地图 {} 重复声明阻断边 {}:{}",
                map.map_id, edge.left, edge.right
            )));
        }
    }

    domain::validate_one_way_edges(&map.adjacency, &map.one_way_edges)?;
    let forbidden: BTreeSet<_> = map.one_way_edges.iter().map(|edge| (edge.to, edge.from)).collect();
    let mut effective_rows = Vec::with_capacity(map.areas.len());
    for area_id in 0..area_count {
        let mut effective = physical_sets[&area_id]
            .iter()
            .copied()
            .filter(|neighbor| !blocked.contains(&canonical_edge(area_id, *neighbor)) && !forbidden.contains(&(area_id, *neighbor)))
            .collect::<Vec<_>>();
        effective.sort_unstable();
        effective_rows.push(effective);
    }
    let adjacency_binary = crate::native_adjacency::encode_native_adjacency(&effective_rows)?;

    let metadata = NativeAdjacencyMetadataOutput {
        adjacency: &map.adjacency,
        one_way_edges: &map.one_way_edges,
        blocked_edges: blocked
            .iter()
            .map(|edge| format!("{}:{}", edge.left, edge.right))
            .collect(),
    };
    let mut adjacency_json = serde_json::to_vec_pretty(&metadata).map_err(|error| {
        invalid(format!(
            "无法编码地图 {} 的 adjacency.json：{error}",
            map.map_id
        ))
    })?;
    adjacency_json.push(b'\n');

    Ok(NativeTopologyStateFiles {
        adjacency_relative_path: format!("maps/{}/adjacency.json", map.map_id),
        adjacency_json,
        adjacency_binary_relative_path: format!("adjion{}.bin", map.map_id),
        adjacency_binary,
    })
}

fn encode_native_area_record(
    bytes: &mut Vec<u8>,
    map_id: u32,
    area: &CanonicalArea,
) -> Result<(), CommandError> {
    for (value, label) in [
        (area.bounds.x, "地块边界 x"),
        (area.bounds.y, "地块边界 y"),
        (area.bounds.width, "地块边界宽度"),
        (area.bounds.height, "地块边界高度"),
        (area.anchors.army.x, "部队锚点 x"),
        (area.anchors.army.y, "部队锚点 y"),
        (area.anchors.construction.x, "建筑锚点 x"),
        (area.anchors.construction.y, "建筑锚点 y"),
        (area.anchors.installation.x, "设施锚点 x"),
        (area.anchors.installation.y, "设施锚点 y"),
    ] {
        let encoded = exact_i32(value, &format!("地图 {map_id} 地块 {} {label}", area.id))?;
        bytes.extend_from_slice(&encoded.to_le_bytes());
    }
    let terrain = match area.terrain {
        CanonicalTerrain::Land => 0i32,
        CanonicalTerrain::Sea => 1i32,
    };
    bytes.extend_from_slice(&terrain.to_le_bytes());
    Ok(())
}

fn load_canonical_map(
    root: &Path,
    map: &NativePackageMapManifestV3,
) -> Result<CanonicalMap, CommandError> {
    crate::native_visual_source::validate_native_visual_source(map, |relative| {
        read_regular_file(root, relative, crate::native_package::map_entry_byte_limit(relative))
    })?;
    let runtime_files = map
        .files
        .native
        .iter()
        .chain(&map.files.runtime)
        .cloned()
        .collect::<Vec<_>>();
    let runtime = load_native_map_files_compatible(root, map.map_id, map, &runtime_files, Some(root))?;

    let metadata_root = format!("maps/{}", map.map_id);
    let areas_source = format!("{metadata_root}/areas.json");
    let area_metadata: Vec<NativeAreaMetadata> =
        read_json_file(root, &areas_source, MAX_METADATA_BYTES)?;
    let mut areas = build_areas(map, &runtime, area_metadata)?;

    let tax_source = read_utf8_file(
        root,
        &format!("areatax{}.xml", map.map_id),
        MAX_METADATA_BYTES,
    )?;
    let tax = parse_area_tax_xml(&tax_source, map.map_id)?;
    for item in &tax.areas {
        if let Some(area) = areas.get_mut(&item.id) {
            if area.attack_bonus.is_none() { area.attack_bonus = item.attack_bonus; }
            if area.defense_bonus.is_none() { area.defense_bonus = item.defense_bonus; }
            if area.visual_terrain.is_none() { area.visual_terrain = item.visual_terrain; }
            validate_native_area_fields(map.map_id, area)?;
        }
    }
    validate_area_tax(map.map_id, &areas, tax)?;

    let adjacency_metadata: NativeAdjacencyMetadata = read_json_file(
        root,
        &format!("{metadata_root}/adjacency.json"),
        MAX_METADATA_BYTES,
    )?;
    let (adjacency, blocked_edges, one_way_edges) = build_adjacency(
        map.map_id,
        map.area_count,
        map.directed_adjacency(),
        adjacency_metadata,
        &runtime.adjacency,
    )?;

    let labels_metadata: Vec<NativeLabelMetadata> = read_json_file(
        root,
        &format!("{metadata_root}/labels.json"),
        MAX_METADATA_BYTES,
    )?;
    let labels = build_labels(map.map_id, labels_metadata)?;

    let asset_metadata: Vec<NativeAnnotationAssetMetadata> = read_json_file(
        root,
        &format!("{metadata_root}/annotation-assets.json"),
        MAX_METADATA_BYTES,
    )?;
    let annotation_assets = build_annotation_assets(map, root, asset_metadata)?;
    let asset_ids = annotation_assets
        .iter()
        .map(|asset| asset.id.as_str())
        .collect::<BTreeSet<_>>();

    let annotation_metadata: Vec<NativeAnnotationMetadata> = read_json_file(
        root,
        &format!("{metadata_root}/annotations.json"),
        MAX_METADATA_BYTES,
    )?;
    let annotations = build_annotations(map.map_id, annotation_metadata, &asset_ids)?;

    if let Some(source) = &map.files.source {
        let bytes = read_regular_file(root, source, MAX_ASSET_BYTES)?;
        if !is_png(&bytes) {
            return Err(invalid(format!(
                "地图 {} 的源图不是有效 PNG 文件：{source}",
                map.map_id
            )));
        }
    }

    Ok(CanonicalMap {
        map_id: map.map_id,
        name: map.name.clone(),
        width: map.width,
        height: map.height,
        grid_size: map.grid_size,
        wrap_x: map.wrap_x(),
        area_ids: runtime.area_ids,
        areas,
        adjacency,
        blocked_edges,
        one_way_edges,
        labels,
        annotations,
        annotation_assets,
        presentation: None,
    })
}

pub(crate) fn load_runtime_canonical_map(
    root: &Path,
    map: &NativePackageMapManifestV3,
) -> Result<CanonicalMap, CommandError> {
    let runtime_files = map
        .files
        .native
        .iter()
        .chain(&map.files.runtime)
        .cloned()
        .collect::<Vec<_>>();
    
    let runtime = load_native_map_files_compatible(root, map.map_id, map, &runtime_files, None)?;
    let tax_source = read_utf8_file(
        root,
        &format!("areatax{}.xml", map.map_id),
        MAX_METADATA_BYTES,
    )?;
    let economy = parse_native_area_economy(map.map_id, map.area_count, &tax_source)?;
    let visual_terrains: BTreeMap<_, _> = parse_area_tax_xml(&tax_source, map.map_id)?.areas.into_iter()
        .filter_map(|area| area.visual_terrain.map(|terrain| (area.id, terrain))).collect();

    let fallback_colors = [
        "#7A6D5F", "#68727E", "#8A7462", "#69656B", "#817D72", "#74646A",
    ];
    let mut areas = BTreeMap::new();
    for (area_id, native) in runtime.areas.iter().enumerate() {
        let area_id = area_id as u32;
        let (area_type, tax, industry, movement_cost, unit_capacity, entry_costs, attack_bonus, defense_bonus) = economy.get(&area_id).cloned().ok_or_else(|| {
            invalid(format!(
                "地图 {} 的 areatax XML 缺少地块 {area_id}",
                map.map_id
            ))
        })?;
        let bounds = CanonicalRect {
            x: f64::from(native.bounds[0]),
            y: f64::from(native.bounds[1]),
            width: f64::from(native.bounds[2]),
            height: f64::from(native.bounds[3]),
        };
        let anchors = CanonicalAreaAnchors {
            army: CanonicalPoint {
                x: f64::from(native.anchors[0][0]),
                y: f64::from(native.anchors[0][1]),
            },
            construction: CanonicalPoint {
                x: f64::from(native.anchors[1][0]),
                y: f64::from(native.anchors[1][1]),
            },
            installation: CanonicalPoint {
                x: f64::from(native.anchors[2][0]),
                y: f64::from(native.anchors[2][1]),
            },
        };
        validate_rect(
            NativeRect {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
            },
            "地块边界",
        )?;
        for (point, label) in [
            (anchors.army, "部队锚点"),
            (anchors.construction, "建筑锚点"),
            (anchors.installation, "设施锚点"),
        ] {
            validate_point(
                NativePoint {
                    x: point.x,
                    y: point.y,
                },
                label,
            )?;
        }
        areas.insert(
            area_id,
            CanonicalArea {
                id: area_id,
                name: format!("地块 {area_id}"),
                color: fallback_colors[area_id as usize % fallback_colors.len()].into(),
                uses_global_color: false,
                visual_terrain: visual_terrains.get(&area_id).copied(),
                movement_cost,
                entry_costs,
                unit_capacity,
                attack_bonus,
                defense_bonus,
                terrain: if native.sea {
                    CanonicalTerrain::Sea
                } else {
                    CanonicalTerrain::Land
                },
                area_type,
                tax,
                industry,
                bounds,
                anchors,
                tags: Vec::new(),
                effects: CanonicalAreaEffects {
                    opacity: 1.0,
                    contrast: 1.0,
                    exposure: 0.0,
                    gaussian_blur: 0.0,
                    sharpen: 0.0,
                    noise: 0.0,
                    dust_and_scratches: 0.0,
                    emboss: 0.0,
                    pointillize: 0.0,
                    high_pass: 0.0,
                    stylize: 0.0,
                    extrude: 0.0,
                    wave: 0.0,
                    ripple: 0.0,
                    squeeze: 0.0,
                    distort: 0.0,
                    stretch: 0.0,
                },
            },
        );
    }

    let adjacency = runtime
        .adjacency
        .into_iter()
        .enumerate()
        .map(|(area_id, neighbors)| (area_id as u32, neighbors))
        .collect();
    Ok(CanonicalMap {
        map_id: map.map_id,
        name: map.name.clone(),
        width: map.width,
        height: map.height,
        grid_size: map.grid_size,
        wrap_x: map.wrap_x(),
        area_ids: runtime.area_ids,
        areas,
        adjacency,
        blocked_edges: Vec::new(),
        one_way_edges: Vec::new(),
        labels: Vec::new(),
        annotations: Vec::new(),
        annotation_assets: Vec::new(),
        presentation: None,
    })
}

pub fn encode_zero_native_area_tax(
    map_id: u32,
    area_count: u32,
) -> Result<Vec<u8>, CommandError> {
    let areas = (0..area_count)
        .map(|id| NativeAreaTaxEntryOutput {
            visual_terrain: None,
            entry_costs: String::new(),
            movement_cost: 1,
            unit_capacity: 4,
            attack_bonus: None,
            defense_bonus: None,
            id,
            area_type: "normal",
            tax: 0,
            industry: 0,
        })
        .collect();
    let body = quick_xml::se::to_string(&NativeAreaTaxOutput { areas }).map_err(|error| {
        invalid(format!(
            "无法生成地图 {map_id} 的零收入 areatax XML：{error}"
        ))
    })?;
    Ok(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}\n").into_bytes())
}

fn parse_native_area_economy(
    map_id: u32,
    area_count: u32,
    source: &str,
) -> Result<BTreeMap<u32, (CanonicalAreaType, i32, i32, u16, u8, BTreeMap<u32, u16>, Option<i16>, Option<i16>)>, CommandError> {
    let tax = parse_area_tax_xml(source, map_id)?;
    if tax.areas.len() != area_count as usize {
        return Err(invalid(format!(
            "地图 {map_id} 的 areatax XML 与原生地块数量不一致"
        )));
    }
    let mut economy = BTreeMap::new();
    for item in tax.areas {
        if item.id >= area_count
            || !(1..=99).contains(&item.movement_cost)
            || !(1..=4).contains(&item.unit_capacity)
            || item.attack_bonus.is_some_and(|value| !(-99..=99).contains(&value))
            || item.defense_bonus.is_some_and(|value| !(-99..=99).contains(&value))
            || !(-9_999..=9_999).contains(&item.tax)
            || !(-9_999..=9_999).contains(&item.industry)
            || economy
                .insert(
                    item.id,
                    (parse_area_type(&item.area_type)?, item.tax, item.industry, item.movement_cost, item.unit_capacity,
                        domain::parse_entry_costs(&item.entry_costs, area_count, item.id)?, item.attack_bonus, item.defense_bonus),
                )
                .is_some()
        {
            return Err(invalid(format!(
                "地图 {map_id} 的 areatax XML 包含越界、重复或无效地块 {}",
                item.id
            )));
        }
    }
    if let Some(area_id) = (0..area_count).find(|area_id| !economy.contains_key(area_id)) {
        return Err(invalid(format!(
            "地图 {map_id} 的 areatax XML 缺少地块 {area_id}"
        )));
    }
    Ok(economy)
}

fn canonical_working_copy_root(root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法读取工作副本目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid("工作副本根目录必须是非符号链接目录"));
    }
    fs::canonicalize(root).map_err(|error| invalid(format!("无法解析工作副本目录：{error}")))
}

fn index_map_list(
    map_list: NativeMapListXml,
) -> Result<BTreeMap<u32, NativeMapListEntryXml>, CommandError> {
    let mut entries = BTreeMap::new();
    for entry in map_list.maps {
        if entries.insert(entry.id, entry).is_some() {
            return Err(invalid("maplist.xml 包含重复地图 ID"));
        }
    }
    Ok(entries)
}

fn build_areas(
    map: &NativePackageMapManifestV3,
    runtime: &NativeRuntimeMap,
    metadata: Vec<NativeAreaMetadata>,
) -> Result<BTreeMap<u32, CanonicalArea>, CommandError> {
    if metadata.len() != map.area_count as usize || runtime.areas.len() != map.area_count as usize {
        return Err(invalid(format!(
            "地图 {} 的 areas.json、area.bin 与清单地块数量不一致",
            map.map_id
        )));
    }

    let mut areas = BTreeMap::new();
    for item in metadata {
        if item.id >= map.area_count {
            return Err(invalid(format!(
                "地图 {} 的 areas.json 包含越界地块 {}",
                map.map_id, item.id
            )));
        }
        if areas.contains_key(&item.id) {
            return Err(invalid(format!(
                "地图 {} 的 areas.json 重复声明地块 {}",
                map.map_id, item.id
            )));
        }
        ensure_text(&item.name, 200, "地块名称")?;
        validate_hex_color(&item.color, "地块颜色")?;
        if item.tags.len() > 32 || item.tags.iter().any(|tag| tag.chars().count() > 200) {
            return Err(invalid(format!(
                "地图 {} 地块 {} 的标签数量或长度超出限制",
                map.map_id, item.id
            )));
        }

        let terrain = parse_terrain(&item.terrain)?;
        let area_type = parse_area_type(&item.area_type)?;
        if !(-9_999..=9_999).contains(&item.tax) || !(-9_999..=9_999).contains(&item.industry) {
            return Err(invalid(format!(
                "地图 {} 地块 {} 的经济数值超出 -9999 到 9999",
                map.map_id, item.id
            )));
        }
        validate_rect(item.bounds, "地块边界")?;
        validate_point(item.anchors.army, "部队锚点")?;
        validate_point(item.anchors.construction, "建筑锚点")?;
        validate_point(item.anchors.installation, "设施锚点")?;
        let effects = convert_effects(item.effects)?;

        let native = &runtime.areas[item.id as usize];
        let expected_bounds = [
            js_round_i32(item.bounds.x, "地块 x")?,
            js_round_i32(item.bounds.y, "地块 y")?,
            js_round_i32(item.bounds.width, "地块宽度")?,
            js_round_i32(item.bounds.height, "地块高度")?,
        ];
        if native.bounds != expected_bounds {
            return Err(invalid(format!(
                "地图 {} 地块 {} 的 areas.json 边界与 area.bin 不一致",
                map.map_id, item.id
            )));
        }
        if native.sea != matches!(terrain, CanonicalTerrain::Sea) {
            return Err(invalid(format!(
                "地图 {} 地块 {} 的 areas.json 地形与 area.bin 不一致",
                map.map_id, item.id
            )));
        }
        let expected_anchors = [
            [
                js_round_i32(item.anchors.army.x, "部队锚点 x")?,
                js_round_i32(item.anchors.army.y, "部队锚点 y")?,
            ],
            [
                js_round_i32(item.anchors.construction.x, "建筑锚点 x")?,
                js_round_i32(item.anchors.construction.y, "建筑锚点 y")?,
            ],
            [
                js_round_i32(item.anchors.installation.x, "设施锚点 x")?,
                js_round_i32(item.anchors.installation.y, "设施锚点 y")?,
            ],
        ];
        if native.anchors != expected_anchors {
            return Err(invalid(format!(
                "地图 {} 地块 {} 的 areas.json 锚点与 area.bin 不一致",
                map.map_id, item.id
            )));
        }

        areas.insert(
            item.id,
            CanonicalArea {
                id: item.id,
                name: item.name,
                color: item.color,
                uses_global_color: item.uses_global_color,
                visual_terrain: item.visual_terrain,
                movement_cost: item.movement_cost,
                entry_costs: item.entry_costs,
                unit_capacity: item.unit_capacity,
                attack_bonus: item.attack_bonus,
                defense_bonus: item.defense_bonus,
                terrain,
                area_type,
                tax: item.tax,
                industry: item.industry,
                bounds: item.bounds.into(),
                anchors: item.anchors.into(),
                tags: item.tags,
                effects,
            },
        );
    }

    for area_id in 0..map.area_count {
        if !areas.contains_key(&area_id) {
            return Err(invalid(format!(
                "地图 {} 的 areas.json 缺少连续地块 {}",
                map.map_id, area_id
            )));
        }
    }
    Ok(areas)
}

fn validate_area_tax(
    map_id: u32,
    areas: &BTreeMap<u32, CanonicalArea>,
    tax: NativeAreaTaxXml,
) -> Result<(), CommandError> {
    if tax.areas.len() != areas.len() {
        return Err(invalid(format!(
            "地图 {map_id} 的 areatax XML 与 areas.json 地块数量不一致"
        )));
    }
    let mut seen = BTreeSet::new();
    for item in tax.areas {
        if !seen.insert(item.id) {
            return Err(invalid(format!(
                "地图 {map_id} 的 areatax XML 重复声明地块 {}",
                item.id
            )));
        }
        let area = areas.get(&item.id).ok_or_else(|| {
            invalid(format!(
                "地图 {map_id} 的 areatax XML 引用了未知地块 {}",
                item.id
            ))
        })?;
        if !(-9_999..=9_999).contains(&item.tax)
            || !(-9_999..=9_999).contains(&item.industry)
            || parse_area_type(&item.area_type)? != area.area_type
            || item.tax != area.tax
            || item.industry != area.industry
            || item.movement_cost != area.movement_cost
            || domain::parse_entry_costs(&item.entry_costs, areas.len() as u32, item.id)? != area.entry_costs
            || item.unit_capacity != area.unit_capacity
            || item.attack_bonus != area.attack_bonus
            || item.defense_bonus != area.defense_bonus
            || item.visual_terrain.is_some_and(|terrain| terrain != area.visual_terrain.unwrap_or(area.terrain))
            || !(1..=4).contains(&item.unit_capacity)
            || !(1..=99).contains(&item.movement_cost)
        {
            return Err(invalid(format!(
                "地图 {map_id} 地块 {} 的 areatax XML 与 areas.json 不一致",
                item.id
            )));
        }
    }
    Ok(())
}

pub(crate) fn validate_native_topology_rows(
    root: &Path,
    map: &NativePackageMapManifestV3,
    native_rows: &[Vec<u32>],
) -> Result<(), CommandError> {
    let metadata = read_json_file(
        root,
        &format!("maps/{}/adjacency.json", map.map_id),
        MAX_METADATA_BYTES,
    )?;
    build_adjacency(map.map_id, map.area_count, map.directed_adjacency(), metadata, native_rows)
        .map(|_| ())
}

fn build_adjacency(
    map_id: u32,
    area_count: u32,
    directed_adjacency: bool,
    metadata: NativeAdjacencyMetadata,
    native_rows: &[Vec<u32>],
) -> Result<AdjacencyBuildResult, CommandError> {
    if metadata.adjacency.len() != area_count as usize || native_rows.len() != area_count as usize {
        return Err(invalid(format!(
            "地图 {map_id} 的邻接元数据、adjion.bin 与清单地块数量不一致"
        )));
    }

    for area_id in 0..area_count {
        let neighbors = metadata.adjacency.get(&area_id).ok_or_else(|| {
            invalid(format!(
                "地图 {map_id} 的 adjacency.json 缺少地块 {area_id}"
            ))
        })?;
        let mut unique = BTreeSet::new();
        for neighbor in neighbors {
            if *neighbor >= area_count || *neighbor == area_id || !unique.insert(*neighbor) {
                return Err(invalid(format!(
                    "地图 {map_id} 地块 {area_id} 的物理邻接包含越界、自环或重复项"
                )));
            }
        }
    }
    if !directed_adjacency {
        for (area_id, neighbors) in &metadata.adjacency {
            for neighbor in neighbors {
                if !metadata
                    .adjacency
                    .get(neighbor)
                    .is_some_and(|reverse| reverse.contains(area_id))
                {
                    return Err(invalid(format!(
                        "地图 {map_id} 的物理邻接 {area_id}:{neighbor} 不对称"
                    )));
                }
            }
        }
    }

    if directed_adjacency && !metadata.blocked_edges.is_empty() {
        return Err(invalid(format!(
            "地图 {map_id} 的有向邻接模式不能声明双向 blockedEdges"
        )));
    }

    let mut blocked_set = BTreeSet::new();
    for edge in metadata.blocked_edges {
        let parsed = parse_blocked_edge(&edge, area_count)?;
        if !metadata
            .adjacency
            .get(&parsed.left)
            .is_some_and(|neighbors| neighbors.contains(&parsed.right))
        {
            return Err(invalid(format!(
                "地图 {map_id} 的阻断边 {edge} 不是实际物理邻接"
            )));
        }
        if !blocked_set.insert(parsed) {
            return Err(invalid(format!("地图 {map_id} 重复声明阻断边 {edge}")));
        }
    }

    domain::validate_one_way_edges(&metadata.adjacency, &metadata.one_way_edges)?;
    let forbidden: BTreeSet<_> = metadata.one_way_edges.iter().map(|edge| (edge.to, edge.from)).collect();
    for area_id in 0..area_count {
        let effective = metadata.adjacency[&area_id]
            .iter()
            .copied()
            .filter(|neighbor| !blocked_set.contains(&canonical_edge(area_id, *neighbor)) && !forbidden.contains(&(area_id, *neighbor)))
            .collect::<Vec<_>>();
        let expected = effective.iter().copied().collect::<BTreeSet<_>>();
        let native = native_rows[area_id as usize]
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if expected.len() != effective.len()
            || native.len() != native_rows[area_id as usize].len()
            || expected != native
        {
            return Err(invalid(format!(
                "地图 {map_id} 地块 {area_id} 的 adjacency.json（扣除阻断及单向限制后）与 adjion.bin 不一致"
            )));
        }
    }

    Ok((metadata.adjacency, blocked_set.into_iter().collect(), { let mut edges = metadata.one_way_edges; edges.sort_unstable(); edges }))
}

fn build_labels(
    map_id: u32,
    metadata: Vec<NativeLabelMetadata>,
) -> Result<Vec<CanonicalLabel>, CommandError> {
    let mut ids = BTreeSet::new();
    let mut labels = Vec::with_capacity(metadata.len());
    for item in metadata {
        ensure_identifier(&item.id, "标签 ID")?;
        if !ids.insert(item.id.clone()) {
            return Err(invalid(format!("地图 {map_id} 重复声明标签 {}", item.id)));
        }
        ensure_text_allow_empty(&item.text, 500, "标签文本")?;
        validate_optional_identifier(item.group_id.as_deref(), "标签组 ID")?;
        validate_point(item.position, "标签位置")?;
        ensure_text(&item.font_family, 200, "标签字体")?;
        validate_hex_color(&item.color, "标签颜色")?;
        validate_hex_color(&item.stroke_color, "标签描边颜色")?;
        ensure_range(item.font_size, 8.0, 160.0, "标签字号")?;
        ensure_range(item.stroke_width, 0.0, 20.0, "标签描边宽度")?;
        validate_transform(item.transform(), "标签变换")?;
        labels.push(CanonicalLabel {
            id: item.id,
            text: item.text,
            group_id: item.group_id,
            boundary_placement: parse_boundary_placement(&item.boundary_placement)?,
            position: item.position.into(),
            font_family: item.font_family,
            font_size: item.font_size,
            color: item.color,
            stroke_color: item.stroke_color,
            stroke_width: item.stroke_width,
            align: parse_text_align(&item.align)?,
            rotation: item.rotation,
            scale_x: item.scale_x,
            scale_y: item.scale_y,
            skew_x: item.skew_x,
            skew_y: item.skew_y,
            bend: item.bend,
            opacity: item.opacity,
            visible: item.visible,
        });
    }
    Ok(labels)
}

fn build_annotations(
    map_id: u32,
    metadata: Vec<NativeAnnotationMetadata>,
    asset_ids: &BTreeSet<&str>,
) -> Result<Vec<CanonicalAnnotation>, CommandError> {
    let mut ids = BTreeSet::new();
    let mut annotations = Vec::with_capacity(metadata.len());
    for item in metadata {
        ensure_identifier(&item.id, "标注 ID")?;
        ensure_identifier(&item.asset_id, "标注资源 ID")?;
        ensure_text(&item.name, 200, "标注名称")?;
        validate_optional_identifier(item.group_id.as_deref(), "标注组 ID")?;
        if !ids.insert(item.id.clone()) {
            return Err(invalid(format!("地图 {map_id} 重复声明标注 {}", item.id)));
        }
        if !asset_ids.contains(item.asset_id.as_str()) {
            return Err(invalid(format!(
                "地图 {map_id} 的标注 {} 引用了未知资源 {}",
                item.id, item.asset_id
            )));
        }
        validate_point(item.position, "标注位置")?;
        ensure_range(item.size, 8.0, 256.0, "标注尺寸")?;
        validate_transform(item.transform(), "标注变换")?;
        annotations.push(CanonicalAnnotation {
            id: item.id,
            asset_id: item.asset_id,
            name: item.name,
            group_id: item.group_id,
            boundary_placement: parse_boundary_placement(&item.boundary_placement)?,
            position: item.position.into(),
            size: item.size,
            rotation: item.rotation,
            scale_x: item.scale_x,
            scale_y: item.scale_y,
            skew_x: item.skew_x,
            skew_y: item.skew_y,
            bend: item.bend,
            opacity: item.opacity,
            visible: item.visible,
        });
    }
    Ok(annotations)
}

fn build_annotation_assets(
    map: &NativePackageMapManifestV3,
    root: &Path,
    metadata: Vec<NativeAnnotationAssetMetadata>,
) -> Result<Vec<CanonicalAnnotationAsset>, CommandError> {
    let prefix = format!("maps/{}/assets/annotation-", map.map_id);
    let expected_files = map
        .files
        .editor_assets
        .iter()
        .filter(|file| file.starts_with(&prefix))
        .cloned()
        .collect::<BTreeSet<_>>();
    let actual_files = metadata
        .iter()
        .map(|asset| asset.file.clone())
        .collect::<BTreeSet<_>>();
    if actual_files.len() != metadata.len() || actual_files != expected_files {
        return Err(invalid(format!(
            "地图 {} 的 annotation-assets.json 与 files.editorAssets 不一致",
            map.map_id
        )));
    }

    let mut ids = BTreeSet::new();
    let mut assets = Vec::with_capacity(metadata.len());
    for item in metadata {
        ensure_identifier(&item.id, "标注资源 ID")?;
        ensure_text(&item.name, 200, "标注资源名称")?;
        if !ids.insert(item.id.clone()) {
            return Err(invalid(format!(
                "地图 {} 重复声明标注资源 {}",
                map.map_id, item.id
            )));
        }
        if !(1..=4096).contains(&item.width)
            || !(1..=4096).contains(&item.height)
            || !item.file.starts_with(&prefix)
        {
            return Err(invalid(format!(
                "地图 {} 的标注资源 {} 尺寸或路径无效",
                map.map_id, item.id
            )));
        }
        let bytes = read_regular_file(root, &item.file, MAX_ASSET_BYTES)?;
        let valid = match item.mime_type.as_str() {
            "image/png" => is_png(&bytes),
            "image/jpeg" => is_jpeg(&bytes),
            "image/webp" => is_webp(&bytes),
            _ => false,
        };
        if !valid {
            return Err(invalid(format!(
                "地图 {} 的标注资源 {} 与 MIME 类型 {} 不匹配",
                map.map_id, item.id, item.mime_type
            )));
        }
        assets.push(CanonicalAnnotationAsset {
            id: item.id,
            name: item.name,
            mime_type: item.mime_type,
            width: item.width,
            height: item.height,
            file: item.file,
        });
    }
    Ok(assets)
}

fn convert_effects(value: NativeAreaEffects) -> Result<CanonicalAreaEffects, CommandError> {
    ensure_range(value.opacity, 0.0, 1.0, "opacity")?;
    ensure_range(value.contrast, 0.25, 3.0, "contrast")?;
    ensure_range(value.exposure, -3.0, 3.0, "exposure")?;
    ensure_range(value.gaussian_blur, 0.0, 24.0, "gaussianBlur")?;
    ensure_range(value.sharpen, 0.0, 2.0, "sharpen")?;
    for (field, candidate) in [
        ("noise", value.noise),
        ("dustAndScratches", value.dust_and_scratches),
        ("emboss", value.emboss),
        ("pointillize", value.pointillize),
        ("highPass", value.high_pass),
        ("stylize", value.stylize),
        ("extrude", value.extrude),
        ("wave", value.wave),
        ("ripple", value.ripple),
        ("distort", value.distort),
    ] {
        ensure_range(candidate, 0.0, 1.0, field)?;
    }
    ensure_range(value.squeeze, -1.0, 1.0, "squeeze")?;
    ensure_range(value.stretch, -1.0, 1.0, "stretch")?;
    Ok(CanonicalAreaEffects {
        opacity: value.opacity,
        contrast: value.contrast,
        exposure: value.exposure,
        gaussian_blur: value.gaussian_blur,
        sharpen: value.sharpen,
        noise: value.noise,
        dust_and_scratches: value.dust_and_scratches,
        emboss: value.emboss,
        pointillize: value.pointillize,
        high_pass: value.high_pass,
        stylize: value.stylize,
        extrude: value.extrude,
        wave: value.wave,
        ripple: value.ripple,
        squeeze: value.squeeze,
        distort: value.distort,
        stretch: value.stretch,
    })
}

fn parse_terrain(value: &str) -> Result<CanonicalTerrain, CommandError> {
    match value {
        "land" => Ok(CanonicalTerrain::Land),
        "sea" => Ok(CanonicalTerrain::Sea),
        _ => Err(invalid(format!("未知地形类型 {value}"))),
    }
}

fn parse_area_type(value: &str) -> Result<CanonicalAreaType, CommandError> {
    match value {
        "normal" => Ok(CanonicalAreaType::Normal),
        "capital" => Ok(CanonicalAreaType::Capital),
        "port" => Ok(CanonicalAreaType::Port),
        "large city" => Ok(CanonicalAreaType::LargeCity),
        "normal city" => Ok(CanonicalAreaType::NormalCity),
        _ => Err(invalid(format!("未知地块类型 {value}"))),
    }
}

fn parse_boundary_placement(value: &str) -> Result<CanonicalBoundaryPlacement, CommandError> {
    match value {
        "above" => Ok(CanonicalBoundaryPlacement::Above),
        "below" => Ok(CanonicalBoundaryPlacement::Below),
        "inherit" => Ok(CanonicalBoundaryPlacement::Inherit),
        _ => Err(invalid(format!("未知对象边界层级 {value}"))),
    }
}

fn parse_text_align(value: &str) -> Result<CanonicalTextAlign, CommandError> {
    match value {
        "left" => Ok(CanonicalTextAlign::Left),
        "center" => Ok(CanonicalTextAlign::Center),
        "right" => Ok(CanonicalTextAlign::Right),
        _ => Err(invalid(format!("未知标签对齐方式 {value}"))),
    }
}

fn parse_blocked_edge(value: &str, area_count: u32) -> Result<CanonicalBlockedEdge, CommandError> {
    let (left, right) = value
        .split_once(':')
        .ok_or_else(|| invalid(format!("阻断边格式无效：{value}")))?;
    let left = left
        .parse::<u32>()
        .map_err(|_| invalid(format!("阻断边格式无效：{value}")))?;
    let right = right
        .parse::<u32>()
        .map_err(|_| invalid(format!("阻断边格式无效：{value}")))?;
    if left >= right || right >= area_count || value != format!("{left}:{right}") {
        return Err(invalid(format!(
            "阻断边必须使用规范的较小ID:较大ID格式：{value}"
        )));
    }
    Ok(CanonicalBlockedEdge { left, right })
}

fn canonical_edge(left: u32, right: u32) -> CanonicalBlockedEdge {
    if left < right {
        CanonicalBlockedEdge { left, right }
    } else {
        CanonicalBlockedEdge {
            left: right,
            right: left,
        }
    }
}

fn validate_rect(value: NativeRect, label: &str) -> Result<(), CommandError> {
    validate_point(
        NativePoint {
            x: value.x,
            y: value.y,
        },
        label,
    )?;
    if !value.width.is_finite()
        || !value.height.is_finite()
        || value.width <= 0.0
        || value.height <= 0.0
    {
        return Err(invalid(format!("{label}尺寸必须为正的有限数")));
    }
    Ok(())
}

fn validate_point(value: NativePoint, label: &str) -> Result<(), CommandError> {
    if !value.x.is_finite() || !value.y.is_finite() {
        return Err(invalid(format!("{label}必须使用有限坐标")));
    }
    Ok(())
}

fn validate_transform(value: NativeObjectTransform, label: &str) -> Result<(), CommandError> {
    ensure_range(value.rotation, -180.0, 180.0, label)?;
    if !value.scale_x.is_finite()
        || !value.scale_y.is_finite()
        || value.scale_x < MIN_OBJECT_SCALE
        || value.scale_y < MIN_OBJECT_SCALE
    {
        return Err(invalid(format!("{label}缩放必须不小于 {MIN_OBJECT_SCALE}")));
    }
    ensure_range(value.skew_x, -60.0, 60.0, label)?;
    ensure_range(value.skew_y, -60.0, 60.0, label)?;
    ensure_range(value.bend, -1.0, 1.0, label)?;
    ensure_range(value.opacity, 0.0, 1.0, label)
}

fn js_round_i32(value: f64, label: &str) -> Result<i32, CommandError> {
    if !value.is_finite() {
        return Err(invalid(format!("{label}不是有限数")));
    }
    let rounded = (value + 0.5).floor();
    if rounded < f64::from(i32::MIN) || rounded > f64::from(i32::MAX) {
        return Err(invalid(format!("{label}超出原生 i32 表达范围")));
    }
    Ok(rounded as i32)
}

fn exact_i32(value: f64, label: &str) -> Result<i32, CommandError> {
    if !value.is_finite()
        || value.fract() != 0.0
        || value < f64::from(i32::MIN)
        || value > f64::from(i32::MAX)
    {
        return Err(invalid(format!(
            "{label} 无法由 native area.bin 无损表达为 i32"
        )));
    }
    Ok(value as i32)
}

fn ensure_range(value: f64, minimum: f64, maximum: f64, label: &str) -> Result<(), CommandError> {
    if !value.is_finite() || value < minimum || value > maximum {
        return Err(invalid(format!(
            "{label} 必须位于 {minimum} 到 {maximum} 之间"
        )));
    }
    Ok(())
}

fn ensure_identifier(value: &str, label: &str) -> Result<(), CommandError> {
    if value.is_empty() || value != value.trim() || value.chars().count() > 100 {
        return Err(invalid(format!("{label}必须为 1 到 100 个非首尾空白字符")));
    }
    Ok(())
}

fn validate_optional_identifier(value: Option<&str>, label: &str) -> Result<(), CommandError> {
    if let Some(value) = value {
        ensure_identifier(value, label)?;
    }
    Ok(())
}

fn ensure_text(value: &str, maximum: usize, label: &str) -> Result<(), CommandError> {
    if value.trim().is_empty() || value.chars().count() > maximum {
        return Err(invalid(format!("{label}必须为 1 到 {maximum} 个字符")));
    }
    Ok(())
}

fn validate_hex_color(value: &str, label: &str) -> Result<(), CommandError> {
    if !is_canonical_hex_color(value) {
        return Err(invalid(format!(
            "{label}必须使用 #RGB、#RGBA、#RRGGBB 或 #RRGGBBAA 十六进制格式"
        )));
    }
    Ok(())
}

fn validate_native_area_fields(map_id: u32, area: &CanonicalArea) -> Result<(), CommandError> {
    if [area.attack_bonus, area.defense_bonus].into_iter().flatten().any(|value| !(-99..=99).contains(&value)) {
        return Err(invalid(format!("地图 {map_id} 地块 {} 的攻防增益须为 -99 到 99", area.id)));
    }
    if !(1..=4).contains(&area.unit_capacity) {
        return Err(invalid(format!("地图 {map_id} 地块 {} 的叠兵上限须为 1 到 4", area.id)));
    }
    if !(1..=99).contains(&area.movement_cost) {
        return Err(invalid(format!("地图 {map_id} 地块 {} 的行动力消耗须为 1 到 99", area.id)));
    }
    ensure_text(&area.name, 200, "地块名称")?;
    validate_hex_color(&area.color, "地块颜色")?;
    if !(-9_999..=9_999).contains(&area.tax) || !(-9_999..=9_999).contains(&area.industry) {
        return Err(invalid(format!(
            "地图 {map_id} 地块 {} 的经济数值超出 -9999 到 9999",
            area.id
        )));
    }
    if area.tags.len() > 32 || area.tags.iter().any(|tag| tag.chars().count() > 200) {
        return Err(invalid(format!(
            "地图 {map_id} 地块 {} 的标签数量或长度超出限制",
            area.id
        )));
    }
    validate_rect(
        NativeRect {
            x: area.bounds.x,
            y: area.bounds.y,
            width: area.bounds.width,
            height: area.bounds.height,
        },
        "地块边界",
    )?;
    for (point, label) in [
        (area.anchors.army, "部队锚点"),
        (area.anchors.construction, "建筑锚点"),
        (area.anchors.installation, "设施锚点"),
    ] {
        validate_point(
            NativePoint {
                x: point.x,
                y: point.y,
            },
            label,
        )?;
    }
    Ok(())
}

fn ensure_text_allow_empty(value: &str, maximum: usize, label: &str) -> Result<(), CommandError> {
    if value.chars().count() > maximum {
        return Err(invalid(format!("{label}不能超过 {maximum} 个字符")));
    }
    Ok(())
}

fn read_json_file<T: DeserializeOwned>(
    root: &Path,
    relative: &str,
    maximum: u64,
) -> Result<T, CommandError> {
    let bytes = read_regular_file(root, relative, maximum)?;
    serde_json::from_slice(&bytes).map_err(|error| invalid(format!("无法解析 {relative}：{error}")))
}

fn read_utf8_file(root: &Path, relative: &str, maximum: u64) -> Result<String, CommandError> {
    let bytes = read_regular_file(root, relative, maximum)?;
    String::from_utf8(bytes).map_err(|_| invalid(format!("{relative} 不是 UTF-8 文本")))
}

fn read_regular_file(root: &Path, relative: &str, maximum: u64) -> Result<Vec<u8>, CommandError> {
    let path = root.join(relative);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法读取 {relative}：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid(format!("{relative} 不是普通文件")));
    }
    if metadata.len() > maximum {
        return Err(invalid(format!("{relative} 超过允许的读取上限")));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法解析 {relative}：{error}")))?;
    if !canonical.starts_with(root) {
        return Err(invalid(format!("{relative} 越过工作副本目录")));
    }
    fs::read(canonical).map_err(|error| invalid(format!("无法读取 {relative}：{error}")))
}

fn parse_xml<T: DeserializeOwned>(
    source: &str,
    label: &str,
    expected_root: &[u8],
) -> Result<T, CommandError> {
    validate_xml_envelope(source, label, expected_root)?;
    quick_xml::de::from_str(source).map_err(|error| invalid(format!("无法解析 {label}：{error}")))
}

fn parse_area_tax_xml(source: &str, map_id: u32) -> Result<NativeAreaTaxXml, CommandError> {
    let label = format!("areatax{map_id}.xml");
    validate_xml_envelope(source, &label, b"areas")?;
    let core = crate::native_area_tax_extensions::core_projection(source)?;
    parse_xml(&core, &label, b"areas")
}

fn validate_xml_envelope(
    source: &str,
    label: &str,
    expected_root: &[u8],
) -> Result<(), CommandError> {
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid(format!("{label} 包含不允许的 XML 声明")));
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(true);
    let mut root_seen = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(event) | Event::Empty(event)) if !root_seen => {
                if event.name().as_ref() != expected_root {
                    return Err(invalid(format!("{label} 根节点无效")));
                }
                root_seen = true;
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid(format!("{label} 包含不允许的 XML 实体")));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(invalid(format!("无法解析 {label}：{error}"))),
        }
    }
    if !root_seen {
        return Err(invalid(format!("{label} 缺少根节点")));
    }
    Ok(())
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes.starts_with(&[0xff, 0xd8, 0xff]) && bytes.ends_with(&[0xff, 0xd9])
}

fn is_webp(bytes: &[u8]) -> bool {
    if bytes.len() < 20 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    declared.checked_add(8) == Some(bytes.len())
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE", message, false)
}

#[derive(Debug, Deserialize)]
#[serde(rename = "maps", deny_unknown_fields)]
struct NativeMapListXml {
    #[serde(rename = "map", default)]
    maps: Vec<NativeMapListEntryXml>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeMapListEntryXml {
    #[serde(rename = "@id")]
    id: u32,
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "@width")]
    width: u32,
    #[serde(rename = "@height")]
    height: u32,
    #[serde(rename = "@areas")]
    areas: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename = "areas", deny_unknown_fields)]
struct NativeAreaTaxXml {
    #[serde(rename = "area", default)]
    areas: Vec<NativeAreaTaxEntryXml>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeAreaTaxEntryXml {
    #[serde(rename = "@visualTerrain", default)]
    visual_terrain: Option<CanonicalTerrain>,
    #[serde(rename = "@attackBonus", default)]
    attack_bonus: Option<i16>,
    #[serde(rename = "@defenseBonus", default)]
    defense_bonus: Option<i16>,
    #[serde(rename = "@entryCosts", default)]
    entry_costs: String,
    #[serde(rename = "@movementCost", default = "domain::default_movement_cost")]
    movement_cost: u16,
    #[serde(rename = "@unitCapacity", default = "domain::default_unit_capacity")]
    unit_capacity: u8,
    #[serde(rename = "@id")]
    id: u32,
    #[serde(rename = "@type")]
    area_type: String,
    #[serde(rename = "@tax")]
    tax: i32,
    #[serde(rename = "@industry")]
    industry: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeAreaMetadata {
    #[serde(default)]
    attack_bonus: Option<i16>,
    #[serde(default)]
    defense_bonus: Option<i16>,
    #[serde(default)]
    entry_costs: BTreeMap<u32, u16>,
    id: u32,
    name: String,
    color: String,
    uses_global_color: bool,
    terrain: String,
    #[serde(default)]
    visual_terrain: Option<CanonicalTerrain>,
    #[serde(default = "domain::default_movement_cost")]
    movement_cost: u16,
    #[serde(default = "domain::default_unit_capacity")]
    unit_capacity: u8,
    #[serde(rename = "type")]
    area_type: String,
    tax: i32,
    industry: i32,
    bounds: NativeRect,
    anchors: NativeAreaAnchors,
    tags: Vec<String>,
    effects: NativeAreaEffects,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct NativeAreaMetadataOutput<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    attack_bonus: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    defense_bonus: Option<i16>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    entry_costs: &'a BTreeMap<u32, u16>,
    id: u32,
    name: &'a str,
    color: &'a str,
    uses_global_color: bool,
    terrain: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    visual_terrain: Option<CanonicalTerrain>,
    movement_cost: u16,
    unit_capacity: u8,
    #[serde(rename = "type")]
    area_type: &'static str,
    tax: i32,
    industry: i32,
    bounds: &'a CanonicalRect,
    anchors: &'a CanonicalAreaAnchors,
    tags: &'a [String],
    effects: &'a CanonicalAreaEffects,
}

#[derive(Debug, Serialize)]
#[serde(rename = "areas")]
struct NativeAreaTaxOutput {
    #[serde(rename = "area")]
    areas: Vec<NativeAreaTaxEntryOutput>,
}

#[derive(Debug, Serialize)]
struct NativeAreaTaxEntryOutput {
    #[serde(rename = "@visualTerrain", skip_serializing_if = "Option::is_none")]
    visual_terrain: Option<CanonicalTerrain>,
    #[serde(rename = "@attackBonus", skip_serializing_if = "Option::is_none")]
    attack_bonus: Option<i16>,
    #[serde(rename = "@defenseBonus", skip_serializing_if = "Option::is_none")]
    defense_bonus: Option<i16>,
    #[serde(rename = "@entryCosts", skip_serializing_if = "String::is_empty")]
    entry_costs: String,
    #[serde(rename = "@movementCost")]
    movement_cost: u16,
    #[serde(rename = "@unitCapacity")]
    unit_capacity: u8,
    #[serde(rename = "@id")]
    id: u32,
    #[serde(rename = "@type")]
    area_type: &'static str,
    #[serde(rename = "@tax")]
    tax: i32,
    #[serde(rename = "@industry")]
    industry: i32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativePoint {
    x: f64,
    y: f64,
}

impl From<NativePoint> for CanonicalPoint {
    fn from(value: NativePoint) -> Self {
        Self {
            x: value.x,
            y: value.y,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<NativeRect> for CanonicalRect {
    fn from(value: NativeRect) -> Self {
        Self {
            x: value.x,
            y: value.y,
            width: value.width,
            height: value.height,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeAreaAnchors {
    army: NativePoint,
    construction: NativePoint,
    installation: NativePoint,
}

impl From<NativeAreaAnchors> for CanonicalAreaAnchors {
    fn from(value: NativeAreaAnchors) -> Self {
        Self {
            army: value.army.into(),
            construction: value.construction.into(),
            installation: value.installation.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeAreaEffects {
    opacity: f64,
    contrast: f64,
    exposure: f64,
    gaussian_blur: f64,
    sharpen: f64,
    noise: f64,
    dust_and_scratches: f64,
    emboss: f64,
    pointillize: f64,
    high_pass: f64,
    stylize: f64,
    extrude: f64,
    wave: f64,
    ripple: f64,
    squeeze: f64,
    distort: f64,
    stretch: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeAdjacencyMetadata {
    #[serde(deserialize_with = "deserialize_adjacency")]
    adjacency: BTreeMap<u32, Vec<u32>>,
    blocked_edges: Vec<String>,
    #[serde(default)]
    one_way_edges: Vec<domain::CanonicalDirectedEdge>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct NativeAdjacencyMetadataOutput<'a> {
    adjacency: &'a BTreeMap<u32, Vec<u32>>,
    blocked_edges: Vec<String>,
    #[serde(skip_serializing_if = "<[domain::CanonicalDirectedEdge]>::is_empty")]
    one_way_edges: &'a [domain::CanonicalDirectedEdge],
}

fn deserialize_adjacency<'de, D>(deserializer: D) -> Result<BTreeMap<u32, Vec<u32>>, D::Error>
where
    D: Deserializer<'de>,
{
    struct AdjacencyVisitor;

    impl<'de> Visitor<'de> for AdjacencyVisitor {
        type Value = BTreeMap<u32, Vec<u32>>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("以规范十进制地块 ID 为键的邻接对象")
        }

        fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut result = BTreeMap::new();
            while let Some(key) = access.next_key::<String>()? {
                let id = key
                    .parse::<u32>()
                    .map_err(|_| de::Error::custom(format!("无效地块 ID 键 {key}")))?;
                if key != id.to_string() {
                    return Err(de::Error::custom(format!("非规范地块 ID 键 {key}")));
                }
                let neighbors = access.next_value::<Vec<u32>>()?;
                if result.insert(id, neighbors).is_some() {
                    return Err(de::Error::custom(format!("重复地块 ID 键 {key}")));
                }
            }
            Ok(result)
        }
    }

    deserializer.deserialize_map(AdjacencyVisitor)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeLabelMetadata {
    id: String,
    text: String,
    group_id: Option<String>,
    boundary_placement: String,
    position: NativePoint,
    font_family: String,
    font_size: f64,
    color: String,
    stroke_color: String,
    stroke_width: f64,
    align: String,
    rotation: f64,
    scale_x: f64,
    scale_y: f64,
    skew_x: f64,
    skew_y: f64,
    bend: f64,
    opacity: f64,
    visible: bool,
}

impl NativeLabelMetadata {
    fn transform(&self) -> NativeObjectTransform {
        NativeObjectTransform {
            rotation: self.rotation,
            scale_x: self.scale_x,
            scale_y: self.scale_y,
            skew_x: self.skew_x,
            skew_y: self.skew_y,
            bend: self.bend,
            opacity: self.opacity,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeAnnotationMetadata {
    id: String,
    asset_id: String,
    name: String,
    group_id: Option<String>,
    boundary_placement: String,
    position: NativePoint,
    size: f64,
    rotation: f64,
    scale_x: f64,
    scale_y: f64,
    skew_x: f64,
    skew_y: f64,
    bend: f64,
    opacity: f64,
    visible: bool,
}

impl NativeAnnotationMetadata {
    fn transform(&self) -> NativeObjectTransform {
        NativeObjectTransform {
            rotation: self.rotation,
            scale_x: self.scale_x,
            scale_y: self.scale_y,
            skew_x: self.skew_x,
            skew_y: self.skew_y,
            bend: self.bend,
            opacity: self.opacity,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct NativeObjectTransform {
    rotation: f64,
    scale_x: f64,
    scale_y: f64,
    skew_x: f64,
    skew_y: f64,
    bend: f64,
    opacity: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeAnnotationAssetMetadata {
    id: String,
    name: String,
    mime_type: String,
    width: u32,
    height: u32,
    file: String,
}

#[cfg(test)]
mod area_tax_extension_tests {
    use super::*;

    #[test]
    fn optional_attributes_keep_legacy_defaults_and_core_validation() {
        let source = r#"<areas custom="root"><area id="0" type="normal" tax="7" industry="2" name="旧地名" extension="value"/></areas>"#;
        let economy = parse_native_area_economy(1, 1, source).unwrap();
        assert_eq!(economy[&0].1, 7);
        assert_eq!(economy[&0].3, 1);
        assert_eq!(economy[&0].4, 4);
        for invalid_source in [
            source.replace("tax=\"7\"", "tax=\"10000\""),
            source.replace("tax=\"7\"", "tax=\"7\" movementCost=\"0\""),
            source.replace("tax=\"7\"", "tax=\"7\" unitCapacity=\"5\""),
            source.replace("id=\"0\"", "id=\"1\""),
            source.replace("/></areas>", "><unexpected/></area></areas>"),
        ] {
            assert!(parse_native_area_economy(1, 1, &invalid_source).is_err(), "{invalid_source}");
        }
    }
}
