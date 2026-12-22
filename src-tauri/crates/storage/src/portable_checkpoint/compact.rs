use super::*;
use crate::directory_tree::{contract_records, directory_records, hash_file, TreeRecord};
use std::collections::BTreeSet;

const PACKED: &str = "packed-objects";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct FileReference {
    source: String,
    bytes: u64,
    sha256: String,
}



pub fn compact_portable_export(
    stage: &Path,
    project_files: &BTreeMap<String, (u64, String)>,
    is_canceled: &dyn Fn() -> bool,
) -> Result<(), CommandError> {
    let root = plain_directory(&stage.join(DIRECTORY))?;
    let _guard = acquire_working_copy_root_lock(&root, "portable-export")?;
    let mut snapshot = read_snapshot(&root)?.ok_or_else(|| failure("导出检查点缺失"))?;
    if snapshot.version != 1 || root.join("previous.json").exists() || root.join(PACKED).exists() {
        return Err(failure("只能精简新建的隔离导出检查点"));
    }
    let objects = plain_directory(&root.join("objects"))?;
    let mut available = BTreeMap::new();
    for (path, (bytes, hash)) in project_files {
        if path.starts_with(&format!("{DIRECTORY}/")) || !is_sha256(hash) {
            return Err(failure("导出来源文件清单无效"));
        }
        
        
        if validate_relative(path).is_err() { continue; }
        available.entry((*bytes, hash.clone())).or_insert_with(|| path.clone());
    }
    let mut omitted = Vec::new();
    for object in snapshot.versions.values().collect::<BTreeSet<_>>() {
        check_cancel(is_canceled)?;
        if !is_sha256(object) { return Err(failure("导出对象摘要无效")); }
        let directory = plain_directory(&objects.join(object))?;
        let records = directory_records(&directory, "待精简工作副本", ERROR, is_canceled)?;
        if contract_records(records.clone(), ERROR)?.sha256 != *object {
            return Err(failure("精简前工作副本校验失败，未生成导出包"));
        }
        for record in records {
            check_cancel(is_canceled)?;
            let TreeRecord::File { path, byte_length, sha256 } = record else { continue; };
            let hash = hex_digest(sha256);
            let key = (byte_length, hash.clone());
            let relative = format!("{object}/{path}");
            let packed_source = format!("{DIRECTORY}/{PACKED}/{relative}");
            if validate_relative(&relative).is_err() || validate_relative(&packed_source).is_err() { continue; }
            if let Some(source) = available.get(&key) {
                snapshot.file_references.insert(relative.clone(), FileReference {
                    source: source.clone(), bytes: byte_length, sha256: hash,
                });
                omitted.push(relative);
            } else {
                available.insert(key, packed_source);
            }
        }
    }
    
    snapshot.checkpoint.managed_resource_cache = None;
    if omitted.is_empty() {
        return checked_write(&root, "current.json", &encode(&snapshot)?);
    }
    snapshot.version = 2;
    let bytes = serde_json::to_vec(&snapshot).map_err(|error| failure(error.to_string()))?;
    
    
    if bytes.len() as u64 > MAX_BYTES {
        snapshot.version = 1;
        snapshot.file_references.clear();
        return checked_write(&root, "current.json", &encode(&snapshot)?);
    }
    fs::rename(&objects, root.join(PACKED)).map_err(io_error)?;
    for relative in omitted {
        check_cancel(is_canceled)?;
        let path = resolve_file(&root.join(PACKED), &relative)?;
        fs::remove_file(path).map_err(io_error)?;
    }
    checked_write(&root, "current.json", &bytes)
}



