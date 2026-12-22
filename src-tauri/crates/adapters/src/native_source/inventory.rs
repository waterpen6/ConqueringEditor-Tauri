
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use domain::CommandError;
use sha2::{Digest, Sha256};

use crate::native_package::{
    validate_archive_directory_path, validate_archive_path, validate_entry_type,
    map_entry_byte_limit, MAX_ARCHIVE_BYTES, MAX_AREA_COUNT, MAX_ENTRY_COUNT, MAX_MAP_ID,
};
use super::support::{invalid, is_link_like, limit};
use super::{NativeSourceProgress, NativeSourceProgressPhase};

pub(super) const INPUT_DIRECTORY: &str = ".native-source-input";
const MAX_SOURCE_CONTAINER_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_SOURCE_ENTRY_COUNT: usize = 50_000;
const MAX_REPORTED_IGNORED_FILES: usize = 128;
const MAX_DIRECTORY_DISCOVERY_DEPTH: usize = 8;
const MAX_DISCOVERED_DIRECTORIES: usize = 4_096;

const MAX_SOURCE_ATLAS_PAGE: u16 = 255;
pub(super) type ZoneIndex = BTreeMap<u32, BTreeMap<(u32, u16), ZoneSourceSet>>;
pub(super) type AreaMaskIndex = BTreeMap<u32, BTreeMap<u32, String>>;
pub(super) type MapMetadataIndex = BTreeMap<u32, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceKind {
    Archive,
    Apk,
    Directory,
    LooseFile,
}

