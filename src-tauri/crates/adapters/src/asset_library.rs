use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, Write},
    path::{Component, Path, PathBuf},
};

use domain::{
    AssetLibraryKind, AssetLibraryMutation, AssetLibraryTrimMetadata,
    CanonicalAssetLibraryGroup,
    CanonicalAssetLibraryItem, CanonicalAssetLibraryProject, CommandError,
};
use image::{ImageFormat, ImageReader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::inspect_mp3;

pub const ASSET_LIBRARY_DIRECTORY: &str = "conquering_editor_library";
pub const ASSET_LIBRARY_MANIFEST: &str = "conquering_editor_library/library.json";
pub const ASSET_LIBRARY_FILES_DIRECTORY: &str = "conquering_editor_library/files";
pub const ASSET_LIBRARY_PROTOCOL: &str = "conquering-editor-asset-library-v1";
pub const MAX_ASSET_LIBRARY_ITEM_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_ASSET_LIBRARY_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_ASSET_LIBRARY_ITEMS: usize = 2_048;
pub const MAX_ASSET_LIBRARY_BATCH: usize = 256;

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_GROUPS: usize = 128;
const MAX_NAME_CHARS: usize = 128;
const MAX_IMAGE_DIMENSION: u32 = 32_768;
const MAX_IMAGE_PIXELS: u64 = 268_435_456;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetLibraryFileContract {
    pub relative_path: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetLibraryInspection {
    pub files: BTreeMap<String, AssetLibraryFileContract>,
    pub project: CanonicalAssetLibraryProject,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetLibraryStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AssetLibraryManifest {
    protocol: String,
    #[serde(default)]
    groups: Vec<CanonicalAssetLibraryGroup>,
    #[serde(default)]
    items: Vec<CanonicalAssetLibraryItem>,
}

#[derive(Debug)]
struct ExternalAsset {
    bytes: Vec<u8>,
    name: String,
    extension: String,
    mime_type: String,
    byte_length: u64,
    sha256: String,
    width: Option<u32>,
    height: Option<u32>,
    duration_ms: Option<u64>,
    frame_count: Option<u64>,
}

#[derive(Debug)]
struct TrimmedAudio {
    bytes: Vec<u8>,
    actual_start_micros: u64,
    actual_end_micros: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WavInspection {
    pub(crate) duration_ms: u64,
    byte_rate: u64,
    pub(crate) block_align: usize,
    data_chunk_start: usize,
    data_start: usize,
    pub(crate) data_length: usize,
    data_padded_end: usize,
}

pub fn inspect_asset_library(
    assets_root: &Path,
) -> Result<AssetLibraryInspection, CommandError> {
    let root = canonical_directory(assets_root, "素材库 assets 根目录")?;
    let library = root.join(ASSET_LIBRARY_DIRECTORY);
    if !library.exists() {
        return Ok(empty_inspection());
    }
    ensure_regular_directory(&library, "素材库目录必须是非符号链接普通目录")?;
    inspect_library_directory(&root, &library)
}

pub fn read_asset_library_state_files(
    assets_root: &Path,
    expected: &AssetLibraryInspection,
) -> Result<Vec<AssetLibraryStateFile>, CommandError> {
    let actual = inspect_asset_library(assets_root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "素材库磁盘内容与请求所基于的冻结库存不一致",
        ));
    }
    let root = canonical_directory(assets_root, "素材库工作副本根目录")?;
    let mut states = Vec::with_capacity(actual.files.len());
    for contract in actual.files.values() {
        let bytes = read_verified_contract(&root, contract)?;
        states.push(AssetLibraryStateFile {
            relative_path: contract.relative_path.clone(),
            bytes,
        });
    }
    Ok(states)
}

pub fn render_asset_library_image_preview(
    assets_root: &Path,
    expected: &AssetLibraryInspection,
    asset_id: &str,
) -> Result<Vec<u8>, CommandError> {
    validate_identifier(asset_id, "assetId")?;
    let item = expected.project.items.iter().find(|item| item.id == asset_id)
        .ok_or_else(|| CommandError::new("ASSET_LIBRARY_ITEM_NOT_FOUND", "素材不存在或已被删除", false).field("assetId"))?;
    if item.kind != AssetLibraryKind::Image {
        return Err(CommandError::new("MANAGED_RESOURCE_PREVIEW_UNAVAILABLE", "该素材不是图片", false));
    }
    let (Some(width), Some(height)) = (item.width, item.height) else {
        return Err(working_copy_error("冻结图片缺少尺寸信息"));
    };
    crate::managed_image_preview::render_frozen_image_preview(
        crate::managed_image_preview::FrozenImagePreviewSource {
            root: assets_root,
            relative_path: &item.path,
            expected_byte_length: item.byte_length,
            expected_sha256: &item.sha256,
            expected_width: width,
            expected_height: height,
            maximum_input_bytes: MAX_ASSET_LIBRARY_ITEM_BYTES,
            label: &item.name,
        },
    )
}

pub fn read_frozen_asset_library_item(
    assets_root: &Path,
    expected: &AssetLibraryInspection,
    asset_id: &str,
) -> Result<(CanonicalAssetLibraryItem, Vec<u8>), CommandError> {
    validate_identifier(asset_id, "assetId")?;
    let item = expected.project.items.iter().find(|item| item.id == asset_id)
        .ok_or_else(|| CommandError::new("ASSET_LIBRARY_ITEM_NOT_FOUND", "素材不存在或已被删除", false).field("assetId"))?;
    let bytes = crate::managed_image_preview::load_frozen_file(&crate::managed_image_preview::FrozenFileSource {
        root: assets_root,
        relative_path: &item.path,
        expected_byte_length: item.byte_length,
        expected_sha256: &item.sha256,
        maximum_input_bytes: MAX_ASSET_LIBRARY_ITEM_BYTES,
        label: &item.name,
    })?;
    Ok((item.clone(), bytes))
}

pub fn read_verified_asset_library_item(
    assets_root: &Path,
    expected: &AssetLibraryInspection,
    asset_id: &str,
) -> Result<(CanonicalAssetLibraryItem, Vec<u8>), CommandError> {
    validate_identifier(asset_id, "assetId")?;
    let actual = inspect_asset_library(assets_root)?;
    if &actual != expected {
        return Err(working_copy_error(
            "素材库磁盘内容与预览或导出请求所基于的冻结库存不一致",
        ));
    }
    let item = actual
        .project
        .items
        .iter()
        .find(|item| item.id == asset_id)
        .cloned()
        .ok_or_else(|| {
            CommandError::new("ASSET_LIBRARY_ITEM_NOT_FOUND", "素材不存在或已被删除", false)
                .field("assetId")
        })?;
    let contract = actual.files.get(&item.path).ok_or_else(|| {
        working_copy_error(format!("素材 {} 的文件合同缺失", item.id))
    })?;
    let root = canonical_directory(assets_root, "素材库工作副本根目录")?;
    Ok((item, read_verified_contract(&root, contract)?))
}

pub fn mutate_asset_library(
    assets_root: &Path,
    mutation: &AssetLibraryMutation,
) -> Result<AssetLibraryInspection, CommandError> {
    let root = canonical_directory(assets_root, "素材库派生工作副本根目录")?;
    let before = inspect_asset_library(&root)?;
    let mut project = before.project.clone();

    match mutation {
        AssetLibraryMutation::ImportFiles {
            source_paths,
            kind,
            group_id,
        } => import_files(&root, &mut project, source_paths, *kind, group_id.as_deref())?,
        AssetLibraryMutation::RenameAsset { asset_id, name } => {
            validate_identifier(asset_id, "assetId")?;
            let requested = validate_name(name, "name")?;
            let unique = unique_asset_name(&project, &requested, Some(asset_id));
            let item = project
                .items
                .iter_mut()
                .find(|item| item.id == *asset_id)
                .ok_or_else(|| asset_not_found(asset_id))?;
            item.name = unique;
        }
        AssetLibraryMutation::MoveAsset { asset_id, group_id } => {
            validate_identifier(asset_id, "assetId")?;
            validate_group_reference(&project, group_id.as_deref())?;
            let item = project
                .items
                .iter_mut()
                .find(|item| item.id == *asset_id)
                .ok_or_else(|| asset_not_found(asset_id))?;
            item.group_id = group_id.clone();
        }
        AssetLibraryMutation::TrimMusic {
            asset_id,
            start_ms,
            end_ms,
            name,
        } => trim_music(
            &root,
            &mut project,
            asset_id,
            *start_ms,
            *end_ms,
            name,
        )?,
        AssetLibraryMutation::RemoveAssets { asset_ids } => {
            remove_assets(&root, &mut project, asset_ids)?;
        }
        AssetLibraryMutation::CreateGroup { name } => {
            if project.groups.len() >= MAX_GROUPS {
                return Err(invalid_library("素材分组数量超过 128 个安全上限"));
            }
            let requested = validate_name(name, "name")?;
            let name = unique_group_name(&project, &requested, None);
            let id = next_group_id(&project, &name);
            let order = project
                .groups
                .iter()
                .map(|group| group.order)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            project.groups.push(CanonicalAssetLibraryGroup { id, name, order });
        }
        AssetLibraryMutation::RenameGroup { group_id, name } => {
            validate_identifier(group_id, "groupId")?;
            let requested = validate_name(name, "name")?;
            let unique = unique_group_name(&project, &requested, Some(group_id));
            let group = project
                .groups
                .iter_mut()
                .find(|group| group.id == *group_id)
                .ok_or_else(|| group_not_found(group_id))?;
            group.name = unique;
        }
        AssetLibraryMutation::RemoveGroup {
            group_id,
            move_assets_to,
        } => remove_group(&mut project, group_id, move_assets_to.as_deref())?,
        AssetLibraryMutation::MergeDirectory { source_path } => {
            merge_directory(&root, &mut project, Path::new(source_path))?
        }
    }

    project.initialized = true;
    normalize_project(&mut project)?;
    write_manifest(&root, &project)?;
    let after = inspect_asset_library(&root)?;
    if after.project != project {
        return Err(working_copy_error(
            "素材库派生工作副本与声明式变更结果不一致",
        ));
    }
    Ok(after)
}

pub fn migrate_asset_library_contents(
    target_root: &Path,
    source_root: &Path,
    expected: &AssetLibraryInspection,
    origin: &str,
    consumed: &mut BTreeSet<String>,
) -> Result<AssetLibraryInspection, CommandError> {
    let source = inspect_asset_library(source_root)?;
    if &source != expected {
        return Err(working_copy_error("迁移期间旧素材库发生变化，原件已保留"));
    }
    let mut project = inspect_asset_library(target_root)?.project;
    let mut groups = BTreeMap::new();
    for group in &source.project.groups {
        let receipt = format!("group:{origin}:{}", group.id);
        let existing = project.groups.iter().find(|entry| name_key(&entry.name) == name_key(&group.name));
        let id = if let Some(existing) = existing { Some(existing.id.clone()) }
        else if !consumed.contains(&receipt) {
            if project.groups.len() >= MAX_GROUPS { return Err(invalid_library("迁移后素材分组超过安全上限，旧库已保留")); }
            let id = next_group_id(&project, &group.name);
            let order = project.groups.iter().map(|entry| entry.order).max().unwrap_or(0).saturating_add(1);
            project.groups.push(CanonicalAssetLibraryGroup { id: id.clone(), name: group.name.clone(), order });
            Some(id)
        } else { None };
        groups.insert(group.id.clone(), id);
        consumed.insert(receipt);
    }
    fs::create_dir_all(target_root.join(ASSET_LIBRARY_FILES_DIRECTORY))
        .map_err(|error| working_copy_error(format!("无法创建全局素材文件目录：{error}")))?;
    for source_item in &source.project.items {
        
        let receipt = format!("media:{:?}:{}", source_item.kind, source_item.sha256);
        if consumed.contains(&receipt) { continue; }
        if !project.items.iter().any(|item| item.sha256 == source_item.sha256 && item.kind == source_item.kind) {
            if project.items.len() >= MAX_ASSET_LIBRARY_ITEMS { return Err(invalid_library("迁移后素材数量超过安全上限，旧库已保留")); }
            let total = checked_total(project.total_bytes, source_item.byte_length)?;
            let (_, bytes) = read_verified_asset_library_item(source_root, &source, &source_item.id)?;
            let id = next_asset_id(&project, &source_item.sha256);
            let extension = extension_for_path(Path::new(&source_item.path))?;
            let path = format!("{ASSET_LIBRARY_FILES_DIRECTORY}/{id}.{extension}");
            write_new_asset(&target_root.join(&path), &bytes)
                .map_err(|error| working_copy_error(format!("无法迁移素材：{error}")))?;
            let mut item = source_item.clone();
            item.id = id;
            item.path = path;
            item.name = unique_asset_name(&project, &item.name, None);
            item.group_id = item.group_id.as_ref().and_then(|id| groups.get(id)).cloned().flatten();
            project.items.push(item);
            project.total_bytes = total;
        }
        consumed.insert(receipt);
    }
    project.initialized = true;
    normalize_project(&mut project)?;
    write_manifest(target_root, &project)?;
    let result = inspect_asset_library(target_root)?;
    if result.project != project { return Err(working_copy_error("全局素材迁移回读不一致，旧库已保留")); }
    Ok(result)
}

fn inspect_library_directory(
    assets_root: &Path,
    library: &Path,
) -> Result<AssetLibraryInspection, CommandError> {
    let manifest_path = library.join("library.json");
    let manifest_bytes = read_regular_file(
        &manifest_path,
        MAX_MANIFEST_BYTES,
        "素材库清单必须是非符号链接普通文件",
    )?;
    let manifest = serde_json::from_slice::<AssetLibraryManifest>(&manifest_bytes)
        .map_err(|error| invalid_library(format!("素材库清单 JSON 无效：{error}")))?;
    if manifest.protocol != ASSET_LIBRARY_PROTOCOL {
        return Err(invalid_library(format!(
            "素材库协议 {} 不受支持，当前仅支持 {}",
            manifest.protocol, ASSET_LIBRARY_PROTOCOL
        )));
    }
    if manifest.groups.len() > MAX_GROUPS || manifest.items.len() > MAX_ASSET_LIBRARY_ITEMS {
        return Err(invalid_library("素材库分组或素材数量超过安全上限"));
    }

    let mut project = CanonicalAssetLibraryProject {
        initialized: true,
        groups: manifest.groups,
        items: manifest.items,
        total_bytes: 0,
    };
    validate_manifest_structure(&project)?;

    let mut files = BTreeMap::new();
    insert_contract(&mut files, ASSET_LIBRARY_MANIFEST, &manifest_bytes)?;
    let mut total_bytes = 0u64;
    for item in &project.items {
        let path = checked_library_relative_path(&item.path)?;
        let bytes = read_regular_file(
            &assets_root.join(&path),
            MAX_ASSET_LIBRARY_ITEM_BYTES,
            "素材文件必须是非符号链接普通文件",
        )?;
        let inspected = inspect_asset_bytes(&bytes, &item.name, item.kind, extension_for_path(&path)?)?;
        if inspected.mime_type != item.mime_type
            || inspected.byte_length != item.byte_length
            || inspected.sha256 != item.sha256
            || inspected.width != item.width
            || inspected.height != item.height
            || inspected.duration_ms != item.duration_ms
            || inspected.frame_count != item.frame_count
        {
            return Err(invalid_library(format!(
                "素材 {} 的清单元数据与真实文件不一致",
                item.id
            )));
        }
        total_bytes = checked_total(total_bytes, item.byte_length)?;
        insert_contract(&mut files, &item.path, &bytes)?;
    }
    project.total_bytes = total_bytes;
    validate_directory_inventory(library, &files)?;
    let fingerprint = inventory_fingerprint(&files);
    Ok(AssetLibraryInspection {
        files,
        project,
        fingerprint,
    })
}

pub fn validate_asset_library_import_request(
    project: &CanonicalAssetLibraryProject,
    source_paths: &[String],
    group_id: Option<&str>,
) -> Result<(), CommandError> {
    if source_paths.is_empty() || source_paths.len() > MAX_ASSET_LIBRARY_BATCH {
        return Err(invalid_library(
            "单次导入必须包含 1 到 256 个图片或音频文件",
        )
        .field("sourcePaths"));
    }
    validate_group_reference(project, group_id)?;
    if project.items.len().saturating_add(source_paths.len()) > MAX_ASSET_LIBRARY_ITEMS {
        return Err(invalid_library("素材总数超过 2048 个安全上限"));
    }
    Ok(())
}
fn import_files(
    root: &Path,
    project: &mut CanonicalAssetLibraryProject,
    source_paths: &[String],
    kind: AssetLibraryKind,
    group_id: Option<&str>,
) -> Result<(), CommandError> {
    validate_asset_library_import_request(project, source_paths, group_id)?;

    let mut prepared = Vec::with_capacity(source_paths.len());
    let mut pending_total = project.total_bytes;
    for source_path in source_paths {
        let external = inspect_external_asset(Path::new(source_path), kind)?;
        pending_total = checked_total(pending_total, external.byte_length)?;
        prepared.push(external);
    }

    let files_dir = root.join(ASSET_LIBRARY_FILES_DIRECTORY);
    fs::create_dir_all(&files_dir).map_err(|error| {
        working_copy_error(format!("无法创建素材库文件目录：{error}"))
    })?;
    for external in prepared {
        let id = next_asset_id(project, &external.sha256);
        let relative_path = format!(
            "{ASSET_LIBRARY_FILES_DIRECTORY}/{id}.{}",
            external.extension
        );
        let target = root.join(&relative_path);
        write_new_asset(&target, &external.bytes)
            .map_err(|error| working_copy_error(format!("无法写入素材 {id}：{error}")))?;
        let name = unique_asset_name(project, &external.name, None);
        project.items.push(CanonicalAssetLibraryItem {
            id,
            name,
            group_id: group_id.map(str::to_owned),
            kind,
            path: relative_path,
            mime_type: external.mime_type,
            byte_length: external.byte_length,
            sha256: external.sha256,
            width: external.width,
            height: external.height,
            duration_ms: external.duration_ms,
            frame_count: external.frame_count,
            trim: None,
        });
    }
    project.total_bytes = pending_total;
    Ok(())
}

fn trim_music(
    root: &Path,
    project: &mut CanonicalAssetLibraryProject,
    asset_id: &str,
    start_ms: u64,
    end_ms: u64,
    requested_name: &str,
) -> Result<(), CommandError> {
    validate_identifier(asset_id, "assetId")?;
    if project.items.len() >= MAX_ASSET_LIBRARY_ITEMS {
        return Err(invalid_library("素材总数超过 2048 个安全上限"));
    }
    let source = project
        .items
        .iter()
        .find(|item| item.id == asset_id)
        .cloned()
        .ok_or_else(|| asset_not_found(asset_id))?;
    let extension = extension_for_path(Path::new(&source.path))?.to_ascii_lowercase();
    if !matches!(source.kind, AssetLibraryKind::Sound | AssetLibraryKind::Music)
        || !matches!(
            (source.mime_type.as_str(), extension.as_str()),
            ("audio/mpeg", "mp3") | ("audio/wav", "wav")
        )
    {
        return Err(
            invalid_library("只有素材库中的 MP3 或 WAV 音频可以进行无损裁剪")
                .field("assetId"),
        );
    }
    let bytes = read_regular_file(
        &root.join(checked_library_relative_path(&source.path)?),
        MAX_ASSET_LIBRARY_ITEM_BYTES,
        "待裁剪音频必须是非符号链接普通文件",
    )?;
    if bytes.len() as u64 != source.byte_length || sha256_hex(&bytes) != source.sha256 {
        return Err(working_copy_error("待裁剪音频已偏离素材库冻结库存"));
    }
    let duration_ms = source
        .duration_ms
        .ok_or_else(|| invalid_library("待裁剪音频缺少时长元数据").field("assetId"))?;
    if start_ms >= end_ms || end_ms > duration_ms {
        return Err(invalid_library(format!(
            "裁剪区间必须满足 0 <= startMs < endMs <= {}",
            duration_ms
        ))
        .field("startMs"));
    }
    let trimmed = match extension.as_str() {
        "mp3" => trim_mp3_bytes(&bytes, &source.name, start_ms, end_ms)?,
        "wav" => trim_wav_bytes(&bytes, &source.name, start_ms, end_ms)?,
        _ => unreachable!("validated audio extension"),
    };

    let requested_name = validate_name(requested_name, "name")?;
    let name = unique_asset_name(project, &requested_name, None);
    let mut generated = inspect_asset_bytes(
        &trimmed.bytes,
        &name,
        source.kind,
        &extension,
    )?;
    let pending_total = checked_total(project.total_bytes, generated.byte_length)?;
    let id = next_asset_id(project, &generated.sha256);
    let relative_path = format!("{ASSET_LIBRARY_FILES_DIRECTORY}/{id}.{extension}");
    let files_dir = root.join(ASSET_LIBRARY_FILES_DIRECTORY);
    fs::create_dir_all(&files_dir)
        .map_err(|error| working_copy_error(format!("无法创建素材库文件目录：{error}")))?;
    write_new_asset(&root.join(&relative_path), &generated.bytes)
        .map_err(|error| working_copy_error(format!("无法写入裁剪音频 {id}：{error}")))?;
    generated.name = name;
    project.items.push(CanonicalAssetLibraryItem {
        id,
        name: generated.name,
        group_id: source.group_id,
        kind: source.kind,
        path: relative_path,
        mime_type: generated.mime_type,
        byte_length: generated.byte_length,
        sha256: generated.sha256,
        width: None,
        height: None,
        duration_ms: generated.duration_ms,
        frame_count: generated.frame_count,
        trim: Some(AssetLibraryTrimMetadata {
            source_asset_id: source.id,
            requested_start_ms: start_ms,
            requested_end_ms: end_ms,
            actual_start_micros: trimmed.actual_start_micros,
            actual_end_micros: trimmed.actual_end_micros,
        }),
    });
    project.total_bytes = pending_total;
    Ok(())
}

fn trim_mp3_bytes(
    bytes: &[u8],
    name: &str,
    start_ms: u64,
    end_ms: u64,
) -> Result<TrimmedAudio, CommandError> {
    let mp3 = inspect_mp3(bytes, name)
        .map_err(|error| invalid_library(error.message).field("assetId"))?;
    let start_target = u128::from(start_ms)
        .checked_mul(1_000_000)
        .ok_or_else(|| invalid_library("MP3 裁剪起点溢出"))?;
    let end_target = u128::from(end_ms)
        .checked_mul(1_000_000)
        .ok_or_else(|| invalid_library("MP3 裁剪终点溢出"))?;
    let mut elapsed_nanos = 0u128;
    let mut start_index = 0usize;
    let mut end_index = mp3.frames.len();
    let mut actual_start_nanos = 0u128;
    let mut actual_end_nanos = None;
    for (index, frame) in mp3.frames.iter().enumerate() {
        let duration_nanos = u128::from(frame.samples_per_frame)
            .checked_mul(1_000_000_000)
            .ok_or_else(|| invalid_library("MP3 裁剪时间轴溢出"))?
            / u128::from(frame.sample_rate);
        let next = elapsed_nanos
            .checked_add(duration_nanos)
            .ok_or_else(|| invalid_library("MP3 裁剪时间轴溢出"))?;
        if next <= start_target {
            start_index = index + 1;
            actual_start_nanos = next;
        }
        if actual_end_nanos.is_none() && next >= end_target {
            end_index = index + 1;
            actual_end_nanos = Some(next);
        }
        elapsed_nanos = next;
    }
    let actual_end_nanos = actual_end_nanos.unwrap_or(elapsed_nanos);
    if start_index >= end_index || start_index >= mp3.frames.len() {
        return Err(invalid_library("裁剪区间短于一个完整 MP3 帧").field("startMs"));
    }

    let first = mp3.frames[start_index];
    let last = mp3.frames[end_index - 1];
    let audio_end = last
        .offset
        .checked_add(last.byte_length)
        .ok_or_else(|| invalid_library("MP3 裁剪帧范围溢出"))?;
    let trailing = &bytes[mp3.audio_end..];
    let mut output = Vec::with_capacity(
        mp3.id3v2_length
            .saturating_add(audio_end.saturating_sub(first.offset))
            .saturating_add(trailing.len()),
    );
    output.extend_from_slice(&bytes[..mp3.id3v2_length]);
    output.extend_from_slice(&bytes[first.offset..audio_end]);
    output.extend_from_slice(trailing);

    Ok(TrimmedAudio {
        bytes: output,
        actual_start_micros: u64::try_from(actual_start_nanos / 1_000)
            .map_err(|_| invalid_library("MP3 裁剪实际起点超出支持范围"))?,
        actual_end_micros: u64::try_from(actual_end_nanos.div_ceil(1_000))
            .map_err(|_| invalid_library("MP3 裁剪实际终点超出支持范围"))?,
    })
}

fn trim_wav_bytes(
    bytes: &[u8],
    name: &str,
    start_ms: u64,
    end_ms: u64,
) -> Result<TrimmedAudio, CommandError> {
    let wav = inspect_wav(bytes, name)?;
    let block_align = u128::try_from(wav.block_align)
        .map_err(|_| invalid_library("WAV 块对齐长度超出支持范围"))?;
    let data_length = u128::try_from(wav.data_length)
        .map_err(|_| invalid_library("WAV 数据长度超出支持范围"))?;
    let start_unaligned = u128::from(start_ms)
        .checked_mul(u128::from(wav.byte_rate))
        .ok_or_else(|| invalid_library("WAV 裁剪起点溢出"))?
        / 1_000;
    let end_unaligned = u128::from(end_ms)
        .checked_mul(u128::from(wav.byte_rate))
        .and_then(|value| value.checked_add(999))
        .ok_or_else(|| invalid_library("WAV 裁剪终点溢出"))?
        / 1_000;
    let start_byte = (start_unaligned / block_align) * block_align;
    let end_byte = end_unaligned
        .checked_add(block_align - 1)
        .map(|value| (value / block_align) * block_align)
        .ok_or_else(|| invalid_library("WAV 裁剪终点对齐溢出"))?
        .min(data_length);
    if start_byte >= end_byte || start_byte >= data_length {
        return Err(invalid_library("裁剪区间短于一个完整 WAV 采样块").field("startMs"));
    }
    let start_byte = usize::try_from(start_byte)
        .map_err(|_| invalid_library("WAV 裁剪起点超出支持范围"))?;
    let end_byte = usize::try_from(end_byte)
        .map_err(|_| invalid_library("WAV 裁剪终点超出支持范围"))?;
    let selected_length = end_byte
        .checked_sub(start_byte)
        .ok_or_else(|| invalid_library("WAV 裁剪区间无效"))?;
    let selected_length_u32 = u32::try_from(selected_length)
        .map_err(|_| invalid_library("WAV 裁剪结果超过 RIFF 长度上限"))?;
    let selected_start = wav
        .data_start
        .checked_add(start_byte)
        .ok_or_else(|| invalid_library("WAV 裁剪数据起点溢出"))?;
    let selected_end = wav
        .data_start
        .checked_add(end_byte)
        .ok_or_else(|| invalid_library("WAV 裁剪数据终点溢出"))?;

    let mut output = Vec::with_capacity(
        bytes
            .len()
            .saturating_sub(wav.data_length)
            .saturating_add(selected_length),
    );
    output.extend_from_slice(&bytes[..wav.data_chunk_start]);
    output.extend_from_slice(b"data");
    output.extend_from_slice(&selected_length_u32.to_le_bytes());
    output.extend_from_slice(&bytes[selected_start..selected_end]);
    if selected_length & 1 != 0 {
        output.push(0);
    }
    output.extend_from_slice(&bytes[wav.data_padded_end..]);
    let riff_size = u32::try_from(output.len().saturating_sub(8))
        .map_err(|_| invalid_library("WAV 裁剪结果超过 RIFF 长度上限"))?;
    output[4..8].copy_from_slice(&riff_size.to_le_bytes());
    let sample_count = u32::try_from(selected_length / wav.block_align)
        .map_err(|_| invalid_library("WAV 裁剪采样块数量超出支持范围"))?;
    patch_wav_fact_sample_count(&mut output, sample_count)?;

    let actual_start_micros = u128::try_from(start_byte)
        .ok()
        .and_then(|value| value.checked_mul(1_000_000))
        .map(|value| value / u128::from(wav.byte_rate))
        .and_then(|value| u64::try_from(value).ok())
        .ok_or_else(|| invalid_library("WAV 裁剪实际起点超出支持范围"))?;
    let actual_end_micros = u128::try_from(end_byte)
        .ok()
        .and_then(|value| value.checked_mul(1_000_000))
        .and_then(|value| value.checked_add(u128::from(wav.byte_rate) - 1))
        .map(|value| value / u128::from(wav.byte_rate))
        .and_then(|value| u64::try_from(value).ok())
        .ok_or_else(|| invalid_library("WAV 裁剪实际终点超出支持范围"))?;

    Ok(TrimmedAudio {
        bytes: output,
        actual_start_micros,
        actual_end_micros,
    })
}

fn patch_wav_fact_sample_count(
    bytes: &mut [u8],
    sample_count: u32,
) -> Result<(), CommandError> {
    let mut offset = 12usize;
    while offset < bytes.len() {
        let header_end = offset
            .checked_add(8)
            .ok_or_else(|| invalid_library("WAV fact 区块偏移溢出"))?;
        if header_end > bytes.len() {
            return Err(invalid_library("WAV 裁剪结果包含截断区块头"));
        }
        let length = u32::from_le_bytes(bytes[offset + 4..header_end].try_into().unwrap()) as usize;
        let content_start = header_end;
        let content_end = content_start
            .checked_add(length)
            .ok_or_else(|| invalid_library("WAV fact 区块长度溢出"))?;
        let padded_end = content_end
            .checked_add(length & 1)
            .ok_or_else(|| invalid_library("WAV fact 区块对齐长度溢出"))?;
        if padded_end > bytes.len() {
            return Err(invalid_library("WAV 裁剪结果包含截断区块"));
        }
        if &bytes[offset..offset + 4] == b"fact" {
            if length < 4 {
                return Err(invalid_library("WAV fact 区块无效"));
            }
            bytes[content_start..content_start + 4]
                .copy_from_slice(&sample_count.to_le_bytes());
        }
        offset = padded_end;
    }
    Ok(())
}

fn write_new_asset(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    
    
    fs::OpenOptions::new().write(true).create_new(true).open(path)?.write_all(bytes)
}

fn remove_assets(
    root: &Path,
    project: &mut CanonicalAssetLibraryProject,
    asset_ids: &[String],
) -> Result<(), CommandError> {
    if asset_ids.is_empty() || asset_ids.len() > MAX_ASSET_LIBRARY_BATCH {
        return Err(invalid_library("单次删除必须包含 1 到 256 个素材 ID").field("assetIds"));
    }
    let ids = asset_ids.iter().cloned().collect::<BTreeSet<_>>();
    if ids.len() != asset_ids.len() {
        return Err(invalid_library("待删除素材 ID 不得重复").field("assetIds"));
    }
    for id in &ids {
        validate_identifier(id, "assetIds")?;
        if !project.items.iter().any(|item| item.id == *id) {
            return Err(asset_not_found(id));
        }
    }
    let removed = project
        .items
        .iter()
        .filter(|item| ids.contains(&item.id))
        .cloned()
        .collect::<Vec<_>>();
    for item in &removed {
        let target = root.join(checked_library_relative_path(&item.path)?);
        fs::remove_file(&target).map_err(|error| {
            working_copy_error(format!("无法删除素材 {} 的工作副本文件：{error}", item.id))
        })?;
    }
    project.items.retain(|item| !ids.contains(&item.id));
    project.total_bytes = project
        .items
        .iter()
        .try_fold(0u64, |total, item| checked_total(total, item.byte_length))?;
    Ok(())
}

fn remove_group(
    project: &mut CanonicalAssetLibraryProject,
    group_id: &str,
    move_assets_to: Option<&str>,
) -> Result<(), CommandError> {
    validate_identifier(group_id, "groupId")?;
    if !project.groups.iter().any(|group| group.id == group_id) {
        return Err(group_not_found(group_id));
    }
    if move_assets_to == Some(group_id) {
        return Err(invalid_library("删除分组时不能把素材移动回同一分组").field("moveAssetsTo"));
    }
    validate_group_reference(project, move_assets_to)?;
    for item in &mut project.items {
        if item.group_id.as_deref() == Some(group_id) {
            item.group_id = move_assets_to.map(str::to_owned);
        }
    }
    project.groups.retain(|group| group.id != group_id);
    Ok(())
}

fn merge_directory(
    target_root: &Path,
    project: &mut CanonicalAssetLibraryProject,
    source_path: &Path,
) -> Result<(), CommandError> {
    let selected = canonical_directory(source_path, "待导入素材库目录")?;
    let source_root = if selected.join(ASSET_LIBRARY_DIRECTORY).is_dir() {
        selected
    } else if selected
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == ASSET_LIBRARY_DIRECTORY)
        && selected.join("library.json").is_file()
    {
        selected
            .parent()
            .ok_or_else(|| invalid_library("待导入素材库目录缺少父目录"))?
            .to_path_buf()
    } else {
        return Err(invalid_library(
            "所选目录不包含 conquering_editor_library/library.json",
        )
        .field("sourcePath"));
    };
    if source_root == target_root {
        return Err(invalid_library("不能从当前素材库工作副本导入自身").field("sourcePath"));
    }
    let source = inspect_asset_library(&source_root)?;
    if !source.project.initialized {
        return Err(invalid_library("待导入目录中没有已初始化的素材库"));
    }
    if project.items.len().saturating_add(source.project.items.len()) > MAX_ASSET_LIBRARY_ITEMS {
        return Err(invalid_library("合并后素材总数超过 2048 个安全上限"));
    }
    if project.groups.len().saturating_add(source.project.groups.len()) > MAX_GROUPS {
        return Err(invalid_library("合并后素材分组数量超过 128 个安全上限"));
    }
    let merged_total = source
        .project
        .items
        .iter()
        .try_fold(project.total_bytes, |total, item| {
            checked_total(total, item.byte_length)
        })?;

    let mut group_map = BTreeMap::new();
    for group in &source.project.groups {
        let name = unique_group_name(project, &group.name, None);
        let id = if !project.groups.iter().any(|candidate| candidate.id == group.id) {
            group.id.clone()
        } else {
            next_group_id(project, &name)
        };
        let order = project
            .groups
            .iter()
            .map(|candidate| candidate.order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        project.groups.push(CanonicalAssetLibraryGroup {
            id: id.clone(),
            name,
            order,
        });
        group_map.insert(group.id.clone(), id);
    }

    fs::create_dir_all(target_root.join(ASSET_LIBRARY_FILES_DIRECTORY)).map_err(|error| {
        working_copy_error(format!("无法创建素材库文件目录：{error}"))
    })?;
    for source_item in &source.project.items {
        let (_, bytes) = read_verified_asset_library_item(
            &source_root,
            &source,
            &source_item.id,
        )?;
        let id = if !project.items.iter().any(|item| item.id == source_item.id) {
            source_item.id.clone()
        } else {
            next_asset_id(project, &source_item.sha256)
        };
        let extension = extension_for_path(Path::new(&source_item.path))?;
        let path = format!("{ASSET_LIBRARY_FILES_DIRECTORY}/{id}.{extension}");
        write_new_asset(&target_root.join(&path), &bytes).map_err(|error| {
            working_copy_error(format!("无法合并素材 {}：{error}", source_item.id))
        })?;
        let mut item = source_item.clone();
        item.id = id;
        item.name = unique_asset_name(project, &item.name, None);
        item.group_id = item
            .group_id
            .as_ref()
            .and_then(|group_id| group_map.get(group_id))
            .cloned();
        item.path = path;
        project.items.push(item);
    }
    project.total_bytes = merged_total;
    Ok(())
}

fn inspect_external_asset(
    path: &Path,
    expected_kind: AssetLibraryKind,
) -> Result<ExternalAsset, CommandError> {
    let canonical = fs::canonicalize(path).map_err(|error| {
        invalid_library(format!("无法读取待导入素材 {}：{error}", path.display()))
            .field("sourcePaths")
    })?;
    let metadata = fs::symlink_metadata(&canonical).map_err(|error| {
        invalid_library(format!("无法检查待导入素材 {}：{error}", canonical.display()))
    })?;
    if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
        return Err(invalid_library("待导入素材必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_ASSET_LIBRARY_ITEM_BYTES {
        return Err(invalid_library("单个素材为空或超过 128 MiB 安全上限"));
    }
    let extension = if expected_kind == AssetLibraryKind::Image {
        canonical.extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase()
    } else {
        extension_for_path(&canonical)?.to_ascii_lowercase()
    };
    let name = canonical
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| invalid_library("待导入素材文件名必须是有效 UTF-8"))?;
    let name = validate_name(name, "sourcePaths")?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid_library(format!("无法读取待导入素材：{error}")))?;
    let mut inspected = inspect_asset_bytes(&bytes, &name, expected_kind, &extension)?;
    inspected.name = name;
    Ok(inspected)
}

fn inspect_asset_bytes(
    bytes: &[u8],
    name: &str,
    expected_kind: AssetLibraryKind,
    extension: &str,
) -> Result<ExternalAsset, CommandError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_ASSET_LIBRARY_ITEM_BYTES {
        return Err(invalid_library("素材为空或超过 128 MiB 安全上限"));
    }
    let sha256 = sha256_hex(bytes);
    let byte_length = bytes.len() as u64;
    match expected_kind {
        AssetLibraryKind::Image => {
            let format = image::guess_format(bytes)
                .map_err(|error| invalid_library(format!("无法识别图片 {name}：{error}")))?;
            let (mime_type, extension) = match format {
                ImageFormat::Png => ("image/png", "png"),
                ImageFormat::Jpeg => ("image/jpeg", "jpg"),
                ImageFormat::WebP => ("image/webp", "webp"),
                _ => return Err(invalid_library("素材库图片只支持 PNG、JPEG 和 WebP")),
            };
            let (width, height) = ImageReader::new(Cursor::new(bytes))
                .with_guessed_format()
                .map_err(|error| invalid_library(format!("无法读取图片 {name}：{error}")))?
                .into_dimensions()
                .map_err(|error| invalid_library(format!("无法解析图片 {name} 尺寸：{error}")))?;
            let pixels = u64::from(width)
                .checked_mul(u64::from(height))
                .ok_or_else(|| invalid_library("图片像素数量溢出"))?;
            if width == 0
                || height == 0
                || width > MAX_IMAGE_DIMENSION
                || height > MAX_IMAGE_DIMENSION
                || pixels > MAX_IMAGE_PIXELS
            {
                return Err(invalid_library("图片尺寸或像素数量超过安全上限"));
            }
            Ok(ExternalAsset {
                bytes: bytes.to_vec(),
                name: name.into(),
                extension: extension.into(),
                mime_type: mime_type.into(),
                byte_length,
                sha256,
                width: Some(width),
                height: Some(height),
                duration_ms: None,
                frame_count: None,
            })
        }
        AssetLibraryKind::Sound | AssetLibraryKind::Music if extension == "mp3" => {
            let inspection = inspect_mp3(bytes, name)?;
            Ok(ExternalAsset {
                bytes: bytes.to_vec(),
                name: name.into(),
                extension: extension.into(),
                mime_type: "audio/mpeg".into(),
                byte_length,
                sha256,
                width: None,
                height: None,
                duration_ms: Some(inspection.duration_ms),
                frame_count: Some(inspection.frame_count),
            })
        }
        AssetLibraryKind::Sound | AssetLibraryKind::Music if extension == "wav" => {
            let wav = inspect_wav(bytes, name)?;
            Ok(ExternalAsset {
                bytes: bytes.to_vec(),
                name: name.into(),
                extension: extension.into(),
                mime_type: "audio/wav".into(),
                byte_length,
                sha256,
                width: None,
                height: None,
                duration_ms: Some(wav.duration_ms),
                frame_count: None,
            })
        }
        AssetLibraryKind::Sound | AssetLibraryKind::Music => {
            Err(invalid_library("素材库音频只支持 MP3 和 WAV"))
        }
    }
}

