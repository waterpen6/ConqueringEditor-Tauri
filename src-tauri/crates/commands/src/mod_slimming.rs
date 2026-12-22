use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use domain::{
    CommandError, ModOrphanRemovalReceipt, ModOrphanResourceCandidate,
    ModOrphanResourceCategory, ModOrphanResourceScan, RemoveModOrphanResourcesRequest,
};
use sha2::{Digest, Sha256};

const MAX_SCANNED_ENTRIES: u64 = 100_000;
const MAX_SCAN_DEPTH: usize = 40;
const MAX_REFERENCE_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_REFERENCE_TOKENS: usize = 1_000_000;
const MAX_REMOVAL_FILES: usize = 20_000;

#[derive(Debug)]
struct MediaFile {
    absolute_path: PathBuf,
    relative_path: String,
    file_name: String,
    stem: String,
    byte_length: u64,
    category: ModOrphanResourceCategory,
}

#[derive(Debug, Default)]
struct ReferenceIndex {
    tokens: BTreeSet<String>,
    dynamic_patterns: BTreeSet<String>,
    file_count: u64,
}

pub(super) fn scan(root: &Path) -> Result<ModOrphanResourceScan, CommandError> {
    let project_root = canonical_project_root(root)?;
    let main_root = project_root.join("app/src/main");
    validate_real_directory(&main_root, "Android main 源目录")?;

    let mut media_files = Vec::new();
    let mut reference_files = Vec::new();
    let mut entry_count = 0u64;
    collect_project_files(
        &project_root,
        &main_root,
        0,
        &mut entry_count,
        &mut media_files,
        &mut reference_files,
    )?;
    collect_root_reference_files(&project_root, &mut reference_files)?;
    reference_files.sort();
    reference_files.dedup();
    media_files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));

    let references = build_reference_index(&reference_files)?;
    let mut candidates = Vec::new();
    let mut referenced_media_files = 0u64;
    let mut protected_dynamic_files = 0u64;

    for media in media_files.iter() {
        if is_directly_referenced(media, &references.tokens) {
            referenced_media_files = referenced_media_files.saturating_add(1);
            continue;
        }
        if is_dynamically_protected(media, &references.dynamic_patterns) {
            protected_dynamic_files = protected_dynamic_files.saturating_add(1);
            continue;
        }

        candidates.push(ModOrphanResourceCandidate {
            relative_path: media.relative_path.clone(),
            byte_length: media.byte_length,
            sha256: file_sha256(&media.absolute_path)?,
            category: media.category,
            reason: "未发现文件名、相对路径、Android 资源标识或受保护动态命名模式引用".into(),
        });
    }

    let candidate_bytes = candidates
        .iter()
        .try_fold(0u64, |total, candidate| {
            total.checked_add(candidate.byte_length).ok_or_else(|| {
                CommandError::new(
                    "ORPHAN_SCAN_SIZE_OVERFLOW",
                    "未引用资源体积累计超出支持范围",
                    false,
                )
            })
        })?;
    let scan_id = scan_identity(&project_root, &candidates);

    Ok(ModOrphanResourceScan {
        scan_id,
        candidates,
        candidate_bytes,
        scanned_media_files: media_files.len() as u64,
        referenced_media_files,
        protected_dynamic_files,
        scanned_reference_files: references.file_count,
    })
}