impl SourceKind {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Archive => "archive",
            Self::Apk => "apk",
            Self::Directory => "directory",
            Self::LooseFile => "loose-file",
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct SourceEntry {
    archive_index: Option<usize>,
    source_path: Option<PathBuf>,
    pub(super) logical_path: String,
    root: String,
    basename: String,
    size: u64,
    recognized: Option<RecognizedFile>,
}

impl SourceEntry {
    fn is_income_file(&self) -> bool {
        matches!(
            self.recognized,
            Some(RecognizedFile::Core {
                kind: CoreFileKind::Tax,
                ..
            })
        )
    }
}

#[derive(Debug)]
pub(super) struct SourceInventory {
    pub(super) kind: SourceKind,
    source_root_label: String,
    archive_path: Option<PathBuf>,
    pub(super) entries: Vec<SourceEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CoreFileKind {
    Area,
    Adjacency,
    AdjacencyAlias,
    Mark,
    Tax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BackgroundFormat {
    Png,
    Pkm,
    WebP,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZoneFileKind {
    Xml,
    Texture(ZoneTextureFormat),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ZoneTextureFormat {
    Pkm,
    Png,
    Pvr,
    PvrCcz,
    WebP,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ZoneSourceSet {
    pub(super) xml: Option<String>,
    pub(super) textures: BTreeMap<ZoneTextureFormat, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RecognizedFile {
    MapList,
    EditorSidecar {
        map_id: u32,
    },
    MapMetadata {
        map_id: u32,
    },
    Core {
        map_id: u32,
        kind: CoreFileKind,
    },
    Background {
        map_id: u32,
        index: u32,
        format: BackgroundFormat,
        high_density: bool,
    },
    Minimap {
        map_id: u32,
        index: u32,
        format: BackgroundFormat,
        high_density: bool,
    },
    AreaMask {
        map_id: u32,
        area_id: u32,
    },
    Zone {
        map_id: u32,
        zone: u32,
        page: u16,
        kind: ZoneFileKind,
    },
}

#[derive(Debug, Clone)]
pub(super) struct PreparedSource {
    pub(super) kind: SourceKind,
    pub(super) root_label: String,
    pub(super) root: PathBuf,
    pub(super) selected_files: Vec<String>,
    pub(super) ignored_file_count: usize,
    pub(super) ignored_files: Vec<String>,
    pub(super) source_fingerprint: String,
    pub(super) total_bytes: u64,
    pub(super) source_paths_by_basename: BTreeMap<String, String>,
}

#[derive(Debug, Default)]
pub(super) struct CoreFiles {
    pub(super) area: Option<String>,
    pub(super) adjacency: Option<String>,
    pub(super) adjacency_alias: Option<String>,
    pub(super) mark: Option<String>,
    pub(super) tax: Option<String>,
}

impl CoreFiles {
    pub(super) fn complete(&self) -> bool {
        self.area.is_some()
            && self.mark.is_some()
            && (self.adjacency.is_some() || self.adjacency_alias.is_some())
    }

    pub(super) fn adjacency_source(&self) -> Result<&str, CommandError> {
        match (self.adjacency.as_deref(), self.adjacency_alias.as_deref()) {
            (Some(_), Some(_)) => Err(invalid(
                "同一地图同时包含 adjion 与 adjoin 邻接文件，无法确定权威来源",
            )),
            (Some(path), None) | (None, Some(path)) => Ok(path),
            (None, None) => Err(invalid("原生资源缺少邻接文件")),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct BackgroundSource {
    pub(super) basename: String,
    pub(super) map_id: u32,
    pub(super) format: BackgroundFormat,
    pub(super) high_density: bool,
}

pub(super) fn inspect_source(source: &Path) -> Result<SourceInventory, CommandError> {
    let metadata = fs::symlink_metadata(source)
        .map_err(|error| invalid(format!("无法读取原生资源路径：{error}")))?;
    if is_link_like(&metadata) {
        return Err(invalid("原生资源入口不能是符号链接或 reparse point"));
    }
    if metadata.is_dir() {
        let root = fs::canonicalize(source)
            .map_err(|error| invalid(format!("无法解析原生资源目录：{error}")))?;
        let assets = resolve_native_resource_root(&root)?;
        return inspect_directory(&assets, SourceKind::Directory);
    }
    if !metadata.is_file() {
        return Err(invalid("原生资源入口必须是普通文件或目录"));
    }
    let canonical = fs::canonicalize(source)
        .map_err(|error| invalid(format!("无法解析原生资源文件：{error}")))?;
    let extension = canonical
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);
    if matches!(extension.as_deref(), Some("zip" | "apk")) || is_zip_container(&canonical)? {
        inspect_archive(
            &canonical,
            if extension.as_deref() == Some("apk") {
                SourceKind::Apk
            } else {
                SourceKind::Archive
            },
        )
    } else {
        let root = canonical
            .parent()
            .ok_or_else(|| invalid("原生散文件缺少父目录"))?;
        let selected_name = canonical
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| invalid("原生散文件名不是 UTF-8"))?;
        if recognize_basename(selected_name).is_none() {
            return Err(invalid(
                "请选择 area/adjion/adjoin/areamark/areatax/mapmeta、地图底图、minimap 或地块图集文件",
            ));
        }
        inspect_directory(root, SourceKind::LooseFile)
    }
}

fn is_zip_container(path: &Path) -> Result<bool, CommandError> {
    let mut file = fs::File::open(path)
        .map_err(|error| invalid(format!("无法探测原生资源文件头：{error}")))?;
    let mut signature = [0u8; 4];
    let read = file
        .read(&mut signature)
        .map_err(|error| invalid(format!("无法读取原生资源文件头：{error}")))?;
    Ok(read == signature.len()
        && matches!(
            signature,
            [b'P', b'K', 3, 4] | [b'P', b'K', 5, 6] | [b'P', b'K', 7, 8]
        ))
}

fn resolve_native_resource_root(root: &Path) -> Result<PathBuf, CommandError> {
    if root
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("assets"))
    {
        return Ok(root.to_path_buf());
    }
    let mut immediate = Vec::new();
    if let Some(assets) = assets_below_project_root(root)? {
        if directory_has_complete_native_set(&assets)? {
            immediate.push(assets);
        }
    }
    if let Some(assets) = direct_assets_below(root)? {
        immediate.push(assets);
    }
    immediate.sort();
    immediate.dedup();
    match immediate.as_slice() {
        [assets] => return Ok(assets.clone()),
        [] => {}
        candidates => {
            return Err(CommandError::new(
                "AMBIGUOUS_NATIVE_SOURCE",
                "所选目录同时包含多个直接地图资源根，请直接选择目标 assets 目录",
                false,
            )
            .details(serde_json::json!({
                "candidateRoots": candidates
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
            })))
        }
    }

    let candidates = discover_nested_native_resource_roots(root)?;
    match candidates.as_slice() {
        [assets] => Ok(assets.clone()),
        [] => Err(invalid(
            "未找到地图资源目录；请选择 assets、带直接 assets 的工程、标准 Android 工程根，或包含 */app/src/main/assets 的目录",
        )),
        candidates => Err(CommandError::new(
            "AMBIGUOUS_NATIVE_SOURCE",
            "所选目录下存在多个可用的 app/src/main/assets，请直接选择目标 assets 目录",
            false,
        )
        .details(serde_json::json!({
            "candidateRoots": candidates
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        }))),
    }
}

fn assets_below_project_root(root: &Path) -> Result<Option<PathBuf>, CommandError> {
    let mut assets = root.to_path_buf();
    for segment in ["app", "src", "main", "assets"] {
        assets.push(segment);
        let metadata = match fs::symlink_metadata(&assets) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(invalid(format!(
                    "无法检查地图资源目录 {}：{error}",
                    assets.display()
                )))
            }
        };
        if is_link_like(&metadata) {
            return Ok(None);
        }
        if !metadata.is_dir() {
            return Ok(None);
        }
    }
    fs::canonicalize(&assets)
        .map(Some)
        .map_err(|error| invalid(format!("无法解析 app/src/main/assets 目录：{error}")))
}

fn direct_assets_below(root: &Path) -> Result<Option<PathBuf>, CommandError> {
    let assets = root.join("assets");
    let metadata = match fs::symlink_metadata(&assets) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(invalid(format!(
                "无法检查直接 assets 目录 {}：{error}",
                assets.display()
            )))
        }
    };
    if is_link_like(&metadata) || !metadata.is_dir() || !directory_has_complete_native_set(&assets)?
    {
        return Ok(None);
    }
    fs::canonicalize(&assets)
        .map(Some)
        .map_err(|error| invalid(format!("无法解析直接 assets 目录：{error}")))
}

fn discover_nested_native_resource_roots(root: &Path) -> Result<Vec<PathBuf>, CommandError> {
    let mut pending = VecDeque::from([(root.to_path_buf(), 0usize)]);
    let mut visited = 0usize;
    let mut candidates = Vec::new();
    while let Some((directory, depth)) = pending.pop_front() {
        visited += 1;
        if visited > MAX_DISCOVERED_DIRECTORIES {
            return Err(limit(format!(
                "目录发现超过 {MAX_DISCOVERED_DIRECTORIES} 个目录；请直接选择目标 assets 目录"
            )));
        }
        if let Some(assets) = assets_below_project_root(&directory)? {
            if directory_has_complete_native_set(&assets)? {
                candidates.push(assets);
            }
        }
        if let Some(assets) = direct_assets_below(&directory)? {
            candidates.push(assets);
        }
        if depth >= MAX_DIRECTORY_DISCOVERY_DEPTH {
            continue;
        }
        for entry in fs::read_dir(&directory)
            .map_err(|error| invalid(format!("无法枚举游戏工程目录：{error}")))?
        {
            let entry =
                entry.map_err(|error| invalid(format!("无法读取游戏工程目录项：{error}")))?;
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)
                .map_err(|error| invalid(format!("无法读取游戏工程目录项元数据：{error}")))?;
            if is_link_like(&metadata) || !metadata.is_dir() {
                continue;
            }
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or_else(|| invalid("游戏工程目录包含非 UTF-8 目录名"))?;
            if name.eq_ignore_ascii_case("app") || skip_directory_during_discovery(name) {
                continue;
            }
            pending.push_back((path, depth + 1));
        }
    }
    candidates.sort();
    candidates.dedup();
    Ok(candidates)
}

fn directory_has_complete_native_set(root: &Path) -> Result<bool, CommandError> {
    let mut maps: BTreeMap<u32, Vec<CoreFileKind>> = BTreeMap::new();
    for entry in
        fs::read_dir(root).map_err(|error| invalid(format!("无法枚举候选地图资源目录：{error}")))?
    {
        let entry = entry.map_err(|error| invalid(format!("无法读取候选地图资源：{error}")))?;
        let metadata = entry.metadata()
            .map_err(|error| invalid(format!("无法读取候选地图资源元数据：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(RecognizedFile::Core { map_id, kind }) = recognize_basename(&name) else {
            continue;
        };
        maps.entry(map_id).or_default().push(kind);
    }
    Ok(maps.values().any(|files| {
        files.contains(&CoreFileKind::Area)
            && files.contains(&CoreFileKind::Mark)
            && (files.contains(&CoreFileKind::Adjacency)
                || files.contains(&CoreFileKind::AdjacencyAlias))
    }))
}

fn skip_directory_during_discovery(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        ".git"
            | ".gradle"
            | ".idea"
            | ".codegraph"
            | ".codex"
            | "build"
            | "$build"
            | "target"
            | "node_modules"
    ) || normalized.starts_with(".conquering-editor-")
}

fn inspect_directory(root: &Path, kind: SourceKind) -> Result<SourceInventory, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法读取原生资源目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("原生资源目录必须是非链接目录"));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法解析原生资源目录：{error}")))?;
    let mut entries = Vec::new();
    for item in fs::read_dir(&canonical_root)
        .map_err(|error| invalid(format!("无法枚举原生资源目录：{error}")))?
    {
        let item = item.map_err(|error| invalid(format!("无法读取原生资源条目：{error}")))?;
        let path = item.path();
        let name = item
            .file_name()
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| invalid("原生资源目录包含非 UTF-8 文件名"))?;
        let metadata = item.metadata()
            .map_err(|error| invalid(format!("无法读取原生资源条目 {name}：{error}")))?;
        if let Some(map_id) = area_mask_directory_map_id(&name) {
            if is_link_like(&metadata) || !metadata.is_dir() {
                return Err(invalid(format!("独立地块遮罩路径 {name} 必须是普通目录")));
            }
            for mask_entry in inspect_area_mask_source_directory(&path, &name, map_id)? {
                entries.push(mask_entry);
            }
            continue;
        }
        let recognized = recognize_basename(&name);
        if recognized.is_some() && (is_link_like(&metadata) || !metadata.is_file()) {
            return Err(invalid(format!("受管原生资源不是普通文件：{name}")));
        }
        if !metadata.is_file() {
            continue;
        }
        entries.push(SourceEntry {
            archive_index: None,
            source_path: Some(path),
            logical_path: name.clone(),
            root: String::new(),
            basename: name,
            size: metadata.len(),
            recognized,
        });
        if entries.len() > MAX_SOURCE_ENTRY_COUNT {
            return Err(limit(format!(
                "原生资源目录文件数量超过 {MAX_SOURCE_ENTRY_COUNT}"
            )));
        }
    }
    Ok(SourceInventory {
        kind,
        source_root_label: canonical_root.to_string_lossy().into_owned(),
        archive_path: None,
        entries,
    })
}

