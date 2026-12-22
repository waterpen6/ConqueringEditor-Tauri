use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read, Write},
    path::{Component, Path},
};

use domain::{CommandError, MAX_NATIVE_AREA_COUNT, MAX_NATIVE_MAP_ID};
use serde::{Deserialize, Serialize};

use crate::native_package_legacy::{
    parse_native_package_manifest_legacy, NativePackageLegacyManifest,
};

const FORMAT: &str = "wc2-map-package";
const VERSION_V3: u8 = 3;
const VERSION_V4: u8 = 4;
pub(crate) const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_ARCHIVE_BYTES: u64 = i32::MAX as u64;
pub(crate) const MAX_UNCOMPRESSED_BYTES: u64 = 8 * 1024 * 1024 * 1024;
pub(crate) const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
pub(crate) const MAX_MAP_IMAGE_BYTES: u64 = 256 * 1024 * 1024;
pub(crate) const MAX_RASTER_BYTES: u64 = i32::MAX as u64;

pub(crate) fn map_entry_byte_limit(path: &str) -> u64 {
    let mut parts = path.rsplit(['/', '\\']);
    if let (Some(file), Some("assets"), Some(id), Some("maps")) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    {
        if !file.is_empty() && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
            return MAX_MAP_IMAGE_BYTES;
        }
    }
    if path == "project.json" {
        return 128 * 1024 * 1024;
    }
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let is_editor_sidecar = name.strip_prefix("mapeditor")
        .and_then(|value| value.strip_suffix(".zip"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()));
    if name == "editor-project.wc2map" || is_editor_sidecar {
        return MAX_ARCHIVE_BYTES;
    }
    let is_native_mark = name.strip_prefix("areamark")
        .and_then(|value| value.strip_suffix(".raw"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()));
    if is_native_mark || name == "area-ids.bin" {
        MAX_RASTER_BYTES
    } else {
        MAX_ENTRY_BYTES
    }
}
const MAX_WORKING_COPY_BYTES: u64 = MAX_UNCOMPRESSED_BYTES;
pub(crate) const MAX_ENTRY_COUNT: usize = 50_000;
pub(crate) const MAX_MAP_ID: u32 = MAX_NATIVE_MAP_ID;
pub(crate) const MAX_AREA_COUNT: u32 = MAX_NATIVE_AREA_COUNT;
const MAX_WIDTH: u32 = i32::MAX as u32;
const MAX_HEIGHT: u32 = i32::MAX as u32;
pub(crate) const MAX_CELLS: u64 = (MAX_RASTER_BYTES - 8) / 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativePackageManifestV3 {
    pub format: String,
    pub version: u8,
    pub created_at: String,
    pub map_ids: Vec<u32>,
    pub content_scope: String,
    pub map_core_complete: bool,
    pub runtime_textures: String,
    pub tiled_export: bool,
    pub maps: Vec<NativePackageMapManifestV3>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativePackageMapManifestV3 {
    pub map_id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub grid_size: u8,
    pub area_count: u32,
    pub source_map_included: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<NativePackageMapCompatibilityV4>,
    pub files: NativePackageFileInventoryV3,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativePackageMapCompatibilityV4 {
    #[serde(default)]
    pub directed_adjacency: bool,
    #[serde(default)]
    pub signed_economy: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unmapped_area_ids: Vec<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_area_type_tokens: BTreeMap<u32, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_visuals_mode: Option<NativePackageRuntimeVisualsModeV4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap_x: Option<bool>,
    pub runtime_visuals_complete: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum NativePackageRuntimeVisualsModeV4 {
    ZoneWebp,
    AreaPng,
}

impl NativePackageMapManifestV3 {
    pub fn wrap_x(&self) -> Option<bool> {
        self.compatibility.as_ref().and_then(|value| value.wrap_x)
    }

    pub fn directed_adjacency(&self) -> bool {
        self.compatibility
            .as_ref()
            .is_some_and(|value| value.directed_adjacency)
    }

    pub fn unmapped_area_ids(&self) -> &[u32] {
        self.compatibility
            .as_ref()
            .map(|value| value.unmapped_area_ids.as_slice())
            .unwrap_or_default()
    }

    pub fn signed_economy(&self) -> bool {
        self.compatibility
            .as_ref()
            .is_some_and(|value| value.signed_economy)
    }

    pub fn runtime_visuals_complete(&self) -> bool {
        self.compatibility
            .as_ref()
            .is_none_or(|value| value.runtime_visuals_complete)
    }

    pub fn runtime_visuals_mode(&self) -> NativePackageRuntimeVisualsModeV4 {
        self.compatibility
            .as_ref()
            .and_then(|value| value.runtime_visuals_mode)
            .unwrap_or(NativePackageRuntimeVisualsModeV4::ZoneWebp)
    }

    pub fn uses_area_mask_visuals(&self) -> bool {
        self.runtime_visuals_mode() == NativePackageRuntimeVisualsModeV4::AreaPng
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativePackageFileInventoryV3 {
    pub native: Vec<String>,
    pub runtime: Vec<String>,
    pub metadata: Vec<String>,
    pub editor_assets: Vec<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativePackageContract {
    Legacy {
        manifest: NativePackageLegacyManifest,
        entry_names: BTreeSet<String>,
    },
    V3 {
        manifest: NativePackageManifestV3,
        entry_names: BTreeSet<String>,
    },
}

impl NativePackageContract {
    pub fn version(&self) -> u8 {
        match self {
            Self::Legacy { manifest, .. } => manifest.version,
            Self::V3 { manifest, .. } => manifest.version,
        }
    }

    pub fn format_name(&self) -> &'static str {
        match self.version() {
            1 => "native-v1",
            2 => "native-v2",
            3 => "native-v3",
            4 => "native-v4",
            _ => unreachable!("已验证的原生地图包版本必须在 v1-v4 范围内"),
        }
    }

    pub fn maps(&self) -> &[NativePackageMapManifestV3] {
        match self {
            Self::Legacy { manifest, .. } => &manifest.maps,
            Self::V3 { manifest, .. } => &manifest.maps,
        }
    }

    pub fn map_ids(&self) -> &[u32] {
        match self {
            Self::Legacy { manifest, .. } => &manifest.map_ids,
            Self::V3 { manifest, .. } => &manifest.map_ids,
        }
    }

    pub fn supports_area_edit(&self, map_id: u32) -> bool {
        match self {
            Self::Legacy { manifest, .. } => manifest.has_complete_editor_metadata(map_id),
            Self::V3 { .. } => true,
        }
    }

    pub fn supports_raster_edit(&self, map_id: u32) -> bool {
        matches!(self, Self::V3 { .. })
            && self.maps().iter().any(|map| {
                map.map_id == map_id
                    && map.runtime_visuals_complete()
                    && !map.uses_area_mask_visuals()
                    && map.unmapped_area_ids().is_empty()
            })
    }

    pub fn supports_topology_edit(&self, map_id: u32) -> bool {
        self.supports_area_edit(map_id)
            && self
                .maps()
                .iter()
                .find(|map| map.map_id == map_id)
                .is_some_and(|map| !map.directed_adjacency())
    }

    pub fn is_legacy(&self) -> bool {
        matches!(self, Self::Legacy { .. })
    }

    pub fn v3_manifest(&self) -> Option<&NativePackageManifestV3> {
        match self {
            Self::V3 { manifest, .. } => Some(manifest),
            Self::Legacy { .. } => None,
        }
    }

    pub(crate) fn entry_names(&self) -> &BTreeSet<String> {
        match self {
            Self::Legacy { entry_names, .. } | Self::V3 { entry_names, .. } => entry_names,
        }
    }

    pub(crate) fn from_v3(manifest: NativePackageManifestV3) -> Self {
        let entry_names = declared_archive_files(&manifest);
        Self::V3 {
            manifest,
            entry_names,
        }
    }

    pub(crate) fn same_project_identity(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Legacy { .. }, Self::Legacy { .. }) => self == other,
            (
                Self::V3 { manifest: left, .. },
                Self::V3 {
                    manifest: right, ..
                },
            ) => native_v3_project_identity_matches(left, right),
            _ => false,
        }
    }

    pub(crate) fn same_project_identity_allowing_map_resize(
        &self,
        other: &Self,
        resized_map_id: u32,
    ) -> bool {
        let (
            Self::V3 { manifest: left, .. },
            Self::V3 {
                manifest: right, ..
            },
        ) = (self, other)
        else {
            return false;
        };
        let mut normalized = right.clone();
        let Some(source) = left.maps.iter().find(|map| map.map_id == resized_map_id) else {
            return false;
        };
        let Some(target) = normalized
            .maps
            .iter_mut()
            .find(|map| map.map_id == resized_map_id)
        else {
            return false;
        };
        target.width = source.width;
        target.height = source.height;
        
        let retained = |map: &NativePackageMapManifestV3| map.files.runtime.iter()
            .filter(|path| !is_map_resize_texture(path, map.map_id)).cloned().collect::<BTreeSet<_>>();
        if retained(target) != retained(source) { return false; }
        target.files.runtime = source.files.runtime.clone();
        native_v3_project_identity_matches(left, &normalized)
    }
}

fn native_v3_project_identity_matches(
    left: &NativePackageManifestV3,
    right: &NativePackageManifestV3,
) -> bool {
    left.format == right.format
        && left.version == right.version
        && left.created_at == right.created_at
        && left.map_ids == right.map_ids
        && left.content_scope == right.content_scope
        && left.map_core_complete == right.map_core_complete
        && left.runtime_textures == right.runtime_textures
        && left.tiled_export == right.tiled_export
        && left.maps.len() == right.maps.len()
        && left
            .maps
            .iter()
            .zip(&right.maps)
            .all(|(left_map, right_map)| {
                left_map.map_id == right_map.map_id
                    && left_map.name == right_map.name
                    && left_map.width == right_map.width
                    && left_map.height == right_map.height
                    && left_map.grid_size == right_map.grid_size
                    && left_map.area_count == right_map.area_count
                    && left_map.source_map_included == right_map.source_map_included
                    && left_map.compatibility == right_map.compatibility
                    && left_map.files.native == right_map.files.native
                    && left_map.files.metadata == right_map.files.metadata
                    && left_map.files.source == right_map.files.source
                    && annotation_independent_runtime_files(left_map)
                        == annotation_independent_runtime_files(right_map)
                    && annotation_independent_editor_assets(left_map)
                        == annotation_independent_editor_assets(right_map)
            })
}

fn annotation_independent_runtime_files(map: &NativePackageMapManifestV3) -> BTreeSet<&str> {
    let annotation_file = format!("mapannotations{}.xml", map.map_id);
    map.files
        .runtime
        .iter()
        .filter(|file| file.as_str() != annotation_file)
        .map(String::as_str)
        .collect()
}

fn annotation_independent_editor_assets(map: &NativePackageMapManifestV3) -> BTreeSet<&str> {
    let annotation_prefix = format!("maps/{}/assets/annotation-", map.map_id);
    map.files
        .editor_assets
        .iter()
        .filter(|file| !file.starts_with(&annotation_prefix))
        .map(String::as_str)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePackageArchiveInspection {
    pub contract: NativePackageContract,
    pub entry_count: usize,
    pub total_uncompressed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NativePackageArchiveSummary {
    pub manifest: NativePackageManifestV3,
    pub entry_count: usize,
    pub total_uncompressed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NativePackageWriteSummary {
    pub entry_count: usize,
    pub total_uncompressed_bytes: u64,
    pub archive_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePackageMapSelectionWrite {
    pub manifest: NativePackageManifestV3,
    pub summary: NativePackageWriteSummary,
}

pub fn inspect_native_package_archive(
    path: &Path,
) -> Result<NativePackageArchiveSummary, CommandError> {
    let mut archive = open_native_package_archive(path)?;
    inspect_archive(&mut archive)
}

pub fn inspect_native_package_archive_any(
    path: &Path,
) -> Result<NativePackageArchiveInspection, CommandError> {
    let mut archive = open_native_package_archive(path)?;
    inspect_archive_any(&mut archive)
}

pub fn probe_native_package_archive(path: &Path) -> Result<bool, CommandError> {
    let mut archive = open_native_package_archive(path)?;
    let manifest_bytes = {
        let mut entry = match archive.by_name("manifest.json") {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(false),
            Err(error) => {
                return Err(archive_error(format!(
                    "无法探测 ZIP 中的 manifest.json：{error}"
                )))
            }
        };
        if entry.is_dir() {
            return Err(archive_error("ZIP 根 manifest.json 不能是目录"));
        }
        if entry.size() > MAX_MANIFEST_BYTES as u64 {
            return Err(archive_limit("ZIP 根 manifest.json 超过 4 MB"));
        }
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry
            .by_ref()
            .take(MAX_MANIFEST_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| archive_error(format!("无法读取 ZIP manifest.json：{error}")))?;
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(archive_limit("ZIP 根 manifest.json 解压后超过 4 MB"));
        }
        bytes
    };
    let value: serde_json::Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| archive_error(format!("ZIP 根 manifest.json 无法解析：{error}")))?;
    if value.get("format").and_then(serde_json::Value::as_str) != Some(FORMAT) {
        return Ok(false);
    }
    Ok(true)
}

pub fn extract_native_package_archive(
    path: &Path,
    destination: &Path,
) -> Result<NativePackageArchiveSummary, CommandError> {
    validate_extraction_destination(destination)?;
    let mut archive = open_native_package_archive(path)?;
    let summary = inspect_archive(&mut archive)?;

    extract_archive_entries(path, &mut archive, destination)?;

    Ok(summary)
}

pub fn extract_native_package_archive_any(
    path: &Path,
    destination: &Path,
) -> Result<NativePackageArchiveInspection, CommandError> {
    validate_extraction_destination(destination)?;
    let mut archive = open_native_package_archive(path)?;
    let summary = inspect_archive_any(&mut archive)?;

    extract_archive_entries(path, &mut archive, destination)?;

    Ok(summary)
}

pub(crate) fn extract_archive_entries(
    source: &Path,
    archive: &mut zip::ZipArchive<fs::File>,
    destination: &Path,
) -> Result<(), CommandError> {
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| archive_error(format!("无法读取 ZIP 条目：{error}")))?;
        validate_entry_type(&entry)?;
        if entry.is_dir() {
            validate_archive_directory_path(entry.name())?;
            continue;
        }
        let name = entry.name().to_owned();
        validate_archive_path(&name)?;
        entries.push((index, name, entry.size(), entry.crc32()));
    }
    let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1)
        .min(8).min(entries.len());
    if workers == 0 { return Ok(()); }
    std::thread::scope(|scope| {
        let handles = (0..workers).map(|worker| {
            let entries = &entries;
            scope.spawn(move || {
                
                let mut reader = open_native_package_archive(source)?;
                for &(index, ref name, size, crc) in entries.iter().skip(worker).step_by(workers) {
                    let mut entry = reader.by_index(index)
                        .map_err(|error| archive_error(format!("无法读取 ZIP 条目：{error}")))?;
                    validate_entry_type(&entry)?;
                    if entry.is_dir() || entry.name() != name || entry.size() != size || entry.crc32() != crc {
                        return Err(archive_error("地图包在提取期间发生变化"));
                    }
                    extract_entry(&mut entry, name, destination)?;
                }
                Ok(())
            })
        }).collect::<Vec<_>>();
        let mut failure = None;
        for handle in handles {
            if let Err(error) = handle.join().unwrap_or_else(|_| Err(archive_error("地图包提取线程异常退出"))) {
                if failure.is_none() { failure = Some(error); }
            }
        }
        failure.map_or(Ok(()), Err)
    })
}

fn extract_entry(entry: &mut zip::read::ZipFile<'_>, name: &str, destination: &Path) -> Result<(), CommandError> {
        let target = destination.join(Path::new(name));
        let parent = target
            .parent()
            .ok_or_else(|| archive_error(format!("地图包文件缺少父目录 {name}")))?;
        fs::create_dir_all(parent)
            .map_err(|error| archive_error(format!("无法创建工作副本目录：{error}")))?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| archive_error(format!("无法创建工作副本文件 {name}：{error}")))?;
        let limit = map_entry_byte_limit(name);
        let copied = io::copy(&mut entry.by_ref().take(limit + 1), &mut output)
            .map_err(|error| archive_error(format!("无法提取地图包文件 {name}：{error}")))?;
        if copied > limit {
            return Err(archive_limit(format!("地图包文件 {name} 解压后超过 {limit} 字节")));
        }
        output
            .flush()
            .and_then(|()| output.sync_all())
            .map_err(|error| archive_error(format!("无法刷新工作副本文件 {name}：{error}")))?;
    Ok(())
}

pub fn write_native_package_archive(
    source_root: &Path,
    manifest: &NativePackageManifestV3,
    target: &Path,
) -> Result<NativePackageWriteSummary, CommandError> {
    validate_native_package_manifest_v3(manifest)?;
    let root_metadata = fs::symlink_metadata(source_root)
        .map_err(|error| archive_write_error(format!("无法读取导出工作副本目录：{error}"), true))?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err(archive_write_error(
            "导出工作副本必须是非符号链接目录",
            false,
        ));
    }
    let source_root = fs::canonicalize(source_root)
        .map_err(|error| archive_write_error(format!("无法解析导出工作副本目录：{error}"), true))?;
    crate::canonical_map::validate_native_package_working_copy(&source_root, manifest)?;

    let manifest_path = source_root.join("manifest.json");
    let manifest_bytes = read_export_source(&source_root, &manifest_path, "manifest.json")?;
    let working_manifest = parse_native_package_manifest_v3(&manifest_bytes)?;
    if &working_manifest != manifest {
        return Err(archive_write_error(
            "工作副本 manifest.json 与导入时已验证清单不一致",
            false,
        ));
    }

    let declared_files = declared_archive_files(manifest);
    write_archive_entries(&source_root, &declared_files, target)
}

