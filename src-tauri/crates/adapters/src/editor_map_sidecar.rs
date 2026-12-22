use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use domain::CommandError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

use crate::native_package::{
    validate_archive_path, validate_entry_type, validate_native_package_manifest_v3,
    NativePackageManifestV3, NativePackageMapManifestV3,
};

const MAX_BYTES: u64 = crate::native_package::MAX_ARCHIVE_BYTES;
const MAX_ENTRIES: usize = 10_000;
const FORMAT: &str = "wc2-editor-map-sidecar";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Header {
    format: String,
    version: u8,
    map: NativePackageMapManifestV3,
    core_sha256: BTreeMap<String, String>,
}

pub fn editor_map_sidecar_name(map_id: u32) -> String {
    format!("mapeditor{map_id}.zip")
}

pub fn inspect_editor_map_descriptor(source: &Path, map_id: u32) -> Result<Option<NativePackageMapManifestV3>, CommandError> {
    let name = editor_map_sidecar_name(map_id);
    match fs::symlink_metadata(source.join(&name)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(error.to_string())), _ => {},
    }
    let bytes = read_file(source, &name)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| invalid(error.to_string()))?;
    let mut header = archive.by_name("editor.json").map_err(|error| invalid(error.to_string()))?;
    let limit = crate::native_package::MAX_MANIFEST_BYTES as u64;
    if header.size() > limit { return Err(invalid("地图编辑元数据头过大")); }
    let mut bytes = Vec::new();
    header.by_ref().take(limit + 1).read_to_end(&mut bytes).map_err(|error| invalid(error.to_string()))?;
    if bytes.len() as u64 > limit { return Err(invalid("地图编辑元数据头过大")); }
    let header: Header = serde_json::from_slice(&bytes).map_err(|error| invalid(error.to_string()))?;
    if header.format != FORMAT || header.version != 1 || header.map.map_id != map_id { return Err(invalid("地图编辑元数据身份无效")); }
    Ok(Some(header.map))
}

pub fn encode_editor_map_name_update(root: &Path, map_id: u32, name: &str) -> Result<Option<Vec<u8>>, CommandError> {
    let path = editor_map_sidecar_name(map_id);
    match fs::symlink_metadata(root.join(&path)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(error.to_string())),
        Ok(_) => {},
    }
    let bytes = read_file(root, &path)?;
    let mut source = ZipArchive::new(Cursor::new(bytes)).map_err(|error| invalid(error.to_string()))?;
    if source.len() > MAX_ENTRIES { return Err(invalid("地图编辑元数据归档文件数量过多")); }
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut names = BTreeSet::new();
    for index in 0..source.len() {
        let mut entry = source.by_index(index).map_err(|error| invalid(error.to_string()))?;
        validate_entry_type(&entry)?;
        safe_path(entry.name())?;
        if !names.insert(entry.name().to_owned()) { return Err(invalid("地图编辑元数据归档包含重复文件")); }
        if entry.name() == "editor.json" {
            let mut bytes = Vec::new();
            let limit = crate::native_package::MAX_MANIFEST_BYTES as u64;
            entry.by_ref().take(limit + 1).read_to_end(&mut bytes).map_err(|error| invalid(error.to_string()))?;
            if bytes.len() as u64 > limit { return Err(invalid("地图编辑元数据头过大")); }
            let mut header: Header = serde_json::from_slice(&bytes).map_err(|error| invalid(error.to_string()))?;
            if header.format != FORMAT || header.version != 1 || header.map.map_id != map_id {
                return Err(invalid("地图编辑元数据身份不匹配"));
            }
            header.map.name = name.into();
            output.start_file("editor.json", SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)).map_err(|error| invalid(error.to_string()))?;
            output.write_all(&serde_json::to_vec(&header).map_err(|error| invalid(error.to_string()))?).map_err(|error| invalid(error.to_string()))?;
        } else {
            
            output.raw_copy_file(entry).map_err(|error| invalid(error.to_string()))?;
        }
    }
    if !names.contains("editor.json") { return Err(invalid("地图编辑元数据缺少 editor.json")); }
    Ok(Some(output.finish().map_err(|error| invalid(error.to_string()))?.into_inner()))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_EDITOR_MAP_SIDECAR", message, false)
}

