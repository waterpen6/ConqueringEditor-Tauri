use std::{collections::BTreeMap, fs, io::Read, path::{Component, Path, PathBuf}};

use domain::CommandError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    acquire_working_copy_root_lock, directory_exchange::clone_directory,
    directory_tree::{directory_tree_sha256, is_sha256}, path_security::is_link_like,
    latest_project_session_checkpoint, prepare_working_copy, resolve_working_copy_locator,
    write_atomic, write_project_session_checkpoint, ProjectSessionCheckpoint,
};

const DIRECTORY: &str = ".conquering-editor-workspace";
const ERROR: &str = "PORTABLE_CHECKPOINT_FAILED";
const MAX_BYTES: u64 = 16 * 1024 * 1024;

mod compact;
pub use compact::compact_portable_export;



pub fn prepare_portable_checkpoint_object(project: &Path, source: &Path) -> Result<PreparedPortableCheckpointObject, CommandError> {
    let root = child_directory(project, DIRECTORY)?;
    let _guard = acquire_working_copy_root_lock(&root, "portable-checkpoint")?;
    let objects = child_directory(&root, "objects")?;
    let source = plain_directory(source)?;
    let hash = directory_tree_sha256(&source, "待携带的工作副本", ERROR)?;
    copy_object(&source, &objects, &hash)?;
    Ok(PreparedPortableCheckpointObject { root, source, hash })
}



pub fn prepare_derived_portable_checkpoint_object(
    project: &Path,
    working: &Path,
    previous_source: &Path,
    source: &Path,
    changed: &std::collections::BTreeSet<String>,
    removed: &std::collections::BTreeSet<String>,
) -> Result<PreparedPortableCheckpointObject, CommandError> {
    let project = plain_directory(project)?;
    let root = child_directory(&project, DIRECTORY)?;
    let _guard = acquire_working_copy_root_lock(&root, "portable-checkpoint")?;
    let objects = child_directory(&root, "objects")?;
    let source = plain_directory(source)?;
    let working = plain_directory(working)?;
    let previous_source = plain_directory(previous_source)?;
    let previous_locator = crate::working_copy_locator(&working, &previous_source)?;
    let previous = read_snapshot(&root)?;
    let previous_hash = previous.as_ref().filter(|snapshot| {
        snapshot.version == 1 && Path::new(&snapshot.checkpoint.working_copy_root) == working
            && Path::new(&snapshot.checkpoint.project_root) == project
    }).and_then(|snapshot| snapshot.versions.get(&previous_locator));
    let hash = directory_tree_sha256(&source, "待携带的工作副本", ERROR)?;
    if objects.join(&hash).try_exists().map_err(|error| failure(error.to_string()))?
        || previous_hash.is_none()
    {
        copy_object(&source, &objects, &hash)?;
    } else {
        let previous_hash = previous_hash.unwrap();
        if !is_sha256(previous_hash) { return Err(failure("工程检查点包含无效内容摘要")); }
        let previous_object = plain_directory(&objects.join(previous_hash))?;
        if directory_tree_sha256(&previous_object, "原工程检查点副本", ERROR)? != *previous_hash {
            return Err(failure("原工程检查点副本损坏，已保留原件"));
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| failure(error.to_string()))?.as_nanos();
        let replaced = removed.union(changed).cloned().collect();
        let transaction = crate::prepare_derived_working_copy_with_removals(
            &previous_object, &objects, &format!("derive-{stamp}"), changed, &replaced,
        )?;
        for relative in changed {
            if removed.contains(relative) { continue; }
            let input = source.join(relative);
            let metadata = fs::symlink_metadata(&input).map_err(|error| failure(error.to_string()))?;
            if is_link_like(&metadata) || !metadata.is_file() {
                return Err(failure("派生检查点变更来源必须是普通文件"));
            }
            let target = transaction.staging_root().join(relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|error| failure(error.to_string()))?;
            }
            crate::directory_exchange::copy_file_cancellable(&input, &target, &metadata, &|| false)?;
        }
        if directory_tree_sha256(transaction.staging_root(), "派生工程检查点复制结果", ERROR)? != hash {
            return Err(failure("派生检查点与最新工作副本不一致，原保存点已保留"));
        }
        let copied = transaction.commit()?;
        fs::rename(copied, objects.join(&hash)).map_err(|error| failure(error.to_string()))?;
    }
    Ok(PreparedPortableCheckpointObject { root, source, hash })
}