pub(super) fn remove(
    root: &Path,
    backup_base: &Path,
    request: &RemoveModOrphanResourcesRequest,
) -> Result<ModOrphanRemovalReceipt, CommandError> {
    if request.relative_paths.is_empty() {
        return Err(CommandError::new(
            "ORPHAN_REMOVAL_EMPTY",
            "至少需要勾选一个待清理资源",
            false,
        )
        .field("relativePaths"));
    }
    if request.relative_paths.len() > MAX_REMOVAL_FILES {
        return Err(CommandError::new(
            "ORPHAN_REMOVAL_LIMIT_EXCEEDED",
            format!("单次最多清理 {MAX_REMOVAL_FILES} 个资源"),
            false,
        )
        .field("relativePaths"));
    }

    let current = scan(root)?;
    if current.scan_id != request.scan_id {
        return Err(CommandError::new(
            "ORPHAN_SCAN_STALE",
            "工程资源或引用关系已变化，请重新扫描后再清理",
            false,
        )
        .field("scanId"));
    }

    let candidates = current
        .candidates
        .iter()
        .map(|candidate| (candidate.relative_path.as_str(), candidate))
        .collect::<BTreeMap<_, _>>();
    let selected = request
        .relative_paths
        .iter()
        .map(|relative| normalize_requested_relative_path(relative))
        .collect::<Result<BTreeSet<_>, _>>()?;
    if selected.len() != request.relative_paths.len() {
        return Err(CommandError::new(
            "ORPHAN_REMOVAL_DUPLICATE",
            "待清理资源列表包含重复路径",
            false,
        )
        .field("relativePaths"));
    }
    for relative in &selected {
        if !candidates.contains_key(relative.as_str()) {
            return Err(CommandError::new(
                "ORPHAN_REMOVAL_NOT_CANDIDATE",
                format!("资源 {relative} 不在当前未引用扫描结果中"),
                false,
            )
            .field("relativePaths"));
        }
    }

    let project_root = canonical_project_root(root)?;
    let backup_directory = create_backup_directory(backup_base, &project_root, &current.scan_id)?;
    let mut moved = Vec::<(PathBuf, PathBuf)>::new();
    let mut removed_files = Vec::with_capacity(selected.len());
    let mut removed_bytes = 0u64;

    for relative in selected {
        let candidate = candidates
            .get(relative.as_str())
            .expect("勾选路径已经过候选集合验证");
        let source = join_verified_relative(&project_root, &relative)?;
        verify_candidate_identity(&source, candidate)?;
        let destination = join_verified_relative(&backup_directory, &relative)?;
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                rollback_moves(&moved);
                io_error(
                    "ORPHAN_BACKUP_CREATE_FAILED",
                    format!("无法创建未引用资源备份目录 {}：{error}", parent.display()),
                )
            })?;
        }
        if let Err(error) = copy_verify_and_remove(&source, &destination, candidate) {
            rollback_moves(&moved);
            return Err(error);
        }
        moved.push((source, destination));
        removed_bytes = removed_bytes
            .checked_add(candidate.byte_length)
            .ok_or_else(|| {
                rollback_moves(&moved);
                CommandError::new(
                    "ORPHAN_REMOVAL_SIZE_OVERFLOW",
                    "已清理资源体积累计超出支持范围",
                    false,
                )
            })?;
        removed_files.push(relative);
    }

    Ok(ModOrphanRemovalReceipt {
        scan_id: current.scan_id,
        removed_files,
        removed_bytes,
        backup_path: backup_directory.to_string_lossy().into_owned(),
    })
}

