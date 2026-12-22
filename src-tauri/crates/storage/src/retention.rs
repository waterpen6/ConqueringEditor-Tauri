use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use domain::CommandError;
use serde::{Deserialize, Serialize};

use crate::{
    path_security::is_link_like, scan_project_session_checkpoints, scan_working_copy_recovery,
    semantic_history::scan_semantic_history_for_retention, ProjectSessionCheckpoint,
    ProjectSessionResource, WorkingCopyRecoveryStatus,
};

const GRACE: Duration = Duration::from_secs(60 * 60);
const MAX_RETIREMENTS: usize = 64;
const TRASH: &str = ".retired-workspace-data";



pub struct IndexedSnapshotRetentionPlan {
    root: PathBuf,
    index: Vec<u8>,
    evidence: BTreeMap<PathBuf, FileStamp>,
    obsolete: Vec<PathBuf>,
}

pub fn plan_indexed_snapshot_retention(
    root: &Path,
    expected_index: &[u8],
    retained: &BTreeSet<String>,
) -> Result<IndexedSnapshotRetentionPlan, CommandError> {
    let root = plain_directory(root)?;
    let index_path = root.join("current.json");
    let index_stamp = stamp(&index_path)?;
    if index_stamp.size > 16 * 1024 * 1024
        || fs::read(&index_path).map_err(io_failure)? != expected_index
    {
        return Err(failure("素材库索引已变化，稍后重新规划清理"));
    }
    let index_value: serde_json::Value = serde_json::from_slice(expected_index)
        .map_err(|error| failure(error.to_string()))?;
    let mut plan = IndexedSnapshotRetentionPlan {
        root: root.clone(), index: expected_index.to_vec(),
        evidence: BTreeMap::from([(index_path, index_stamp.clone())]),
        obsolete: Vec::new(),
    };
    let snapshots = root.join("snapshots");
    for id in retained {
        if !snapshot_id(id) { return Err(failure("素材库保留快照标识无效")); }
        checked_directory(&root, &snapshots.join(id))?;
        let manifest = snapshots.join(id).join("conquering_editor_library/library.json");
        checked_file(&root, &manifest)?;
        plan.evidence.insert(manifest.clone(), stamp(&manifest)?);
    }
    for path in child_directories(&root, &snapshots)? {
        let id = file_name(&path)?;
        
        if !snapshot_id(&id) || retained.contains(&id)
            || index_references_snapshot(&index_value, &id, &path)
            || !old_enough(&path)? { continue; }
        let manifest = path.join("conquering_editor_library/library.json");
        if !manifest.try_exists().map_err(io_failure)? { continue; }
        checked_file(&root, &manifest)?;
        let evidence = stamp(&manifest)?;
        if evidence.size > 1024 * 1024 || evidence.modified >= index_stamp.modified {
            continue;
        }
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).map_err(io_failure)?)
            .map_err(|error| failure(error.to_string()))?;
        if value["protocol"] != "conquering-editor-asset-library-v1" { continue; }
        plan.evidence.insert(manifest, evidence);
        plan.obsolete.push(path);
        if plan.obsolete.len() > MAX_RETIREMENTS { break; }
    }
    Ok(plan)
}

fn snapshot_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 160
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn index_references_snapshot(value: &serde_json::Value, id: &str, path: &Path) -> bool {
    match value {
        serde_json::Value::String(text) => {
            let key = path_key(Path::new(text));
            let relative = path_key(&PathBuf::from("snapshots").join(id));
            key == path_key(Path::new(id)) || overlaps(&key, &relative) || overlaps(&key, &path_key(path))
        }
        serde_json::Value::Array(values) => values.iter().any(|value| index_references_snapshot(value, id, path)),
        serde_json::Value::Object(values) => values.iter().any(|(key, value)|
            index_references_snapshot(&serde_json::Value::String(key.clone()), id, path)
                || index_references_snapshot(value, id, path)),
        _ => false,
    }
}