fn inspect_area_mask_source_directory(
    root: &Path,
    root_name: &str,
    map_id: u32,
) -> Result<Vec<SourceEntry>, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法复检独立地块遮罩目录 {root_name}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("独立地块遮罩目录在枚举期间发生变化"));
    }
    let mut items = fs::read_dir(root)
        .map_err(|error| invalid(format!("无法枚举独立地块遮罩目录 {root_name}：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid(format!("无法读取独立地块遮罩目录 {root_name}：{error}")))?;
    items.sort_by_key(|item| item.file_name());
    let mut entries = Vec::new();
    for item in items {
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| invalid(format!("独立地块遮罩目录 {root_name} 包含非 UTF-8 文件名")))?;
        let path = item.path();
        let metadata = item.metadata().map_err(|error| {
            invalid(format!("无法读取独立地块遮罩 {root_name}/{name}：{error}"))
        })?;
        let recognized = recognize_area_mask_file(map_id, &name);
        if recognized.is_some() && (is_link_like(&metadata) || !metadata.is_file()) {
            return Err(invalid(format!(
                "受管独立地块遮罩不是普通文件：{root_name}/{name}"
            )));
        }
        if !metadata.is_file() {
            continue;
        }
        let relative_path = format!("{root_name}/{name}");
        entries.push(SourceEntry {
            archive_index: None,
            source_path: Some(path),
            logical_path: relative_path.clone(),
            root: String::new(),
            basename: relative_path,
            size: metadata.len(),
            recognized,
        });
    }
    Ok(entries)
}

fn inspect_archive(path: &Path, kind: SourceKind) -> Result<SourceInventory, CommandError> {
    let metadata =
        fs::metadata(path).map_err(|error| invalid(format!("无法读取地图资源归档：{error}")))?;
    if metadata.len() > MAX_SOURCE_CONTAINER_BYTES {
        return Err(limit("地图资源归档超过 2 GiB 容器安全上限"));
    }
    let file =
        fs::File::open(path).map_err(|error| invalid(format!("无法打开地图资源归档：{error}")))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| invalid(format!("地图资源归档中央目录无效：{error}")))?;
    if archive.len() > MAX_SOURCE_ENTRY_COUNT {
        return Err(limit(format!(
            "地图资源归档文件数量超过 {MAX_SOURCE_ENTRY_COUNT}"
        )));
    }
    let mut entries = Vec::new();
    let mut total_declared = 0u64;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| invalid(format!("无法读取地图资源归档条目：{error}")))?;
        validate_entry_type(&entry)
            .map_err(|error| invalid(format!("地图资源归档条目类型不安全：{}", error.message)))?;
        let name = entry.name().to_owned();
        if entry.is_dir() {
            validate_archive_directory_path(&name).map_err(|error| {
                invalid(format!("地图资源归档目录路径不安全：{}", error.message))
            })?;
            continue;
        }
        validate_archive_path(&name)
            .map_err(|error| invalid(format!("地图资源归档文件路径不安全：{}", error.message)))?;
        total_declared = total_declared
            .checked_add(entry.size())
            .ok_or_else(|| limit("地图资源归档解压体积计算溢出"))?;
        if kind == SourceKind::Archive && total_declared > MAX_ARCHIVE_BYTES {
            return Err(limit("MOD ZIP 声明的解压总体积超过 2 GiB"));
        }
        let (root, basename) = split_archive_path(&name)?;
        let (root, materialized_name, recognized) = recognize_source_path(&root, &basename);
        entries.push(SourceEntry {
            archive_index: Some(index),
            source_path: None,
            logical_path: name,
            root,
            basename: materialized_name,
            size: entry.size(),
            recognized,
        });
    }
    Ok(SourceInventory {
        kind,
        source_root_label: path.to_string_lossy().into_owned(),
        archive_path: Some(path.to_path_buf()),
        entries,
    })
}