pub(crate) fn inspect_wav(bytes: &[u8], name: &str) -> Result<WavInspection, CommandError> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(invalid_library(format!("WAV 文件 {name} 的 RIFF/WAVE 头无效")));
    }
    let riff_size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    
    
    let legacy_terminal_padding = riff_size & 1 == 1
        && riff_size.checked_add(9) == Some(bytes.len());
    if riff_size.checked_add(8) != Some(bytes.len()) && !legacy_terminal_padding {
        return Err(invalid_library(format!("WAV 文件 {name} 的 RIFF 长度无效")));
    }
    let mut offset = 12usize;
    let mut byte_rate = None;
    let mut block_align = None;
    let mut data = None;
    while offset < bytes.len() {
        let header_end = offset
            .checked_add(8)
            .ok_or_else(|| invalid_library("WAV 区块头偏移溢出"))?;
        if header_end > bytes.len() {
            return Err(invalid_library(format!("WAV 文件 {name} 的区块头被截断")));
        }
        let id = &bytes[offset..offset + 4];
        let length = u32::from_le_bytes(bytes[offset + 4..header_end].try_into().unwrap()) as usize;
        let content_start = header_end;
        let content_end = content_start
            .checked_add(length)
            .ok_or_else(|| invalid_library("WAV 区块长度溢出"))?;
        let padded_end = content_end
            .checked_add(length & 1)
            .ok_or_else(|| invalid_library("WAV 区块对齐长度溢出"))?;
        if padded_end > bytes.len() {
            return Err(invalid_library(format!("WAV 文件 {name} 的区块被截断")));
        }
        if id == b"fmt " {
            if byte_rate.is_some() {
                return Err(invalid_library(format!("WAV 文件 {name} 包含重复 fmt 区块")));
            }
            if length < 16 {
                return Err(invalid_library(format!("WAV 文件 {name} 的 fmt 区块无效")));
            }
            let format = u16::from_le_bytes(bytes[content_start..content_start + 2].try_into().unwrap());
            let channels = u16::from_le_bytes(bytes[content_start + 2..content_start + 4].try_into().unwrap());
            let sample_rate = u32::from_le_bytes(bytes[content_start + 4..content_start + 8].try_into().unwrap());
            let rate = u32::from_le_bytes(bytes[content_start + 8..content_start + 12].try_into().unwrap());
            let align = u16::from_le_bytes(bytes[content_start + 12..content_start + 14].try_into().unwrap());
            if !matches!(format, 1 | 3)
                || channels == 0
                || channels > 8
                || sample_rate == 0
                || rate == 0
                || align == 0
                || sample_rate.checked_mul(u32::from(align)) != Some(rate)
            {
                return Err(invalid_library(format!("WAV 文件 {name} 使用了不支持的音频参数")));
            }
            byte_rate = Some(rate);
            block_align = Some(align);
        } else if id == b"data" {
            if data.is_some() {
                return Err(invalid_library(format!("WAV 文件 {name} 包含重复 data 区块")));
            }
            data = Some((offset, content_start, length, padded_end));
        } else if id == b"fact" && length < 4 {
            return Err(invalid_library(format!("WAV 文件 {name} 的 fact 区块无效")));
        }
        offset = padded_end;
    }
    let byte_rate = u64::from(byte_rate.ok_or_else(|| invalid_library("WAV 缺少 fmt 区块"))?);
    let block_align = usize::from(block_align.ok_or_else(|| invalid_library("WAV 缺少块对齐信息"))?);
    let (data_chunk_start, data_start, data_length, data_padded_end) =
        data.ok_or_else(|| invalid_library("WAV 缺少 data 区块"))?;
    if legacy_terminal_padding && (data_length & 1 != 1
        || data_start.checked_add(data_length) != riff_size.checked_add(8)
        || data_padded_end != bytes.len()) {
        return Err(invalid_library(format!("WAV 文件 {name} 的尾部填充与 RIFF 长度不一致")));
    }
    if data_length == 0 || data_length % block_align != 0 {
        return Err(invalid_library(format!("WAV 文件 {name} 的音频数据长度无效")));
    }
    let duration_ms = u64::try_from(data_length)
        .ok()
        .and_then(|length| length.checked_mul(1_000))
        .and_then(|value| value.checked_add(byte_rate - 1))
        .map(|value| value / byte_rate)
        .ok_or_else(|| invalid_library("WAV 时长溢出"))?;
    Ok(WavInspection {
        duration_ms,
        byte_rate,
        block_align,
        data_chunk_start,
        data_start,
        data_length,
        data_padded_end,
    })
}