pub struct PreparedPortableCheckpointObject {
    root: PathBuf,
    source: PathBuf,
    hash: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    version: u32,
    checkpoint: ProjectSessionCheckpoint,
    versions: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    file_references: BTreeMap<String, compact::FileReference>,
}

pub fn persist_portable_project_checkpoint(
    project: &Path,
    working: &Path,
    checkpoint: &ProjectSessionCheckpoint,
) -> Result<(), CommandError> {
    persist_portable_project_checkpoint_hashes(project, working, checkpoint).map(drop)
}

pub fn persist_portable_project_checkpoint_hashes(
    project: &Path,
    working: &Path,
    checkpoint: &ProjectSessionCheckpoint,
) -> Result<BTreeMap<String, String>, CommandError> {
    persist_portable_project_checkpoint_hashes_prepared(project, working, checkpoint, None)
}

pub fn persist_portable_project_checkpoint_hashes_prepared(
    project: &Path,
    working: &Path,
    checkpoint: &ProjectSessionCheckpoint,
    prepared: Option<&PreparedPortableCheckpointObject>,
) -> Result<BTreeMap<String, String>, CommandError> {
    let root = child_directory(project, DIRECTORY)?;
    let _guard = acquire_working_copy_root_lock(&root, "portable-checkpoint")?;
    let objects = child_directory(&root, "objects")?;
    let previous = read_snapshot(&root)?;
    let reusable = previous.as_ref().filter(|snapshot| {
        snapshot.version == 1 && snapshot.checkpoint.working_copy_root == checkpoint.working_copy_root
            && snapshot.checkpoint.project_root == checkpoint.project_root
    });
    let mut versions = BTreeMap::new();
    for resource in &checkpoint.resources {
        for locator in std::iter::once(&resource.current_version)
            .chain(std::iter::once(&resource.saved_version)).chain(resource.deployed_version.iter())
        {
            if versions.contains_key(locator) { continue; }
            
            
            let hash = if let Some(hash) = reusable.and_then(|old| old.versions.get(locator)) {
                if !is_sha256(hash) { return Err(failure("工程检查点包含无效内容摘要")); }
                plain_directory(&objects.join(hash))?;
                hash.clone()
            } else {
                let source = resolve_working_copy_locator(working, locator)?;
                let prepared = prepared.filter(|object| object.root == root && object.source == source);
                let hash = match prepared {
                    Some(object) => object.hash.clone(),
                    None => directory_tree_sha256(&source, "待携带的工作副本", ERROR)?,
                };
                copy_object(&source, &objects, &hash)?;
                hash
            };
            versions.insert(locator.clone(), hash);
        }
    }
    let snapshot = Snapshot { version: 1, checkpoint: checkpoint.clone(), versions, file_references: BTreeMap::new() };
    let bytes = encode(&snapshot)?;
    if let Some(previous) = previous.filter(|previous| previous.versions != snapshot.versions) {
        checked_write(&root, "previous.json", &encode(&previous)?)?;
    }
    
    checked_write(&root, "current.json", &bytes)?;
    Ok(snapshot.versions)
}