impl IndexedSnapshotRetentionPlan {
    pub fn retire(self) -> Result<RetiredWorkingCopyData, CommandError> {
        if plain_directory(&self.root)? != self.root {
            return Err(failure("素材库根目录身份已变化，原件已保留"));
        }
        for (path, expected) in &self.evidence {
            
            
            
            if path != &self.root.join("current.json") {
                checked_file(&self.root, path)?;
            }
            if stamp(path)? != *expected { return Err(failure("素材库清理依据已变化，原件已保留")); }
        }
        if fs::read(self.root.join("current.json")).map_err(io_failure)? != self.index {
            return Err(failure("素材库索引已变化，原件已保留"));
        }
        retire_owned_directories(&self.root, &self.obsolete)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RetirementMarker {
    version: u32,
    kind: String,
    root: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionReceipt {
    pub retired_sessions: usize,
    pub retired_directories: usize,
    pub removed_files: u64,
    pub removed_logical_bytes: u64,
    pub retained_recovery_sessions: usize,
    pub more_work: bool,
}

pub struct WorkingCopyRetentionPlan {
    root: PathBuf,
    evidence: BTreeMap<PathBuf, FileStamp>,
    content_evidence: BTreeMap<PathBuf, (u64, SystemTime, bool)>,
    checkpoint_entries: BTreeSet<PathBuf>,
    sessions: Vec<PathBuf>,
    directories: Vec<PathBuf>,
    receipt: RetentionReceipt,
}

#[derive(Clone, PartialEq, Eq)]
struct FileStamp {
    size: u64,
    modified: SystemTime,
}



pub fn plan_working_copy_retention(
    root: &Path,
    active_session: Option<&str>,
    active_paths: &[PathBuf],
) -> Result<WorkingCopyRetentionPlan, CommandError> {
    let root = plain_directory(root)?;
    let report = scan_project_session_checkpoints(&root)?;
    if let Some(invalid) = report
        .entries
        .iter()
        .find(|entry| entry.checkpoint.is_none())
    {
        return Err(failure(format!(
            "恢复检查点需要修复，保留工作副本：{}：{}",
            invalid.path.display(),
            invalid.message
        )));
    }
    let mut plan = WorkingCopyRetentionPlan {
        checkpoint_entries: report
            .entries
            .iter()
            .map(|entry| entry.path.clone())
            .collect(),
        root: root.clone(),
        evidence: BTreeMap::new(),
        content_evidence: BTreeMap::new(),
        sessions: Vec::new(),
        directories: Vec::new(),
        receipt: RetentionReceipt::default(),
    };
    let mut latest: BTreeMap<String, &ProjectSessionCheckpoint> = BTreeMap::new();
    for entry in &report.entries {
        plan.observe(&entry.path)?;
        let checkpoint = entry.checkpoint.as_ref().unwrap();
        let key = path_key(Path::new(&checkpoint.project_root));
        let replace = latest.get(&key).is_none_or(|old| {
            (checkpoint.updated_at_unix_ms, &checkpoint.session_id)
                > (old.updated_at_unix_ms, &old.session_id)
        });
        if replace {
            latest.insert(key, checkpoint);
        }
    }
    let mut pins = BTreeSet::new();
    for path in active_paths {
        pin_path(&root, path, &mut pins);
    }
    let mut retired = BTreeSet::new();
    let mut ordered = report.entries.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| {
        let left = left.checkpoint.as_ref().unwrap();
        let right = right.checkpoint.as_ref().unwrap();
        (right.updated_at_unix_ms, &right.session_id)
            .cmp(&(left.updated_at_unix_ms, &left.session_id))
    });
    let mut coverage: BTreeMap<(String, String, String), Vec<(&ProjectSessionResource, Option<&str>)>> =
        BTreeMap::new();
    let mut verified_hashes = BTreeMap::new();
    for entry in ordered {
        let checkpoint = entry.checkpoint.as_ref().unwrap();
        let project_key = path_key(Path::new(&checkpoint.project_root));
        let newest = latest[&project_key];
        
        
        let forced = checkpoint.session_id == newest.session_id
            || active_session == Some(checkpoint.session_id.as_str())
            || !checkpoint.pending_adoptions.is_empty()
            || !old_enough(&entry.path)?;
        let mut redundant = !forced;
        if redundant && retired.len() >= MAX_RETIREMENTS / 2 {
            
            
            plan.receipt.more_work = true;
            redundant = false;
        }
        if redundant {
            for resource in &checkpoint.resources {
                let Some(versions) = coverage.get(&retention_resource_key(&project_key, resource)) else {
                    redundant = false;
                    break;
                };
                if !resource_is_covered(&mut plan, checkpoint, resource, versions, &mut verified_hashes)? {
                    redundant = false;
                    break;
                }
            }
        }
        let must_keep = forced || !redundant;
        let deferred = !must_keep && retired.len() >= MAX_RETIREMENTS / 2;
        plan.receipt.more_work |= deferred;
        let keep = must_keep || deferred;
        if keep {
            for resource in &checkpoint.resources {
                coverage
                    .entry(retention_resource_key(&project_key, resource))
                    .or_default()
                    .push((resource, managed_hash(checkpoint, resource)));
                pin_resource(&root, resource, &mut pins)?;
            }
            for operation in &checkpoint.pending_adoptions {
                pin_path(&root, &root.join("transactions").join(operation), &mut pins);
            }
            if !deferred
                && checkpoint.session_id != newest.session_id
                && active_session != Some(checkpoint.session_id.as_str())
            {
                plan.receipt.retained_recovery_sessions += 1;
            }
        } else {
            retired.insert(checkpoint.session_id.clone());
            plan.sessions.push(entry.path.clone());
        }
    }
    
    
    let history_root = root.join("semantic-history");
    for path in child_directories(&root, &history_root)? {
        let id = file_name(&path)?;
        if retired.contains(&id) {
            continue;
        }
        let scan = scan_semantic_history_for_retention(&root, &id)?;
        if !scan.issues.is_empty() {
            return Err(failure(format!("会话历史不完整，保留工作副本：{id}")));
        }
        plan.observe(&path.join("manifest.json"))?;
        for entry in fs::read_dir(path.join("events")).map_err(io_failure)? {
            plan.observe(&entry.map_err(io_failure)?.path())?;
        }
        for event in scan.events {
            for change in event.payload.resource_changes {
                for resource in change.before.iter().chain(change.after.iter()) {
                    pin_resource(&root, resource, &mut pins)?;
                }
            }
            if let Some(descriptor) = event.payload.descriptor {
                pin_json(&root, &descriptor, &mut pins);
            }
        }
    }
    for bucket in ["imports", "portable-versions", "external-refresh"] {
        for path in child_directories(&root, &root.join(bucket))? {
            if !file_name(&path)?.starts_with('.') {
                plan.consider(path, &pins)?;
            }
        }
    }
    for bucket in ["versions", "project-resources"] {
        for group in child_directories(&root, &root.join(bucket))? {
            for path in child_directories(&root, &group)? {
                if !file_name(&path)?.starts_with('.') {
                    plan.consider(path, &pins)?;
                }
            }
        }
    }
    for entry in scan_working_copy_recovery(&root.join("transactions"))?.entries {
        if entry.status == WorkingCopyRecoveryStatus::Adopted {
            plan.consider(entry.path, &pins)?;
        }
    }
    for id in retired {
        let path = history_root.join(id);
        if path.exists() {
            plan.directories.insert(0, path);
        }
    }
    plan.receipt.more_work |= plan.directories.len() > MAX_RETIREMENTS;
    Ok(plan)
}

fn managed_hash<'a>(checkpoint: &'a ProjectSessionCheckpoint, resource: &ProjectSessionResource) -> Option<&'a str> {
    if resource.resource_kind != crate::ProjectSessionResourceKind::ManagedProjectResource
        || resource.current_version != resource.saved_version
        || resource.deployed_version.as_ref().is_some_and(|version| version != &resource.current_version) {
        return None;
    }
    checkpoint.managed_resource_cache.as_ref()?.working_copy_sha256.get(&resource.resource_id).map(String::as_str)
}