fn write_manifest(
    root: &Path,
    project: &CanonicalAssetLibraryProject,
) -> Result<(), CommandError> {
    let manifest = AssetLibraryManifest {
        protocol: ASSET_LIBRARY_PROTOCOL.into(),
        groups: project.groups.clone(),
        items: project.items.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| working_copy_error(format!("无法编码素材库清单：{error}")))?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(invalid_library("素材库清单超过 1 MiB 安全上限"));
    }
    let path = root.join(ASSET_LIBRARY_MANIFEST);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            working_copy_error(format!("无法创建素材库目录：{error}"))
        })?;
    }
    
    
    let temporary = root.join(".conquering_editor_library_manifest.next");
    match fs::symlink_metadata(&temporary) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            fs::remove_file(&temporary).map_err(|error| {
                working_copy_error(format!("无法清理素材库临时清单：{error}"))
            })?;
        }
        Ok(_) => return Err(working_copy_error("素材库临时清单路径不是普通文件")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(working_copy_error(format!(
                "无法检查素材库临时清单：{error}"
            )))
        }
    }
    fs::write(&temporary, bytes)
        .map_err(|error| working_copy_error(format!("无法写入素材库临时清单：{error}")))?;
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            fs::remove_file(&path).map_err(|error| {
                working_copy_error(format!("无法替换素材库清单：{error}"))
            })?;
        }
        Ok(_) => return Err(working_copy_error("素材库清单路径不是普通文件")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(working_copy_error(format!("无法检查素材库清单：{error}")))
        }
    }
    fs::rename(&temporary, &path)
        .map_err(|error| working_copy_error(format!("无法提交素材库清单：{error}")))
}