pub fn restore_portable_project_checkpoint(project: &Path, working: &Path) -> Result<(), CommandError> {
    let root = project.join(DIRECTORY);
    match fs::symlink_metadata(&root) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(failure(error.to_string())),
        Ok(_) => {},
    }
    let root = plain_directory(&root)?;
    let _guard = acquire_working_copy_root_lock(&root, "portable-restore")?;
    let Some(mut snapshot) = read_snapshot(&root)? else { return Ok(()); };
    let local = latest_project_session_checkpoint(working, project)?;
    
    
    
    if local.as_ref().is_some_and(|local| {
        local.updated_at_unix_ms >= snapshot.checkpoint.updated_at_unix_ms
    }) { return Ok(()); }
    compact::expand(&root, project, &mut snapshot)?;
    let objects = plain_directory(&root.join("objects"))?;
    let destination = child_directory(working, "portable-versions")?;
    let mut versions = BTreeMap::new();
    for (locator, hash) in &snapshot.versions {
        if locator.is_empty() || locator.contains(['\\', ':']) || Path::new(locator).components()
            .any(|part| !matches!(part, Component::Normal(_))) {
            return Err(failure("工程检查点版本定位越界"));
        }
        if !is_sha256(hash) { return Err(failure("工程检查点包含无效内容摘要")); }
        let source = plain_directory(&objects.join(hash))?;
        if directory_tree_sha256(&source, "工程携带的工作副本", ERROR)? != *hash {
            return Err(failure(format!("工程携带的工作副本校验失败：{}", source.display())));
        }
        copy_object(&source, &destination, hash)?;
        versions.insert(locator.clone(), format!("portable-versions/{hash}"));
    }
    let rebase_source = |source: &str| -> Result<String, CommandError> {
        let path = Path::new(source);
        if let Ok(relative) = path.strip_prefix(&snapshot.checkpoint.project_root) {
            if relative.components().any(|part| !matches!(part, Component::Normal(_))) {
                return Err(failure("工程检查点来源路径越界"));
            }
            return Ok(project.join(relative).to_string_lossy().into_owned());
        }
        
        for (old, new) in &versions {
            let original = Path::new(&snapshot.checkpoint.working_copy_root).join(old);
            if let Ok(relative) = path.strip_prefix(original) {
                if relative.components().any(|part| !matches!(part, Component::Normal(_))) {
                    return Err(failure("工程检查点工作副本来源路径越界"));
                }
                return Ok(working.join(new).join(relative).to_string_lossy().into_owned());
            }
        }
        
        
        Ok(source.to_owned())
    };
    let version = |locator: &str| versions.get(locator).cloned()
        .ok_or_else(|| failure(format!("工程检查点缺少工作副本：{locator}")));
    let mut resources = snapshot.checkpoint.resources.clone();
    for resource in &mut resources {
        resource.current_version = version(&resource.current_version)?;
        resource.saved_version = version(&resource.saved_version)?;
        resource.deployed_version = resource.deployed_version.as_deref().map(version).transpose()?;
        resource.source_path = resource.source_path.as_deref().map(&rebase_source).transpose()?;
        if let Some(report) = &mut resource.migration_report {
            report.source_root = rebase_source(&report.source_root)?;
        }
    }
    let mut cache = snapshot.checkpoint.managed_resource_cache.clone();
    if let Some(cache) = &mut cache {
        for artifact in cache.project_artifact_capabilities.values_mut() {
            artifact.current_version = version(&artifact.current_version)?;
        }
        if let Some(projection) = &mut cache.country_visual_projection {
            projection.current_version = version(&projection.current_version)?;
        }
    }
    let id = format!("portable-{:x}", Sha256::digest(encode(&snapshot)?));
    let mut restored = ProjectSessionCheckpoint::new(
        id, project, working, snapshot.checkpoint.revision, resources, cache, Vec::new(),
    )?;
    restored.version = snapshot.checkpoint.version;
    restored.kind = snapshot.checkpoint.kind.clone();
    write_project_session_checkpoint(working, &restored)?;
    Ok(())
}

