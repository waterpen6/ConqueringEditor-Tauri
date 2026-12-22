use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use domain::{
    ArtifactMigrationReport, CanonicalCountryVisualProject, CapabilityEntry, CommandError,
    ValidationIssue,
};
use serde::{Deserialize, Serialize};

use crate::{path_security::is_link_like, validate_operation_id, write_atomic};

const SESSION_CHECKPOINT_DIRECTORY: &str = "session-checkpoints";
const SESSION_CHECKPOINT_KIND: &str = "project-session-checkpoint";
const SESSION_CHECKPOINT_VERSION: u32 = 6;
const MIN_SESSION_CHECKPOINT_VERSION: u32 = 1;
pub(crate) const MAX_SESSION_CHECKPOINT_BYTES: u64 = 8 * 1024 * 1024;
const MAX_SESSION_CHECKPOINTS: usize = 10_000;
pub(crate) const MAX_SESSION_RESOURCES: usize = 512;
const MAX_MIGRATION_IGNORED_FILE_COUNT: usize = 10_000;
const MAX_MIGRATION_V4_IGNORED_FILE_COUNT: usize = 50_000;
const MAX_MIGRATION_V4_FILE_COUNT: usize = 50_000;
const MAX_MANAGED_RESOURCE_PROVIDERS: usize = 128;
const MAX_MANAGED_RESOURCE_CACHE_BYTES: usize = 384 * 1024;
const MAX_PATH_TEXT_BYTES: usize = 32 * 1024;
const MAX_FORMAT_BYTES: usize = 80;
const MAX_RESOURCE_TOMBSTONE_BYTES: u64 = 4 * 1024;
const MAX_RESOURCE_TOMBSTONE_METADATA: usize = 16;
const MAX_RESOURCE_TOMBSTONE_METADATA_KEY_BYTES: usize = 64;
const MAX_RESOURCE_TOMBSTONE_METADATA_VALUE_BYTES: usize = 512;
const JSON_SAFE_INTEGER_MAX: u64 = 9_007_199_254_740_991;

const EMPTY_PIXEL_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

pub const PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE: &str =
    ".project-session-resource-tombstone.json";