fn normalize_project(project: &mut CanonicalAssetLibraryProject) -> Result<(), CommandError> {
    for (index, group) in project.groups.iter_mut().enumerate() {
        group.order = u32::try_from(index + 1)
            .map_err(|_| invalid_library("素材分组排序索引溢出"))?;
    }
    project.items.sort_by(|left, right| left.id.cmp(&right.id));
    project.total_bytes = project
        .items
        .iter()
        .try_fold(0u64, |total, item| checked_total(total, item.byte_length))?;
    validate_manifest_structure(project)
}

fn validate_manifest_structure(project: &CanonicalAssetLibraryProject) -> Result<(), CommandError> {
    let mut group_ids = BTreeSet::new();
    let mut group_names = BTreeSet::new();
    for group in &project.groups {
        validate_identifier(&group.id, "groups.id")?;
        validate_name(&group.name, "groups.name")?;
        if !group_ids.insert(group.id.clone()) || !group_names.insert(name_key(&group.name)) {
            return Err(invalid_library("素材库分组 ID 或名称重复"));
        }
    }
    let mut item_ids = BTreeSet::new();
    let mut item_names = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for item in &project.items {
        validate_identifier(&item.id, "items.id")?;
        validate_name(&item.name, "items.name")?;
        if !item_ids.insert(item.id.clone())
            || !item_names.insert(name_key(&item.name))
            || !paths.insert(checked_library_relative_path(&item.path)?)
        {
            return Err(invalid_library("素材库素材 ID、名称或路径重复"));
        }
        if item
            .group_id
            .as_ref()
            .is_some_and(|group_id| !group_ids.contains(group_id))
        {
            return Err(invalid_library(format!(
                "素材 {} 引用了不存在的分组",
                item.id
            )));
        }
        let extension = extension_for_path(Path::new(&item.path))?;
        let expected_path = format!("{ASSET_LIBRARY_FILES_DIRECTORY}/{}.{}", item.id, extension);
        if item.path != expected_path {
            return Err(invalid_library(format!(
                "素材 {} 的文件路径不符合稳定 ID 合同",
                item.id
            )));
        }
        if let Some(trim) = &item.trim {
            validate_identifier(&trim.source_asset_id, "items.trim.sourceAssetId")?;
            let requested_start = trim
                .requested_start_ms
                .checked_mul(1_000)
                .ok_or_else(|| invalid_library("素材裁剪请求起点溢出"))?;
            let requested_end = trim
                .requested_end_ms
                .checked_mul(1_000)
                .ok_or_else(|| invalid_library("素材裁剪请求终点溢出"))?;
            let actual_end_with_rounding = trim.actual_end_micros.saturating_add(999);
            if !matches!(item.kind, AssetLibraryKind::Sound | AssetLibraryKind::Music)
                || !matches!(item.mime_type.as_str(), "audio/mpeg" | "audio/wav")
                || requested_start >= requested_end
                || trim.actual_start_micros >= trim.actual_end_micros
                || trim.actual_start_micros > requested_start
                || actual_end_with_rounding < requested_end
            {
                return Err(invalid_library(format!(
                    "素材 {} 的音频裁剪来源或实际边界无效",
                    item.id
                )));
            }
        }
    }
    Ok(())
}