pub(super) fn select_importable_source_entries(
    entries: &[SourceEntry],
    root: &str,
) -> Result<Vec<SourceEntry>, CommandError> {
    let core_maps = index_source_core_files(entries, root)?;
    let complete_map_ids = core_maps
        .iter()
        .filter_map(|(&map_id, core)| core.complete().then_some(map_id))
        .collect::<BTreeSet<_>>();
    if complete_map_ids.is_empty() {
        return Err(invalid(
            "所选地图资源根没有完整的 area/adjion(or adjoin)/areamark 几何集合",
        ));
    }
    let own_background_ids = entries
        .iter()
        .filter(|entry| entry.root == root)
        .filter_map(|entry| match entry.recognized {
            Some(RecognizedFile::Background { map_id, .. }) => Some(map_id),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    let mut consumed_background_ids = BTreeSet::new();
    for map_id in &complete_map_ids {
        if own_background_ids.contains(map_id) {
            consumed_background_ids.insert(*map_id);
        } else if *map_id != 1 && own_background_ids.contains(&1) {
            consumed_background_ids.insert(1);
        }
    }

    let mut selected = Vec::new();
    let mut backgrounds: BTreeMap<(u32, u32), (&SourceEntry, u8)> = BTreeMap::new();
    let mut background_paths = BTreeSet::new();
    let mut background_variants = BTreeSet::new();
    for entry in entries.iter().filter(|entry| entry.root == root) {
        match entry.recognized {
            None | Some(RecognizedFile::Minimap { .. }) => {}
            Some(RecognizedFile::Background {
                map_id,
                index,
                format,
                high_density,
            }) if consumed_background_ids.contains(&map_id) => {
                if !background_paths.insert(entry.logical_path.to_ascii_lowercase()) {
                    return Err(invalid(format!(
                        "地图底图包含重复路径：{}",
                        entry.logical_path
                    )));
                }
                let rank = background_source_rank(format, high_density);
                if !background_variants.insert((map_id, index, rank)) {
                    return Err(invalid(format!(
                        "地图 {map_id} 的底图瓦片 {index} 包含多个等价格式候选"
                    )));
                }
                let key = (map_id, index);
                let replace = backgrounds.get(&key).is_none_or(|(current, current_rank)| {
                    rank < *current_rank
                        || (rank == *current_rank && entry.logical_path < current.logical_path)
                });
                if replace {
                    backgrounds.insert(key, (entry, rank));
                }
            }
            Some(RecognizedFile::MapList) => selected.push(entry.clone()),
            Some(
                RecognizedFile::MapMetadata { map_id }
                | RecognizedFile::EditorSidecar { map_id }
                | RecognizedFile::Core { map_id, .. }
                | RecognizedFile::AreaMask { map_id, .. }
                | RecognizedFile::Zone { map_id, .. },
            ) if complete_map_ids.contains(&map_id) => selected.push(entry.clone()),
            Some(_) => {}
        }
    }
    selected.extend(backgrounds.into_values().map(|(entry, _)| entry.clone()));
    Ok(selected)
}

fn index_source_core_files(
    entries: &[SourceEntry],
    root: &str,
) -> Result<BTreeMap<u32, CoreFiles>, CommandError> {
    let mut candidates: BTreeMap<u32, Vec<(CoreFileKind, &str)>> = BTreeMap::new();
    for entry in entries.iter().filter(|entry| entry.root == root) {
        let Some(RecognizedFile::Core { map_id, kind }) = entry.recognized else {
            continue;
        };
        candidates
            .entry(map_id)
            .or_default()
            .push((kind, entry.basename.as_str()));
    }

    let mut maps = BTreeMap::new();
    for (map_id, files) in candidates {
        let has_area = files.iter().any(|(kind, _)| *kind == CoreFileKind::Area);
        let has_mark = files.iter().any(|(kind, _)| *kind == CoreFileKind::Mark);
        let has_adjacency = files.iter().any(|(kind, _)| {
            matches!(
                *kind,
                CoreFileKind::Adjacency | CoreFileKind::AdjacencyAlias
            )
        });
        if !has_area || !has_mark || !has_adjacency {
            continue;
        }
        let mut core = CoreFiles::default();
        for (kind, name) in files {
            assign_core_file(&mut core, kind, name)?;
        }
        maps.insert(map_id, core);
    }
    Ok(maps)
}

fn background_source_rank(format: BackgroundFormat, high_density: bool) -> u8 {
    
    match (format, high_density) {
        (BackgroundFormat::Png, true) => 0,
        (BackgroundFormat::Png, false) => 1,
        (BackgroundFormat::WebP, true) => 2,
        (BackgroundFormat::WebP, false) => 3,
        (BackgroundFormat::Pkm, true) => 4,
        (BackgroundFormat::Pkm, false) => 5,
    }
}

#[cfg(test)]
mod background_priority_tests {
    use super::*;

    #[test]
    fn stages_nested_legacy_area_masks_without_flattening() {
        let temporary = tempfile::tempdir().unwrap();
        let source = temporary.path().join("mask.png");
        fs::write(&source, b"source-mask").unwrap();
        let destination = temporary.path().join("staged");
        fs::create_dir(&destination).unwrap();
        let entry = SourceEntry {
            archive_index: None,
            source_path: Some(source.clone()),
            logical_path: "map1/0000.png".into(),
            root: String::new(),
            basename: "map1/0000.png".into(),
            size: 11,
            recognized: Some(RecognizedFile::AreaMask { map_id: 1, area_id: 0 }),
        };
        let inventory = SourceInventory {
            kind: SourceKind::Directory,
            source_root_label: temporary.path().display().to_string(),
            archive_path: None,
            entries: Vec::new(),
        };
        let mut visited = 0;
        visit_source_entries(&inventory, &[entry], Some(&destination), |entry, bytes| {
            assert_eq!(entry.logical_path, "map1/0000.png");
            assert_eq!(bytes, b"source-mask");
            visited += 1;
            Ok(())
        }).unwrap();
        assert_eq!(visited, 1);
        assert_eq!(fs::read(destination.join("map1/0000.png")).unwrap(), fs::read(source).unwrap());
        assert!(!destination.join("0000.png").exists());
        assert!(inventory_prepared_root(&destination).unwrap().contains_key("map1/0000.png"));
    }

    #[test]
    fn png_then_webp_then_pkm_with_hd_first_in_each_format() {
        let ordered = [
            (BackgroundFormat::Png, true), (BackgroundFormat::Png, false),
            (BackgroundFormat::WebP, true), (BackgroundFormat::WebP, false),
            (BackgroundFormat::Pkm, true), (BackgroundFormat::Pkm, false),
        ];
        for pair in ordered.windows(2) {
            assert!(background_source_rank(pair[0].0, pair[0].1) < background_source_rank(pair[1].0, pair[1].1));
        }
    }
}

pub(super) fn prepare_selected_source(
    inventory: SourceInventory,
    destination: &Path,
    on_progress: &mut dyn FnMut(NativeSourceProgress) -> Result<(), CommandError>,
) -> Result<PreparedSource, CommandError> {
    let selected_root = select_candidate_root(&inventory.entries)?;
    let mut selected = select_importable_source_entries(&inventory.entries, &selected_root)?;
    selected.sort_by(|left, right| left.logical_path.cmp(&right.logical_path));
    validate_selected_inventory(&selected)?;

    let selected_paths = selected
        .iter()
        .map(|entry| entry.logical_path.clone())
        .collect::<BTreeSet<_>>();
    let mut ignored = inventory
        .entries
        .iter()
        .filter(|entry| !selected_paths.contains(&entry.logical_path))
        .map(|entry| entry.logical_path.clone())
        .collect::<Vec<_>>();
    ignored.sort();
    let ignored_file_count = ignored.len();
    let ignored_files = ignored
        .into_iter()
        .take(MAX_REPORTED_IGNORED_FILES)
        .collect::<Vec<_>>();

    let input_root = destination.join(INPUT_DIRECTORY);
    fs::create_dir(&input_root)
        .map_err(|error| invalid(format!("无法创建原生资源暂存目录：{error}")))?;
    let mut hasher = Sha256::new();
    let mut total_bytes = 0u64;
    let mut source_paths_by_basename = BTreeMap::new();
    let selected_total = selected.len() as u64;
    let mut selected_index = 0u64;
    visit_source_entries(&inventory, &selected, Some(&input_root), |selected_entry, bytes| {
        selected_index = selected_index.saturating_add(1);
        on_progress(NativeSourceProgress {
            phase: NativeSourceProgressPhase::ExtractingFile,
            item: selected_entry.logical_path.clone(),
            current: selected_index,
            total: selected_total,
        })?;
        update_source_fingerprint(&mut hasher, &selected_entry.logical_path, bytes);
        total_bytes = checked_source_total(total_bytes, bytes.len() as u64)?;
        source_paths_by_basename.insert(
            selected_entry.basename.clone(),
            selected_entry.logical_path.clone(),
        );
        Ok(())
    })?;

    let root_label = if selected_root.is_empty() {
        inventory.source_root_label
    } else {
        format!("{}!/{}", inventory.source_root_label, selected_root)
    };
    Ok(PreparedSource {
        kind: inventory.kind,
        root_label,
        root: input_root,
        selected_files: selected_paths.into_iter().collect(),
        ignored_file_count,
        ignored_files,
        source_fingerprint: format!("{:x}", hasher.finalize()),
        total_bytes,
        source_paths_by_basename,
    })
}

pub(super) fn visit_selected_source_entries(
    inventory: &SourceInventory,
    selected: &[SourceEntry],
    visit: impl FnMut(&SourceEntry, &[u8]) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    visit_source_entries(inventory, selected, None, visit)
}

fn visit_source_entries(
    inventory: &SourceInventory,
    selected: &[SourceEntry],
    staging_root: Option<&Path>,
    mut visit: impl FnMut(&SourceEntry, &[u8]) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    visit_mapped_source_entries(inventory, selected, staging_root, 160 * 1024 * 1024, |bytes| bytes,
        |entry, bytes| visit(entry, &bytes))
}

pub(super) fn visit_selected_source_hashes(
    inventory: &SourceInventory,
    selected: &[SourceEntry],
    mut visit: impl FnMut(&SourceEntry, u64, [u8; 32]) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    
    
    let peak = selected.iter().map(|entry| entry.size).max().unwrap_or(0)
        .saturating_mul(2).saturating_add(64 * 1024).max(8 * 1024 * 1024);
    visit_mapped_source_entries(inventory, selected, None, peak,
        |bytes| (bytes.len() as u64, Sha256::digest(&bytes).into()),
        |entry, (length, digest)| visit(entry, length, digest))
}

fn visit_mapped_source_entries<R: Send>(
    inventory: &SourceInventory,
    selected: &[SourceEntry],
    staging_root: Option<&Path>,
    peak_bytes: u64,
    map: impl Fn(Vec<u8>) -> R + Sync,
    mut visit: impl FnMut(&SourceEntry, R) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    let archive = match inventory.archive_path.as_ref() {
        Some(archive_path) => {
            let file = super::archive_reader::SourceArchiveReader::open(archive_path)
                .map_err(|error| invalid(format!("无法重新打开地图资源归档：{error}")))?;
            Some(zip::ZipArchive::new(file)
                .map_err(|error| invalid(format!("地图资源归档中央目录漂移：{error}")))?)
        }
        None => None,
    };
    let groups = source_entry_groups(selected)?;
    crate::resource_parallel::for_each(&groups, peak_bytes, |group| {
        let mut archive = archive.clone();
        let mut contents = Vec::with_capacity(group.len());
        for selected_entry in *group {
            let bytes = if let Some(archive) = archive.as_mut() {
                let index = selected_entry
                    .archive_index
                    .ok_or_else(|| invalid("地图资源归档条目索引缺失"))?;
                let mut entry = archive
                    .by_index(index)
                    .map_err(|error| invalid(format!("无法读取地图资源归档受管条目：{error}")))?;
                if entry.name() != selected_entry.logical_path
                    || entry.size() != selected_entry.size
                {
                    return Err(invalid("地图资源归档在盘点和提取之间发生变化"));
                }
                match read_limited(&mut entry, &selected_entry.logical_path) {
                    Ok(bytes) => bytes,
                    Err(error)
                        if selected_entry.is_income_file()
                            && error.code == "INVALID_NATIVE_SOURCE" =>
                    {
                        Vec::new()
                    }
                    Err(error) => return Err(error),
                }
            } else {
                let path = selected_entry
                    .source_path
                    .as_ref()
                    .ok_or_else(|| invalid("原生目录条目缺少磁盘路径"))?;
                verify_regular_source_file(path, selected_entry.size)?;
                let read = fs::File::open(path)
                    .map_err(|error| invalid(format!("无法读取原生资源 {}：{error}", path.display())))
                    .and_then(|mut file| read_limited(&mut file, &selected_entry.logical_path));
                match read {
                    Ok(bytes) => bytes,
                    Err(error) if selected_entry.is_income_file() && error.code == "INVALID_NATIVE_SOURCE" => Vec::new(),
                    Err(error) => {
                        return Err(error)
                    }
                }
            };
            if bytes.len() as u64 != selected_entry.size
                && !(selected_entry.is_income_file() && bytes.is_empty()) {
                return Err(invalid(format!("原生资源 {} 在盘点和读取之间发生变化", selected_entry.logical_path)));
            }
            if let Some(root) = staging_root {
                
                
                
                use std::io::Write;
                let target = root.join(&selected_entry.basename);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|error| CommandError::new(
                        "NATIVE_SOURCE_IO_FAILED",
                        format!("无法创建原生资源暂存目录 {}：{error}", selected_entry.logical_path), true,
                    ))?;
                }
                fs::OpenOptions::new().write(true).create_new(true)
                    .open(&target)
                    .and_then(|mut file| file.write_all(&bytes))
                    .map_err(|error| CommandError::new("NATIVE_SOURCE_IO_FAILED",
                        format!("无法暂存原生资源 {}：{error}", selected_entry.logical_path), true))?;
            }
            contents.push(map(bytes));
        }
        Ok(contents)
    }, |group, contents| {
        for (entry, value) in group.iter().zip(contents) {
            visit(entry, value)?;
        }
        Ok(())
    })
}