fn collect_project_files(
    project_root: &Path,
    directory: &Path,
    depth: usize,
    entry_count: &mut u64,
    media_files: &mut Vec<MediaFile>,
    reference_files: &mut Vec<PathBuf>,
) -> Result<(), CommandError> {
    if depth > MAX_SCAN_DEPTH {
        return Err(CommandError::new(
            "ORPHAN_SCAN_DEPTH_EXCEEDED",
            format!("资源目录层级超过 {MAX_SCAN_DEPTH} 层"),
            false,
        ));
    }
    let entries = fs::read_dir(directory).map_err(|error| {
        io_error(
            "ORPHAN_SCAN_READ_FAILED",
            format!("无法读取目录 {}：{error}", directory.display()),
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            io_error("ORPHAN_SCAN_READ_FAILED", format!("读取目录项失败：{error}"))
        })?;
        *entry_count = entry_count.saturating_add(1);
        if *entry_count > MAX_SCANNED_ENTRIES {
            return Err(CommandError::new(
                "ORPHAN_SCAN_ENTRY_LIMIT_EXCEEDED",
                format!("工程文件数超过扫描上限 {MAX_SCANNED_ENTRIES}"),
                false,
            ));
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            io_error(
                "ORPHAN_SCAN_METADATA_FAILED",
                format!("无法读取 {} 的元数据：{error}", path.display()),
            )
        })?;
        if is_link_like(&metadata) {
            return Err(CommandError::new(
                "ORPHAN_SCAN_UNSAFE_LINK",
                format!("扫描范围包含符号链接或重解析点：{}", path.display()),
                false,
            ));
        }
        if metadata.is_dir() {
            collect_project_files(
                project_root,
                &path,
                depth + 1,
                entry_count,
                media_files,
                reference_files,
            )?;
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        if is_reference_file(&path) {
            if metadata.len() > MAX_REFERENCE_FILE_BYTES {
                return Err(CommandError::new(
                    "ORPHAN_SCAN_REFERENCE_TOO_LARGE",
                    format!(
                        "引用文件 {} 超过 {} MiB，无法在保守模式下证明资源未使用",
                        path.display(),
                        MAX_REFERENCE_FILE_BYTES / 1024 / 1024
                    ),
                    false,
                ));
            }
            reference_files.push(path.clone());
        }
        let Some(category) = media_category(&path) else {
            continue;
        };
        let relative = normalized_relative(project_root, &path)?;
        if !relative.starts_with("app/src/main/assets/")
            && !relative.starts_with("app/src/main/res/")
        {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| {
                CommandError::new(
                    "ORPHAN_SCAN_NON_UTF8_PATH",
                    format!("资源文件名不是有效 UTF-8：{}", path.display()),
                    false,
                )
            })?
            .to_lowercase();
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_lowercase();
        media_files.push(MediaFile {
            absolute_path: path,
            relative_path: relative,
            file_name,
            stem,
            byte_length: metadata.len(),
            category,
        });
    }
    Ok(())
}

fn collect_root_reference_files(
    project_root: &Path,
    reference_files: &mut Vec<PathBuf>,
) -> Result<(), CommandError> {
    const FILES: &[&str] = &[
        "settings.gradle",
        "settings.gradle.kts",
        "build.gradle",
        "build.gradle.kts",
        "gradle.properties",
        "app/build.gradle",
        "app/build.gradle.kts",
        "app/proguard-rules.pro",
    ];
    for relative in FILES {
        let path = project_root.join(relative);
        if !path.exists() {
            continue;
        }
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            io_error(
                "ORPHAN_SCAN_METADATA_FAILED",
                format!("无法读取 {} 的元数据：{error}", path.display()),
            )
        })?;
        if is_link_like(&metadata) || !metadata.is_file() {
            return Err(CommandError::new(
                "ORPHAN_SCAN_UNSAFE_REFERENCE",
                format!("构建引用文件不是普通文件：{}", path.display()),
                false,
            ));
        }
        if metadata.len() > MAX_REFERENCE_FILE_BYTES {
            return Err(CommandError::new(
                "ORPHAN_SCAN_REFERENCE_TOO_LARGE",
                format!("引用文件 {} 过大，无法安全扫描", path.display()),
                false,
            ));
        }
        reference_files.push(path);
    }
    Ok(())
}

fn build_reference_index(files: &[PathBuf]) -> Result<ReferenceIndex, CommandError> {
    let mut index = ReferenceIndex::default();
    for path in files {
        let bytes = fs::read(path).map_err(|error| {
            io_error(
                "ORPHAN_SCAN_REFERENCE_READ_FAILED",
                format!("无法读取引用文件 {}：{error}", path.display()),
            )
        })?;
        let text = String::from_utf8_lossy(&bytes).to_lowercase();
        collect_tokens(&text, &mut index)?;
        index.file_count = index.file_count.saturating_add(1);
    }
    Ok(index)
}

