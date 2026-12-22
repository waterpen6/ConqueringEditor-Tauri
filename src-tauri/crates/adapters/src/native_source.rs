
mod backgrounds;
mod archive_reader;
mod core;
mod geometry;
mod migration;
pub use migration::load_map_migration_source;
mod inventory;
mod metadata;
mod pkm;
mod support;
mod zones;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use domain::{
    ArtifactFileMigration, ArtifactMigrationReport, CanonicalMap, CommandError, ValidationIssue,
};
use sha2::{Digest, Sha256};

use crate::{
    canonical_map::{load_runtime_canonical_map, load_verified_native_package_working_copy},
    native_package::{
        validate_extraction_destination, validate_native_package_manifest_v3, working_copy_inventory,
        NativePackageContract, NativePackageFileInventoryV3, NativePackageManifestV3,
        NativePackageMapCompatibilityV4, NativePackageMapManifestV3,
    },
};
use self::backgrounds::{materialize_backgrounds, materialize_map_overview};
pub(crate) use self::backgrounds::{map_overview_dimensions, render_map_overview};
use self::core::{copy_core_files, CoreFileCopyContext};
use self::geometry::inspect_geometry;
use self::inventory::{
    index_area_masks, index_backgrounds, index_core_files, index_map_metadata, index_zones,
    inspect_source, inventory_prepared_root, prepare_selected_source, select_candidate_root,
    select_importable_source_entries, source_logical_path, update_source_fingerprint,
    validate_selected_inventory, visit_selected_source_entries, AreaMaskIndex, BackgroundSource,
    CoreFiles, MapMetadataIndex, PreparedSource, ZoneIndex, INPUT_DIRECTORY,
};
use self::metadata::{
    copy_map_metadata, load_source_map_list, materialize_default_annotation_assets,
    validate_source_map_metadata, write_generated_metadata, SourceMapListEntry,
};
use self::support::{invalid, verify_child_path, write_new_file};
use self::zones::{copy_zone_files, ZoneFileCopyContext};

pub use self::metadata::{encode_native_map_list_for_manifests, encode_native_map_list_update, encode_native_map_name_update, read_native_map_names};
pub(crate) use self::pkm::decode_pkm_etc1;