fn copy_object(source: &Path, destination: &Path, hash: &str) -> Result<(), CommandError> {
    let target = destination.join(hash);
    match fs::symlink_metadata(&target) {
        Ok(_) => {
            plain_directory(&target)?;
            if directory_tree_sha256(&target, "已有工程检查点副本", ERROR)? != hash {
                return Err(failure(format!("已有检查点副本损坏，已保留原件：{}", target.display())));
            }
            return Ok(());
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => return Err(failure(error.to_string())),
    }
    
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| failure(error.to_string()))?.as_nanos();
    let transaction = prepare_working_copy(destination, &format!("copy-{stamp}"))?;
    copy_checkpoint_files(source, transaction.staging_root())?;
    if directory_tree_sha256(transaction.staging_root(), "工程检查点复制结果", ERROR)? != hash {
        return Err(failure("工程检查点复制期间来源发生变化；原保存点已保留"));
    }
    let copied = transaction.commit()?;
    fs::rename(copied, target).map_err(|error| failure(error.to_string()))
}

fn copy_checkpoint_files(source: &Path, destination: &Path) -> Result<(), CommandError> {
    let entries = fs::read_dir(source).map_err(|error| failure(error.to_string()))?
        .collect::<Result<Vec<_>, _>>().map_err(|error| failure(error.to_string()))?;
    crate::file_batch_exchange::run_file_batch(&entries, &|entry| {
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let metadata = fs::symlink_metadata(&path).map_err(|error| failure(error.to_string()))?;
        if is_link_like(&metadata) { return Err(failure("工程检查点来源包含链接")); }
        if metadata.is_dir() {
            clone_directory(&path, &target, &|| false)
        } else if metadata.is_file() {
            crate::directory_exchange::copy_file_cancellable(&path, &target, &metadata, &|| false)
        } else {
            Err(failure("工程检查点来源包含不支持的文件类型"))
        }
    }).map(drop)
}

fn read_snapshot(root: &Path) -> Result<Option<Snapshot>, CommandError> {
    read_named_snapshot(root, "current.json")
}

fn read_named_snapshot(root: &Path, name: &str) -> Result<Option<Snapshot>, CommandError> {
    let path = root.join(name);
    let metadata = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failure(error.to_string())),
        Ok(metadata) => metadata,
    };
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(failure("工程检查点必须是大小受限的普通文件"));
    }
    let mut bytes = Vec::new();
    fs::File::open(&path).map_err(|error| failure(error.to_string()))?
        .take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|error| failure(error.to_string()))?;
    if bytes.len() as u64 > MAX_BYTES { return Err(failure("工程检查点超过大小限制")); }
    let snapshot: Snapshot = serde_json::from_slice(&bytes).map_err(|error| failure(error.to_string()))?;
    if !matches!(snapshot.version, 1 | 2) || snapshot.versions.len() > 1536 || snapshot.checkpoint.resources.len() > 512
        || (snapshot.version == 1 && !snapshot.file_references.is_empty()) {
        return Err(failure("工程检查点版本或资源数量不受支持"));
    }
    Ok(Some(snapshot))
}