const PROJECT_SESSION_RESOURCE_TOMBSTONE_KIND: &str = "project-session-resource-tombstone";
const PROJECT_SESSION_RESOURCE_TOMBSTONE_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectSessionResourceKind {
    ProjectArtifact,
    Scenario,
    ScenarioEvents,
    ManagedProjectResource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectSessionResourceVersionPresence {
    Present,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectSessionResourceTombstone {
    pub version: u32,
    pub kind: String,
    pub resource_id: String,
    pub resource_kind: ProjectSessionResourceKind,
    pub format: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectSessionResource {
    pub resource_id: String,
    pub resource_kind: ProjectSessionResourceKind,
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_artifact_sha256: Option<String>,
    pub current_version: String,
    pub saved_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployed_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_baseline_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_report: Option<ArtifactMigrationReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManagedResourceCheckpointCache {
    pub provider_ids: Vec<String>,
    pub source_tree_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_schema: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub working_copy_sha256: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub project_artifact_capabilities: BTreeMap<String, ProjectArtifactCapabilityCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_visual_projection: Option<CountryVisualProjectionCheckpoint>,
    pub capabilities: Vec<CapabilityEntry>,
    pub warnings: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectArtifactCapabilityCheckpoint {
    pub current_version: String,
    pub working_copy_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_history_sha256: Option<String>,
    pub capabilities: Vec<CapabilityEntry>,
    pub capabilities_by_map: BTreeMap<u32, Vec<CapabilityEntry>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountryVisualProjectionCheckpoint {
    pub resource_id: String,
    pub current_version: String,
    pub working_copy_sha256: String,
    pub project: CanonicalCountryVisualProject,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectSessionCheckpoint {
    pub version: u32,
    pub kind: String,
    pub session_id: String,
    pub owner_pid: u32,
    pub project_root: String,
    pub working_copy_root: String,
    pub revision: u64,
    pub updated_at_unix_ms: u64,
    pub resources: Vec<ProjectSessionResource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_resource_cache: Option<ManagedResourceCheckpointCache>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_adoptions: Vec<String>,
}

impl ProjectSessionCheckpoint {
    pub fn new(
        session_id: impl Into<String>,
        project_root: &Path,
        working_copy_root: &Path,
        revision: u64,
        mut resources: Vec<ProjectSessionResource>,
        managed_resource_cache: Option<ManagedResourceCheckpointCache>,
        mut pending_adoptions: Vec<String>,
    ) -> Result<Self, CommandError> {
        let working_copy_root =
            canonical_regular_directory(working_copy_root, "项目会话检查点的工作副本根目录")?;
        let project_root = canonical_regular_directory(project_root, "项目会话检查点的工程根目录")?;
        resources.sort_by(|left, right| left.resource_id.cmp(&right.resource_id));
        pending_adoptions.sort();
        pending_adoptions.dedup();
        let checkpoint = Self {
            version: SESSION_CHECKPOINT_VERSION,
            kind: SESSION_CHECKPOINT_KIND.into(),
            session_id: session_id.into(),
            owner_pid: std::process::id(),
            project_root: path_text(&project_root, "工程根目录")?,
            working_copy_root: path_text(&working_copy_root, "工作副本根目录")?,
            revision,
            updated_at_unix_ms: current_unix_ms()?,
            resources,
            managed_resource_cache,
            pending_adoptions,
        };
        match validate_checkpoint(&checkpoint, &working_copy_root) {
            Ok(()) => Ok(checkpoint),
            Err(error) if error.code == "SESSION_CHECKPOINT_CACHE_LIMIT" => {
                Ok(checkpoint_with_bounded_cache(&checkpoint, &working_copy_root)?.into_owned())
            }
            Err(error) => Err(error),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectSessionCheckpointStatus {
    Valid,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSessionCheckpointEntry {
    pub path: PathBuf,
    pub status: ProjectSessionCheckpointStatus,
    pub checkpoint: Option<ProjectSessionCheckpoint>,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectSessionCheckpointReport {
    pub entries: Vec<ProjectSessionCheckpointEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectSessionCheckpointSortKey {
    project_root: String,
    updated_at_unix_ms: u64,
}

impl ProjectSessionCheckpointReport {
    pub fn valid_checkpoints(&self) -> impl Iterator<Item = &ProjectSessionCheckpoint> {
        self.entries
            .iter()
            .filter_map(|entry| entry.checkpoint.as_ref())
    }
}

pub fn working_copy_locator(
    working_copy_root: &Path,
    version_path: &Path,
) -> Result<String, CommandError> {
    let root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    let (unresolved_root, unresolved_relative) = version_path
        .strip_prefix(working_copy_root)
        .map(|relative| (working_copy_root, relative))
        .or_else(|_| {
            version_path
                .strip_prefix(&root)
                .map(|relative| (root.as_path(), relative))
        })
        .map_err(|_| checkpoint_error("工作副本版本路径必须直接位于受控工作副本根目录内"))?;
    let unresolved_locator = normalize_locator(unresolved_relative)?;
    validate_locator_directory_unresolved(unresolved_root, &unresolved_locator)?;
    let version_path = fs::canonicalize(version_path)
        .map_err(|error| checkpoint_error(format!("无法解析检查点引用的工作副本版本：{error}")))?;
    let relative = version_path
        .strip_prefix(&root)
        .map_err(|_| checkpoint_error("工作副本版本路径越出受控工作副本根目录"))?;
    let locator = normalize_locator(relative)?;
    validate_locator_directory(&root, &locator)?;
    Ok(locator)
}

pub fn resolve_working_copy_locator(
    working_copy_root: &Path,
    locator: &str,
) -> Result<PathBuf, CommandError> {
    let root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    validate_locator_directory(&root, locator)
}

pub fn encode_project_session_resource_tombstone(
    resource_id: &str,
    resource_kind: ProjectSessionResourceKind,
    format: &str,
) -> Result<Vec<u8>, CommandError> {
    encode_project_session_resource_tombstone_with_metadata(
        resource_id,
        resource_kind,
        format,
        BTreeMap::new(),
    )
}

pub fn encode_project_session_resource_tombstone_with_metadata(
    resource_id: &str,
    resource_kind: ProjectSessionResourceKind,
    format: &str,
    metadata: BTreeMap<String, String>,
) -> Result<Vec<u8>, CommandError> {
    validate_project_session_resource_id(resource_id)?;
    validate_format(format)?;
    validate_tombstone_metadata(&metadata)?;
    let tombstone = ProjectSessionResourceTombstone {
        version: PROJECT_SESSION_RESOURCE_TOMBSTONE_VERSION,
        kind: PROJECT_SESSION_RESOURCE_TOMBSTONE_KIND.into(),
        resource_id: resource_id.into(),
        resource_kind,
        format: format.into(),
        metadata,
    };
    let mut bytes = serde_json::to_vec_pretty(&tombstone)
        .map_err(|error| checkpoint_error(format!("无法编码资源 tombstone：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_RESOURCE_TOMBSTONE_BYTES {
        return Err(checkpoint_error("资源 tombstone 超过 4 KiB 安全上限"));
    }
    Ok(bytes)
}

pub fn read_project_session_resource_tombstone(
    working_copy_root: &Path,
    resource: &ProjectSessionResource,
    locator: &str,
) -> Result<Option<ProjectSessionResourceTombstone>, CommandError> {
    let version_path = resolve_working_copy_locator(working_copy_root, locator)?;
    inspect_resource_tombstone(&version_path, resource)
}

pub fn project_session_resource_version_presence(
    working_copy_root: &Path,
    resource: &ProjectSessionResource,
    locator: &str,
) -> Result<ProjectSessionResourceVersionPresence, CommandError> {
    let root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    project_session_resource_version_presence_in_root(&root, resource, locator)
}

fn project_session_resource_version_presence_in_root(
    working_copy_root: &Path,
    resource: &ProjectSessionResource,
    locator: &str,
) -> Result<ProjectSessionResourceVersionPresence, CommandError> {
    validate_project_session_resource_id(&resource.resource_id)?;
    validate_format(&resource.format)?;
    let version_path = validate_locator_directory(working_copy_root, locator)?;
    inspect_resource_version_presence(&version_path, resource)
}

pub fn write_project_session_checkpoint(
    working_copy_root: &Path,
    checkpoint: &ProjectSessionCheckpoint,
) -> Result<PathBuf, CommandError> {
    let root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    let mut checkpoint = checkpoint_with_bounded_cache(checkpoint, &root)?;
    let checkpoint_root = ensure_checkpoint_root(&root)?;
    let path = checkpoint_root.join(format!("{}.json", checkpoint.session_id));
    reject_unsafe_existing_file(&path)?;
    let mut bytes = serde_json::to_vec(checkpoint.as_ref())
        .map_err(|error| checkpoint_error(format!("无法编码项目会话检查点：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_SESSION_CHECKPOINT_BYTES
        && checkpoint.managed_resource_cache.is_some()
    {
        checkpoint.to_mut().managed_resource_cache = None;
        bytes = serde_json::to_vec(checkpoint.as_ref())
            .map_err(|error| checkpoint_error(format!("无法编码项目会话检查点：{error}")))?;
        bytes.push(b'\n');
    }
    if bytes.len() as u64 > MAX_SESSION_CHECKPOINT_BYTES {
        return Err(checkpoint_error(format!("项目会话检查点为 {} 字节，超过 {} MiB 安全上限",
            bytes.len(), MAX_SESSION_CHECKPOINT_BYTES / (1024 * 1024))));
    }
    write_atomic(&path, &bytes).map_err(|error| {
        checkpoint_error(format!("无法持久化项目会话检查点：{}", error.message))
    })?;
    Ok(path)
}

fn checkpoint_with_bounded_cache<'a>(
    checkpoint: &'a ProjectSessionCheckpoint,
    root: &Path,
) -> Result<std::borrow::Cow<'a, ProjectSessionCheckpoint>, CommandError> {
    match validate_checkpoint(checkpoint, root) {
        Ok(()) => return Ok(std::borrow::Cow::Borrowed(checkpoint)),
        Err(error) if error.code == "SESSION_CHECKPOINT_CACHE_LIMIT" => {}
        Err(error) => return Err(error),
    }
    let mut bounded = checkpoint.clone();
    if let Some(cache) = bounded.managed_resource_cache.as_mut() {
        cache.country_visual_projection = None;
    }
    match validate_checkpoint(&bounded, root) {
        Ok(()) => {}
        Err(error) if error.code == "SESSION_CHECKPOINT_CACHE_LIMIT" => {
            bounded.managed_resource_cache = None;
            validate_checkpoint(&bounded, root)?;
        }
        Err(error) => return Err(error),
    }
    eprintln!("[session-checkpoint] oversized derived cache omitted; resource state retained");
    Ok(std::borrow::Cow::Owned(bounded))
}

pub fn scan_project_session_checkpoints(
    working_copy_root: &Path,
) -> Result<ProjectSessionCheckpointReport, CommandError> {
    scan_checkpoints(working_copy_root, false)
}


pub fn scan_relocatable_project_session_checkpoints(
    working_copy_root: &Path,
) -> Result<ProjectSessionCheckpointReport, CommandError> {
    scan_checkpoints(working_copy_root, true)
}

fn scan_checkpoints(
    working_copy_root: &Path,
    allow_root_relocation: bool,
) -> Result<ProjectSessionCheckpointReport, CommandError> {
    let Some((root, checkpoint_root, mut entries)) = checkpoint_entries(working_copy_root)? else {
        return Ok(ProjectSessionCheckpointReport::default());
    };
    entries.sort_by_key(|entry| entry.file_name());

    Ok(ProjectSessionCheckpointReport {
        entries: inspect_checkpoint_entries(&entries, |entry|
            classify_checkpoint_entry(&root, &checkpoint_root, entry, allow_root_relocation))?,
    })
}

pub fn latest_project_session_checkpoint(
    working_copy_root: &Path,
    project_root: &Path,
) -> Result<Option<ProjectSessionCheckpoint>, CommandError> {
    let expected_project_root = path_text(
        &canonical_regular_directory(project_root, "工程根目录")?,
        "工程根目录",
    )?;
    let Some((root, checkpoint_root, entries)) = checkpoint_entries(working_copy_root)? else {
        return Ok(None);
    };
    let times = inspect_checkpoint_entries(&entries, |entry| {
            let bytes = read_checkpoint_candidate(&entry.path()).ok()?;
            let key = serde_json::from_slice::<ProjectSessionCheckpointSortKey>(&bytes).ok()?;
            (key.project_root == expected_project_root)
                .then_some(key.updated_at_unix_ms)
        })?;
    let mut candidates = times.into_iter().enumerate()
        .filter_map(|(index, time)| time.map(|time| (time, index)))
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| entries[right.1].file_name().cmp(&entries[left.1].file_name()))
    });
    for (_, index) in candidates {
        if let Some(checkpoint) =
            classify_checkpoint_entry(&root, &checkpoint_root, &entries[index], false).checkpoint
        {
            return Ok(Some(checkpoint));
        }
    }
    Ok(None)
}

fn inspect_checkpoint_entries<T: Send>(
    entries: &[fs::DirEntry],
    inspect: impl Fn(&fs::DirEntry) -> T + Sync,
) -> Result<Vec<T>, CommandError> {
    
    
    
    let largest_entry = entries.iter().map(|entry| entry.metadata()
        .map(|metadata| metadata.len().min(MAX_SESSION_CHECKPOINT_BYTES).max(1))
        .unwrap_or(MAX_SESSION_CHECKPOINT_BYTES)).max().unwrap_or(1);
    let input_budget = 4 * MAX_SESSION_CHECKPOINT_BYTES;
    let workers = std::thread::available_parallelism()
        .map(|count| count.get().div_ceil(2).min(8)).unwrap_or(1)
        .min((input_budget / largest_entry) as usize).max(1);
    if entries.len() < 8 || workers == 1 {
        return Ok(entries.iter().map(inspect).collect());
    }
    std::thread::scope(|scope| {
        let inspect = &inspect;
        let tasks = entries.chunks(entries.len().div_ceil(workers))
            .map(|chunk| scope.spawn(move || chunk.iter().map(inspect).collect::<Vec<_>>()))
            .collect::<Vec<_>>();
        let mut results = Vec::with_capacity(entries.len());
        let mut failed = false;
        for task in tasks {
            match task.join() {
                Ok(batch) => results.extend(batch),
                Err(_) => failed = true,
            }
        }
        if failed { return Err(checkpoint_error("项目会话检查点扫描线程意外终止")); }
        Ok(results)
    })
}

fn checkpoint_entries(
    working_copy_root: &Path,
) -> Result<Option<(PathBuf, PathBuf, Vec<fs::DirEntry>)>, CommandError> {
    let root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    let checkpoint_root = root.join(SESSION_CHECKPOINT_DIRECTORY);
    let metadata = match fs::symlink_metadata(&checkpoint_root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(checkpoint_error(format!(
                "无法读取项目会话检查点目录：{error}"
            )));
        }
    };
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(checkpoint_error("项目会话检查点根路径必须是非符号链接目录"));
    }
    let checkpoint_root = fs::canonicalize(&checkpoint_root)
        .map_err(|error| checkpoint_error(format!("无法解析项目会话检查点目录：{error}")))?;
    if checkpoint_root.parent() != Some(root.as_path()) {
        return Err(checkpoint_error("项目会话检查点目录越出受控工作副本根目录"));
    }
    let entries = fs::read_dir(&checkpoint_root)
        .map_err(|error| checkpoint_error(format!("无法枚举项目会话检查点：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| checkpoint_error(format!("无法读取项目会话检查点项：{error}")))?;
    if entries.len() > MAX_SESSION_CHECKPOINTS {
        return Err(checkpoint_error(format!(
            "项目会话检查点数量不能超过 {MAX_SESSION_CHECKPOINTS}"
        )));
    }
    Ok(Some((root, checkpoint_root, entries)))
}

fn read_checkpoint_candidate(path: &Path) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| checkpoint_error(format!("无法读取项目会话检查点元数据：{error}")))?;
    if is_link_like(&metadata)
        || !metadata.is_file()
        || metadata.len() > MAX_SESSION_CHECKPOINT_BYTES
    {
        return Err(checkpoint_error("项目会话检查点必须是受限大小的普通文件"));
    }
    use std::io::Read;
    let file = fs::File::open(path)
        .map_err(|error| checkpoint_error(format!("无法读取项目会话检查点：{error}")))?;
    let mut bytes = Vec::new();
    file.take(MAX_SESSION_CHECKPOINT_BYTES + 1).read_to_end(&mut bytes)
        .map_err(|error| checkpoint_error(format!("无法读取项目会话检查点：{error}")))?;
    if bytes.len() as u64 > MAX_SESSION_CHECKPOINT_BYTES {
        return Err(checkpoint_error("项目会话检查点超过大小上限"));
    }
    Ok(bytes)
}

pub fn checkpoint_references_transaction(
    checkpoint: &ProjectSessionCheckpoint,
    operation_id: &str,
) -> bool {
    if validate_operation_id(operation_id).is_err() {
        return false;
    }
    let prefix = format!("transactions/{operation_id}");
    checkpoint.resources.iter().any(|resource| {
        locator_matches_transaction(&resource.current_version, &prefix)
            || locator_matches_transaction(&resource.saved_version, &prefix)
            || resource
                .deployed_version
                .as_deref()
                .is_some_and(|version| locator_matches_transaction(version, &prefix))
    })
}

fn classify_checkpoint_entry(
    root: &Path,
    checkpoint_root: &Path,
    entry: &fs::DirEntry,
    allow_root_relocation: bool,
) -> ProjectSessionCheckpointEntry {
    let path = entry.path();
    let invalid = |message: String| ProjectSessionCheckpointEntry {
        path: path.clone(),
        status: ProjectSessionCheckpointStatus::Invalid,
        checkpoint: None,
        message,
    };
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) => return invalid(format!("无法读取项目会话检查点元数据：{error}")),
    };
    if is_link_like(&metadata)
        || !metadata.is_file()
        || metadata.len() > MAX_SESSION_CHECKPOINT_BYTES
    {
        return invalid("项目会话检查点必须是受限大小的普通文件".into());
    }
    let canonical = match fs::canonicalize(&path) {
        Ok(canonical) => canonical,
        Err(error) => return invalid(format!("无法解析项目会话检查点：{error}")),
    };
    if canonical.parent() != Some(checkpoint_root) {
        return invalid("项目会话检查点越出受控目录".into());
    }
    let file_session_id = match path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".json"))
    {
        Some(value) if validate_operation_id(value).is_ok() => value,
        _ => return invalid("项目会话检查点文件名不是有效会话 ID".into()),
    };
    let bytes = match read_checkpoint_candidate(&path) {
        Ok(bytes) => bytes,
        Err(error) => return invalid(error.message),
    };
    let mut checkpoint = match serde_json::from_slice::<ProjectSessionCheckpoint>(&bytes) {
        Ok(checkpoint) => checkpoint,
        Err(error) => return invalid(format!("项目会话检查点 JSON 无效：{error}")),
    };
    if checkpoint.session_id != file_session_id {
        return invalid("项目会话检查点会话 ID 与文件名不一致".into());
    }
    if let Err(error) = validate_path_text(&checkpoint.working_copy_root, "工作副本根目录") {
        return invalid(error.message);
    }
    let current_root = match path_text(root, "工作副本根目录") {
        Ok(value) => value,
        Err(error) => return invalid(error.message),
    };
    let relocated = allow_root_relocation && checkpoint.working_copy_root != current_root;
    
    if relocated { checkpoint.working_copy_root = current_root; }
    if let Err(error) = validate_checkpoint(&checkpoint, root) {
        return invalid(error.message);
    }
    ProjectSessionCheckpointEntry {
        path,
        status: ProjectSessionCheckpointStatus::Valid,
        checkpoint: Some(checkpoint),
        message: if relocated {
            "项目会话检查点已按当前受控根目录复检，原检查点保留".into()
        } else {
            "项目会话检查点已通过结构与工作副本路径复检".into()
        },
    }
}

fn validate_checkpoint(
    checkpoint: &ProjectSessionCheckpoint,
    working_copy_root: &Path,
) -> Result<(), CommandError> {
    if !(MIN_SESSION_CHECKPOINT_VERSION..=SESSION_CHECKPOINT_VERSION)
        .contains(&checkpoint.version)
        || checkpoint.kind != SESSION_CHECKPOINT_KIND
    {
        return Err(checkpoint_error("项目会话检查点版本或类型不受支持"));
    }
    if checkpoint.version == MIN_SESSION_CHECKPOINT_VERSION
        && checkpoint.managed_resource_cache.is_some()
    {
        return Err(checkpoint_error(
            "旧版项目会话检查点不能声明受管资源缓存契约",
        ));
    }
    validate_operation_id(&checkpoint.session_id)
        .map_err(|_| checkpoint_error("项目会话检查点包含无效会话 ID"))?;
    if checkpoint.owner_pid == 0 {
        return Err(checkpoint_error("项目会话检查点包含无效进程 ID"));
    }
    if checkpoint.revision == 0 {
        return Err(checkpoint_error("项目会话检查点 revision 必须大于 0"));
    }
    if checkpoint.updated_at_unix_ms == 0 || checkpoint.updated_at_unix_ms > JSON_SAFE_INTEGER_MAX {
        return Err(checkpoint_error("项目会话检查点时间戳无效"));
    }
    validate_path_text(&checkpoint.project_root, "工程根目录")?;
    validate_path_text(&checkpoint.working_copy_root, "工作副本根目录")?;
    if checkpoint.working_copy_root != path_text(working_copy_root, "工作副本根目录")? {
        return Err(checkpoint_error(
            "项目会话检查点声明的工作副本根目录与当前受控根目录不一致",
        ));
    }
    if checkpoint.resources.len() > MAX_SESSION_RESOURCES {
        return Err(checkpoint_error(format!(
            "项目会话检查点资源数量不能超过 {MAX_SESSION_RESOURCES}"
        )));
    }
    let mut resource_ids = BTreeSet::new();
    let mut managed_resource_ids = BTreeSet::new();
    for resource in &checkpoint.resources {
        validate_project_session_resource_in_root(working_copy_root, resource)?;
        if !resource_ids.insert(resource.resource_id.as_str()) {
            return Err(checkpoint_error("项目会话检查点包含重复资源 ID"));
        }
        if resource.resource_kind == ProjectSessionResourceKind::ManagedProjectResource {
            managed_resource_ids.insert(resource.resource_id.as_str());
        }
    }
    if checkpoint
        .resources
        .windows(2)
        .any(|resources| resources[0].resource_id >= resources[1].resource_id)
    {
        return Err(checkpoint_error(
            "项目会话检查点资源必须按 ID 严格排序且唯一",
        ));
    }
    if let Some(cache) = &checkpoint.managed_resource_cache {
        validate_managed_resource_cache(cache, &managed_resource_ids, &checkpoint.resources)?;
    }
    for operation_id in &checkpoint.pending_adoptions {
        validate_operation_id(operation_id)
            .map_err(|_| checkpoint_error("项目会话检查点包含无效待接管操作 ID"))?;
        if !checkpoint_references_transaction(checkpoint, operation_id) {
            return Err(checkpoint_error(
                "项目会话检查点的待接管操作没有被任何当前、已保存或已部署资源引用",
            ));
        }
    }
    if checkpoint
        .pending_adoptions
        .windows(2)
        .any(|operations| operations[0] >= operations[1])
    {
        return Err(checkpoint_error(
            "项目会话检查点待接管操作必须严格排序且唯一",
        ));
    }
    Ok(())
}

fn validate_managed_resource_cache(
    cache: &ManagedResourceCheckpointCache,
    managed_resource_ids: &BTreeSet<&str>,
    resources: &[ProjectSessionResource],
) -> Result<(), CommandError> {
    if cache.provider_ids.is_empty()
        || cache.provider_ids.len() > MAX_MANAGED_RESOURCE_PROVIDERS
    {
        return Err(checkpoint_error("受管资源缓存的 Provider 数量无效"));
    }
    for provider_id in &cache.provider_ids {
        validate_operation_id(provider_id)
            .map_err(|_| checkpoint_error("受管资源缓存包含无效 Provider ID"))?;
    }
    if cache
        .provider_ids
        .windows(2)
        .any(|providers| providers[0] >= providers[1])
    {
        return Err(checkpoint_error(
            "受管资源缓存 Provider 必须按 ID 严格排序且唯一",
        ));
    }
    if !crate::directory_tree::is_sha256(&cache.source_tree_sha256) {
        return Err(checkpoint_error(
            "受管资源缓存来源树摘要必须是 64 位小写 SHA-256",
        ));
    }
    if let Some(schema) = &cache.restore_schema {
        validate_format(schema)
            .map_err(|_| checkpoint_error("受管资源缓存的恢复校验模式无效"))?;
    }
    let provider_ids = cache
        .provider_ids
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    for (resource_id, sha256) in &cache.working_copy_sha256 {
        if !provider_ids.contains(resource_id.as_str()) {
            return Err(checkpoint_error(
                "受管资源缓存的工作副本摘要引用了未知 Provider",
            ));
        }
        if !crate::directory_tree::is_sha256(sha256) {
            return Err(checkpoint_error(
                "受管资源缓存的工作副本摘要必须是 64 位小写 SHA-256",
            ));
        }
    }
    for resource_id in managed_resource_ids {
        if !provider_ids.contains(resource_id) {
            return Err(checkpoint_error(
                "受管资源缓存没有覆盖检查点中的受管 Provider",
            ));
        }
    }
    for (resource_id, artifact) in &cache.project_artifact_capabilities {
        let Some(resource) = resources.iter().find(|resource| {
            resource.resource_kind == ProjectSessionResourceKind::ProjectArtifact
                && resource.resource_id == *resource_id
        }) else {
            return Err(checkpoint_error(
                "工程制品能力缓存引用了未知项目制品资源",
            ));
        };
        if artifact.current_version != resource.current_version {
            return Err(checkpoint_error(
                "工程制品能力缓存与检查点工作副本版本不一致",
            ));
        }
        if !crate::directory_tree::is_sha256(&artifact.working_copy_sha256) {
            return Err(checkpoint_error(
                "工程制品能力缓存的工作副本摘要必须是 64 位小写 SHA-256",
            ));
        }
        if artifact
            .semantic_history_sha256
            .as_ref()
            .is_some_and(|sha256| !crate::directory_tree::is_sha256(sha256))
        {
            return Err(checkpoint_error(
                "工程制品能力缓存的语义历史摘要必须是 64 位小写 SHA-256",
            ));
        }
    }
    if let Some(projection) = &cache.country_visual_projection {
        let Some(resource) = resources.iter().find(|resource| {
            resource.resource_kind == ProjectSessionResourceKind::ManagedProjectResource
                && resource.resource_id == projection.resource_id
        }) else {
            return Err(checkpoint_error(
                "国家视觉投影缓存引用了未知受管资源",
            ));
        };
        if projection.current_version != resource.current_version
            || cache
                .working_copy_sha256
                .get(&projection.resource_id)
                .is_none_or(|sha256| sha256 != &projection.working_copy_sha256)
        {
            return Err(checkpoint_error(
                "国家视觉投影缓存与检查点工作副本版本或摘要不一致",
            ));
        }
        validate_country_visual_projection(projection)?;
    }
    let encoded = serde_json::to_vec(cache)
        .map_err(|error| checkpoint_error(format!("无法编码受管资源缓存契约：{error}")))?;
    if encoded.len() > MAX_MANAGED_RESOURCE_CACHE_BYTES {
        return Err(CommandError::new("SESSION_CHECKPOINT_CACHE_LIMIT",
            format!("受管资源缓存为 {} 字节，超过 {} KiB 派生缓存上限", encoded.len(), MAX_MANAGED_RESOURCE_CACHE_BYTES / 1024), true));
    }
    Ok(())
}

fn validate_country_visual_projection(
    projection: &CountryVisualProjectionCheckpoint,
) -> Result<(), CommandError> {
    validate_operation_id(&projection.resource_id)
        .map_err(|_| checkpoint_error("国家视觉投影缓存包含无效资源 ID"))?;
    if !crate::directory_tree::is_sha256(&projection.working_copy_sha256)
        || projection.project.atlases.len() > 512
    {
        return Err(checkpoint_error("国家视觉投影缓存的摘要或 Atlas 数量无效"));
    }
    let mut sprite_count = 0usize;
    for atlas in &projection.project.atlases {
        validate_path_text(&atlas.descriptor_file, "国家视觉 Atlas 描述路径")?;
        validate_path_text(&atlas.texture_file, "国家视觉 Atlas 纹理路径")?;
        if atlas.texture_width == 0 || atlas.texture_height == 0 {
            return Err(checkpoint_error("国家视觉投影缓存包含无效纹理尺寸"));
        }
        sprite_count = sprite_count
            .checked_add(atlas.sprites.len())
            .ok_or_else(|| checkpoint_error("国家视觉投影缓存 Sprite 数量溢出"))?;
        if sprite_count > 100_000 {
            return Err(checkpoint_error("国家视觉投影缓存 Sprite 数量超过安全上限"));
        }
        for sprite in &atlas.sprites {
            let invalid_reason = if sprite.name.is_empty() {
                Some("名称为空".to_owned())
            } else if sprite.name.len() > MAX_PATH_TEXT_BYTES {
                Some(format!("名称长度 {} 超过上限", sprite.name.len()))
            } else if !is_sha256_hex_case_insensitive(&sprite.pixel_sha256) {
                Some(format!("pixelSha256 长度或字符集无效：{}", sprite.pixel_sha256))
            } else {
                let Some(x_end) = sprite.x.checked_add(sprite.width) else {
                    return Err(checkpoint_error(format!(
                        "国家视觉投影缓存包含无效 Sprite 元数据：atlas={} sprite={}，X 坐标计算溢出",
                        atlas.descriptor_file, sprite.name
                    )));
                };
                let Some(y_end) = sprite.y.checked_add(sprite.height) else {
                    return Err(checkpoint_error(format!(
                        "国家视觉投影缓存包含无效 Sprite 元数据：atlas={} sprite={}，Y 坐标计算溢出",
                        atlas.descriptor_file, sprite.name
                    )));
                };
                let has_readable_pixels = sprite.width > 0
                    && sprite.height > 0
                    && x_end <= atlas.texture_width
                    && y_end <= atlas.texture_height;
                let uses_empty_pixel_digest =
                    sprite.pixel_sha256.eq_ignore_ascii_case(EMPTY_PIXEL_SHA256);
                if has_readable_pixels && uses_empty_pixel_digest {
                    Some("有效 Sprite 几何不能使用空像素摘要".to_owned())
                } else if !has_readable_pixels && !uses_empty_pixel_digest {
                    Some("不可读取的兼容 Sprite 几何必须使用空像素摘要".to_owned())
                } else {
                    None
                }
            };
            if let Some(reason) = invalid_reason {
                return Err(checkpoint_error(format!(
                    "国家视觉投影缓存包含无效 Sprite 元数据：atlas={} sprite={}，{}",
                    atlas.descriptor_file, sprite.name, reason
                )));
            }
        }
    }
    Ok(())
}

fn is_sha256_hex_case_insensitive(value: &str) -> bool {
    value.len() == 64
        && value.bytes().all(|byte| {
            byte.is_ascii_digit() || matches!(byte, b'a'..=b'f' | b'A'..=b'F')
        })
}

pub fn validate_project_session_resource_id(resource_id: &str) -> Result<(), CommandError> {
    validate_operation_id(resource_id).map_err(|_| {
        checkpoint_error(format!(
            "项目会话检查点包含无效资源 ID {resource_id:?}；资源 ID 必须为 1 到 80 位 ASCII 字母、数字、连字符或下划线，不能使用文件路径"
        ))
        .field("resourceId")
        .details(serde_json::json!({ "resourceId": resource_id, "maxLength": 80 }))
    })
}

pub(crate) fn validate_project_session_resource(
    working_copy_root: &Path,
    resource: &ProjectSessionResource,
) -> Result<(), CommandError> {
    let root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    validate_project_session_resource_in_root(&root, resource)
}

fn validate_project_session_resource_in_root(
    working_copy_root: &Path,
    resource: &ProjectSessionResource,
) -> Result<(), CommandError> {
    validate_project_session_resource_id(&resource.resource_id)?;
    validate_format(&resource.format)?;
    if let Some(source_path) = &resource.source_path {
        validate_path_text(source_path, "资源源路径")?;
    }
    if resource.source_artifact_sha256.is_some()
        && resource.resource_kind != ProjectSessionResourceKind::ProjectArtifact
    {
        return Err(checkpoint_error(
            "来源制品摘要只能附着在工程制品资源上",
        ));
    }
    if let Some(source_artifact_sha256) = &resource.source_artifact_sha256 {
        if !crate::directory_tree::is_sha256(source_artifact_sha256) {
            return Err(checkpoint_error(
                "来源制品摘要必须是 64 位小写 SHA-256",
            ));
        }
    }
    if resource.source_baseline_sha256.is_some()
        && !matches!(
            resource.resource_kind,
            ProjectSessionResourceKind::ManagedProjectResource
                | ProjectSessionResourceKind::Scenario
                | ProjectSessionResourceKind::ScenarioEvents
        )
    {
        return Err(checkpoint_error(
            "外部来源摘要只能附着在受管工程资源、场景或事件资源上",
        ));
    }
    if let Some(source_baseline_sha256) = &resource.source_baseline_sha256 {
        if !crate::directory_tree::is_sha256(source_baseline_sha256) {
            return Err(checkpoint_error(
                "资源外部来源摘要必须是 64 位小写 SHA-256",
            ));
        }
    }
    if let Some(report) = &resource.migration_report {
        if resource.resource_kind != ProjectSessionResourceKind::ProjectArtifact
            || !matches!(resource.format.as_str(), "native-v3" | "native-v4")
        {
            return Err(checkpoint_error(
                "迁移报告只能附着在 native-v3/v4 工程制品资源上",
            ));
        }
        validate_migration_report(report)?;
    }
    let mut version_locators = BTreeSet::from([
        resource.current_version.as_str(),
        resource.saved_version.as_str(),
    ]);
    if let Some(deployed_version) = &resource.deployed_version {
        version_locators.insert(deployed_version);
    }
    for locator in version_locators {
        project_session_resource_version_presence_in_root(
            working_copy_root,
            resource,
            locator,
        )?;
    }
    Ok(())
}

fn inspect_resource_version_presence(
    version_path: &Path,
    resource: &ProjectSessionResource,
) -> Result<ProjectSessionResourceVersionPresence, CommandError> {
    Ok(if inspect_resource_tombstone(version_path, resource)?.is_some() {
        ProjectSessionResourceVersionPresence::Absent
    } else {
        ProjectSessionResourceVersionPresence::Present
    })
}

fn inspect_resource_tombstone(
    version_path: &Path,
    resource: &ProjectSessionResource,
) -> Result<Option<ProjectSessionResourceTombstone>, CommandError> {
    let marker_path = version_path.join(PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE);
    let marker_metadata = match fs::symlink_metadata(&marker_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(checkpoint_error(format!(
                "无法检查资源 tombstone：{error}"
            )));
        }
    };
    if is_link_like(&marker_metadata)
        || !marker_metadata.is_file()
        || marker_metadata.len() == 0
        || marker_metadata.len() > MAX_RESOURCE_TOMBSTONE_BYTES
    {
        return Err(checkpoint_error(
            "资源 tombstone 必须是非链接、非空且不超过 4 KiB 的普通文件",
        ));
    }
    let entries = fs::read_dir(version_path)
        .map_err(|error| checkpoint_error(format!("无法枚举资源 tombstone 目录：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| checkpoint_error(format!("无法读取资源 tombstone 目录项：{error}")))?;
    if entries.len() != 1
        || entries[0].file_name().to_str() != Some(PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE)
    {
        return Err(checkpoint_error(
            "资源 tombstone 版本目录只能包含唯一 tombstone 清单",
        ));
    }
    let bytes = fs::read(&marker_path)
        .map_err(|error| checkpoint_error(format!("无法读取资源 tombstone：{error}")))?;
    if bytes.len() as u64 != marker_metadata.len() {
        return Err(checkpoint_error("资源 tombstone 在检查期间发生变化"));
    }
    let tombstone = serde_json::from_slice::<ProjectSessionResourceTombstone>(&bytes)
        .map_err(|error| checkpoint_error(format!("资源 tombstone JSON 无效：{error}")))?;
    validate_tombstone_metadata(&tombstone.metadata)?;
    if tombstone.version != PROJECT_SESSION_RESOURCE_TOMBSTONE_VERSION
        || tombstone.kind != PROJECT_SESSION_RESOURCE_TOMBSTONE_KIND
        || tombstone.resource_id != resource.resource_id
        || tombstone.resource_kind != resource.resource_kind
        || tombstone.format != resource.format
    {
        return Err(checkpoint_error(
            "资源 tombstone 的版本、身份、种类或格式与会话资源不一致",
        ));
    }
    Ok(Some(tombstone))
}

fn validate_tombstone_metadata(metadata: &BTreeMap<String, String>) -> Result<(), CommandError> {
    if metadata.len() > MAX_RESOURCE_TOMBSTONE_METADATA {
        return Err(checkpoint_error(format!(
            "资源 tombstone 元数据不能超过 {MAX_RESOURCE_TOMBSTONE_METADATA} 项"
        )));
    }
    for (key, value) in metadata {
        if key.is_empty()
            || key.len() > MAX_RESOURCE_TOMBSTONE_METADATA_KEY_BYTES
            || !key.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
            })
        {
            return Err(checkpoint_error("资源 tombstone 包含无效元数据键"));
        }
        if value.len() > MAX_RESOURCE_TOMBSTONE_METADATA_VALUE_BYTES
            || value.chars().any(|character| character.is_control())
        {
            return Err(checkpoint_error("资源 tombstone 包含过长或无效的元数据值"));
        }
    }
    Ok(())
}

fn validate_migration_report(report: &ArtifactMigrationReport) -> Result<(), CommandError> {
    let high_capacity_protocol = matches!(
        report.protocol.as_str(),
        "native-source-migration/v4" | "native-source-migration/v5" | "native-source-migration/v6" | "native-source-migration/v7"
    );
    let maximum_ignored_file_count = if high_capacity_protocol {
        MAX_MIGRATION_V4_IGNORED_FILE_COUNT
    } else {
        MAX_MIGRATION_IGNORED_FILE_COUNT
    };
    let maximum_file_count = if high_capacity_protocol {
        MAX_MIGRATION_V4_FILE_COUNT
    } else {
        MAX_SESSION_RESOURCES * 8
    };
    if !matches!(
        report.protocol.as_str(),
        "native-source-migration/v1"
            | "native-source-migration/v2"
            | "native-source-migration/v3"
            | "native-source-migration/v4"
            | "native-source-migration/v5"
            | "native-source-migration/v6"
            | "native-source-migration/v7"
    ) {
        return Err(checkpoint_error("项目会话检查点包含未知迁移报告协议"));
    }
    if !matches!(
        report.source_kind.as_str(),
        "archive" | "apk" | "directory" | "loose-file"
    ) {
        return Err(checkpoint_error("项目会话检查点包含未知迁移来源类型"));
    }
    validate_path_text(&report.source_root, "迁移来源根路径")?;
    if report.source_fingerprint.len() != 64
        || !report
            .source_fingerprint
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(checkpoint_error("项目会话检查点包含无效迁移来源指纹"));
    }
    if report.selected_files.is_empty()
        || report.selected_files.len() > maximum_file_count
        || report.generated_files.is_empty()
        || report.generated_files.len() > maximum_file_count
        || report.converted_files.len() > maximum_file_count
        || report.ignored_files.len() > 128
        || report.ignored_file_count > maximum_ignored_file_count
        || report.ignored_file_count < report.ignored_files.len()
    {
        return Err(checkpoint_error("项目会话检查点的迁移报告库存无效"));
    }
    for path in report
        .selected_files
        .iter()
        .chain(&report.generated_files)
        .chain(&report.ignored_files)
    {
        validate_path_text(path, "迁移报告文件路径")?;
    }
    for migration in &report.converted_files {
        validate_path_text(&migration.source_path, "迁移报告源文件路径")?;
        validate_path_text(&migration.target_path, "迁移报告目标文件路径")?;
        let legacy_operation = matches!(
            migration.operation.as_str(),
            "canonical-name"
                | "etc1-pkm-to-lossless-webp"
                | "downsample-2x-webp-to-lossless-webp"
                | "downsample-2x-png-to-lossless-webp"
                | "png-to-lossless-webp"
                | "rename-webp"
                | "legacy-tail-row-split"
                | "canonical-map-list"
                | "normalize-legacy-adjacency"
                | "normalize-area-economy"
        );
        let v2_operation = report.protocol == "native-source-migration/v2"
            && migration.operation == "compose-minimap-overview";
        let v3_operation = report.protocol == "native-source-migration/v3"
            && migration.operation == "zero-area-economy-fallback";
        let high_capacity_operation = high_capacity_protocol
            && matches!(
                migration.operation.as_str(),
                "zero-area-economy-fallback"
                    | "repack-legacy-atlas-to-zone-webp"
                    | "extract-atlas-area-mask-png"
            );
        let v5_operation = matches!(report.protocol.as_str(), "native-source-migration/v5" | "native-source-migration/v6" | "native-source-migration/v7")
            && matches!(
                migration.operation.as_str(),
                "repair-incompatible-area-records" | "rebuild-area-visuals-from-verified-grid"
            );
        let v6_operation = matches!(report.protocol.as_str(), "native-source-migration/v6" | "native-source-migration/v7")
            && matches!(migration.operation.as_str(), "preserve-2x-webp" | "preserve-2x-png-to-lossless-webp");
        let v7_operation = report.protocol == "native-source-migration/v7"
            && migration.operation == "exclude-stale-area-atlas-declarations";
        if !legacy_operation && !v2_operation && !v3_operation && !high_capacity_operation && !v5_operation && !v6_operation && !v7_operation {
            return Err(checkpoint_error(format!(
                "项目会话检查点包含未知迁移操作：{}（{}）",
                migration.operation, report.protocol
            )));
        }
    }
    Ok(())
}

fn ensure_checkpoint_root(root: &Path) -> Result<PathBuf, CommandError> {
    let path = root.join(SESSION_CHECKPOINT_DIRECTORY);
    fs::create_dir_all(&path)
        .map_err(|error| checkpoint_error(format!("无法创建项目会话检查点目录：{error}")))?;
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| checkpoint_error(format!("无法读取项目会话检查点目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(checkpoint_error("项目会话检查点根路径必须是非符号链接目录"));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| checkpoint_error(format!("无法解析项目会话检查点目录：{error}")))?;
    if canonical.parent() != Some(root) {
        return Err(checkpoint_error("项目会话检查点目录越出受控工作副本根目录"));
    }
    Ok(canonical)
}

pub(crate) fn canonical_regular_directory(
    path: &Path,
    label: &str,
) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| checkpoint_error(format!("无法读取{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(checkpoint_error(format!("{label}必须是非符号链接目录")));
    }
    fs::canonicalize(path).map_err(|error| checkpoint_error(format!("无法解析{label}：{error}")))
}

fn validate_locator_directory(root: &Path, locator: &str) -> Result<PathBuf, CommandError> {
    let relative = locator_path(locator)?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(component) = component else {
            return Err(checkpoint_error("工作副本相对定位包含不安全路径分量"));
        };
        current.push(component);
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            checkpoint_error(format!("无法读取检查点引用的工作副本版本：{error}"))
        })?;
        if is_link_like(&metadata) {
            return Err(checkpoint_error(
                "检查点引用的工作副本路径不能包含符号链接或重解析点",
            ));
        }
    }
    let metadata = fs::symlink_metadata(&current)
        .map_err(|error| checkpoint_error(format!("无法读取检查点引用的工作副本版本：{error}")))?;
    if !metadata.is_dir() {
        return Err(checkpoint_error("检查点引用的工作副本版本不是目录"));
    }
    let canonical = fs::canonicalize(&current)
        .map_err(|error| checkpoint_error(format!("无法解析检查点引用的工作副本版本：{error}")))?;
    if canonical == root || !canonical.starts_with(root) {
        return Err(checkpoint_error("检查点引用的工作副本版本越出受控根目录"));
    }
    Ok(canonical)
}

fn validate_locator_directory_unresolved(root: &Path, locator: &str) -> Result<(), CommandError> {
    let relative = locator_path(locator)?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(component) = component else {
            return Err(checkpoint_error("工作副本相对定位包含不安全路径分量"));
        };
        current.push(component);
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            checkpoint_error(format!("无法读取检查点引用的工作副本版本：{error}"))
        })?;
        if is_link_like(&metadata) {
            return Err(checkpoint_error(
                "检查点引用的工作副本路径不能包含符号链接或重解析点",
            ));
        }
    }
    Ok(())
}

fn normalize_locator(path: &Path) -> Result<String, CommandError> {
    let mut parts = Vec::new();
    for component in path.components() {
        let Component::Normal(component) = component else {
            return Err(checkpoint_error("工作副本相对定位包含不安全路径分量"));
        };
        let value = component
            .to_str()
            .ok_or_else(|| checkpoint_error("工作副本相对定位不是有效 UTF-8"))?;
        if value.is_empty() || value == "." || value == ".." {
            return Err(checkpoint_error("工作副本相对定位包含无效路径分量"));
        }
        parts.push(value);
    }
    if parts.is_empty() {
        return Err(checkpoint_error("工作副本相对定位不能为空"));
    }
    let locator = parts.join("/");
    if locator.len() > MAX_PATH_TEXT_BYTES {
        return Err(checkpoint_error("工作副本相对定位超过长度上限"));
    }
    Ok(locator)
}

fn locator_path(locator: &str) -> Result<PathBuf, CommandError> {
    if locator.is_empty()
        || locator.len() > MAX_PATH_TEXT_BYTES
        || locator.contains('\\')
        || locator.starts_with('/')
        || locator.ends_with('/')
        || locator
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(checkpoint_error("工作副本相对定位无效"));
    }
    let mut path = PathBuf::new();
    for part in locator.split('/') {
        path.push(part);
    }
    Ok(path)
}

fn locator_matches_transaction(locator: &str, prefix: &str) -> bool {
    locator == prefix
        || locator
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn reject_unsafe_existing_file(path: &Path) -> Result<(), CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_link_like(&metadata) || !metadata.is_file() => {
            Err(checkpoint_error("项目会话检查点目标必须是普通文件或不存在"))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(checkpoint_error(format!(
            "无法读取项目会话检查点目标：{error}"
        ))),
    }
}

fn validate_format(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > MAX_FORMAT_BYTES
        || !value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.')
        })
    {
        return Err(checkpoint_error("项目会话检查点包含无效资源格式"));
    }
    Ok(())
}