const REPORT_PROTOCOL: &str = "native-source-migration/v7";
const LEGACY_REPORT_PROTOCOL: &str = "native-source-migration/v2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeSourceImport {
    pub contract: NativePackageContract,
    pub report: ArtifactMigrationReport,
    pub entry_count: usize,
    pub total_uncompressed_bytes: u64,
    pub warnings: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSourceProgressPhase {
    Inspecting,
    ExtractingFile,
    NormalizingMapCore,
    ConvertingBackgrounds,
    ConvertingAreaVisuals,
    Verifying,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeSourceProgress {
    pub phase: NativeSourceProgressPhase,
    pub item: String,
    pub current: u64,
    pub total: u64,
}

pub fn extract_native_source(
    source: &Path,
    destination: &Path,
) -> Result<NativeSourceImport, CommandError> {
    extract_native_source_with_progress(source, destination, &mut |_| Ok(()))
}

pub fn extract_native_source_with_progress(
    source: &Path,
    destination: &Path,
    on_progress: &mut dyn FnMut(NativeSourceProgress) -> Result<(), CommandError>,
) -> Result<NativeSourceImport, CommandError> {
    validate_extraction_destination(destination)?;
    let destination = fs::canonicalize(destination)
        .map_err(|error| invalid(format!("无法解析 native 工作副本目录：{error}")))?;
    on_progress(NativeSourceProgress {
        phase: NativeSourceProgressPhase::Inspecting,
        item: source
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("地图资源来源")
            .to_owned(),
        current: 0,
        total: 1,
    })?;
    let inventory = inspect_source(source)?;
    let prepared = prepare_selected_source(inventory, &destination, on_progress)?;
    let mut generated_files = Vec::new();
    let mut converted_files = Vec::new();
    let mut warnings = Vec::new();
    let manifest = materialize_v3_working_copy(
        &prepared,
        &destination,
        &mut generated_files,
        &mut converted_files,
        &mut warnings,
        on_progress,
    )?;

    let input_root = destination.join(INPUT_DIRECTORY);
    verify_child_path(&destination, &input_root)?;
    fs::remove_dir_all(&input_root)
        .map_err(|error| invalid(format!("无法清理原生资源暂存目录：{error}")))?;

    on_progress(NativeSourceProgress {
        phase: NativeSourceProgressPhase::Verifying,
        item: "manifest.json".into(),
        current: 1,
        total: 1,
    })?;
    validate_native_package_manifest_v3(&manifest)?;
    let contract = NativePackageContract::from_v3(manifest.clone());
    load_verified_native_package_working_copy(&destination, &manifest)?;
    let entry_count = working_copy_inventory(&destination)?.len();

    generated_files.sort();
    generated_files.dedup();
    converted_files.sort_by(|left, right| {
        left.target_path
            .cmp(&right.target_path)
            .then(left.source_path.cmp(&right.source_path))
    });
    Ok(NativeSourceImport {
        contract,
        report: ArtifactMigrationReport {
            protocol: REPORT_PROTOCOL.into(),
            source_kind: prepared.kind.as_str().into(),
            source_root: prepared.root_label,
            source_fingerprint: prepared.source_fingerprint,
            selected_files: prepared.selected_files,
            generated_files,
            converted_files,
            ignored_file_count: prepared.ignored_file_count,
            ignored_files: prepared.ignored_files,
        },
        entry_count,
        total_uncompressed_bytes: prepared.total_bytes,
        warnings,
    })
}

pub fn native_source_matches_migration_report(
    source: &Path,
    report: &ArtifactMigrationReport,
) -> Result<bool, CommandError> {
    if !native_source_report_supports_fast_restore(report) {
        return Ok(false);
    }
    let inventory = inspect_source(source)?;
    if report.source_kind != inventory.kind.as_str() {
        return Ok(false);
    }
    let selected_root = select_candidate_root(&inventory.entries)?;
    let mut selected = select_importable_source_entries(&inventory.entries, &selected_root)?;
    selected.sort_by(|left, right| left.logical_path.cmp(&right.logical_path));
    validate_selected_inventory(&selected)?;
    let selected_files = selected
        .iter()
        .map(|entry| entry.logical_path.clone())
        .collect::<Vec<_>>();
    if selected_files != report.selected_files {
        return Ok(false);
    }

    let mut hasher = Sha256::new();
    inventory::visit_selected_source_hashes(&inventory, &selected, |entry, length, digest| {
        hasher.update((entry.logical_path.len() as u64).to_le_bytes());
        hasher.update(entry.logical_path.as_bytes());
        hasher.update(length.to_le_bytes());
        hasher.update(digest);
        Ok(())
    })?;
    Ok(format!("{:x}", hasher.finalize()) == report.source_fingerprint)
}

pub fn native_source_report_supports_fast_restore(report: &ArtifactMigrationReport) -> bool {
    report.protocol == REPORT_PROTOCOL
}

pub type NativeSourceFileChanges = BTreeMap<String, (Option<(u64, String)>, Option<(u64, String)>)>;



pub fn native_source_report_after_replacement(source: &Path, previous: &ArtifactMigrationReport,
    changes: &NativeSourceFileChanges) -> Result<Option<ArtifactMigrationReport>, CommandError> {
    if !native_source_report_supports_fast_restore(previous) { return Ok(None); }
    let inventory = inspect_source(source)?;
    if previous.source_kind != inventory.kind.as_str() { return Ok(None); }
    let root = select_candidate_root(&inventory.entries)?;
    let prefix = if root.is_empty() { String::new() } else { format!("{root}/") };
    let mut selected = select_importable_source_entries(&inventory.entries, &root)?;
    selected.sort_by(|a, b| a.logical_path.cmp(&b.logical_path));
    validate_selected_inventory(&selected)?;
    let old_paths = previous.selected_files.iter().cloned().collect::<BTreeSet<_>>();
    let mut current = BTreeMap::new();
    let mut next_hash = Sha256::new();
    inventory::visit_selected_source_hashes(&inventory, &selected, |entry, length, digest| {
        next_hash.update((entry.logical_path.len() as u64).to_le_bytes());
        next_hash.update(entry.logical_path.as_bytes());
        next_hash.update(length.to_le_bytes());
        next_hash.update(digest);
        let digest = digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        current.insert(entry.logical_path.clone(), (length, digest));
        Ok(())
    })?;
    for (path, value) in &current {
        let Some(relative) = path.strip_prefix(&prefix) else { return Ok(None); };
        if let Some((_, expected)) = changes.get(relative) {
            if expected.as_ref() != Some(value) { return Ok(None); }
        } else if !old_paths.contains(path) { return Ok(None); }
    }
    let mut old_hash = Sha256::new();
    for path in &previous.selected_files {
        let Some(relative) = path.strip_prefix(&prefix) else { return Ok(None); };
        let prior = match changes.get(relative) { Some((previous, _)) => previous.as_ref(), None => current.get(path) };
        let Some((length, digest)) = prior else { return Ok(None); };
        if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) { return Err(invalid("地图事务文件摘要无效")); }
        let mut decoded = [0u8; 32];
        for (index, byte) in decoded.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&digest[index * 2..index * 2 + 2], 16).map_err(|_| invalid("地图事务文件摘要无效"))?;
        }
        old_hash.update((path.len() as u64).to_le_bytes()); old_hash.update(path.as_bytes());
        old_hash.update(length.to_le_bytes()); old_hash.update(decoded);
    }
    if format!("{:x}", old_hash.finalize()) != previous.source_fingerprint { return Ok(None); }
    let mut report = previous.clone();
    report.source_fingerprint = format!("{:x}", next_hash.finalize());
    report.selected_files = current.into_keys().collect();
    Ok(Some(report))
}