fn resource_is_covered(
    plan: &mut WorkingCopyRetentionPlan,
    checkpoint: &ProjectSessionCheckpoint,
    resource: &ProjectSessionResource,
    versions: &[(&ProjectSessionResource, Option<&str>)],
    hashes: &mut BTreeMap<String, String>,
) -> Result<bool, CommandError> {
    if resource.current_version == resource.saved_version
        && resource.deployed_version.as_deref() == Some(resource.current_version.as_str()) {
        return Ok(true);
    }
    if versions.iter().any(|(other, _)| resource.current_version == other.current_version
        && resource.saved_version == other.saved_version && resource.deployed_version == other.deployed_version) {
        return Ok(true);
    }
    let Some(expected) = managed_hash(checkpoint, resource) else { return Ok(false); };
    for (other, hint) in versions {
        if *hint != Some(expected) || resource.source_baseline_sha256 != other.source_baseline_sha256
            || resource.source_artifact_sha256 != other.source_artifact_sha256
            || resource.migration_report != other.migration_report
            || resource.deployed_version.is_some() != other.deployed_version.is_some() { continue; }
        
        
        if verified_content_hash(plan, &other.current_version, hashes)? == expected
            && verified_content_hash(plan, &resource.current_version, hashes)? == expected {
            return Ok(true);
        }
    }
    Ok(false)
}