fn validate_directory_inventory(
    library: &Path,
    expected_files: &BTreeMap<String, AssetLibraryFileContract>,
) -> Result<(), CommandError> {
    let expected = expected_files
        .keys()
        .map(|path| {
            Path::new(path)
                .strip_prefix(ASSET_LIBRARY_DIRECTORY)
                .map(Path::to_path_buf)
                .map_err(|_| invalid_library("素材库文件路径不在受管目录内"))
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    let mut actual = BTreeSet::new();
    for entry in fs::read_dir(library)
        .map_err(|error| invalid_library(format!("无法枚举素材库目录：{error}")))?
    {
        let entry = entry.map_err(|error| invalid_library(format!("无法读取素材库目录项：{error}")))?;
        let name = entry.file_name();
        let file_type = entry
            .file_type()
            .map_err(|error| invalid_library(format!("无法检查素材库目录项：{error}")))?;
        if name == "library.json" && file_type.is_file() {
            actual.insert(PathBuf::from("library.json"));
        } else if name == "files" && file_type.is_dir() && !file_type.is_symlink() {
            for file in fs::read_dir(entry.path()).map_err(|error| {
                invalid_library(format!("无法枚举素材库文件目录：{error}"))
            })? {
                let file = file.map_err(|error| {
                    invalid_library(format!("无法读取素材库文件目录项：{error}"))
                })?;
                let file_type = file.file_type().map_err(|error| {
                    invalid_library(format!("无法检查素材库文件目录项：{error}"))
                })?;
                if !file_type.is_file() || file_type.is_symlink() {
                    return Err(invalid_library("素材库 files 目录只能包含普通文件"));
                }
                actual.insert(PathBuf::from("files").join(file.file_name()));
            }
        } else {
            return Err(invalid_library(format!(
                "素材库目录包含未登记内容：{}",
                entry.path().display()
            )));
        }
    }
    if actual != expected {
        return Err(invalid_library("素材库目录库存与清单不一致"));
    }
    Ok(())
}

fn read_verified_contract(
    root: &Path,
    contract: &AssetLibraryFileContract,
) -> Result<Vec<u8>, CommandError> {
    let bytes = read_regular_file(
        &root.join(checked_library_relative_path(&contract.relative_path)?),
        if contract.relative_path == ASSET_LIBRARY_MANIFEST {
            MAX_MANIFEST_BYTES
        } else {
            MAX_ASSET_LIBRARY_ITEM_BYTES
        },
        "素材库状态文件必须是非符号链接普通文件",
    )?;
    if bytes.len() as u64 != contract.byte_length || sha256_hex(&bytes) != contract.sha256 {
        return Err(working_copy_error(format!(
            "素材库文件 {} 的长度或 SHA-256 已变化",
            contract.relative_path
        )));
    }
    Ok(bytes)
}

fn checked_library_relative_path(value: &str) -> Result<PathBuf, CommandError> {
    let path = Path::new(value);
    if path.is_absolute()
        || value.contains('\\')
        || path.components().any(|component| {
            !matches!(component, Component::Normal(_))
        })
        || !value.starts_with(&format!("{ASSET_LIBRARY_DIRECTORY}/"))
    {
        return Err(invalid_library(format!("素材库相对路径不安全：{value}")));
    }
    Ok(path.to_path_buf())
}

fn insert_contract(
    files: &mut BTreeMap<String, AssetLibraryFileContract>,
    relative_path: &str,
    bytes: &[u8],
) -> Result<(), CommandError> {
    checked_library_relative_path(relative_path)?;
    if files
        .insert(
            relative_path.into(),
            AssetLibraryFileContract {
                relative_path: relative_path.into(),
                sha256: sha256_hex(bytes),
                byte_length: bytes.len() as u64,
            },
        )
        .is_some()
    {
        return Err(invalid_library(format!("素材库文件路径重复：{relative_path}")));
    }
    Ok(())
}

fn inventory_fingerprint(files: &BTreeMap<String, AssetLibraryFileContract>) -> String {
    let mut digest = Sha256::new();
    digest.update(ASSET_LIBRARY_PROTOCOL.as_bytes());
    for contract in files.values() {
        digest.update([0]);
        digest.update(contract.relative_path.as_bytes());
        digest.update([0]);
        digest.update(contract.sha256.as_bytes());
        digest.update(contract.byte_length.to_le_bytes());
    }
    format!("{:x}", digest.finalize())
}

fn empty_inspection() -> AssetLibraryInspection {
    let files = BTreeMap::new();
    AssetLibraryInspection {
        fingerprint: inventory_fingerprint(&files),
        files,
        project: CanonicalAssetLibraryProject::default(),
    }
}

fn validate_group_reference(
    project: &CanonicalAssetLibraryProject,
    group_id: Option<&str>,
) -> Result<(), CommandError> {
    let Some(group_id) = group_id else {
        return Ok(());
    };
    validate_identifier(group_id, "groupId")?;
    if !project.groups.iter().any(|group| group.id == group_id) {
        return Err(group_not_found(group_id));
    }
    Ok(())
}

fn validate_identifier(value: &str, field: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 80
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(invalid_library("素材或分组 ID 格式无效").field(field));
    }
    Ok(())
}

fn validate_name(value: &str, field: &str) -> Result<String, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_NAME_CHARS
        || matches!(trimmed, "." | "..")
        || trimmed
            .chars()
            .any(|character| character.is_control() || matches!(character, '/' | '\\'))
    {
        return Err(invalid_library("名称必须为 1 到 128 个字符且不能包含路径字符").field(field));
    }
    Ok(trimmed.to_owned())
}