fn safe_path(relative: &str) -> Result<(), CommandError> {
    validate_archive_path(relative)?;
    for part in relative.split('/') {
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && matches!(stem.as_bytes()[3], b'1'..=b'9'));
        if device
            || part.ends_with(['.', ' '])
            || part
                .chars()
                .any(|value| value.is_control() || "<>:\"|?*".contains(value))
        {
            return Err(invalid("地图编辑元数据包含Windows不安全路径"));
        }
    }
    Ok(())
}

fn read_file(root: &Path, relative: &str) -> Result<Vec<u8>, CommandError> {
    safe_path(relative)?;
    let mut current = root.to_path_buf();
    for component in relative.split('/') {
        current.push(component);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|error| invalid(format!("无法读取地图编辑元数据 {relative}：{error}")))?;
        #[cfg(windows)]
        let reparse = {
            use std::os::windows::fs::MetadataExt;
            metadata.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let reparse = false;
        if metadata.file_type().is_symlink() || reparse {
            return Err(invalid("地图编辑元数据不能引用链接或重解析路径"));
        }
    }
    let metadata = fs::metadata(&current).map_err(|error| invalid(error.to_string()))?;
    let limit = if relative.starts_with("mapeditor") && relative.ends_with(".zip") {
        MAX_BYTES
    } else { crate::native_package::map_entry_byte_limit(relative) };
    if !metadata.is_file() || metadata.len() > limit {
        return Err(invalid("地图编辑元数据不是普通文件或超过对应资源容量"));
    }
    let mut bytes = Vec::new();
    fs::File::open(current)
        .map_err(|error| invalid(error.to_string()))?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| invalid(error.to_string()))?;
    if bytes.len() as u64 > limit {
        return Err(invalid("地图编辑元数据读取超过对应资源容量"));
    }
    Ok(bytes)
}

fn editor_files(map: &NativePackageMapManifestV3) -> BTreeSet<String> {
    map.files
        .metadata
        .iter()
        .chain(&map.files.editor_assets)
        .chain(map.files.source.iter())
        .cloned()
        .collect()
}

fn remap_path(value: &str, source_id: u32, target_id: u32) -> String {
    if let Some(suffix) = value.strip_prefix(&format!("maps/{source_id}/")) {
        format!("maps/{target_id}/{suffix}")
    } else if value == format!("sources/map{source_id}.png") {
        format!("sources/map{target_id}.png")
    } else {
        value.to_owned()
    }
}

pub fn encode_editor_map_sidecar(
    root: &Path,
    map: &NativePackageMapManifestV3,
    target_id: u32,
) -> Result<Vec<u8>, CommandError> {
    encode_editor_map_sidecar_with_areas(root, map, target_id, None)
}

pub fn remap_editor_map_descriptor(map: &NativePackageMapManifestV3, target_id: u32) -> NativePackageMapManifestV3 {
    let source_id = map.map_id;
    let mut descriptor = map.clone();
    descriptor.map_id = target_id;
    descriptor.files.metadata = map
        .files
        .metadata
        .iter()
        .map(|path| remap_path(path, source_id, target_id))
        .collect();
    descriptor.files.editor_assets = map
        .files
        .editor_assets
        .iter()
        .map(|path| remap_path(path, source_id, target_id))
        .collect();
    descriptor.files.source = map
        .files
        .source
        .as_deref()
        .map(|path| remap_path(path, source_id, target_id));
    descriptor
}