pub(super) fn expand(root: &Path, project: &Path, snapshot: &mut Snapshot) -> Result<(), CommandError> {
    if snapshot.version == 1 { return Ok(()); }
    let packed = plain_directory(&root.join(PACKED))?;
    let objects = child_directory(root, "objects")?;
    let hashes: BTreeSet<_> = snapshot.versions.values().cloned().collect();
    let mut references = BTreeMap::<&str, Vec<(&str, &FileReference)>>::new();
    for (relative, reference) in &snapshot.file_references {
        validate_relative(relative)?;
        let (hash, path) = relative.split_once('/').ok_or_else(|| failure("精简检查点对象路径无效"))?;
        if !hashes.contains(hash) || !is_sha256(hash) || !is_sha256(&reference.sha256) {
            return Err(failure("精简检查点引用了未知对象或无效摘要"));
        }
        validate_relative(&reference.source)?;
        references.entry(hash).or_default().push((path, reference));
    }
    checked_write(root, "compact-v2.json", &encode(snapshot)?)?;
    for hash in &hashes {
        if !is_sha256(hash) { return Err(failure("精简检查点对象摘要无效")); }
        let target = objects.join(hash);
        if target.try_exists().map_err(io_error)? {
            plain_directory(&target)?;
            if directory_tree_sha256(&target, "已重建检查点", ERROR)? != *hash {
                return Err(failure("已有重建检查点损坏，原件已保留"));
            }
            continue;
        }
        let source = plain_directory(&packed.join(hash))?;
        crate::directory_tree::contract_directory(&source, "精简检查点源目录", ERROR)?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| failure(error.to_string()))?.as_nanos();
        let transaction = prepare_working_copy(&objects, &format!("expand-{stamp}"))?;
        copy_checkpoint_files(&source, transaction.staging_root())?;
        for (relative, reference) in references.get(hash.as_str()).into_iter().flatten() {
            let input = resolve_file(project, &reference.source)?;
            if fs::metadata(&input).map_err(io_error)?.len() != reference.bytes {
                return Err(failure(format!("重建检查点来源大小已变化：{}", reference.source)));
            }
            let output = transaction.staging_root().join(relative);
            
            
            let parent = output.parent().ok_or_else(|| failure("重建文件没有父目录"))?;
            plain_directory(parent)?;
            let mut writer = fs::OpenOptions::new().write(true).create_new(true).open(&output).map_err(io_error)?;
            let mut reader = fs::File::open(&input).map_err(io_error)?.take(reference.bytes.saturating_add(1));
            let copied = std::io::copy(&mut reader, &mut writer).map_err(io_error)?;
            writer.sync_all().map_err(io_error)?;
            drop(writer);
            let (size, digest) = hash_file(&output, "重建检查点文件", ERROR, &|| false)?;
            if copied != reference.bytes || size != reference.bytes || hex_digest(digest) != reference.sha256 {
                return Err(failure(format!("重建检查点来源已变化或损坏：{}", reference.source)));
            }
        }
        if directory_tree_sha256(transaction.staging_root(), "重建检查点结果", ERROR)? != *hash {
            return Err(failure("重建检查点与原始内容不一致，原件已保留"));
        }
        let restored = transaction.commit()?;
        fs::rename(restored, target).map_err(io_error)?;
    }
    snapshot.version = 1;
    snapshot.file_references.clear();
    checked_write(root, "current.json", &encode(snapshot)?)
}

fn validate_relative(path: &str) -> Result<(), CommandError> {
    if path.is_empty() || path.len() > 4096 || path.contains(['\\', ':', '\0'])
        || path.split('/').any(|part| part.is_empty() || part == "." || part == ".." || part.ends_with([' ', '.']))
        || Path::new(path).components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(failure("精简检查点包含不安全的相对路径"));
    }
    Ok(())
}

fn resolve_file(root: &Path, relative: &str) -> Result<PathBuf, CommandError> {
    validate_relative(relative)?;
    let mut path = plain_directory(root)?;
    let parts: Vec<_> = relative.split('/').collect();
    for (index, part) in parts.iter().enumerate() {
        path.push(part);
        let metadata = fs::symlink_metadata(&path).map_err(io_error)?;
        if is_link_like(&metadata) || if index + 1 == parts.len() { !metadata.is_file() } else { !metadata.is_dir() } {
            return Err(failure("精简检查点引用必须位于工程内的普通文件"));
        }
    }
    Ok(path)
}

fn hex_digest(digest: [u8; 32]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn check_cancel(is_canceled: &dyn Fn() -> bool) -> Result<(), CommandError> {
    if is_canceled() { Err(CommandError::new("OPERATION_CANCELED", "工程导出已取消", true)) } else { Ok(()) }
}

fn io_error(error: std::io::Error) -> CommandError { failure(error.to_string()) }