fn validate_path_text(value: &str, label: &str) -> Result<(), CommandError> {
    if value.is_empty() || value.len() > MAX_PATH_TEXT_BYTES || value.contains('\0') {
        return Err(checkpoint_error(format!("项目会话检查点的{label}无效")));
    }
    Ok(())
}

pub(crate) fn path_text(path: &Path, label: &str) -> Result<String, CommandError> {
    let value = path
        .to_str()
        .ok_or_else(|| checkpoint_error(format!("{label}不是有效 UTF-8")))?
        .to_owned();
    validate_path_text(&value, label)?;
    Ok(value)
}

fn current_unix_ms() -> Result<u64, CommandError> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| checkpoint_error("系统时间早于 Unix Epoch"))?
        .as_millis();
    let millis = u64::try_from(millis).map_err(|_| checkpoint_error("系统时间戳超出 u64 范围"))?;
    if millis == 0 || millis > JSON_SAFE_INTEGER_MAX {
        return Err(checkpoint_error("系统时间戳超出 JSON 安全整数范围"));
    }
    Ok(millis)
}

fn checkpoint_error(message: impl Into<String>) -> CommandError {
    CommandError::new("SESSION_CHECKPOINT_FAILED", message, true)
}

#[cfg(test)]
mod loading_scan_tests {
    use super::*;