pub fn retire_portable_checkpoint_objects(project: &Path) -> Result<Option<crate::RetiredWorkingCopyData>, CommandError> {
    let root = project.join(DIRECTORY);
    if !root.exists() { return Ok(None); }
    let root = plain_directory(&root)?;
    let _guard = acquire_working_copy_root_lock(&root, "portable-retention")?;
    let Some(current) = read_snapshot(&root)? else { return Ok(None); };
    if current.version == 2 { return Ok(None); }
    let previous = read_named_snapshot(&root, "previous.json")?;
    let objects = plain_directory(&root.join("objects"))?;
    let mut retained = std::collections::BTreeSet::new();
    for snapshot in std::iter::once(&current).chain(previous.as_ref()) {
        if snapshot.version == 2 {
            for hash in snapshot.versions.values() {
                if !is_sha256(hash) { return Err(failure("精简检查点摘要无效，已保留对象")); }
                if objects.join(hash).try_exists().map_err(|error| failure(error.to_string()))? {
                    retained.insert(hash.clone());
                }
            }
            continue;
        }
        for resource in &snapshot.checkpoint.resources {
            for locator in std::iter::once(&resource.current_version)
                .chain(std::iter::once(&resource.saved_version)).chain(resource.deployed_version.iter()) {
                let hash = snapshot.versions.get(locator).ok_or_else(|| failure("携带检查点缺少版本映射，已保留对象"))?;
                if !is_sha256(hash) { return Err(failure("携带检查点摘要无效，已保留对象")); }
                retained.insert(hash.clone());
            }
        }
        retained.extend(snapshot.versions.values().cloned());
    }
    let mut obsolete = Vec::new();
    
    
    if current.version == 1 && previous.as_ref().is_none_or(|snapshot| snapshot.version == 1)
        && root.join("packed-objects").try_exists().map_err(|error| failure(error.to_string()))? {
        plain_directory(&root.join("packed-objects"))?;
        obsolete.push(root.join("packed-objects"));
    }
    for entry in fs::read_dir(&objects).map_err(|error| failure(error.to_string()))? {
        let entry = entry.map_err(|error| failure(error.to_string()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_sha256(&name) || retained.contains(&name) { continue; }
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| failure(error.to_string()))?;
        if is_link_like(&metadata) || !metadata.is_dir() { return Err(failure("携带检查点对象不是独立目录")); }
        let modified = metadata.modified().map_err(|error| failure(error.to_string()))?;
        if std::time::SystemTime::now().duration_since(modified).is_ok_and(|age| age.as_secs() >= 3600) {
            obsolete.push(entry.path());
        }
    }
    if obsolete.is_empty() {
        return if root.join(".retired-workspace-data").exists() {
            crate::retention::retire_owned_directories(&root, &[]).map(Some)
        } else { Ok(None) };
    }
    
    
    for hash in &retained {
        if !is_sha256(hash) || directory_tree_sha256(&objects.join(hash), "保留的携带检查点", ERROR)? != *hash {
            return Err(failure("携带检查点校验失败，已保留全部旧对象"));
        }
    }
    crate::retention::retire_owned_directories(&root, &obsolete).map(Some)
}

fn encode(snapshot: &Snapshot) -> Result<Vec<u8>, CommandError> {
    let bytes = serde_json::to_vec(snapshot).map_err(|error| failure(error.to_string()))?;
    if bytes.len() as u64 > MAX_BYTES { return Err(failure("工程检查点超过大小限制")); }
    Ok(bytes)
}

fn checked_write(root: &Path, name: &str, bytes: &[u8]) -> Result<(), CommandError> {
    let target = root.join(name);
    match fs::symlink_metadata(&target) {
        Ok(metadata) if is_link_like(&metadata) || !metadata.is_file() => return Err(failure("工程检查点目标不是普通文件")),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(failure(error.to_string())),
        _ => {},
    }
    write_atomic(&target, bytes)
}

fn child_directory(parent: &Path, name: &str) -> Result<PathBuf, CommandError> {
    let parent = plain_directory(parent)?;
    let path = parent.join(name);
    match fs::create_dir(&path) {
        Ok(()) => {},
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {},
        Err(error) => return Err(failure(error.to_string())),
    }
    let child = plain_directory(&path)?;
    if child.parent() != Some(parent.as_path()) { return Err(failure("工程检查点目录越界")); }
    Ok(child)
}

fn plain_directory(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| failure(error.to_string()))?;
    if is_link_like(&metadata) || !metadata.is_dir() { return Err(failure("工程检查点路径必须是非链接目录")); }
    fs::canonicalize(path).map_err(|error| failure(error.to_string()))
}