fn collect_tokens(text: &str, index: &mut ReferenceIndex) -> Result<(), CommandError> {
    let mut token = String::new();
    for character in text.chars().chain(std::iter::once(' ')) {
        if character.is_alphanumeric()
            || matches!(character, '_' | '-' | '.' | '/' | '\\' | '@' | '%' | '+')
        {
            if token.len() < 1024 {
                token.push(character);
            }
            continue;
        }
        if !token.is_empty() {
            insert_reference_token(index, &token)?;
            token.clear();
        }
    }
    Ok(())
}

fn insert_reference_token(index: &mut ReferenceIndex, raw: &str) -> Result<(), CommandError> {
    let normalized = raw
        .trim_matches(|character: char| matches!(character, '.' | '/' | '\\' | '@' | '+'))
        .replace('\\', "/");
    if normalized.is_empty() {
        return Ok(());
    }
    insert_token(index, &normalized)?;
    for part in normalized.split(['/', '.', ':', '@', '+']) {
        let part = part.trim();
        if !part.is_empty() {
            insert_token(index, part)?;
        }
    }
    if normalized.contains('%') && has_media_extension(&normalized) {
        index.dynamic_patterns.insert(normalized);
    }
    Ok(())
}

fn insert_token(index: &mut ReferenceIndex, value: &str) -> Result<(), CommandError> {
    index.tokens.insert(value.into());
    if index.tokens.len() > MAX_REFERENCE_TOKENS {
        return Err(CommandError::new(
            "ORPHAN_SCAN_TOKEN_LIMIT_EXCEEDED",
            "引用索引规模超出安全上限",
            false,
        ));
    }
    Ok(())
}

fn is_directly_referenced(media: &MediaFile, tokens: &BTreeSet<String>) -> bool {
    let asset_relative = media
        .relative_path
        .strip_prefix("app/src/main/assets/")
        .or_else(|| media.relative_path.strip_prefix("app/src/main/res/"))
        .unwrap_or(&media.relative_path)
        .to_lowercase();
    let project_relative = media.relative_path.to_lowercase();
    tokens.contains(&media.file_name)
        || tokens.contains(&asset_relative)
        || tokens.contains(&project_relative)
        || tokens.contains(&media.stem)
}

fn is_dynamically_protected(media: &MediaFile, patterns: &BTreeSet<String>) -> bool {
    if patterns
        .iter()
        .any(|pattern| dynamic_pattern_matches(pattern, &media.file_name))
    {
        return true;
    }
    let name = media.file_name.as_str();
    let stem = media.stem.as_str();
    numbered_family(name, "battle", ".mp3")
        || map_tile_family(name)
        || zone_atlas_family(name)
        || terrain_family(name)
        || four_digit_sprite(name)
        || stem.starts_with("card_custom_title_")
        || stem.starts_with("card_custom_text_")
        || stem.starts_with("flag_")
        || stem.starts_with("general_")
        || stem.starts_with("font")
}

fn dynamic_pattern_matches(pattern: &str, file_name: &str) -> bool {
    let pattern_name = pattern.rsplit('/').next().unwrap_or(pattern);
    let mut literals = Vec::new();
    let bytes = pattern_name.as_bytes();
    let mut literal_start = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            index += 1;
            continue;
        }
        literals.push(&pattern_name[literal_start..index]);
        index += 1;
        while index < bytes.len()
            && matches!(bytes[index], b'0'..=b'9' | b'.' | b'-' | b'+' | b'l' | b'h')
        {
            index += 1;
        }
        if index >= bytes.len() || !bytes[index].is_ascii_alphabetic() {
            return false;
        }
        index += 1;
        literal_start = index;
    }
    if literals.is_empty() {
        return false;
    }
    literals.push(&pattern_name[literal_start..]);
    let mut cursor = 0usize;
    for (literal_index, literal) in literals.iter().enumerate() {
        if literal.is_empty() {
            continue;
        }
        if literal_index == 0 {
            if !file_name.starts_with(literal) {
                return false;
            }
            cursor = literal.len();
            continue;
        }
        let Some(found) = file_name[cursor..].find(literal) else {
            return false;
        };
        cursor += found + literal.len();
    }
    literals.last().is_some_and(|tail| tail.is_empty() || file_name.ends_with(tail))
}