pub fn write_native_package_contract_archive(
    source_root: &Path,
    contract: &NativePackageContract,
    target: &Path,
) -> Result<NativePackageWriteSummary, CommandError> {
    validate_working_copy_inventory(source_root, contract.entry_names())?;
    let source_root = fs::canonicalize(source_root)
        .map_err(|error| archive_write_error(format!("无法解析导出工作副本目录：{error}"), true))?;
    write_archive_entries(&source_root, contract.entry_names(), target)
}

pub fn write_native_package_map_selection_archive(
    source_root: &Path,
    contract: &NativePackageContract,
    selected_map_ids: &BTreeSet<u32>,
    target: &Path,
) -> Result<NativePackageMapSelectionWrite, CommandError> {
    write_native_package_map_selection_with_gameplay(source_root, contract, selected_map_ids, target, None, None)
}

pub fn write_native_package_map_selection_with_gameplay(
    source_root: &Path, contract: &NativePackageContract, selected_map_ids: &BTreeSet<u32>,
    target: &Path, gameplay: Option<(&domain::GameplayRules, &Path)>,
    object_scale: Option<&domain::CanonicalMapObjectScaleProject>,
) -> Result<NativePackageMapSelectionWrite, CommandError> {
    let source_manifest = contract.v3_manifest().ok_or_else(|| {
        CommandError::new(
            "LOSSY_EXPORT_BLOCKED",
            "native-v1/v2 缺少可重写的严格地图清单，不能另存为地图子集",
            false,
        )
    })?;
    if selected_map_ids.is_empty() {
        return Err(CommandError::new(
            "INVALID_EXPORT_SOURCE",
            "另存地图资源必须至少选择一张地图",
            false,
        )
        .field("mapIds"));
    }
    let available_map_ids = source_manifest
        .maps
        .iter()
        .map(|map| map.map_id)
        .collect::<BTreeSet<_>>();
    let unknown_map_ids = selected_map_ids
        .difference(&available_map_ids)
        .copied()
        .collect::<Vec<_>>();
    if !unknown_map_ids.is_empty() {
        return Err(CommandError::new(
            "INVALID_EXPORT_SOURCE",
            format!("另存选择了来源中不存在的地图：{unknown_map_ids:?}"),
            false,
        )
        .field("mapIds"));
    }

    validate_working_copy_inventory(source_root, contract.entry_names())?;
    let mut manifest = source_manifest.clone();
    manifest
        .maps
        .retain(|map| selected_map_ids.contains(&map.map_id));
    manifest.maps.sort_by_key(|map| map.map_id);
    manifest.map_ids = manifest.maps.iter().map(|map| map.map_id).collect();
    let canonical_maps = crate::canonical_map::load_native_package_contract_working_copy(source_root, contract)?;
    let mut roundtrip_files = BTreeMap::new();
    for descriptor in &mut manifest.maps {
        let map = canonical_maps.iter().find(|map| map.map_id == descriptor.map_id)
            .ok_or_else(|| invalid("导出地图缺少规范数据"))?;
        let path = format!("maps/{}/roundtrip.json", map.map_id);
        if !descriptor.files.metadata.contains(&path) { descriptor.files.metadata.push(path.clone()); }
        let mut trace = crate::create_map_roundtrip(map);
        if let Some(scale) = object_scale {
            let prefix = format!("area:{}:", map.map_id);
            let mut placements = BTreeMap::new();
            for (key, value) in &scale.placements {
                let mut value = value.clone();
                if let Some(local) = key.strip_prefix(&prefix) {
                    let Some((id, kind)) = local.split_once(':') else { continue; };
                    let Some(area) = id.parse::<u32>().ok().and_then(|id| map.areas.get(&id)) else { continue; };
                    let anchor = match kind.split('@').next().unwrap_or(kind) { kind if kind.starts_with("resource-") => area.anchors.construction,
                        "construction" | "flag" => area.anchors.construction,
                        "installation" => area.anchors.installation, _ => area.anchors.army };
                    value.x += anchor.x; value.y += anchor.y;
                    value.origin_x = value.origin_x.map(|v| v + anchor.x);
                    value.origin_y = value.origin_y.map(|v| v + anchor.y);
                } else if !key.starts_with("type:") { continue; }
                placements.insert(key.clone(), value);
            }
            if !placements.is_empty() { trace.object_tuning = Some(domain::MapObjectTuningSnapshot { version: 1, placements }); }
        } else if let Some(previous) = crate::read_map_roundtrip(source_root, map)? {
            if previous.object_tuning.is_some() { trace = previous; }
        }
        if let Some((rules, icon_root)) = gameplay {
            if !rules.resources.is_empty() {
                let mut definitions = domain::GameplayRules::default();
                definitions.resources = rules.resources.clone(); definitions.buildings = rules.buildings.clone();
                let areas = rules.maps.iter().find(|m| m.map_id == map.map_id).map(|m| m.areas.clone()).unwrap_or_default();
                let icons = crate::gameplay_icon_names(&definitions).into_iter().map(|name| crate::read_gameplay_icon(icon_root, &name).map(|bytes| (name, bytes))).collect::<Result<BTreeMap<_, _>, _>>()?;
                trace.resource_economy = Some(domain::MapResourceEconomy { definitions, baseline: areas.clone(), areas, edits: BTreeMap::new(), icons });
            }
        } else if let Some(previous) = crate::read_map_roundtrip(source_root, map)? {
            trace.resource_economy = previous.resource_economy.map(|mut economy| { economy.baseline = economy.areas.clone(); economy.edits.clear(); economy });
        }
        let bytes = serde_json::to_vec(&trace)
            .map_err(|error| invalid(error.to_string()))?;
        roundtrip_files.insert(path, bytes);
    }
    validate_native_package_manifest_v3(&manifest)?;

    let mut manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| archive_write_error(format!("无法编码所选地图清单：{error}"), false))?;
    manifest_bytes.push(b'\n');
    if manifest_bytes.len() > MAX_MANIFEST_BYTES {
        return Err(archive_limit("所选地图 manifest.json 超过 4 MB"));
    }
    let map_list_bytes = crate::native_source::encode_native_map_list_update(
        source_root, &manifest.maps, &contract.maps().iter().map(|map| map.map_id).collect())?;
    let mut overrides = BTreeMap::from([
        ("manifest.json".to_owned(), manifest_bytes),
        ("maplist.xml".to_owned(), map_list_bytes),
    ]);
    overrides.extend(roundtrip_files);
    let declared_files = declared_archive_files(&manifest);
    let summary =
        write_archive_entries_with_overrides(source_root, &declared_files, &overrides, target)?;
    Ok(NativePackageMapSelectionWrite { manifest, summary })
}