fn source_entry_groups(selected: &[SourceEntry]) -> Result<Vec<&[SourceEntry]>, CommandError> {
    
    let mut groups = Vec::new();
    let mut start = 0;
    let mut bytes = 0;
    for (index, entry) in selected.iter().enumerate() {
        let maximum = map_entry_byte_limit(&entry.basename.to_ascii_lowercase());
        if entry.size > maximum {
            return Err(limit(format!("受管原生资源 {} 超过 {maximum} 字节", entry.logical_path)));
        }
        if index > start && (index - start >= 32 || bytes + entry.size > 8 * 1024 * 1024) {
            groups.push(&selected[start..index]);
            start = index;
            bytes = 0;
        }
        bytes += entry.size;
    }
    if start < selected.len() { groups.push(&selected[start..]); }
    Ok(groups)
}

pub(super) fn select_candidate_root(entries: &[SourceEntry]) -> Result<String, CommandError> {
    let roots = entries
        .iter()
        .filter_map(|entry| {
            matches!(entry.recognized, Some(RecognizedFile::Core { .. }))
                .then_some(entry.root.clone())
        })
        .collect::<BTreeSet<_>>();
    let mut complete_roots = Vec::new();
    for root in roots {
        if !index_source_core_files(entries, &root)?.is_empty() {
            complete_roots.push(root);
        }
    }
    match complete_roots.as_slice() {
        [root] => Ok(root.clone()),
        [] => Err(invalid(
            "未找到同一目录内至少一张完整的 area/adjion(or adjoin)/areamark 原生地图",
        )),
        roots => Err(CommandError::new(
            "AMBIGUOUS_NATIVE_SOURCE",
            "地图资源归档中存在多个完整原生资源根，请先提取并选择明确的 assets 目录",
            false,
        )
        .details(serde_json::json!({ "candidateRoots": roots }))),
    }
}