fn content_stamp(path: &Path) -> Result<(u64, SystemTime, bool), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(io_failure)?;
    if is_link_like(&metadata) || (!metadata.is_dir() && !metadata.is_file()) {
        return Err(failure("会话内容校验包含不安全文件类型"));
    }
    Ok((metadata.len(), metadata.modified().map_err(io_failure)?, metadata.is_dir()))
}

fn verified_content_hash(plan: &mut WorkingCopyRetentionPlan, locator: &str,
    hashes: &mut BTreeMap<String, String>) -> Result<String, CommandError> {
    if let Some(hash) = hashes.get(locator) { return Ok(hash.clone()); }
    let directory = crate::resolve_working_copy_locator(&plan.root, locator)?;
    checked_directory(&plan.root, &directory)?;
    let mut stack = vec![directory.clone()];
    let mut evidence = BTreeMap::new();
    while let Some(path) = stack.pop() {
        let stamp = content_stamp(&path)?;
        if evidence.len() >= 50_000 { return Err(failure("会话内容校验目录超过安全上限")); }
        if stamp.2 {
            for entry in fs::read_dir(&path).map_err(io_failure)? { stack.push(entry.map_err(io_failure)?.path()); }
        }
        evidence.insert(path, stamp);
    }
    let hash = crate::directory_tree_sha256(&directory, "跨会话保留副本", "WORKSPACE_RETENTION_FAILED")?;
    for (path, expected) in &evidence {
        if content_stamp(path)? != *expected { return Err(failure("会话内容校验期间文件已变化，原件已保留")); }
    }
    plan.content_evidence.extend(evidence);
    hashes.insert(locator.into(), hash.clone());
    Ok(hash)
}

fn retention_resource_key(
    project: &str,
    resource: &ProjectSessionResource,
) -> (String, String, String) {
    let provider =
        if resource.resource_kind == crate::ProjectSessionResourceKind::ManagedProjectResource {
            resource.resource_id.as_str()
        } else {
            ""
        };
    (
        project.to_owned(),
        format!(
            "{:?}:{}:{provider}",
            resource.resource_kind, resource.format
        ),
        resource
            .source_path
            .as_deref()
            .map(|path| path_key(Path::new(path)))
            .unwrap_or_else(|| format!("#{}", resource.resource_id)),
    )
}