pub(crate) fn write_archive_entries(
    source_root: &Path,
    declared_files: &BTreeSet<String>,
    target: &Path,
) -> Result<NativePackageWriteSummary, CommandError> {
    write_archive_entries_with_overrides(source_root, declared_files, &BTreeMap::new(), target)
}

fn write_archive_entries_with_overrides(
    source_root: &Path,
    declared_files: &BTreeSet<String>,
    overrides: &BTreeMap<String, Vec<u8>>,
    target: &Path,
) -> Result<NativePackageWriteSummary, CommandError> {
    if declared_files.len() > MAX_ENTRY_COUNT {
        return Err(archive_limit(format!("导出文件数量超过 {MAX_ENTRY_COUNT}")));
    }
    if overrides.keys().any(|name| !declared_files.contains(name)) {
        return Err(archive_write_error("导出覆盖文件未在目标清单中声明", false));
    }
    let source_root = fs::canonicalize(source_root)
        .map_err(|error| archive_write_error(format!("无法解析导出工作副本目录：{error}"), true))?;
    let output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .map_err(|error| archive_write_error(format!("无法创建导出暂存文件：{error}"), true))?;
    let mut writer = zip::ZipWriter::new(io::BufWriter::with_capacity(1024 * 1024, output));
    let mut total_uncompressed_bytes = 0u64;
    let names = declared_files.iter().collect::<Vec<_>>();
    crate::resource_parallel::for_each(&names, 160 * 1024 * 1024, |&name| {
        let mut fragment = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let compressed = Path::new(name).extension().and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(),
                "png" | "webp" | "jpg" | "jpeg" | "zip" | "ogg" | "mp3"));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(if compressed { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated })
            .compression_level(if compressed { None } else { Some(1) })
            .unix_permissions(0o644);
        let copied = if let Some(bytes) = overrides.get(name) {
            write_inline_export_entry(name, bytes, &mut fragment, options)?
        } else {
            let source = source_root.join(Path::new(name));
            write_export_entry(&source_root, &source, name, &mut fragment, options)?
        };
        let buffer = fragment.finish()
            .map_err(|error| archive_write_error(format!("无法完成 ZIP 条目：{error}"), true))?;
        Ok((copied, buffer))
    }, |_, (copied, buffer)| {
        total_uncompressed_bytes =
            checked_package_total(total_uncompressed_bytes, copied, "导出文件总体积")?;
        let mut fragment = zip::ZipArchive::new(buffer)
            .map_err(|error| archive_write_error(format!("无法读取已压缩条目：{error}"), true))?;
        let entry = fragment.by_index(0)
            .map_err(|error| archive_write_error(format!("无法读取已压缩条目：{error}"), true))?;
        writer.raw_copy_file(entry)
            .map_err(|error| archive_write_error(format!("无法合并 ZIP 条目：{error}"), true))?;
        Ok(())
    })?;
    let output = writer
        .finish()
        .map_err(|error| archive_write_error(format!("无法完成 ZIP 中央目录：{error}"), true))?
        .into_inner()
        .map_err(|error| archive_write_error(format!("无法刷新 ZIP 输出缓冲：{error}"), true))?;
    output
        .sync_all()
        .map_err(|error| archive_write_error(format!("无法刷新导出暂存文件：{error}"), true))?;
    let archive_bytes = output
        .metadata()
        .map_err(|error| archive_write_error(format!("无法读取导出文件大小：{error}"), true))?
        .len();
    if archive_bytes > MAX_ARCHIVE_BYTES {
        return Err(archive_limit("导出 ZIP 超过 2 GiB"));
    }
    Ok(NativePackageWriteSummary {
        entry_count: declared_files.len(),
        total_uncompressed_bytes,
        archive_bytes,
    })
}