pub fn encode_editor_map_sidecar_with_areas(
    root: &Path,
    map: &NativePackageMapManifestV3,
    target_id: u32,
    areas_json: Option<&[u8]>,
) -> Result<Vec<u8>, CommandError> {
    let source_id = map.map_id;
    let descriptor = remap_editor_map_descriptor(map, target_id);
    let mut core_sha256 = BTreeMap::new();
    for (prefix, suffix) in [("area", ".bin"), ("adjion", ".bin"), ("areamark", ".raw")] {
        let bytes = read_file(root, &format!("{prefix}{source_id}{suffix}"))?;
        let bytes = if prefix == "adjion" {
            crate::canonicalize_native_adjacency_padding(bytes, map.area_count)?
        } else {
            bytes
        };
        core_sha256.insert(
            format!("{prefix}{target_id}{suffix}"),
            format!("{:x}", Sha256::digest(&bytes)),
        );
    }
    let header = Header {
        format: FORMAT.into(),
        version: 1,
        map: descriptor,
        core_sha256,
    };
    if editor_files(map).len() + 1 > MAX_ENTRIES {
        return Err(invalid("地图编辑元数据归档文件数量过多"));
    }
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).compression_level(Some(1));
    archive
        .start_file("editor.json", options)
        .map_err(|error| invalid(error.to_string()))?;
    let header_bytes = serde_json::to_vec(&header).map_err(|error| invalid(error.to_string()))?;
    archive
        .write_all(&header_bytes)
        .map_err(|error| invalid(error.to_string()))?;
    let mut total = header_bytes.len() as u64;
    for relative in editor_files(map) {
        let mut bytes = if relative == format!("maps/{source_id}/areas.json") {
            match areas_json { Some(bytes) => bytes.to_vec(), None => read_file(root, &relative)? }
        } else { read_file(root, &relative)? };
        if source_id != target_id && relative == format!("maps/{source_id}/annotation-assets.json")
        {
            let mut assets: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|error| invalid(error.to_string()))?;
            for asset in assets
                .as_array_mut()
                .ok_or_else(|| invalid("标注资源必须为数组"))?
            {
                let file = asset
                    .get("file")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| invalid("标注资源缺少文件路径"))?;
                asset["file"] = remap_path(file, source_id, target_id).into();
            }
            bytes = serde_json::to_vec(&assets).map_err(|error| invalid(error.to_string()))?;
        }
        if source_id != target_id && relative == format!("maps/{source_id}/roundtrip.json") {
            let mut trace: domain::MapRoundtrip = serde_json::from_slice(&bytes).map_err(|error| invalid(error.to_string()))?;
            trace.map_id = target_id;
            bytes = serde_json::to_vec(&trace).map_err(|error| invalid(error.to_string()))?;
        }
        total += bytes.len() as u64;
        if total > MAX_BYTES {
            return Err(invalid("地图编辑元数据和素材合计超过2GiB，不能无损部署"));
        }
        archive
            .start_file(remap_path(&relative, source_id, target_id), if Path::new(&relative).extension()
                .and_then(|extension| extension.to_str()).is_some_and(|extension|
                    matches!(extension, "wc2map" | "zip" | "png" | "webp" | "jpg" | "jpeg")) {
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
            } else { options })
            .map_err(|error| invalid(error.to_string()))?;
        archive
            .write_all(&bytes)
            .map_err(|error| invalid(error.to_string()))?;
    }
    let bytes = archive
        .finish()
        .map_err(|error| invalid(error.to_string()))?
        .into_inner();
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("地图编辑元数据归档超过2GiB"));
    }
    Ok(bytes)
}