pub fn native_source_report_after_append(
    source: &Path,
    previous: &ArtifactMigrationReport,
    previous_map_list: Option<&[u8]>,
    written_sha256: &BTreeMap<String, String>,
) -> Result<ArtifactMigrationReport, CommandError> {
    let inventory = inspect_source(source)?;
    let root = select_candidate_root(&inventory.entries)?;
    let mut selected = select_importable_source_entries(&inventory.entries, &root)?;
    selected.sort_by(|a, b| a.logical_path.cmp(&b.logical_path));
    validate_selected_inventory(&selected)?;
    let old_paths = previous.selected_files.iter().cloned().collect::<BTreeSet<_>>();
    let paths = selected.iter().map(|entry| entry.logical_path.clone()).collect::<BTreeSet<_>>();
    if !native_source_report_supports_fast_restore(previous)
        || inventory.kind.as_str() != previous.source_kind || !old_paths.is_subset(&paths) {
        return Err(invalid("追加地图后原有资源库存发生变化"));
    }
    let mut old_hash = Sha256::new();
    let mut new_hash = Sha256::new();
    visit_selected_source_entries(&inventory, &selected, |entry, bytes| {
        let relative = if root.is_empty() { entry.logical_path.as_str() }
            else { entry.logical_path.strip_prefix(&format!("{root}/")).ok_or_else(|| invalid("追加资源根目录不一致"))? };
        if let Some(expected) = written_sha256.get(relative) {
            if &format!("{:x}", Sha256::digest(bytes)) != expected {
                return Err(invalid(format!("追加地图资源 {relative} 在提交后发生变化")));
            }
        } else if !old_paths.contains(&entry.logical_path) {
            return Err(invalid(format!("追加地图后出现未声明资源 {relative}")));
        }
        if old_paths.contains(&entry.logical_path) {
            let original = if relative == "maplist.xml" {
                previous_map_list.ok_or_else(|| invalid("原地图列表快照缺失"))?
            } else { bytes };
            update_source_fingerprint(&mut old_hash, &entry.logical_path, original);
        }
        update_source_fingerprint(&mut new_hash, &entry.logical_path, bytes);
        Ok(())
    })?;
    if format!("{:x}", old_hash.finalize()) != previous.source_fingerprint {
        return Err(invalid("追加地图期间原有地图资源发生变化"));
    }
    let mut report = previous.clone();
    report.source_fingerprint = format!("{:x}", new_hash.finalize());
    report.selected_files = paths.iter().cloned().collect();
    let mut ignored = inventory.entries.iter().filter(|entry| !paths.contains(&entry.logical_path))
        .map(|entry| entry.logical_path.clone()).collect::<Vec<_>>();
    ignored.sort();
    report.ignored_file_count = ignored.len();
    ignored.truncate(128);
    report.ignored_files = ignored;
    Ok(report)
}

pub fn native_source_report_requires_overview_upgrade(report: &ArtifactMigrationReport) -> bool {
    report.protocol == LEGACY_REPORT_PROTOCOL
}