fn write_inline_export_entry<W: Write + io::Seek>(
    name: &str,
    bytes: &[u8],
    writer: &mut zip::ZipWriter<W>,
    options: zip::write::SimpleFileOptions,
) -> Result<u64, CommandError> {
    validate_archive_path(name)?;
    let size = u64::try_from(bytes.len())
        .map_err(|_| archive_limit(format!("导出文件 {name} 体积计算溢出")))?;
    let limit = map_entry_byte_limit(name);
    if size > limit {
        return Err(archive_limit(format!("导出文件 {name} 超过 {limit} 字节")));
    }
    writer
        .start_file(name, options)
        .map_err(|error| archive_write_error(format!("无法写入 ZIP 条目 {name}：{error}"), true))?;
    writer
        .write_all(bytes)
        .map_err(|error| archive_write_error(format!("无法写入 ZIP 条目 {name}：{error}"), true))?;
    Ok(size)
}

fn write_export_entry<W: Write + io::Seek>(
    source_root: &Path,
    source: &Path,
    name: &str,
    writer: &mut zip::ZipWriter<W>,
    options: zip::write::SimpleFileOptions,
) -> Result<u64, CommandError> {
    validate_archive_path(name)?;
    let metadata = fs::symlink_metadata(source)
        .map_err(|error| archive_write_error(format!("无法读取导出文件 {name}：{error}"), false))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(archive_write_error(
            format!("导出文件不是普通文件：{name}"),
            false,
        ));
    }
    let limit = map_entry_byte_limit(name);
    if metadata.len() > limit {
        return Err(archive_limit(format!("导出文件 {name} 超过 {limit} 字节")));
    }
    let canonical = fs::canonicalize(source)
        .map_err(|error| archive_write_error(format!("无法解析导出文件 {name}：{error}"), false))?;
    if !canonical.starts_with(source_root) {
        return Err(archive_write_error(
            format!("导出文件越过工作副本目录：{name}"),
            false,
        ));
    }
    let file = fs::File::open(&canonical)
        .map_err(|error| archive_write_error(format!("无法打开导出文件 {name}：{error}"), true))?;
    writer
        .start_file(name, options)
        .map_err(|error| archive_write_error(format!("无法写入 ZIP 条目 {name}：{error}"), true))?;
    let copied = io::copy(&mut file.take(limit + 1), writer)
        .map_err(|error| archive_write_error(format!("无法复制导出文件 {name}：{error}"), true))?;
    if copied > limit {
        return Err(archive_limit(format!("导出文件 {name} 超过 {limit} 字节")));
    }
    if copied != metadata.len() {
        return Err(archive_write_error(
            format!("导出期间文件发生变化：{name}"),
            true,
        ));
    }
    Ok(copied)
}

fn read_export_source(
    source_root: &Path,
    source: &Path,
    name: &str,
) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(source)
        .map_err(|error| archive_write_error(format!("无法读取导出文件 {name}：{error}"), false))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(archive_write_error(
            format!("导出文件不是普通文件：{name}"),
            false,
        ));
    }
    if metadata.len() > MAX_MANIFEST_BYTES as u64 {
        return Err(archive_limit(format!("导出文件 {name} 超过 4 MB")));
    }
    let canonical = fs::canonicalize(source)
        .map_err(|error| archive_write_error(format!("无法解析导出文件 {name}：{error}"), false))?;
    if !canonical.starts_with(source_root) {
        return Err(archive_write_error(
            format!("导出文件越过工作副本目录：{name}"),
            false,
        ));
    }
    fs::read(canonical)
        .map_err(|error| archive_write_error(format!("无法读取导出文件 {name}：{error}"), true))
}