fn failure(message: impl Into<String>) -> CommandError { CommandError::new(ERROR, message, true) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepared_hash_is_scoped_to_its_resource_and_publication_rechecks_copy() {
        let temporary = tempfile::tempdir().unwrap();
        let project = temporary.path().join("project");
        let working = temporary.path().join("working");
        fs::create_dir(&project).unwrap();
        for (name, bytes) in [("a", b"first".as_slice()), ("b", b"second".as_slice())] {
            fs::create_dir_all(working.join(name)).unwrap();
            fs::write(working.join(name).join("map.bin"), bytes).unwrap();
        }
        let prepared = prepare_portable_checkpoint_object(&project, &working.join("a")).unwrap();
        assert_eq!(prepared.source, resolve_working_copy_locator(&working, "a").unwrap());
        let resources = ["a", "b"].into_iter().map(|name| crate::ProjectSessionResource {
            resource_id: name.into(), resource_kind: crate::ProjectSessionResourceKind::ProjectArtifact,
            format: "native-v4".into(), source_path: None, source_artifact_sha256: None,
            current_version: name.into(), saved_version: name.into(), deployed_version: None,
            source_baseline_sha256: None, migration_report: None,
        }).collect();
        let checkpoint = ProjectSessionCheckpoint::new("prepared-test", &project, &working, 1, resources, None, Vec::new()).unwrap();
        let copied = prepared.root.join("objects").join(&prepared.hash).join("map.bin");
        fs::write(&copied, b"corrupted").unwrap();
        assert!(persist_portable_project_checkpoint_hashes_prepared(&project, &working, &checkpoint, Some(&prepared)).is_err());
        assert!(!prepared.root.join("current.json").exists());
        fs::write(&copied, b"first").unwrap();
        let hashes = persist_portable_project_checkpoint_hashes_prepared(&project, &working, &checkpoint, Some(&prepared)).unwrap();
        assert_eq!(hashes["a"], prepared.hash);
        assert_ne!(hashes["a"], hashes["b"]);
        assert_eq!(hashes["b"], directory_tree_sha256(&working.join("b"), "source", ERROR).unwrap());
    }

    #[test]
    fn prepared_object_is_not_published_and_is_reverified() {
        let temporary = tempfile::tempdir().unwrap();
        let project = temporary.path().join("project");
        let source = temporary.path().join("source");
        fs::create_dir(&project).unwrap();
        fs::create_dir(&source).unwrap();
        fs::write(source.join("map.bin"), b"original").unwrap();
        prepare_portable_checkpoint_object(&project, &source).unwrap();
        let root = project.join(DIRECTORY);
        assert!(!root.join("current.json").exists());
        assert!(!root.join("previous.json").exists());
        let hash = directory_tree_sha256(&source, "source", ERROR).unwrap();
        let target = root.join("objects").join(&hash).join("map.bin");
        fs::write(&target, b"corrupted").unwrap();
        assert!(prepare_portable_checkpoint_object(&project, &source).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"corrupted");
        assert_eq!(fs::read(source.join("map.bin")).unwrap(), b"original");
    }

    #[test]
    fn checkpoint_copy_is_independent_and_rejects_corruption() {
        let temporary = tempfile::tempdir().unwrap();
        let source = temporary.path().join("source");
        let objects = temporary.path().join("objects");
        fs::create_dir_all(source.join("nested/empty")).unwrap();
        fs::create_dir(&objects).unwrap();
        for index in 0..40 {
            fs::write(source.join(format!("{index}.bin")), vec![index as u8; 4096]).unwrap();
        }
        fs::write(source.join("nested/metadata.json"), b"original").unwrap();
        let hash = directory_tree_sha256(&source, "source", ERROR).unwrap();
        assert_eq!(hash, crate::directory_tree::contract_directory(&source, "source", ERROR).unwrap().sha256);
        copy_object(&source, &objects, &hash).unwrap();
        let copy = objects.join(&hash);
        assert_eq!(directory_tree_sha256(&copy, "copy", ERROR).unwrap(), hash);
        fs::write(source.join("0.bin"), b"later edit").unwrap();
        assert_eq!(fs::read(copy.join("0.bin")).unwrap(), vec![0; 4096]);
        fs::write(copy.join("nested/metadata.json"), b"corrupted").unwrap();
        assert!(copy_object(&source, &objects, &hash).is_err());
        assert_eq!(fs::read(copy.join("nested/metadata.json")).unwrap(), b"corrupted");
    }
}