pub(super) fn validate_selected_inventory(entries: &[SourceEntry]) -> Result<(), CommandError> {
    if entries.len() > MAX_ENTRY_COUNT {
        return Err(limit(format!("受管地图资源文件数量超过 {MAX_ENTRY_COUNT}")));
    }
    let mut basenames = BTreeSet::new();
    let mut core_maps: BTreeMap<u32, CoreFiles> = BTreeMap::new();
    for entry in entries {
        let maximum = map_entry_byte_limit(&entry.basename.to_ascii_lowercase());
        if entry.size > maximum {
            return Err(limit(format!(
                "受管原生资源 {} 超过 {maximum} 字节",
                entry.logical_path
            )));
        }
        if !basenames.insert(entry.basename.to_ascii_lowercase()) {
            return Err(invalid(format!(
                "原生资源根包含重复 basename：{}",
                entry.basename
            )));
        }
        if let Some(RecognizedFile::Core { map_id, kind }) = entry.recognized {
            assign_core_file(core_maps.entry(map_id).or_default(), kind, &entry.basename)?;
        }
    }
    if core_maps.is_empty() || core_maps.values().any(|core| !core.complete()) {
        return Err(invalid(
            "原生资源的 area/adjion(or adjoin)/areamark 几何文件集合不完整",
        ));
    }
    for (&map_id, core) in &core_maps {
        core.adjacency_source().map_err(|error| {
            CommandError::new(
                error.code,
                format!("地图 {map_id} 的邻接来源无效：{}", error.message),
                error.retryable,
            )
        })?;
    }
    Ok(())
}

pub(super) fn inventory_prepared_root(root: &Path) -> Result<BTreeMap<String, RecognizedFile>, CommandError> {
    let mut files = BTreeMap::new();
    for item in
        fs::read_dir(root).map_err(|error| invalid(format!("无法枚举原生资源暂存目录：{error}")))?
    {
        let item = item.map_err(|error| invalid(format!("无法读取原生资源暂存条目：{error}")))?;
        let name = item
            .file_name()
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| invalid("原生资源暂存目录包含非 UTF-8 文件名"))?;
        let metadata = fs::symlink_metadata(item.path())
            .map_err(|error| invalid(format!("无法读取原生资源暂存文件 {name}：{error}")))?;
        if is_link_like(&metadata) {
            return Err(invalid(format!("原生资源暂存条目不是普通文件：{name}")));
        }
        if metadata.is_dir() {
            let map_id = area_mask_directory_map_id(&name)
                .ok_or_else(|| invalid(format!("原生资源暂存目录包含未盘点目录：{name}")))?;
            let mut masks = fs::read_dir(item.path())
                .map_err(|error| invalid(format!("无法枚举暂存地块遮罩目录 {name}：{error}")))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| invalid(format!("无法读取暂存地块遮罩目录 {name}：{error}")))?;
            masks.sort_by_key(|entry| entry.file_name());
            for mask in masks {
                let mask_name = mask
                    .file_name()
                    .into_string()
                    .map_err(|_| invalid(format!("暂存地块遮罩目录 {name} 包含非 UTF-8 文件名")))?;
                let relative_path = format!("{name}/{mask_name}");
                let mask_metadata = fs::symlink_metadata(mask.path()).map_err(|error| {
                    invalid(format!("无法读取暂存地块遮罩 {relative_path}：{error}"))
                })?;
                if is_link_like(&mask_metadata) || !mask_metadata.is_file() {
                    return Err(invalid(format!(
                        "暂存地块遮罩不是普通文件：{relative_path}"
                    )));
                }
                let recognized = recognize_area_mask_file(map_id, &mask_name).ok_or_else(|| {
                    invalid(format!("原生资源暂存目录包含未盘点文件：{relative_path}"))
                })?;
                if files.insert(relative_path.clone(), recognized).is_some() {
                    return Err(invalid(format!("原生资源暂存文件重复：{relative_path}")));
                }
            }
            continue;
        }
        if !metadata.is_file() {
            return Err(invalid(format!("原生资源暂存条目类型无效：{name}")));
        }
        let recognized = recognize_basename(&name)
            .ok_or_else(|| invalid(format!("原生资源暂存目录包含未盘点文件：{name}")))?;
        files.insert(name, recognized);
    }
    Ok(files)
}