fn open_native_package_archive(path: &Path) -> Result<zip::ZipArchive<fs::File>, CommandError> {
    let metadata =
        fs::metadata(path).map_err(|error| archive_error(format!("无法读取地图包：{error}")))?;
    if !metadata.is_file() {
        return Err(archive_error("地图包路径不是文件"));
    }
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(archive_limit("地图包超过 2 GiB 安全上限"));
    }

    let file =
        fs::File::open(path).map_err(|error| archive_error(format!("无法打开地图包：{error}")))?;
    zip::ZipArchive::new(file).map_err(|error| archive_error(format!("ZIP 目录无效：{error}")))
}

fn inspect_archive(
    archive: &mut zip::ZipArchive<fs::File>,
) -> Result<NativePackageArchiveSummary, CommandError> {
    let inspected = scan_archive(archive)?;
    let manifest = parse_native_package_manifest_v3(&inspected.manifest_bytes)?;
    validate_v3_archive_inventory(&inspected.entry_names, &manifest)?;

    Ok(NativePackageArchiveSummary {
        manifest,
        entry_count: inspected.entry_names.len(),
        total_uncompressed_bytes: inspected.total_uncompressed_bytes,
    })
}

fn inspect_archive_any(
    archive: &mut zip::ZipArchive<fs::File>,
) -> Result<NativePackageArchiveInspection, CommandError> {
    let inspected = scan_archive(archive)?;
    let contract =
        parse_native_package_contract(&inspected.manifest_bytes, &inspected.entry_names)?;

    Ok(NativePackageArchiveInspection {
        contract,
        entry_count: inspected.entry_names.len(),
        total_uncompressed_bytes: inspected.total_uncompressed_bytes,
    })
}

pub(crate) fn parse_native_package_contract(
    manifest_bytes: &[u8],
    entry_names: &BTreeSet<String>,
) -> Result<NativePackageContract, CommandError> {
    Ok(match manifest_version(manifest_bytes)? {
        1 | 2 => NativePackageContract::Legacy {
            manifest: parse_native_package_manifest_legacy(manifest_bytes, entry_names)?,
            entry_names: entry_names.clone(),
        },
        3 | 4 => {
            let manifest = parse_native_package_manifest_v3(manifest_bytes)?;
            validate_v3_archive_inventory(entry_names, &manifest)?;
            NativePackageContract::V3 {
                manifest,
                entry_names: entry_names.clone(),
            }
        }
        _ => return Err(invalid("不是受支持的 WC2 地图包 v1-v4 清单")),
    })
}

struct ScannedArchive {
    entry_names: BTreeSet<String>,
    manifest_bytes: Vec<u8>,
    total_uncompressed_bytes: u64,
}

fn scan_archive(archive: &mut zip::ZipArchive<fs::File>) -> Result<ScannedArchive, CommandError> {
    if archive.len() > MAX_ENTRY_COUNT {
        return Err(archive_limit(format!(
            "地图包文件数量超过 {MAX_ENTRY_COUNT}"
        )));
    }

    let mut entry_names = BTreeSet::new();
    let mut manifest_bytes = None;
    let mut total_uncompressed_bytes = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| archive_error(format!("无法读取 ZIP 条目：{error}")))?;
        validate_entry_type(&entry)?;
        let name = entry.name().to_owned();
        if entry.is_dir() {
            validate_archive_directory_path(&name)?;
            continue;
        }
        validate_archive_path(&name)?;
        if !entry_names.insert(name.clone()) {
            return Err(archive_error(format!("地图包包含重复文件 {name}")));
        }
        let limit = map_entry_byte_limit(&name);
        if entry.size() > limit {
            return Err(archive_limit(format!("地图包文件 {name} 解压后超过 {limit} 字节")));
        }

        let actual_size = if name == "manifest.json" {
            let mut bytes = Vec::new();
            entry
                .by_ref()
                .take(MAX_MANIFEST_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| archive_error(format!("无法读取 manifest.json：{error}")))?;
            if bytes.len() > MAX_MANIFEST_BYTES {
                return Err(archive_limit("manifest.json 超过 4 MB 安全上限"));
            }
            let length = bytes.len() as u64;
            manifest_bytes = Some(bytes);
            length
        } else {
            let copied = io::copy(
                &mut entry.by_ref().take(limit + 1),
                &mut io::sink(),
            )
            .map_err(|error| archive_error(format!("无法校验地图包文件 {name}：{error}")))?;
            if copied > limit {
                return Err(archive_limit(format!("地图包文件 {name} 解压后超过 {limit} 字节")));
            }
            copied
        };
        total_uncompressed_bytes =
            checked_package_total(total_uncompressed_bytes, actual_size, "地图包解压后总体积")?;
    }

    let manifest_bytes = manifest_bytes.ok_or_else(|| archive_error("地图包缺少 manifest.json"))?;

    Ok(ScannedArchive {
        entry_names,
        manifest_bytes,
        total_uncompressed_bytes,
    })
}

fn validate_v3_archive_inventory(
    entry_names: &BTreeSet<String>,
    manifest: &NativePackageManifestV3,
) -> Result<(), CommandError> {
    let expected_names = declared_archive_files(manifest);
    if *entry_names != expected_names {
        let missing = expected_names
            .difference(entry_names)
            .cloned()
            .collect::<Vec<_>>();
        let unexpected = entry_names
            .difference(&expected_names)
            .cloned()
            .collect::<Vec<_>>();
        return Err(archive_error(format!(
            "地图包文件与清单不一致；缺失：{}；未声明：{}",
            missing.join(", "),
            unexpected.join(", ")
        )));
    }

    Ok(())
}

fn manifest_version(bytes: &[u8]) -> Result<u8, CommandError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|error| invalid(format!("manifest.json 无法解析：{error}")))?;
    value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|version| u8::try_from(version).ok())
        .ok_or_else(|| invalid("manifest.json version 必须是 1 到 4 的整数"))
}