pub fn upgrade_native_source_report(report: &ArtifactMigrationReport) -> ArtifactMigrationReport {
    let mut upgraded = report.clone();
    upgraded.protocol = REPORT_PROTOCOL.into();
    let overview_targets = upgraded
        .converted_files
        .iter()
        .filter(|migration| migration.operation == "compose-minimap-overview")
        .map(|migration| migration.target_path.clone())
        .collect::<Vec<_>>();
    upgraded
        .converted_files
        .retain(|migration| migration.operation != "compose-minimap-overview");
    upgraded.generated_files.extend(overview_targets);
    upgraded.generated_files.sort();
    upgraded.generated_files.dedup();
    upgraded
}

pub fn render_native_map_overview(
    working_copy: &Path,
    map: &CanonicalMap,
) -> Result<Vec<u8>, CommandError> {
    render_map_overview(working_copy, map.map_id, map.width, map.height)
}

fn materialize_v3_working_copy(
    prepared: &PreparedSource,
    destination: &Path,
    generated_files: &mut Vec<String>,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
    on_progress: &mut dyn FnMut(NativeSourceProgress) -> Result<(), CommandError>,
) -> Result<NativePackageManifestV3, CommandError> {
    let recognized = inventory_prepared_root(&prepared.root)?;
    let core_maps = index_core_files(&recognized)?;
    let source_map_list = load_source_map_list(&prepared.root)?;
    let background_sources = index_backgrounds(&recognized)?;
    let zone_sources = index_zones(&recognized)?;
    let area_mask_sources = index_area_masks(&recognized)?;
    let map_metadata_sources = index_map_metadata(&recognized)?;
    validate_managed_map_ownership(
        &core_maps,
        &source_map_list,
        &background_sources,
        &zone_sources,
        &area_mask_sources,
        &map_metadata_sources,
        warnings,
    )?;
    let mut maps = Vec::new();

    let map_total = core_maps.len() as u64;
    for (map_index, (&map_id, core)) in core_maps.iter().enumerate() {
        let map_current = map_index as u64 + 1;
        on_progress(NativeSourceProgress {
            phase: NativeSourceProgressPhase::NormalizingMapCore,
            item: map_id.to_string(),
            current: map_current,
            total: map_total,
        })?;
        if !core.complete() {
            return Err(invalid(format!(
                "地图 {map_id} 的 area/adjion(or adjoin)/areamark 原生几何资源不完整"
            )));
        }
        let geometry = inspect_geometry(&prepared.root, map_id, core)?;
        let source_metadata = source_map_list.get(&map_id);
        validate_source_map_metadata(map_id, &geometry, source_metadata, warnings)?;
        let name = source_metadata
            .and_then(|entry| entry.name.as_deref())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| default_source_map_name(prepared, map_id));

        let core_compatibility = copy_core_files(
            CoreFileCopyContext {
                source_root: &prepared.root,
                destination,
                map_id,
                core,
                geometry: &geometry,
                prepared,
            },
            generated_files,
            converted_files,
            warnings,
        )?;
        on_progress(NativeSourceProgress {
            phase: NativeSourceProgressPhase::ConvertingBackgrounds,
            item: map_id.to_string(),
            current: map_current,
            total: map_total,
        })?;
        let (mut runtime_files, background_visuals_complete) = materialize_backgrounds(
            prepared,
            destination,
            map_id,
            &geometry,
            &background_sources,
            converted_files,
            warnings,
        )?;
        on_progress(NativeSourceProgress {
            phase: NativeSourceProgressPhase::ConvertingAreaVisuals,
            item: map_id.to_string(),
            current: map_current,
            total: map_total,
        })?;
        let (zone_files, zone_visuals_complete, runtime_visuals_mode) = match copy_zone_files(
            ZoneFileCopyContext {
                prepared,
                destination,
                map_id,
                zones: &zone_sources,
                area_masks: &area_mask_sources,
                geometry: &geometry,
            },
            converted_files,
            warnings,
        ) {
            Ok(result) => result,
            Err(error) if error.code == "NATIVE_SOURCE_IO_FAILED" => return Err(error),
            Err(error) => {
                warnings.push(ValidationIssue::warning(
                    "NATIVE_SOURCE_ATLAS_VALIDATION_FAILED",
                    format!(
                        "地图 {map_id} 的运行地块图集无法安全规范化（{}）；已降级为编辑器调色板预览并阻断运行替换",
                        error.message
                    ),
                ));
                (Vec::new(), false, None)
            }
        };
        runtime_files.extend(zone_files);
        let runtime_visuals_complete = background_visuals_complete && zone_visuals_complete;
        if let Some(metadata_file) = copy_map_metadata(
            &prepared.root,
            destination,
            map_id,
            geometry.area_count,
            &map_metadata_sources,
        )? {
            runtime_files.push(metadata_file);
        }
        runtime_files.sort();
        let has_editor_sidecar = recognized.contains_key(&crate::editor_map_sidecar::editor_map_sidecar_name(map_id));
        let mut editor_assets = if background_visuals_complete && !has_editor_sidecar {
            materialize_map_overview(destination, map_id, &geometry)?
        } else {
            Vec::new()
        };
        let annotation_assets = if has_editor_sidecar {
            Vec::new()
        } else {
            materialize_default_annotation_assets(destination, map_id)?
        };
        editor_assets.extend(annotation_assets.iter().map(|asset| asset.file.clone()));
        editor_assets.sort();
        generated_files.extend(editor_assets.iter().cloned());

        let metadata_files = vec![
            format!("maps/{map_id}/areas.json"),
            format!("maps/{map_id}/adjacency.json"),
            format!("maps/{map_id}/labels.json"),
            format!("maps/{map_id}/annotations.json"),
            format!("maps/{map_id}/annotation-assets.json"),
        ];
        let compatibility = NativePackageMapCompatibilityV4 {
            directed_adjacency: core_compatibility.directed_adjacency,
            signed_economy: core_compatibility.signed_economy,
            unmapped_area_ids: geometry.unmapped_area_ids.clone(),
            source_area_type_tokens: core_compatibility.source_area_type_tokens.clone(),
            runtime_visuals_mode,
            wrap_x: geometry.wrap_x,
            runtime_visuals_complete,
        };
        let compatibility = (compatibility.directed_adjacency
            || compatibility.signed_economy
            || !compatibility.unmapped_area_ids.is_empty()
            || !compatibility.source_area_type_tokens.is_empty()
            || compatibility.runtime_visuals_mode.is_some()
            || compatibility.wrap_x.is_some()
            || !compatibility.runtime_visuals_complete)
            .then_some(compatibility);
        let mut map_manifest = NativePackageMapManifestV3 {
            map_id,
            name: name.clone(),
            width: geometry.width,
            height: geometry.height,
            grid_size: geometry.grid_size,
            area_count: geometry.area_count,
            source_map_included: false,
            compatibility,
            files: NativePackageFileInventoryV3 {
                native: vec![
                    format!("area{map_id}.bin"),
                    format!("adjion{map_id}.bin"),
                    format!("areamark{map_id}.raw"),
                    format!("areatax{map_id}.xml"),
                ],
                runtime: runtime_files,
                metadata: metadata_files.clone(),
                editor_assets,
                source: None,
            },
        };
        if has_editor_sidecar {
            map_manifest = crate::editor_map_sidecar::restore_editor_map_sidecar(&prepared.root, destination, &map_manifest, core.adjacency_source()?)?
                .ok_or_else(|| invalid("地图编辑元数据在读取期间消失"))?;
            generated_files.extend(map_manifest.files.metadata.iter().cloned());
            generated_files.extend(map_manifest.files.editor_assets.iter().cloned());
            generated_files.extend(map_manifest.files.source.iter().cloned());
        } else {
            let mut runtime_map = load_runtime_canonical_map(destination, &map_manifest)?;
            runtime_map.annotation_assets = annotation_assets;
            write_generated_metadata(
                destination,
                &runtime_map,
                &metadata_files,
                core_compatibility.directed_adjacency,
            )?;
            generated_files.extend(metadata_files);
        }
        maps.push(map_manifest);
    }

    let maplist_path = destination.join("maplist.xml");
    let changed_ids = source_map_list.keys().copied().chain(maps.iter().map(|map| map.map_id)).collect();
    write_new_file(&maplist_path, &encode_native_map_list_update(&prepared.root, &maps, &changed_ids)?)?;
    if prepared
        .source_paths_by_basename
        .contains_key("maplist.xml")
    {
        converted_files.push(ArtifactFileMigration {
            source_path: source_logical_path(prepared, "maplist.xml"),
            target_path: "maplist.xml".into(),
            operation: "canonical-map-list".into(),
        });
    }
    generated_files.push("maplist.xml".into());
    let version = if maps.iter().any(|map| map.compatibility.is_some()) {
        4
    } else {
        3
    };
    let manifest = NativePackageManifestV3 {
        format: "wc2-map-package".into(),
        version,
        created_at: "1970-01-01T00:00:00.000Z".into(),
        map_ids: maps.iter().map(|map| map.map_id).collect(),
        content_scope: "map-only".into(),
        map_core_complete: true,
        runtime_textures: "remake-webp-fallback".into(),
        tiled_export: true,
        maps,
    };
    validate_native_package_manifest_v3(&manifest)?;
    let mut manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| invalid(format!("无法编码 native manifest.json：{error}")))?;
    manifest_bytes.push(b'\n');
    write_new_file(&destination.join("manifest.json"), &manifest_bytes)?;
    generated_files.push("manifest.json".into());
    Ok(manifest)
}