impl WorkingCopyRetentionPlan {
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty() && self.directories.is_empty()
    }
    pub fn planned_counts(&self) -> (usize, usize) {
        (self.sessions.len(), self.directories.len())
    }

    fn observe(&mut self, path: &Path) -> Result<(), CommandError> {
        self.evidence.insert(path.to_owned(), stamp(path)?);
        Ok(())
    }

    fn consider(&mut self, path: PathBuf, pins: &BTreeSet<String>) -> Result<(), CommandError> {
        let key = path_key(&path);
        if pins.iter().any(|pin| overlaps(pin, &key)) || !old_enough(&path)? {
            return Ok(());
        }
        self.directories.push(path);
        Ok(())
    }

    
    
    pub fn retire(self) -> Result<RetiredWorkingCopyData, CommandError> {
        let checkpoint_root = self.root.join("session-checkpoints");
        let current_entries = if checkpoint_root.exists() {
            fs::read_dir(&checkpoint_root)
                .map_err(io_failure)?
                .map(|entry| entry.map(|entry| entry.path()).map_err(io_failure))
                .collect::<Result<BTreeSet<_>, _>>()?
        } else {
            BTreeSet::new()
        };
        if current_entries != self.checkpoint_entries
            || self
                .evidence
                .iter()
                .any(|(path, expected)| !stamp(path).is_ok_and(|actual| actual == *expected))
            || self.content_evidence.iter().any(|(path, expected)|
                !content_stamp(path).is_ok_and(|actual| actual == *expected))
        {
            return Err(failure(
                "清理期间检查点或历史已变化，将在下次空闲时重新分析",
            ));
        }
        let trash = prepare_retirement_directory(&self.root)?;
        let mut receipt = self.receipt;
        
        
        for path in &self.sessions {
            checked_file(&self.root, path)?;
            let destination = trash.join(format!("checkpoint-{}", file_name(path)?));
            if destination.exists() {
                return Err(failure("清理暂存目标冲突，已保留原件"));
            }
            fs::rename(path, destination).map_err(io_failure)?;
            receipt.retired_sessions += 1;
        }
        for path in self.directories.into_iter().take(MAX_RETIREMENTS) {
            let path = checked_directory(&self.root, &path)?;
            let relative = path
                .strip_prefix(&self.root)
                .map_err(|_| failure("清理路径越界"))?;
            let destination = trash.join(relative);
            let parent = destination
                .parent()
                .ok_or_else(|| failure("清理目标缺少父目录"))?;
            fs::create_dir_all(parent).map_err(io_failure)?;
            checked_directory(&self.root, parent)?;
            if destination.exists() {
                return Err(failure("清理暂存目标冲突，已保留原件"));
            }
            fs::rename(path, destination).map_err(io_failure)?;
            receipt.retired_directories += 1;
        }
        Ok(RetiredWorkingCopyData {
            root: self.root,
            receipt,
        })
    }
}

pub struct RetiredWorkingCopyData {
    root: PathBuf,
    receipt: RetentionReceipt,
}

impl RetiredWorkingCopyData {
    pub fn remove(mut self) -> Result<RetentionReceipt, CommandError> {
        let trash = self.root.join(TRASH);
        if trash.exists() {
            checked_directory(&self.root, &trash)?;
            verify_retirement_directory(&self.root, &trash)?;
            let mut budget = RemovalBudget { entries: 2048, started: Instant::now() };
            for entry in fs::read_dir(&trash).map_err(io_failure)? {
                let entry = entry.map_err(io_failure)?;
                if entry.file_name() != ".retention.json" {
                    if !remove_tree(&entry.path(), &mut self.receipt, &mut budget, 0)? {
                        self.receipt.more_work = true;
                        break;
                    }
                }
            }
        }
        Ok(self.receipt)
    }
}

pub fn remove_retired_working_copy_data(root: &Path) -> Result<RetentionReceipt, CommandError> {
    RetiredWorkingCopyData {
        root: plain_directory(root)?,
        receipt: RetentionReceipt::default(),
    }
    .remove()
}