pub(super) fn index_core_files(
    files: &BTreeMap<String, RecognizedFile>,
) -> Result<BTreeMap<u32, CoreFiles>, CommandError> {
    let mut maps: BTreeMap<u32, CoreFiles> = BTreeMap::new();
    for (name, recognized) in files {
        let RecognizedFile::Core { map_id, kind } = recognized else {
            continue;
        };
        assign_core_file(maps.entry(*map_id).or_default(), *kind, name)?;
    }
    if maps.is_empty() {
        return Err(invalid("原生资源不包含任何地图核心文件"));
    }
    for (&map_id, core) in &maps {
        if !core.complete() {
            return Err(invalid(format!("地图 {map_id} 的核心原生资源不完整")));
        }
        core.adjacency_source()?;
    }
    Ok(maps)
}

fn assign_core_file(
    core: &mut CoreFiles,
    kind: CoreFileKind,
    name: &str,
) -> Result<(), CommandError> {
    let slot = match kind {
        CoreFileKind::Area => &mut core.area,
        CoreFileKind::Adjacency => &mut core.adjacency,
        CoreFileKind::AdjacencyAlias => &mut core.adjacency_alias,
        CoreFileKind::Mark => &mut core.mark,
        CoreFileKind::Tax => &mut core.tax,
    };
    if slot.replace(name.to_owned()).is_some() {
        return Err(invalid(format!("原生资源重复声明核心文件 {name}")));
    }
    Ok(())
}

pub(super) fn index_backgrounds(
    files: &BTreeMap<String, RecognizedFile>,
) -> Result<BTreeMap<u32, BTreeMap<u32, BackgroundSource>>, CommandError> {
    let mut maps: BTreeMap<u32, BTreeMap<u32, BackgroundSource>> = BTreeMap::new();
    for (name, recognized) in files {
        let RecognizedFile::Background {
            map_id,
            index,
            format,
            high_density,
        } = recognized
        else {
            continue;
        };
        let source = BackgroundSource {
            basename: name.clone(),
            map_id: *map_id,
            format: *format,
            high_density: *high_density,
        };
        if maps
            .entry(*map_id)
            .or_default()
            .insert(*index, source)
            .is_some()
        {
            return Err(invalid(format!(
                "地图 {map_id} 的背景瓦片 {index} 存在多个 PKM/WebP 候选"
            )));
        }
    }
    Ok(maps)
}

pub(super) fn index_zones(files: &BTreeMap<String, RecognizedFile>) -> Result<ZoneIndex, CommandError> {
    let mut maps = BTreeMap::new();
    for (name, recognized) in files {
        let RecognizedFile::Zone {
            map_id,
            zone,
            page,
            kind,
        } = recognized
        else {
            continue;
        };
        let sources = maps
            .entry(*map_id)
            .or_insert_with(BTreeMap::new)
            .entry((*zone, *page))
            .or_insert_with(ZoneSourceSet::default);
        match kind {
            ZoneFileKind::Xml => {
                if sources.xml.replace(name.clone()).is_some() {
                    return Err(invalid(format!("地块图集 XML 重复：{name}")));
                }
            }
            ZoneFileKind::Texture(format) => {
                if sources.textures.insert(*format, name.clone()).is_some() {
                    return Err(invalid(format!("地块图集纹理重复：{name}")));
                }
            }
        }
    }
    Ok(maps)
}

pub(super) fn index_area_masks(
    files: &BTreeMap<String, RecognizedFile>,
) -> Result<AreaMaskIndex, CommandError> {
    let mut maps = BTreeMap::new();
    for (name, recognized) in files {
        let RecognizedFile::AreaMask { map_id, area_id } = recognized else {
            continue;
        };
        if maps
            .entry(*map_id)
            .or_insert_with(BTreeMap::new)
            .insert(*area_id, name.clone())
            .is_some()
        {
            return Err(invalid(format!(
                "地图 {map_id} 重复声明独立地块遮罩 {area_id}"
            )));
        }
    }
    Ok(maps)
}

pub(super) fn index_map_metadata(
    files: &BTreeMap<String, RecognizedFile>,
) -> Result<MapMetadataIndex, CommandError> {
    let mut maps = BTreeMap::new();
    for (name, recognized) in files {
        let RecognizedFile::MapMetadata { map_id } = recognized else {
            continue;
        };
        if maps.insert(*map_id, name.clone()).is_some() {
            return Err(invalid(format!("地图 {map_id} 包含重复的 mapmeta 元数据")));
        }
    }
    Ok(maps)
}

fn recognize_basename(name: &str) -> Option<RecognizedFile> {
    if let Some(map_id) = parse_number_between(name, "mapeditor", ".zip") {
        return Some(RecognizedFile::EditorSidecar { map_id });
    }
    let normalized = name.to_ascii_lowercase();
    let name = normalized.as_str();
    if name == "maplist.xml" {
        return Some(RecognizedFile::MapList);
    }
    if let Some(map_id) = parse_number_between(name, "mapmeta", ".xml") {
        return Some(RecognizedFile::MapMetadata { map_id });
    }
    for (prefix, suffix, kind) in [
        ("area", ".bin", CoreFileKind::Area),
        ("adjion", ".bin", CoreFileKind::Adjacency),
        ("adjoin", ".bin", CoreFileKind::AdjacencyAlias),
        ("adjacency", ".bin", CoreFileKind::AdjacencyAlias),
        ("areamark", ".raw", CoreFileKind::Mark),
        ("areamark", ".bin", CoreFileKind::Mark),
        ("areatax", ".xml", CoreFileKind::Tax),
    ] {
        if let Some(map_id) = parse_number_between(name, prefix, suffix) {
            return Some(RecognizedFile::Core { map_id, kind });
        }
    }
    if let Some(background) = recognize_background(name) {
        return Some(background);
    }
    if let Some(minimap) = recognize_minimap(name) {
        return Some(minimap);
    }
    recognize_zone(name)
}

fn recognize_background(name: &str) -> Option<RecognizedFile> {
    let body = name.strip_prefix("map")?;
    let (map_id, tail) = parse_leading_number(body, MAX_MAP_ID)?;
    let tail = tail.strip_prefix('_')?;
    let (index, extension) = parse_leading_number(tail, 9_999)?;
    if index == 0 {
        return None;
    }
    let (format, high_density) = match extension {
        ".png" => (BackgroundFormat::Png, false),
        "@2x.png" => (BackgroundFormat::Png, true),
        ".pkm" => (BackgroundFormat::Pkm, false),
        "@2x.pkm" => (BackgroundFormat::Pkm, true),
        ".webp" => (BackgroundFormat::WebP, false),
        "@2x.webp" => (BackgroundFormat::WebP, true),
        _ => return None,
    };
    Some(RecognizedFile::Background {
        map_id,
        index,
        format,
        high_density,
    })
}