fn default_source_map_name(prepared: &PreparedSource, map_id: u32) -> String {
    let source_label = if let Some((archive, _)) = prepared.root_label.split_once("!/") {
        Path::new(archive)
            .file_stem()
            .and_then(|value| value.to_str())
    } else {
        let path = Path::new(&prepared.root_label);
        if path
            .file_name()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("assets"))
        {
            path.ancestors()
                .nth(4)
                .and_then(Path::file_name)
                .and_then(|value| value.to_str())
        } else {
            path.file_name().and_then(|value| value.to_str())
        }
    }
    .map(str::trim)
    .filter(|value| !value.is_empty())
    .unwrap_or("原生地图源");
    format!("{source_label} · 地图 {map_id}")
}

fn validate_managed_map_ownership(
    core_maps: &BTreeMap<u32, CoreFiles>,
    source_map_list: &BTreeMap<u32, SourceMapListEntry>,
    backgrounds: &BTreeMap<u32, BTreeMap<u32, BackgroundSource>>,
    zones: &ZoneIndex,
    area_masks: &AreaMaskIndex,
    map_metadata: &MapMetadataIndex,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<(), CommandError> {
    let core_map_ids = core_maps.keys().copied().collect::<BTreeSet<_>>();
    let unowned_metadata = source_map_list
        .keys()
        .copied()
        .filter(|map_id| !core_map_ids.contains(map_id))
        .collect::<Vec<_>>();
    if !unowned_metadata.is_empty() {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_UNAVAILABLE_MAPS_EXCLUDED",
            format!("来源 maplist.xml 中缺少完整核心资源的地图 {unowned_metadata:?} 未纳入导入；其余完整地图继续提取，来源文件未修改"),
        ));
    }

    let mut consumed_background_ids = BTreeSet::new();
    for map_id in &core_map_ids {
        if backgrounds.contains_key(map_id) {
            consumed_background_ids.insert(*map_id);
        } else if *map_id != 1 && backgrounds.contains_key(&1) {
            consumed_background_ids.insert(1);
        }
    }
    let unowned_backgrounds = backgrounds
        .keys()
        .copied()
        .filter(|map_id| !consumed_background_ids.contains(map_id))
        .collect::<Vec<_>>();
    if !unowned_backgrounds.is_empty() {
        return Err(invalid(format!(
            "原生资源包含不会被任何导入地图消费的背景瓦片：{unowned_backgrounds:?}"
        )));
    }

    let unowned_zones = zones
        .keys()
        .copied()
        .filter(|map_id| !core_map_ids.contains(map_id))
        .collect::<Vec<_>>();
    if !unowned_zones.is_empty() {
        return Err(invalid(format!(
            "原生资源包含没有完整核心资源的地块图集：{unowned_zones:?}"
        )));
    }
    let unowned_area_masks = area_masks
        .keys()
        .copied()
        .filter(|map_id| !core_map_ids.contains(map_id))
        .collect::<Vec<_>>();
    if !unowned_area_masks.is_empty() {
        return Err(invalid(format!(
            "原生资源包含没有完整核心资源的独立地块遮罩：{unowned_area_masks:?}"
        )));
    }
    let unowned_map_metadata = map_metadata
        .keys()
        .copied()
        .filter(|map_id| !core_map_ids.contains(map_id))
        .collect::<Vec<_>>();
    if !unowned_map_metadata.is_empty() {
        return Err(invalid(format!(
            "原生资源包含没有完整核心资源的 mapmeta 地图元数据：{unowned_map_metadata:?}"
        )));
    }
    Ok(())
}