pub fn restore_editor_map_sidecar(
    source: &Path,
    destination: &Path,
    runtime: &NativePackageMapManifestV3,
    source_adjacency: &str,
) -> Result<Option<NativePackageMapManifestV3>, CommandError> {
    let name = editor_map_sidecar_name(runtime.map_id);
    match fs::symlink_metadata(source.join(&name)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(error.to_string())),
        Ok(_) => {}
    }
    let bytes = read_file(source, &name)?;
    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|error| invalid(error.to_string()))?;
    if archive.len() > MAX_ENTRIES {
        return Err(invalid("地图编辑元数据归档文件数量过多"));
    }
    let mut files = BTreeMap::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| invalid(error.to_string()))?;
        validate_entry_type(&entry)?;
        safe_path(entry.name())?;
        total = total
            .checked_add(entry.size())
            .ok_or_else(|| invalid("元数据归档大小溢出"))?;
        if total > MAX_BYTES {
            return Err(invalid("地图编辑元数据归档解压超过2GiB"));
        }
        let name = entry.name().to_owned();
        let limit = if name == "editor.json" { crate::native_package::MAX_MANIFEST_BYTES as u64 }
            else { crate::native_package::map_entry_byte_limit(&name) };
        if entry.size() > limit { return Err(invalid("地图编辑元数据条目超过对应资源容量")); }
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| invalid(error.to_string()))?;
        if bytes.len() as u64 != entry.size() || files.insert(name, bytes).is_some() {
            return Err(invalid("地图编辑元数据归档重复或长度不匹配"));
        }
    }
    let header: Header = serde_json::from_slice(
        &files
            .remove("editor.json")
            .ok_or_else(|| invalid("缺少editor.json"))?,
    )
    .map_err(|error| invalid(error.to_string()))?;
    if header.format != FORMAT
        || header.version != 1
        || header.map.map_id != runtime.map_id
        || header.map.width != runtime.width
        || header.map.height != runtime.height
        || header.map.grid_size != runtime.grid_size
        || header.map.area_count != runtime.area_count
    {
        return Err(invalid("地图编辑元数据的版本、编号或几何与运行文件不一致"));
    }
    let expected_core: BTreeSet<_> = [
        format!("area{}.bin", runtime.map_id),
        format!("adjion{}.bin", runtime.map_id),
        format!("areamark{}.raw", runtime.map_id),
    ]
    .into_iter()
    .collect();
    if header.core_sha256.keys().cloned().collect::<BTreeSet<_>>() != expected_core {
        return Err(invalid("地图编辑元数据的几何摘要清单不完整"));
    }
    for (relative, expected) in &header.core_sha256 {
        let bytes = read_file(destination, relative)?;
        if relative == &format!("adjion{}.bin", runtime.map_id) {
            let normalized = crate::canonicalize_native_adjacency_padding(bytes.clone(), runtime.area_count)?;
            if format!("{:x}", Sha256::digest(&normalized)) == *expected
                || format!("{:x}", Sha256::digest(&bytes)) == *expected {
                continue;
            }
            
            
            let original = read_file(source, source_adjacency)?;
            if format!("{:x}", Sha256::digest(&original)) == *expected
                && crate::canonicalize_native_adjacency_padding(original, runtime.area_count)? == normalized {
                continue;
            }
        } else if format!("{:x}", Sha256::digest(&bytes)) == *expected {
            continue;
        }
        return Err(invalid(format!(
            "地图运行几何在元数据保存后改变（{relative}），禁止覆盖为旧编辑值"
        )));
    }
    if files.keys().cloned().collect::<BTreeSet<_>>() != editor_files(&header.map) {
        return Err(invalid("地图编辑元数据归档库存不完整或含有未声明文件"));
    }
    let mut restored = header.map;
    restored.files.native = runtime.files.native.clone();
    restored.files.runtime = runtime.files.runtime.clone();
    
    if let Some(compatibility) = restored.compatibility.as_mut() {
        compatibility.runtime_visuals_mode = runtime.compatibility.as_ref()
            .and_then(|value| value.runtime_visuals_mode);
        compatibility.runtime_visuals_complete = runtime.runtime_visuals_complete();
    } else {
        restored.compatibility = runtime.compatibility.clone();
        
        if let Some(compatibility) = restored.compatibility.as_mut() {
            compatibility.directed_adjacency = false;
        }
    }
    validate_native_package_manifest_v3(&NativePackageManifestV3 {
        format: "wc2-map-package".into(),
        version: 4,
        created_at: "1970-01-01T00:00:00.000Z".into(),
        map_ids: vec![restored.map_id],
        content_scope: "map-only".into(),
        map_core_complete: true,
        runtime_textures: "remake-webp-fallback".into(),
        tiled_export: true,
        maps: vec![restored.clone()],
    })?;
    for (relative, bytes) in files {
        let target = destination.join(&relative);
        fs::create_dir_all(
            target
                .parent()
                .ok_or_else(|| invalid("元数据路径缺少父目录"))?,
        )
        .map_err(|error| invalid(error.to_string()))?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)
            .map_err(|error| invalid(error.to_string()))?;
        file.write_all(&bytes)
            .map_err(|error| invalid(error.to_string()))?;
    }
    Ok(Some(restored))
}