fn numbered_family(name: &str, prefix: &str, suffix: &str) -> bool {
    name.strip_prefix(prefix)
        .and_then(|value| value.strip_suffix(suffix))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
}

fn map_tile_family(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".pkm") else {
        return false;
    };
    let Some(body) = stem.strip_prefix("map") else {
        return false;
    };
    let mut parts = body.split('_');
    matches!((parts.next(), parts.next(), parts.next()), (Some(map), Some(tile), None)
        if !map.is_empty() && !tile.is_empty()
            && map.bytes().all(|byte| byte.is_ascii_digit())
            && tile.bytes().all(|byte| byte.is_ascii_digit()))
}

fn zone_atlas_family(name: &str) -> bool {
    if !name.ends_with(".webp") && !name.ends_with(".png") {
        return false;
    }
    let stem = name.rsplit_once('.').map(|(value, _)| value).unwrap_or(name);
    let Some(after_map) = stem.strip_prefix('m') else {
        return false;
    };
    let Some((map, rest)) = after_map.split_once("_zone") else {
        return false;
    };
    let mut parts = rest.split('_');
    matches!((parts.next(), parts.next(), parts.next()), (Some(zone), Some(page), None)
        if !map.is_empty() && !zone.is_empty() && !page.is_empty()
            && map.bytes().all(|byte| byte.is_ascii_digit())
            && zone.bytes().all(|byte| byte.is_ascii_digit())
            && page.bytes().all(|byte| byte.is_ascii_digit()))
}

fn terrain_family(name: &str) -> bool {
    name.strip_prefix("terrain_")
        .and_then(|value| value.strip_suffix(".png"))
        .is_some_and(|value| !value.is_empty())
}

fn four_digit_sprite(name: &str) -> bool {
    name.strip_suffix(".png").is_some_and(|stem| {
        stem.len() == 4 && stem.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn media_category(path: &Path) -> Option<ModOrphanResourceCategory> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "pkm" | "pvr" | "dds" | "bmp"
        | "gif" | "tga" => Some(ModOrphanResourceCategory::Image),
        "mp3" | "ogg" | "wav" | "m4a" | "aac" | "flac" => {
            Some(ModOrphanResourceCategory::Audio)
        }
        _ => None,
    }
}

fn has_media_extension(value: &str) -> bool {
    media_category(Path::new(value)).is_some()
}

fn is_reference_file(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "xml"
            | "json"
            | "plist"
            | "fnt"
            | "atlas"
            | "ini"
            | "txt"
            | "properties"
            | "gradle"
            | "kts"
            | "pro"
            | "cpp"
            | "cc"
            | "c"
            | "h"
            | "hpp"
            | "java"
            | "kt"
            | "aidl"
            | "srt"
    )
}

fn scan_identity(root: &Path, candidates: &[ModOrphanResourceCandidate]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"conquering-editor-mod-orphan-scan-v1\0");
    digest.update(root.to_string_lossy().as_bytes());
    digest.update([0]);
    for candidate in candidates {
        digest.update(candidate.relative_path.as_bytes());
        digest.update([0]);
        digest.update(candidate.byte_length.to_le_bytes());
        digest.update(candidate.sha256.as_bytes());
        digest.update([0]);
    }
    format!("{:x}", digest.finalize())
}