fn unique_asset_name(
    project: &CanonicalAssetLibraryProject,
    requested: &str,
    excluded_id: Option<&str>,
) -> String {
    unique_name(requested, |candidate| {
        project.items.iter().any(|item| {
            Some(item.id.as_str()) != excluded_id && names_equal(&item.name, candidate)
        })
    })
}

fn unique_group_name(
    project: &CanonicalAssetLibraryProject,
    requested: &str,
    excluded_id: Option<&str>,
) -> String {
    unique_name(requested, |candidate| {
        project.groups.iter().any(|group| {
            Some(group.id.as_str()) != excluded_id && names_equal(&group.name, candidate)
        })
    })
}

fn unique_name(requested: &str, exists: impl Fn(&str) -> bool) -> String {
    if !exists(requested) {
        return requested.into();
    }
    let path = Path::new(requested);
    let extension = path.extension().and_then(|value| value.to_str());
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(requested);
    for index in 2u32.. {
        let suffix = format!(" ({index})");
        let candidate = extension
            .map(|extension| format!(".{extension}"))
            .filter(|extension| suffix.chars().count() + extension.chars().count() < MAX_NAME_CHARS)
            .map_or_else(
                || {
                    let prefix = truncate_chars(
                        requested,
                        MAX_NAME_CHARS.saturating_sub(suffix.chars().count()),
                    );
                    format!("{prefix}{suffix}")
                },
                |extension| {
                    let maximum_stem = MAX_NAME_CHARS
                        .saturating_sub(suffix.chars().count() + extension.chars().count());
                    format!("{}{suffix}{extension}", truncate_chars(stem, maximum_stem))
                },
            );
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!("u32 name suffix space cannot be exhausted in a bounded library")
}

fn truncate_chars(value: &str, maximum: usize) -> String {
    value.chars().take(maximum).collect()
}

fn next_asset_id(project: &CanonicalAssetLibraryProject, sha256: &str) -> String {
    let base = format!("asset-{}", &sha256[..16]);
    unique_identifier(&base, |id| project.items.iter().any(|item| item.id == id))
}

fn next_group_id(project: &CanonicalAssetLibraryProject, name: &str) -> String {
    let hash = sha256_hex(name_key(name).as_bytes());
    let base = format!("group-{}", &hash[..12]);
    unique_identifier(&base, |id| project.groups.iter().any(|group| group.id == id))
}

fn unique_identifier(base: &str, exists: impl Fn(&str) -> bool) -> String {
    if !exists(base) {
        return base.into();
    }
    for index in 2u32.. {
        let candidate = format!("{base}-{index}");
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!("u32 identifier suffix space cannot be exhausted in a bounded library")
}

fn extension_for_path(path: &Path) -> Result<&str, CommandError> {
    path.extension()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid_library("素材文件缺少有效扩展名"))
}

fn names_equal(left: &str, right: &str) -> bool {
    name_key(left) == name_key(right)
}

fn name_key(value: &str) -> String {
    value.to_lowercase()
}

fn checked_total(total: u64, addition: u64) -> Result<u64, CommandError> {
    total
        .checked_add(addition)
        .filter(|total| *total <= MAX_ASSET_LIBRARY_TOTAL_BYTES)
        .ok_or_else(|| invalid_library("素材库总大小超过 2 GiB 安全上限"))
}

fn read_regular_file(path: &Path, max_bytes: u64, message: &str) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid_library(format!("{message}：{error}")))?;
    if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
        return Err(invalid_library(message));
    }
    if metadata.len() == 0 || metadata.len() > max_bytes {
        return Err(invalid_library(format!("{message}，且文件为空或超过安全上限")));
    }
    fs::read(path).map_err(|error| invalid_library(format!("无法读取 {}：{error}", path.display())))
}

fn canonical_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| invalid_library(format!("无法规范化 {label}：{error}")))?;
    ensure_regular_directory(&canonical, &format!("{label} 必须是非符号链接普通目录"))?;
    Ok(canonical)
}

fn ensure_regular_directory(path: &Path, message: &str) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid_library(format!("{message}：{error}")))?;
    if !metadata.file_type().is_dir() || metadata.file_type().is_symlink() {
        return Err(invalid_library(message));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn asset_not_found(asset_id: &str) -> CommandError {
    CommandError::new(
        "ASSET_LIBRARY_ITEM_NOT_FOUND",
        format!("素材 {asset_id} 不存在或已被删除"),
        false,
    )
    .field("assetId")
}

fn group_not_found(group_id: &str) -> CommandError {
    CommandError::new(
        "ASSET_LIBRARY_GROUP_NOT_FOUND",
        format!("素材分组 {group_id} 不存在或已被删除"),
        false,
    )
    .field("groupId")
}

fn invalid_library(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_ASSET_LIBRARY", message, false)
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}