pub(crate) fn retire_owned_directories(
    root: &Path,
    paths: &[PathBuf],
) -> Result<RetiredWorkingCopyData, CommandError> {
    let root = plain_directory(root)?;
    let trash = prepare_retirement_directory(&root)?;
    let mut receipt = RetentionReceipt {
        more_work: paths.len() > MAX_RETIREMENTS,
        ..Default::default()
    };
    for path in paths.iter().take(MAX_RETIREMENTS) {
        let path = checked_directory(&root, path)?;
        let relative = path
            .strip_prefix(&root)
            .map_err(|_| failure("清理目录越界"))?;
        let destination = trash.join(relative);
        let parent = destination
            .parent()
            .ok_or_else(|| failure("清理目标缺少父目录"))?;
        fs::create_dir_all(parent).map_err(io_failure)?;
        checked_directory(&root, parent)?;
        if destination.exists() {
            return Err(failure("清理暂存目标冲突，已保留原件"));
        }
        fs::rename(path, destination).map_err(io_failure)?;
        receipt.retired_directories += 1;
    }
    Ok(RetiredWorkingCopyData { root, receipt })
}

fn pin_resource(
    root: &Path,
    resource: &ProjectSessionResource,
    pins: &mut BTreeSet<String>,
) -> Result<(), CommandError> {
    pin_json(
        root,
        &serde_json::to_value(resource).map_err(|error| failure(error.to_string()))?,
        pins,
    );
    Ok(())
}

fn pin_json(root: &Path, value: &serde_json::Value, pins: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::String(text) => {
            let path = Path::new(text);
            if path.is_absolute() {
                pin_path(root, path, pins);
            } else if [
                "imports/",
                "versions/",
                "project-resources/",
                "portable-versions/",
                "transactions/",
                "external-refresh/",
            ]
            .iter()
            .any(|prefix| text.starts_with(prefix))
            {
                pin_path(root, &root.join(path), pins);
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                pin_json(root, value, pins);
            }
        }
        serde_json::Value::Object(values) => {
            for value in values.values() {
                pin_json(root, value, pins);
            }
        }
        _ => {}
    }
}

fn pin_path(root: &Path, path: &Path, pins: &mut BTreeSet<String>) {
    let key = path_key(path);
    if overlaps(&path_key(root), &key) {
        pins.insert(key);
    }
}

fn overlaps(left: &str, right: &str) -> bool {
    left == right
        || left
            .strip_prefix(right)
            .is_some_and(|tail| tail.starts_with('/'))
        || right
            .strip_prefix(left)
            .is_some_and(|tail| tail.starts_with('/'))
}

pub(crate) fn path_key(path: &Path) -> String {
    let value = path.to_string_lossy().replace('\\', "/");
    let value = if let Some(tail) = value.strip_prefix("//?/UNC/") {
        format!("//{tail}")
    } else {
        value.strip_prefix("//?/").unwrap_or(&value).to_owned()
    };
    let value = value.trim_end_matches('/');
    if cfg!(windows) {
        value.to_lowercase()
    } else {
        value.to_owned()
    }
}

fn old_enough(path: &Path) -> Result<bool, CommandError> {
    let modified = fs::symlink_metadata(path)
        .map_err(io_failure)?
        .modified()
        .map_err(io_failure)?;
    Ok(SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age >= GRACE))
}

fn stamp(path: &Path) -> Result<FileStamp, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(io_failure)?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(failure("清理依据不是普通文件"));
    }
    Ok(FileStamp {
        size: metadata.len(),
        modified: metadata.modified().map_err(io_failure)?,
    })
}

fn child_directories(root: &Path, path: &Path) -> Result<Vec<PathBuf>, CommandError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    checked_directory(root, path)?;
    let mut result = Vec::new();
    for entry in fs::read_dir(path).map_err(io_failure)? {
        let entry = entry.map_err(io_failure)?;
        let metadata = fs::symlink_metadata(entry.path()).map_err(io_failure)?;
        if is_link_like(&metadata) {
            return Err(failure("受管数据目录包含链接，已停止清理"));
        }
        if metadata.is_dir() {
            result.push(entry.path());
        }
    }
    result.sort();
    Ok(result)
}