fn file_sha256(path: &Path) -> Result<String, CommandError> {
    let mut file = fs::File::open(path).map_err(|error| {
        io_error(
            "ORPHAN_SCAN_HASH_FAILED",
            format!("无法打开资源 {}：{error}", path.display()),
        )
    })?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            io_error(
                "ORPHAN_SCAN_HASH_FAILED",
                format!("无法读取资源 {}：{error}", path.display()),
            )
        })?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn verify_candidate_identity(
    path: &Path,
    candidate: &ModOrphanResourceCandidate,
) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        io_error(
            "ORPHAN_REMOVAL_SOURCE_CHANGED",
            format!("无法重新读取 {}：{error}", path.display()),
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() != candidate.byte_length {
        return Err(CommandError::new(
            "ORPHAN_REMOVAL_SOURCE_CHANGED",
            format!("资源 {} 已在清理前发生变化", candidate.relative_path),
            false,
        ));
    }
    if file_sha256(path)? != candidate.sha256 {
        return Err(CommandError::new(
            "ORPHAN_REMOVAL_SOURCE_CHANGED",
            format!("资源 {} 的内容指纹已变化", candidate.relative_path),
            false,
        ));
    }
    Ok(())
}

fn copy_verify_and_remove(
    source: &Path,
    destination: &Path,
    candidate: &ModOrphanResourceCandidate,
) -> Result<(), CommandError> {
    let result = (|| {
        let mut source_file = fs::File::open(source).map_err(|error| {
            io_error(
                "ORPHAN_BACKUP_COPY_FAILED",
                format!("无法打开待备份资源 {}：{error}", source.display()),
            )
        })?;
        let mut destination_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)
            .map_err(|error| {
                io_error(
                    "ORPHAN_BACKUP_COPY_FAILED",
                    format!("无法创建备份文件 {}：{error}", destination.display()),
                )
            })?;
        std::io::copy(&mut source_file, &mut destination_file).map_err(|error| {
            io_error(
                "ORPHAN_BACKUP_COPY_FAILED",
                format!("备份资源 {} 失败：{error}", source.display()),
            )
        })?;
        destination_file.flush().map_err(|error| {
            io_error(
                "ORPHAN_BACKUP_COPY_FAILED",
                format!("刷新备份文件 {} 失败：{error}", destination.display()),
            )
        })?;
        destination_file.sync_all().map_err(|error| {
            io_error(
                "ORPHAN_BACKUP_COPY_FAILED",
                format!("同步备份文件 {} 失败：{error}", destination.display()),
            )
        })?;
        drop(destination_file);
        if file_sha256(destination)? != candidate.sha256 {
            return Err(CommandError::new(
                "ORPHAN_BACKUP_VERIFY_FAILED",
                format!("资源 {} 的备份内容复检失败", candidate.relative_path),
                true,
            ));
        }
        fs::remove_file(source).map_err(|error| {
            io_error(
                "ORPHAN_REMOVAL_FAILED",
                format!("备份完成但无法从 Mod 移除 {}：{error}", source.display()),
            )
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(destination);
    }
    result
}

fn rollback_moves(moved: &[(PathBuf, PathBuf)]) {
    for (source, backup) in moved.iter().rev() {
        if source.exists() || !backup.is_file() {
            continue;
        }
        if let Some(parent) = source.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::copy(backup, source).is_ok() {
            let _ = fs::remove_file(backup);
        }
    }
}

fn create_backup_directory(
    backup_base: &Path,
    project_root: &Path,
    scan_id: &str,
) -> Result<PathBuf, CommandError> {
    fs::create_dir_all(backup_base).map_err(|error| {
        io_error(
            "ORPHAN_BACKUP_CREATE_FAILED",
            format!("无法创建编辑器备份根目录 {}：{error}", backup_base.display()),
        )
    })?;
    let canonical_base = backup_base.canonicalize().map_err(|error| {
        io_error(
            "ORPHAN_BACKUP_CREATE_FAILED",
            format!("无法解析编辑器备份根目录 {}：{error}", backup_base.display()),
        )
    })?;
    if canonical_base.starts_with(project_root) {
        return Err(CommandError::new(
            "ORPHAN_BACKUP_INSIDE_PROJECT",
            "未引用资源备份目录不能位于当前 Mod 工程内",
            false,
        ));
    }
    let parent = canonical_base.join("mod-orphan-backups");
    fs::create_dir_all(&parent).map_err(|error| {
        io_error(
            "ORPHAN_BACKUP_CREATE_FAILED",
            format!("无法创建未引用资源备份目录 {}：{error}", parent.display()),
        )
    })?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let scan_prefix = scan_id.get(..12).unwrap_or(scan_id);
    for suffix in 0..100u32 {
        let candidate = parent.join(format!("{timestamp}-{scan_prefix}-{suffix:02}"));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(io_error(
                    "ORPHAN_BACKUP_CREATE_FAILED",
                    format!("无法创建备份批次目录 {}：{error}", candidate.display()),
                ));
            }
        }
    }
    Err(CommandError::new(
        "ORPHAN_BACKUP_CREATE_FAILED",
        "无法分配唯一的未引用资源备份目录",
        true,
    ))
}