    #[test]
    fn parallel_scan_keeps_order_legacy_versions_and_invalid_latest_fallback() {
        let working = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        for index in 0..32 {
            let mut checkpoint = ProjectSessionCheckpoint::new(
                format!("session-{index:02}"), project.path(), working.path(), 1,
                Vec::new(), None, Vec::new(),
            ).unwrap();
            checkpoint.updated_at_unix_ms = 1000 + index / 2;
            if index == 0 { checkpoint.version = 1; }
            let path = write_project_session_checkpoint(working.path(), &checkpoint).unwrap();
            if index == 31 {
                checkpoint.revision = 0;
                fs::write(path, serde_json::to_vec(&checkpoint).unwrap()).unwrap();
            }
        }
        let mut unrelated = ProjectSessionCheckpoint::new("unrelated", other.path(), working.path(), 1,
            Vec::new(), None, Vec::new()).unwrap();
        unrelated.updated_at_unix_ms = 2000;
        write_project_session_checkpoint(working.path(), &unrelated).unwrap();
        fs::write(working.path().join(SESSION_CHECKPOINT_DIRECTORY).join("bad-json.json"), b"{").unwrap();
        let report = scan_project_session_checkpoints(working.path()).unwrap();
        assert_eq!(report.entries.len(), 34);
        assert!(report.entries.windows(2).all(|pair| pair[0].path < pair[1].path));
        assert_eq!(report.entries.iter().filter(|entry| entry.status == ProjectSessionCheckpointStatus::Invalid).count(), 2);
        assert!(report.valid_checkpoints().any(|checkpoint| checkpoint.version == 1));
        assert_eq!(latest_project_session_checkpoint(working.path(), project.path()).unwrap().unwrap().session_id, "session-30");
        assert_eq!(latest_project_session_checkpoint(working.path(), other.path()).unwrap().unwrap().session_id, "unrelated");
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    fn report(operation: &str) -> ArtifactMigrationReport {
        ArtifactMigrationReport {
            protocol: "native-source-migration/v5".into(),
            source_kind: "apk".into(),
            source_root: "fixture.apk!/assets".into(),
            source_fingerprint: "a".repeat(64),
            selected_files: vec!["assets/area1.bin".into()],
            generated_files: vec!["manifest.json".into()],
            converted_files: vec![domain::ArtifactFileMigration {
                source_path: "assets/area1.bin".into(),
                target_path: "area1.bin".into(),
                operation: operation.into(),
            }],
            ignored_file_count: 0,
            ignored_files: vec![],
        }
    }

    #[test]
    fn v5_schema_operations_can_be_persisted() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../protocol/native-source-migration/v5/schema.json"
        )).unwrap();
        for operation in schema["$defs"]["fileMigration"]["properties"]["operation"]["enum"]
            .as_array().unwrap()
        {
            validate_migration_report(&report(operation.as_str().unwrap())).unwrap();
        }
    }

    #[test]
    fn v6_hd_operations_can_be_persisted_without_widening_legacy_reports() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../protocol/native-source-migration/v6/schema.json"
        )).unwrap();
        for operation in schema["$defs"]["fileMigration"]["properties"]["operation"]["enum"].as_array().unwrap() {
            let mut current = report(operation.as_str().unwrap());
            current.protocol = "native-source-migration/v6".into();
            validate_migration_report(&current).unwrap();
        }
        assert!(validate_migration_report(&report("preserve-2x-webp")).is_err());
        assert!(validate_migration_report(&report("preserve-2x-png-to-lossless-webp")).is_err());
    }

    #[test]
    fn repair_operations_require_v5_and_unknown_operations_remain_blocked() {
        for operation in ["repair-incompatible-area-records", "rebuild-area-visuals-from-verified-grid"] {
            let mut current = report(operation);
            validate_migration_report(&current).unwrap();
            current.protocol = "native-source-migration/v4".into();
            assert!(validate_migration_report(&current).is_err());
        }
        let error = validate_migration_report(&report("unknown-operation")).unwrap_err();
        assert!(error.message.contains("unknown-operation"));
    }
}