pub(crate) fn validate_extraction_destination(destination: &Path) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(destination)
        .map_err(|error| archive_error(format!("无法读取工作副本目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(archive_error("工作副本目标必须是非符号链接目录"));
    }
    if fs::read_dir(destination)
        .map_err(|error| archive_error(format!("无法读取工作副本目录：{error}")))?
        .next()
        .is_some()
    {
        return Err(archive_error("工作副本目标目录必须为空"));
    }
    Ok(())
}

pub(crate) fn validate_working_copy_inventory(
    root: &Path,
    expected_names: &BTreeSet<String>,
) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| archive_error(format!("无法读取工作副本目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(archive_error("工作副本根目录必须是非符号链接目录"));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| archive_error(format!("无法解析工作副本目录：{error}")))?;
    let mut pending = vec![canonical_root.clone()];
    let mut actual_names = BTreeSet::new();
    let mut total_bytes = 0u64;

    while let Some(directory) = pending.pop() {
        let metadata = fs::symlink_metadata(&directory)
            .map_err(|error| archive_error(format!("无法复检工作副本目录：{error}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(archive_error("工作副本目录在枚举期间发生变化"));
        }
        for entry in fs::read_dir(&directory)
            .map_err(|error| archive_error(format!("无法枚举工作副本目录：{error}")))?
        {
            let entry =
                entry.map_err(|error| archive_error(format!("无法读取工作副本条目：{error}")))?;
            let path = entry.path();
            let metadata = entry.metadata().map_err(|error| {
                archive_error(format!("无法读取工作副本条目 {}：{error}", path.display()))
            })?;
            if metadata.file_type().is_symlink() {
                return Err(archive_error(format!(
                    "工作副本包含符号链接 {}",
                    path.display()
                )));
            }
            if metadata.is_dir() {
                pending.push(path);
                continue;
            }
            if !metadata.is_file() {
                return Err(archive_error(format!(
                    "工作副本包含不支持的文件类型 {}",
                    path.display()
                )));
            }
            let limit = map_entry_byte_limit(&path.to_string_lossy());
            if metadata.len() > limit {
                return Err(archive_limit(format!(
                    "工作副本文件 {} 超过 {limit} 字节",
                    path.display()
                )));
            }
            total_bytes = total_bytes
                .checked_add(metadata.len())
                .ok_or_else(|| archive_limit("工作副本总体积计算溢出"))?;
            if total_bytes > MAX_WORKING_COPY_BYTES {
                return Err(archive_limit("工作副本总体积超过 8 GiB"));
            }
            let relative = path
                .strip_prefix(&canonical_root)
                .map_err(|_| archive_error(format!("工作副本文件越过根目录 {}", path.display())))?;
            let name = archive_name(relative)?;
            validate_archive_path(&name)?;
            if !actual_names.insert(name.clone()) {
                return Err(archive_error(format!("工作副本包含重复文件 {name}")));
            }
            if actual_names.len() > MAX_ENTRY_COUNT {
                return Err(archive_limit(format!(
                    "工作副本文件数量超过 {MAX_ENTRY_COUNT}"
                )));
            }
        }
    }

    if actual_names != *expected_names {
        let missing = expected_names
            .difference(&actual_names)
            .cloned()
            .collect::<Vec<_>>();
        let unexpected = actual_names
            .difference(expected_names)
            .cloned()
            .collect::<Vec<_>>();
        return Err(archive_error(format!(
            "工作副本文件与导入契约不一致；缺失：{}；未声明：{}",
            missing.join(", "),
            unexpected.join(", ")
        )));
    }
    Ok(())
}

pub(crate) fn working_copy_inventory(root: &Path) -> Result<BTreeSet<String>, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| archive_error(format!("无法读取工作副本目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(archive_error("工作副本根目录必须是非符号链接目录"));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| archive_error(format!("无法解析工作副本目录：{error}")))?;
    let mut pending = vec![canonical_root.clone()];
    let mut names = BTreeSet::new();
    let mut total_bytes = 0u64;
    while let Some(directory) = pending.pop() {
        let metadata = fs::symlink_metadata(&directory)
            .map_err(|error| archive_error(format!("无法复检工作副本目录：{error}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(archive_error("工作副本目录在枚举期间发生变化"));
        }
        for entry in fs::read_dir(&directory)
            .map_err(|error| archive_error(format!("无法枚举工作副本目录：{error}")))?
        {
            let entry =
                entry.map_err(|error| archive_error(format!("无法读取工作副本条目：{error}")))?;
            let path = entry.path();
            let metadata = entry.metadata().map_err(|error| {
                archive_error(format!("无法读取工作副本条目 {}：{error}", path.display()))
            })?;
            if metadata.file_type().is_symlink() {
                return Err(archive_error(format!(
                    "工作副本包含符号链接 {}",
                    path.display()
                )));
            }
            if metadata.is_dir() {
                pending.push(path);
                continue;
            }
            if !metadata.is_file() || metadata.len() > map_entry_byte_limit(&path.to_string_lossy()) {
                return Err(archive_error(format!(
                    "工作副本包含无效文件 {}",
                    path.display()
                )));
            }
            total_bytes = total_bytes
                .checked_add(metadata.len())
                .ok_or_else(|| archive_limit("工作副本总体积计算溢出"))?;
            if total_bytes > MAX_WORKING_COPY_BYTES {
                return Err(archive_limit("工作副本总体积超过 8 GiB"));
            }
            let relative = path
                .strip_prefix(&canonical_root)
                .map_err(|_| archive_error("工作副本文件越过根目录"))?;
            let name = archive_name(relative)?;
            validate_archive_path(&name)?;
            if !names.insert(name.clone()) {
                return Err(archive_error(format!("工作副本包含重复文件 {name}")));
            }
            if names.len() > MAX_ENTRY_COUNT {
                return Err(archive_limit(format!(
                    "工作副本文件数量超过 {MAX_ENTRY_COUNT}"
                )));
            }
        }
    }
    Ok(names)
}

fn archive_name(path: &Path) -> Result<String, CommandError> {
    let mut parts = Vec::new();
    for component in path.components() {
        let Component::Normal(value) = component else {
            return Err(archive_error(format!(
                "工作副本包含非法相对路径 {}",
                path.display()
            )));
        };
        let value = value
            .to_str()
            .ok_or_else(|| archive_error(format!("工作副本路径不是 UTF-8：{}", path.display())))?;
        parts.push(value);
    }
    Ok(parts.join("/"))
}

pub(crate) fn validate_entry_type(entry: &zip::read::ZipFile<'_>) -> Result<(), CommandError> {
    if entry.unix_mode().is_some_and(|mode| {
        let file_type = mode & 0o170000;
        file_type != 0 && !matches!(file_type, 0o040000 | 0o100000)
    }) {
        return Err(archive_error(format!(
            "地图包包含不支持的文件类型 {}",
            entry.name()
        )));
    }
    Ok(())
}

pub fn parse_native_package_manifest_v3(
    bytes: &[u8],
) -> Result<NativePackageManifestV3, CommandError> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(invalid("manifest.json 超过 4 MB 安全上限"));
    }
    let manifest = serde_json::from_slice(bytes)
        .map_err(|error| invalid(format!("manifest.json 无法解析：{error}")))?;
    validate_native_package_manifest_v3(&manifest)?;
    Ok(manifest)
}

pub fn validate_native_package_manifest_v3(
    manifest: &NativePackageManifestV3,
) -> Result<(), CommandError> {
    if manifest.format != FORMAT || !matches!(manifest.version, VERSION_V3 | VERSION_V4) {
        return Err(invalid("不是受支持的 WC2 地图包 v3/v4 清单"));
    }
    if manifest.content_scope != "map-only"
        || !manifest.map_core_complete
        || manifest.runtime_textures != "remake-webp-fallback"
        || !manifest.tiled_export
    {
        return Err(invalid("地图包缺少完整的 WC2 运行时能力声明"));
    }
    if manifest.map_ids.is_empty() || manifest.maps.len() != manifest.map_ids.len() {
        return Err(invalid("地图 ID 清单与地图元数据数量不一致"));
    }

    let declared_map_ids = unique_ids(&manifest.map_ids, "地图 ID")?;
    let metadata_ids = unique_ids(
        &manifest
            .maps
            .iter()
            .map(|map| map.map_id)
            .collect::<Vec<_>>(),
        "地图元数据 ID",
    )?;
    if declared_map_ids != metadata_ids {
        return Err(invalid("地图 ID 清单与地图元数据不一致"));
    }

    let mut package_files = BTreeSet::new();
    for map in &manifest.maps {
        validate_map(manifest.version, map, &mut package_files)?;
    }
    Ok(())
}

pub fn encode_native_package_resize_manifest(
    contract: &NativePackageContract,
    map_id: u32,
    width: u32,
    height: u32,
    atlas_files: &[String],
) -> Result<Vec<u8>, CommandError> {
    let mut manifest = contract.v3_manifest().cloned().ok_or_else(|| {
        CommandError::new(
            "MAP_RESIZE_UNSUPPORTED",
            "旧版原生地图缺少可重写的完整资源清单",
            false,
        )
    })?;
    let target = manifest
        .maps
        .iter_mut()
        .find(|map| map.map_id == map_id)
        .ok_or_else(|| invalid(format!("原生地图清单缺少地图 {map_id}")))?;
    target.width = width;
    target.height = height;
    let has_background = target.files.runtime.iter().any(|path| path.starts_with(&format!("map{map_id}_")));
    let density = if target.files.runtime.iter().any(|path|
        crate::background_texture::index(path, map_id).is_some() && crate::background_texture::density(path) == 2
    ) { 2 } else { 1 };
    target.files.runtime.retain(|path| !is_map_resize_texture(path, map_id));
    target.files.runtime.extend(atlas_files.iter().cloned());
    if has_background {
        target.files.runtime.extend((1..=width.div_ceil(500) * height.div_ceil(500))
            .map(|index| crate::background_texture::name(map_id, index, density)));
    }
    target.files.runtime.sort();
    validate_native_package_manifest_v3(&manifest)?;
    let mut bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| invalid(format!("无法编码原生地图清单：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(archive_limit("编辑后的 manifest.json 超过 4 MB"));
    }
    Ok(bytes)
}

pub(crate) fn is_map_resize_texture(path: &str, map_id: u32) -> bool {
    path.starts_with(&format!("map{map_id}_")) && path.ends_with(".webp")
        || path.starts_with(&format!("m{map_id}_zone"))
            && (path.ends_with(".xml") || path.ends_with(".webp"))
}

fn validate_map(
    version: u8,
    map: &NativePackageMapManifestV3,
    package_files: &mut BTreeSet<String>,
) -> Result<(), CommandError> {
    if map.map_id > MAX_MAP_ID {
        return Err(invalid(format!("地图 {} 的 ID 超出范围", map.map_id)));
    }
    if map.name.trim().is_empty() || map.name.chars().count() > 200 {
        return Err(invalid(format!("地图 {} 的名称无效", map.map_id)));
    }
    if !matches!(map.grid_size, 4 | 8)
        || map.width < u32::from(map.grid_size)
        || map.height < u32::from(map.grid_size)
        || map.width > MAX_WIDTH
        || map.height > MAX_HEIGHT
        || !map.width.is_multiple_of(u32::from(map.grid_size))
        || !map.height.is_multiple_of(u32::from(map.grid_size))
    {
        return Err(invalid(format!("地图 {} 的尺寸或网格无效", map.map_id)));
    }
    let cells = u64::from(map.width / u32::from(map.grid_size))
        * u64::from(map.height / u32::from(map.grid_size));
    if cells > MAX_CELLS {
        return Err(invalid(format!("地图 {} 的数据超出当前文件格式可表示的大小", map.map_id)));
    }
    if !(1..=MAX_AREA_COUNT).contains(&map.area_count) {
        return Err(invalid(format!("地图 {} 的地块数量无效", map.map_id)));
    }
    if version == VERSION_V3 && map.compatibility.is_some() {
        return Err(invalid(format!(
            "地图 {} 的兼容扩展只能由 native-v4 声明",
            map.map_id
        )));
    }
    if let Some(compatibility) = &map.compatibility {
        let unmapped = compatibility
            .unmapped_area_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if unmapped.len() != compatibility.unmapped_area_ids.len()
            || unmapped.iter().any(|area_id| *area_id >= map.area_count)
        {
            return Err(invalid(format!("地图 {} 的未映射地块清单无效", map.map_id)));
        }
        if compatibility
            .source_area_type_tokens
            .iter()
            .any(|(area_id, value)| {
                *area_id >= map.area_count
                    || value.is_empty()
                    || value.chars().count() > 128
                    || value.chars().any(char::is_control)
            })
        {
            return Err(invalid(format!(
                "地图 {} 的来源地块类型令牌无效",
                map.map_id
            )));
        }
        if compatibility.runtime_visuals_mode == Some(NativePackageRuntimeVisualsModeV4::AreaPng)
            && !compatibility.runtime_visuals_complete
        {
            return Err(invalid(format!(
                "地图 {} 的 area-png 运行视觉必须声明完整",
                map.map_id
            )));
        }
    }

    let expected_native = [
        format!("area{}.bin", map.map_id),
        format!("adjion{}.bin", map.map_id),
        format!("areamark{}.raw", map.map_id),
        format!("areatax{}.xml", map.map_id),
    ];
    require_exact_files(&map.files.native, &expected_native, "原生文件")?;
    let expected_metadata = [
        format!("maps/{}/areas.json", map.map_id),
        format!("maps/{}/adjacency.json", map.map_id),
        format!("maps/{}/labels.json", map.map_id),
        format!("maps/{}/annotations.json", map.map_id),
        format!("maps/{}/annotation-assets.json", map.map_id),
    ];
    let optional_metadata = [
        format!("maps/{}/roundtrip.json", map.map_id),
        format!("maps/{}/label-groups.json", map.map_id),
        format!("maps/{}/annotation-groups.json", map.map_id),
        format!("maps/{}/native-visuals.json", map.map_id),
        format!("maps/{}/editor-project.json", map.map_id),
    ];
    require_files_with_optional(
        &map.files.metadata,
        &expected_metadata,
        &optional_metadata,
        "编辑数据",
    )?;
    validate_runtime_files(map)?;
    let annotation_prefix = format!("maps/{}/assets/annotation-", map.map_id);
    let overview_path = format!("maps/{}/assets/minimap-overview.webp", map.map_id);
    let native_source_prefix = format!("maps/{}/native-source/", map.map_id);
    let has_native_source = map.files.metadata.contains(&format!("maps/{}/native-visuals.json", map.map_id));
    let editor_project = format!("maps/{}/editor-project.wc2map", map.map_id);
    if map.files.metadata.contains(&format!("maps/{}/editor-project.json", map.map_id))
        != map.files.editor_assets.contains(&editor_project) {
        return Err(invalid(format!("地图 {} 的完整编辑源数据清单不成对", map.map_id)));
    }
    if map
        .files
        .editor_assets
        .iter()
        .any(|file| !file.starts_with(&annotation_prefix) && file != &overview_path && file != &editor_project
            && !(has_native_source && file.strip_prefix(&native_source_prefix).is_some_and(|name| {
                let name = name.strip_prefix("recovery/").unwrap_or(name);
                name == "area-ids.bin" || name.strip_suffix(".bin").and_then(|index| index.parse::<u32>().ok())
                    .is_some_and(|index| index < MAX_ENTRY_COUNT as u32 && name == format!("{index}.bin"))
            })))
    {
        return Err(invalid(format!(
            "地图 {} 包含无效编辑器资源路径",
            map.map_id
        )));
    }
    let expected_source = format!("sources/map{}.png", map.map_id);
    if map.source_map_included != map.files.source.is_some()
        || map
            .files
            .source
            .as_deref()
            .is_some_and(|source| source != expected_source)
    {
        return Err(invalid(format!("地图 {} 的源图清单不一致", map.map_id)));
    }

    for file in map
        .files
        .native
        .iter()
        .chain(&map.files.runtime)
        .chain(&map.files.metadata)
        .chain(&map.files.editor_assets)
        .chain(map.files.source.iter())
    {
        validate_archive_path(file)?;
        if !package_files.insert(file.clone()) {
            return Err(invalid(format!("地图包重复声明文件 {file}")));
        }
    }
    Ok(())
}

pub(crate) fn validate_runtime_files(map: &NativePackageMapManifestV3) -> Result<(), CommandError> {
    let area_mask_prefix = format!("map{}/", map.map_id);
    let zone_prefix = format!("m{}_zone", map.map_id);
    let map_metadata_file = format!("mapmeta{}.xml", map.map_id);
    let map_annotations_file = format!("mapannotations{}.xml", map.map_id);
    let mut backgrounds = BTreeSet::new();
    let mut zone_xml = BTreeSet::new();
    let mut zone_webp = BTreeSet::new();
    let mut area_masks = BTreeSet::new();
    let mut map_metadata_seen = false;
    let maximum_zone = map.width.div_ceil(1_000) * map.height.div_ceil(1_000);

    for file in &map.files.runtime {
        if file == &map_metadata_file {
            if map_metadata_seen {
                return Err(invalid(format!(
                    "地图 {} 重复声明 mapmeta 元数据",
                    map.map_id
                )));
            }
            map_metadata_seen = true;
            continue;
        }
        if file == &map_annotations_file {
            continue;
        }
        if let Some(index) = crate::background_texture::index(file, map.map_id)
        {
            if index == 0 || !backgrounds.insert(index) {
                return Err(invalid(format!("地图 {} 的背景瓦片清单无效", map.map_id)));
            }
            continue;
        }

        if let Some(mask_name) = file
            .strip_prefix(&area_mask_prefix)
            .and_then(|value| value.strip_suffix(".png"))
        {
            let area_id = mask_name
                .parse::<u32>()
                .ok()
                .filter(|value| *value < map.area_count)
                .filter(|value| format!("{value:04}") == mask_name)
                .ok_or_else(|| invalid(format!("地图 {} 的独立地块遮罩路径无效", map.map_id)))?;
            if !area_masks.insert(area_id) {
                return Err(invalid(format!(
                    "地图 {} 重复声明独立地块遮罩 {area_id}",
                    map.map_id
                )));
            }
            continue;
        }

        let (base, target) = if let Some(base) = file.strip_suffix(".xml") {
            (base, &mut zone_xml)
        } else if let Some(base) = file.strip_suffix(".webp") {
            (base, &mut zone_webp)
        } else {
            return Err(invalid(format!("地图 {} 包含无效运行时文件", map.map_id)));
        };
        let Some(zone_page) = base.strip_prefix(&zone_prefix) else {
            return Err(invalid(format!("地图 {} 包含无效运行时文件", map.map_id)));
        };
        let Some((zone, page)) = zone_page.split_once('_') else {
            return Err(invalid(format!("地图 {} 包含无效图集文件", map.map_id)));
        };
        if zone
            .parse::<u32>()
            .ok()
            .filter(|value| (1..=maximum_zone).contains(value))
            .is_none()
            || !matches!(page, "1" | "2")
            || !target.insert(base.to_owned())
        {
            return Err(invalid(format!("地图 {} 包含无效图集文件", map.map_id)));
        }
    }

    let tile_columns = map.width.div_ceil(500);
    let tile_rows = map.height.div_ceil(500);
    let expected_backgrounds = (1..=tile_columns * tile_rows).collect::<BTreeSet<_>>();
    if map.runtime_visuals_complete() && backgrounds != expected_backgrounds {
        return Err(invalid(format!("地图 {} 的背景瓦片清单不完整", map.map_id)));
    }
    if !map.runtime_visuals_complete()
        && !backgrounds.is_empty()
        && backgrounds != expected_backgrounds
    {
        return Err(invalid(format!(
            "地图 {} 的已声明背景瓦片不完整",
            map.map_id
        )));
    }
    let mapped_area_ids = (0..map.area_count)
        .filter(|area_id| !map.unmapped_area_ids().contains(area_id))
        .collect::<BTreeSet<_>>();
    match map.runtime_visuals_mode() {
        NativePackageRuntimeVisualsModeV4::ZoneWebp => {
            if !area_masks.is_empty() {
                return Err(invalid(format!(
                    "地图 {} 的 zone-webp 模式不能声明独立地块遮罩",
                    map.map_id
                )));
            }
            if map.runtime_visuals_complete() && (zone_xml.is_empty() || zone_xml != zone_webp) {
                return Err(invalid(format!("地图 {} 的地块图集清单不完整", map.map_id)));
            }
            if !map.runtime_visuals_complete() && !zone_xml.is_empty() && zone_xml != zone_webp {
                return Err(invalid(format!(
                    "地图 {} 的已声明地块图集未成对",
                    map.map_id
                )));
            }
        }
        NativePackageRuntimeVisualsModeV4::AreaPng => {
            if !zone_xml.is_empty() || !zone_webp.is_empty() {
                return Err(invalid(format!(
                    "地图 {} 的 area-png 模式不能混入 zone 图集",
                    map.map_id
                )));
            }
            if area_masks != mapped_area_ids {
                return Err(invalid(format!(
                    "地图 {} 的独立地块遮罩与已映射地块集合不一致",
                    map.map_id
                )));
            }
        }
    }
    Ok(())
}

fn unique_ids(values: &[u32], label: &str) -> Result<BTreeSet<u32>, CommandError> {
    let ids = values.iter().copied().collect::<BTreeSet<_>>();
    if ids.len() != values.len() || values.iter().any(|id| *id > MAX_MAP_ID) {
        return Err(invalid(format!("{label} 无效或包含重复项")));
    }
    Ok(ids)
}

fn require_exact_files(
    actual: &[String],
    expected: &[String],
    label: &str,
) -> Result<(), CommandError> {
    let actual_set = actual.iter().cloned().collect::<BTreeSet<_>>();
    let expected_set = expected.iter().cloned().collect::<BTreeSet<_>>();
    if actual_set.len() != actual.len() || actual_set != expected_set {
        return Err(invalid(format!("{label}清单不完整或包含重复项")));
    }
    Ok(())
}

fn require_files_with_optional(
    actual: &[String],
    required: &[String],
    optional: &[String],
    label: &str,
) -> Result<(), CommandError> {
    let actual_set = actual.iter().cloned().collect::<BTreeSet<_>>();
    let required_set = required.iter().cloned().collect::<BTreeSet<_>>();
    let allowed_set = required
        .iter()
        .chain(optional)
        .cloned()
        .collect::<BTreeSet<_>>();
    if actual_set.len() != actual.len()
        || !required_set.is_subset(&actual_set)
        || !actual_set.is_subset(&allowed_set)
    {
        return Err(invalid(format!("{label}清单不完整、包含重复项或未知文件")));
    }
    Ok(())
}

pub(crate) fn validate_archive_path(path: &str) -> Result<(), CommandError> {
    if path.is_empty()
        || path.contains('\\')
        || path.contains('\0')
        || path.starts_with('/')
        || path.as_bytes().get(1) == Some(&b':')
        || path
            .split('/')
            .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
    {
        return Err(invalid(format!("地图包包含非法路径 {path}")));
    }
    Ok(())
}

pub(crate) fn validate_archive_directory_path(path: &str) -> Result<(), CommandError> {
    let directory = path
        .strip_suffix('/')
        .ok_or_else(|| invalid(format!("地图包包含非法目录路径 {path}")))?;
    validate_archive_path(directory)
}

fn declared_archive_files(manifest: &NativePackageManifestV3) -> BTreeSet<String> {
    let mut files = BTreeSet::from(["manifest.json".to_owned(), "maplist.xml".to_owned()]);
    for map in &manifest.maps {
        files.extend(map.files.native.iter().cloned());
        files.extend(map.files.runtime.iter().cloned());
        files.extend(map.files.metadata.iter().cloned());
        files.extend(map.files.editor_assets.iter().cloned());
        files.extend(map.files.source.iter().cloned());
    }
    files
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE_MANIFEST", message, false)
}

fn archive_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE", message, false)
}

fn archive_limit(message: impl Into<String>) -> CommandError {
    CommandError::new("ARCHIVE_LIMIT_EXCEEDED", message, false)
}

fn checked_package_total(current: u64, added: u64, label: &str) -> Result<u64, CommandError> {
    let total = current
        .checked_add(added)
        .ok_or_else(|| archive_limit(format!("{label}计算溢出")))?;
    if total > MAX_UNCOMPRESSED_BYTES {
        return Err(archive_limit(format!("{label}超过 8 GiB")));
    }
    Ok(total)
}

fn archive_write_error(message: impl Into<String>, retryable: bool) -> CommandError {
    CommandError::new("EXPORT_FAILED", message, retryable)
}

#[cfg(test)]
mod extraction_tests {
    use super::*;
    use std::io::{Seek, SeekFrom};

    #[test]
    fn parallel_extraction_preserves_mixed_entries_and_rejects_crc_damage() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let temporary = std::env::temp_dir().join(format!("parallel-map-extraction-{}-{stamp}", std::process::id()));
        fs::create_dir(&temporary).unwrap();
        let path = temporary.join("mixed.zip");
        let mut writer = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for index in 0..40 {
            let compression = if index % 2 == 0 { zip::CompressionMethod::Stored }
                else { zip::CompressionMethod::Deflated };
            writer.start_file(format!("images/{index}.bin"), zip::write::SimpleFileOptions::default()
                .compression_method(compression)).unwrap();
            writer.write_all(&vec![index as u8; index * 127]).unwrap();
        }
        writer.finish().unwrap();
        let destination = temporary.join("extracted");
        fs::create_dir(&destination).unwrap();
        let mut archive = open_native_package_archive(&path).unwrap();
        extract_archive_entries(&path, &mut archive, &destination).unwrap();
        for index in 0..40 {
            assert_eq!(fs::read(destination.join(format!("images/{index}.bin"))).unwrap(), vec![index as u8; index * 127]);
        }
        let start = archive.by_index(2).unwrap().data_start();
        drop(archive);
        let mut file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.seek(SeekFrom::Start(start)).unwrap();
        file.write_all(&[99]).unwrap();
        drop(file);
        let damaged_destination = temporary.join("damaged");
        fs::create_dir(&damaged_destination).unwrap();
        let mut archive = open_native_package_archive(&path).unwrap();
        assert!(extract_archive_entries(&path, &mut archive, &damaged_destination).is_err());
        drop(archive);
        fs::remove_dir_all(&temporary).unwrap();
    }
}