fn canonical_project_root(root: &Path) -> Result<PathBuf, CommandError> {
    validate_real_directory(root, "WC2 工程目录")?;
    root.canonicalize().map_err(|error| {
        io_error(
            "ORPHAN_SCAN_ROOT_INVALID",
            format!("无法解析 WC2 工程目录 {}：{error}", root.display()),
        )
    })
}

fn validate_real_directory(path: &Path, label: &str) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        io_error(
            "ORPHAN_SCAN_ROOT_INVALID",
            format!("无法读取{label} {}：{error}", path.display()),
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "ORPHAN_SCAN_ROOT_INVALID",
            format!("{label}必须是非链接目录：{}", path.display()),
            false,
        ));
    }
    Ok(())
}

fn normalize_requested_relative_path(value: &str) -> Result<String, CommandError> {
    let normalized = value.replace('\\', "/");
    if normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.ends_with('/')
        || normalized.split('/').any(|part| part.is_empty() || part == "." || part == "..")
        || !(normalized.starts_with("app/src/main/assets/")
            || normalized.starts_with("app/src/main/res/"))
    {
        return Err(CommandError::new(
            "ORPHAN_REMOVAL_PATH_INVALID",
            format!("非法待清理资源路径：{value}"),
            false,
        )
        .field("relativePaths"));
    }
    Ok(normalized)
}

fn normalized_relative(root: &Path, path: &Path) -> Result<String, CommandError> {
    let relative = path.strip_prefix(root).map_err(|_| {
        CommandError::new(
            "ORPHAN_SCAN_PATH_ESCAPE",
            format!("扫描路径逃逸工程目录：{}", path.display()),
            false,
        )
    })?;
    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(value) => parts.push(value.to_str().ok_or_else(|| {
                CommandError::new(
                    "ORPHAN_SCAN_NON_UTF8_PATH",
                    format!("资源路径不是有效 UTF-8：{}", path.display()),
                    false,
                )
            })?),
            _ => {
                return Err(CommandError::new(
                    "ORPHAN_SCAN_PATH_ESCAPE",
                    format!("资源路径包含非法分量：{}", path.display()),
                    false,
                ));
            }
        }
    }
    Ok(parts.join("/"))
}

fn join_verified_relative(root: &Path, relative: &str) -> Result<PathBuf, CommandError> {
    let normalized = normalize_requested_relative_path(relative)?;
    let mut result = root.to_path_buf();
    for part in normalized.split('/') {
        result.push(part);
    }
    if !result.starts_with(root) {
        return Err(CommandError::new(
            "ORPHAN_REMOVAL_PATH_ESCAPE",
            format!("资源路径逃逸允许范围：{relative}"),
            false,
        ));
    }
    Ok(result)
}

fn io_error(code: &'static str, message: String) -> CommandError {
    CommandError::new(code, message, true)
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_type().is_symlink() || metadata.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