pub(crate) fn plain_directory(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(io_failure)?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(failure("清理目录必须是独立目录"));
    }
    fs::canonicalize(path).map_err(io_failure)
}

pub(crate) fn checked_directory(root: &Path, path: &Path) -> Result<PathBuf, CommandError> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| failure("清理目录越界"))?;
    if relative.as_os_str().is_empty() {
        return Err(failure("禁止清理工作副本根目录"));
    }
    let mut current = root.to_owned();
    for part in relative.components() {
        if !matches!(part, Component::Normal(_)) {
            return Err(failure("清理目录包含不安全分量"));
        }
        current.push(part);
        plain_directory(&current)?;
    }
    Ok(current)
}

fn checked_file(root: &Path, path: &Path) -> Result<(), CommandError> {
    checked_directory(
        root,
        path.parent().ok_or_else(|| failure("清理文件缺少父目录"))?,
    )?;
    stamp(path).map(drop)
}

fn file_name(path: &Path) -> Result<String, CommandError> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| failure("受管文件名称无效"))
}

struct RemovalBudget {
    entries: usize,
    started: Instant,
}

fn remove_tree(path: &Path, receipt: &mut RetentionReceipt, budget: &mut RemovalBudget, depth: usize) -> Result<bool, CommandError> {
    if depth > 256 { return Err(failure("清理暂存区层级超过安全上限")); }
    if budget.entries == 0 || budget.started.elapsed() >= Duration::from_millis(250) {
        return Ok(false);
    }
    budget.entries -= 1;
    let metadata = fs::symlink_metadata(path).map_err(io_failure)?;
    if is_link_like(&metadata) {
        return Err(failure("清理暂存区包含链接，已停止删除"));
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path).map_err(io_failure)? {
            if !remove_tree(&entry.map_err(io_failure)?.path(), receipt, budget, depth + 1)? {
                return Ok(false);
            }
        }
        fs::remove_dir(path).map_err(io_failure)?;
    } else if metadata.is_file() {
        fs::remove_file(path).map_err(io_failure)?;
        receipt.removed_files += 1;
        receipt.removed_logical_bytes =
            receipt.removed_logical_bytes.saturating_add(metadata.len());
    } else {
        return Err(failure("清理暂存区包含特殊文件"));
    }
    Ok(true)
}

fn io_failure(error: std::io::Error) -> CommandError {
    failure(error.to_string())
}

fn prepare_retirement_directory(root: &Path) -> Result<PathBuf, CommandError> {
    let trash = root.join(TRASH);
    match fs::create_dir(&trash) {
        Ok(()) => {
            let marker = RetirementMarker {
                version: 1,
                kind: "workspace-retirement".into(),
                root: path_key(root),
            };
            crate::write_atomic(
                &trash.join(".retention.json"),
                &serde_json::to_vec(&marker).map_err(|error| failure(error.to_string()))?,
            )?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(io_failure(error)),
    }
    checked_directory(root, &trash)?;
    verify_retirement_directory(root, &trash)?;
    Ok(trash)
}

fn verify_retirement_directory(root: &Path, trash: &Path) -> Result<(), CommandError> {
    use std::io::Read;
    let path = trash.join(".retention.json");
    let metadata = fs::symlink_metadata(&path).map_err(io_failure)?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 4096 {
        return Err(failure("回收目录所有权记录无效，已停止删除"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(io_failure)?
        .take(4097)
        .read_to_end(&mut bytes)
        .map_err(io_failure)?;
    let marker: RetirementMarker =
        serde_json::from_slice(&bytes).map_err(|error| failure(error.to_string()))?;
    if marker.version != 1 || marker.kind != "workspace-retirement" || marker.root != path_key(root)
    {
        return Err(failure("回收目录不属于当前数据根目录，已停止删除"));
    }
    Ok(())
}
fn failure(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKSPACE_RETENTION_FAILED", message, true)
}