fn recognize_minimap(name: &str) -> Option<RecognizedFile> {
    let body = name.strip_prefix("minimap")?;
    let (map_id, tail) = parse_leading_number(body, MAX_MAP_ID)?;
    let tail = tail.strip_prefix('_')?;
    let (index, extension) = parse_leading_number(tail, 9_999)?;
    if index == 0 {
        return None;
    }
    let (format, high_density) = match extension {
        ".pkm" => (BackgroundFormat::Pkm, false),
        "@2x.pkm" => (BackgroundFormat::Pkm, true),
        ".webp" => (BackgroundFormat::WebP, false),
        "@2x.webp" => (BackgroundFormat::WebP, true),
        _ => return None,
    };
    Some(RecognizedFile::Minimap {
        map_id,
        index,
        format,
        high_density,
    })
}

fn recognize_zone(name: &str) -> Option<RecognizedFile> {
    let body = name.strip_prefix('m')?;
    let (map_id, tail) = parse_leading_number(body, MAX_MAP_ID)?;
    let tail = tail.strip_prefix("_zone")?;
    let (zone, tail) = parse_leading_number(tail, 9_999)?;
    if zone == 0 {
        return None;
    }
    let (page, extension) = if let Some(extension) = tail.strip_prefix('.') {
        (0, extension)
    } else {
        let tail = tail.strip_prefix('_')?;
        let (page, extension) =
            parse_leading_number(tail, u32::from(MAX_SOURCE_ATLAS_PAGE))?;
        let page = u16::try_from(page)
            .ok()
            .filter(|value| (1..=MAX_SOURCE_ATLAS_PAGE).contains(value))?;
        (page, extension.strip_prefix('.')?)
    };
    let kind = match extension {
        "xml" => ZoneFileKind::Xml,
        "pkm" => ZoneFileKind::Texture(ZoneTextureFormat::Pkm),
        "png" => ZoneFileKind::Texture(ZoneTextureFormat::Png),
        "pvr" => ZoneFileKind::Texture(ZoneTextureFormat::Pvr),
        "pvr.ccz" => ZoneFileKind::Texture(ZoneTextureFormat::PvrCcz),
        "webp" => ZoneFileKind::Texture(ZoneTextureFormat::WebP),
        _ => return None,
    };
    Some(RecognizedFile::Zone {
        map_id,
        zone,
        page,
        kind,
    })
}

fn parse_number_between(value: &str, prefix: &str, suffix: &str) -> Option<u32> {
    let number = value.strip_prefix(prefix)?.strip_suffix(suffix)?;
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    number.parse().ok().filter(|value| *value <= MAX_MAP_ID)
}

fn parse_leading_number(value: &str, maximum: u32) -> Option<(u32, &str)> {
    let length = value
        .bytes()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if length == 0 {
        return None;
    }
    let number = value[..length]
        .parse()
        .ok()
        .filter(|value| *value <= maximum)?;
    Some((number, &value[length..]))
}

fn split_archive_path(path: &str) -> Result<(String, String), CommandError> {
    let (root, basename) = path.rsplit_once('/').unwrap_or(("", path));
    if basename.is_empty() {
        return Err(invalid(format!("地图资源归档文件缺少 basename：{path}")));
    }
    Ok((root.into(), basename.into()))
}

fn recognize_source_path(root: &str, basename: &str) -> (String, String, Option<RecognizedFile>) {
    if let Some(recognized) = recognize_basename(basename) {
        return (root.to_owned(), basename.to_owned(), Some(recognized));
    }
    let (parent, directory) = root.rsplit_once('/').unwrap_or(("", root));
    let Some(map_id) = area_mask_directory_map_id(directory) else {
        return (root.to_owned(), basename.to_owned(), None);
    };
    let Some(recognized) = recognize_area_mask_file(map_id, basename) else {
        return (root.to_owned(), basename.to_owned(), None);
    };
    (
        parent.to_owned(),
        format!("{directory}/{basename}"),
        Some(recognized),
    )
}

fn area_mask_directory_map_id(name: &str) -> Option<u32> {
    let prefix = name.get(..3)?;
    if !prefix.eq_ignore_ascii_case("map") {
        return None;
    }
    name.get(3..)?
        .parse::<u32>()
        .ok()
        .filter(|map_id| *map_id <= MAX_MAP_ID)
}

fn recognize_area_mask_file(map_id: u32, name: &str) -> Option<RecognizedFile> {
    let (stem, extension) = name.rsplit_once('.')?;
    if !extension.eq_ignore_ascii_case("png") {
        return None;
    }
    if stem.len() < 4 || !stem.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let area_id = stem
        .parse::<u32>()
        .ok()
        .filter(|area_id| *area_id < MAX_AREA_COUNT)?;
    (format!("{area_id:04}") == stem).then_some(RecognizedFile::AreaMask { map_id, area_id })
}

fn read_limited(reader: &mut impl Read, label: &str) -> Result<Vec<u8>, CommandError> {
    let mut bytes = Vec::new();
    let maximum = map_entry_byte_limit(&label.to_ascii_lowercase());
    reader
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| invalid(format!("无法读取受管原生资源 {label}：{error}")))?;
    if bytes.len() as u64 > maximum {
        return Err(limit(format!("受管原生资源 {label} 解压后超过 {maximum} 字节")));
    }
    Ok(bytes)
}

fn verify_regular_source_file(path: &Path, expected_size: u64) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法复核原生资源 {}：{error}", path.display())))?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() != expected_size {
        return Err(invalid(format!(
            "原生资源在盘点和读取之间发生变化：{}",
            path.display()
        )));
    }
    Ok(())
}

fn checked_source_total(current: u64, added: u64) -> Result<u64, CommandError> {
    let total = current
        .checked_add(added)
        .ok_or_else(|| limit("受管原生资源总体积计算溢出"))?;
    if total > MAX_ARCHIVE_BYTES {
        return Err(limit("受管原生资源总体积超过 2 GiB"));
    }
    Ok(total)
}

pub(super) fn update_source_fingerprint(hasher: &mut Sha256, path: &str, bytes: &[u8]) {
    hasher.update((path.len() as u64).to_le_bytes());
    hasher.update(path.as_bytes());
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(Sha256::digest(bytes));
}

pub(super) fn source_logical_path(prepared: &PreparedSource, basename: &str) -> String {
    prepared
        .source_paths_by_basename
        .get(basename)
        .cloned()
        .unwrap_or_else(|| basename.into())
}
