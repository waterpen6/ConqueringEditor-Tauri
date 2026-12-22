use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

use domain::CommandError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::path_security::is_link_like;

const MAX_TREE_ENTRIES: usize = 200_000;
const MAX_RELATIVE_PATH_BYTES: usize = 4096;
const MAX_DIRECTORY_DEPTH: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DirectoryTreeContract {
    pub(crate) file_count: u64,
    pub(crate) directory_count: u64,
    pub(crate) total_bytes: u64,
    pub(crate) sha256: String,
}

#[derive(Debug, Clone)]
pub(crate) enum TreeRecord {
    Directory(String),
    File {
        path: String,
        byte_length: u64,
        sha256: [u8; 32],
    },
}

pub(crate) fn contract_directory(
    root: &Path,
    label: &str,
    error_code: &'static str,
) -> Result<DirectoryTreeContract, CommandError> {
    contract_directory_with_cancel(root, label, error_code, &|| false)
}

pub fn directory_tree_sha256(
    root: &Path,
    label: &str,
    error_code: &'static str,
) -> Result<String, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| contract_error(error_code, format!("无法读取{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(contract_error(error_code, format!("{label}必须是非符号链接目录")));
    }
    let mut records = Vec::new();
    let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1).min(8);
    let (sender, receiver) = std::sync::mpsc::sync_channel::<(usize, PathBuf)>(workers * 2);
    let receiver = std::sync::Mutex::new(receiver);
    let results = std::thread::scope(|scope| {
        let handles = (0..workers).map(|_| {
            let receiver = &receiver;
            scope.spawn(move || {
                let mut results = Vec::new();
                loop {
                    let item = receiver.lock().map_err(|_| contract_error(error_code, "目录校验任务队列异常"))?.recv();
                    let Ok((index, path)) = item else { break; };
                    
                    results.push((index, hash_file(&path, label, error_code, &|| false)));
                }
                Ok::<_, CommandError>(results)
            })
        }).collect::<Vec<_>>();
        let collected = collect_records(root, root, label, error_code, 0, &mut records, &|| false,
            Some(&mut |index, path| sender.send((index, path))
                .map_err(|_| contract_error(error_code, "目录校验任务队列已关闭"))));
        drop(sender);
        let results = handles.into_iter().map(|handle| handle.join().unwrap_or_else(|_|
            Err(contract_error(error_code, "目录校验线程异常退出")))).collect::<Vec<_>>();
        collected?;
        Ok::<_, CommandError>(results)
    })?;
    for result in results {
        for (index, result) in result? {
            let (length, hash) = result?;
            if let TreeRecord::File { byte_length, sha256, .. } = &mut records[index] {
                *byte_length = length;
                *sha256 = hash;
            }
        }
    }
    contract_records(records, error_code).map(|contract| contract.sha256)
}

pub(crate) fn contract_directory_with_cancel(
    root: &Path,
    label: &str,
    error_code: &'static str,
    is_canceled: &dyn Fn() -> bool,
) -> Result<DirectoryTreeContract, CommandError> {
    contract_records(directory_records(root, label, error_code, is_canceled)?, error_code)
}

pub(crate) fn directory_records(
    root: &Path,
    label: &str,
    error_code: &'static str,
    is_canceled: &dyn Fn() -> bool,
) -> Result<Vec<TreeRecord>, CommandError> {
    check_canceled(is_canceled)?;
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| contract_error(error_code, format!("无法读取{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(contract_error(
            error_code,
            format!("{label}必须是非符号链接目录"),
        ));
    }

    let mut records = Vec::new();
    collect_records(
        root,
        root,
        label,
        error_code,
        0,
        &mut records,
        is_canceled,
        None,
    )?;
    Ok(records)
}

pub(crate) fn contract_records(
    mut records: Vec<TreeRecord>,
    error_code: &'static str,
) -> Result<DirectoryTreeContract, CommandError> {
    if records.len() > MAX_TREE_ENTRIES || records.iter().any(|record| {
        let path = record_path(record);
        let depth = path.split('/').count() - usize::from(matches!(record, TreeRecord::File { .. }));
        path.len() > MAX_RELATIVE_PATH_BYTES || depth > MAX_DIRECTORY_DEPTH
    }) {
        return Err(contract_error(error_code, "目录项数量或路径长度超过安全上限"));
    }
    records.sort_by(|left, right| record_path(left).cmp(record_path(right)));

    let mut file_count = 0u64;
    let mut directory_count = 1u64;
    let mut total_bytes = 0u64;
    let mut tree_hasher = Sha256::new();
    hash_field(&mut tree_hasher, b"directory-tree-v1");
    for record in records {
        match record {
            TreeRecord::Directory(path) => {
                directory_count = directory_count
                    .checked_add(1)
                    .ok_or_else(|| contract_error(error_code, "目录数量溢出"))?;
                tree_hasher.update(b"D");
                hash_field(&mut tree_hasher, path.as_bytes());
            }
            TreeRecord::File {
                path,
                byte_length,
                sha256,
            } => {
                file_count = file_count
                    .checked_add(1)
                    .ok_or_else(|| contract_error(error_code, "文件数量溢出"))?;
                total_bytes = total_bytes
                    .checked_add(byte_length)
                    .ok_or_else(|| contract_error(error_code, "目录总字节数溢出"))?;
                tree_hasher.update(b"F");
                hash_field(&mut tree_hasher, path.as_bytes());
                tree_hasher.update(byte_length.to_le_bytes());
                tree_hasher.update(sha256);
            }
        }
    }

    Ok(DirectoryTreeContract {
        file_count,
        directory_count,
        total_bytes,
        sha256: format!("{:x}", tree_hasher.finalize()),
    })
}

pub(crate) fn optional_directory_contract(
    path: &Path,
    label: &str,
    error_code: &'static str,
) -> Result<Option<DirectoryTreeContract>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(_) => contract_directory(path, label, error_code).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(contract_error(
            error_code,
            format!("无法读取{label}：{error}"),
        )),
    }
}

pub(crate) fn resolve_expected_directory_path(
    path: &Path,
    label: &str,
    error_code: &'static str,
) -> Result<PathBuf, CommandError> {
    if !path.is_absolute() {
        return Err(contract_error(error_code, format!("{label}必须是绝对路径")));
    }

    let mut current = path;
    let mut missing = Vec::<OsString>::new();
    loop {
        match fs::symlink_metadata(current) {
            Ok(metadata) => {
                if is_link_like(&metadata) || !metadata.is_dir() {
                    return Err(contract_error(
                        error_code,
                        format!("{label}路径层级必须是非符号链接目录"),
                    ));
                }
                let mut resolved = fs::canonicalize(current).map_err(|error| {
                    contract_error(error_code, format!("无法规范化{label}：{error}"))
                })?;
                for component in missing.iter().rev() {
                    resolved.push(component);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let name = current.file_name().ok_or_else(|| {
                    contract_error(error_code, format!("{label}缺少可解析父目录"))
                })?;
                missing.push(name.to_os_string());
                current = current.parent().ok_or_else(|| {
                    contract_error(error_code, format!("{label}缺少可解析父目录"))
                })?;
            }
            Err(error) => {
                return Err(contract_error(
                    error_code,
                    format!("无法检查{label}路径层级：{error}"),
                ));
            }
        }
    }
}

pub(crate) fn validate_contract(
    contract: &DirectoryTreeContract,
    error_code: &'static str,
) -> Result<(), CommandError> {
    if contract.directory_count == 0
        || contract.file_count > MAX_TREE_ENTRIES as u64
        || contract.directory_count > MAX_TREE_ENTRIES as u64 + 1
        || !is_sha256(&contract.sha256)
    {
        return Err(contract_error(error_code, "目录事务清单包含无效目录树合同"));
    }
    Ok(())
}

pub(crate) fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn collect_records(
    root: &Path,
    directory: &Path,
    label: &str,
    error_code: &'static str,
    depth: usize,
    records: &mut Vec<TreeRecord>,
    is_canceled: &dyn Fn() -> bool,
    mut deferred: Option<&mut dyn FnMut(usize, PathBuf) -> Result<(), CommandError>>,
) -> Result<(), CommandError> {
    check_canceled(is_canceled)?;
    if depth > 0 {
        let metadata = fs::symlink_metadata(directory)
            .map_err(|error| contract_error(error_code, format!("无法读取{label}目录：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(contract_error(error_code, format!("{label}目录类型在校验期间发生变化")));
        }
    }
    if depth > MAX_DIRECTORY_DEPTH {
        return Err(contract_error(
            error_code,
            format!("{label}目录深度超过安全上限"),
        ));
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| {
            contract_error(
                error_code,
                format!("无法枚举{label} {}：{error}", directory.display()),
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| contract_error(error_code, format!("无法读取{label}目录项：{error}")))?;
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        check_canceled(is_canceled)?;
        let path = entry.path();
        let metadata = entry.metadata().map_err(|error| {
            contract_error(error_code, format!("无法读取{label}目录项元数据：{error}"))
        })?;
        if is_link_like(&metadata) {
            return Err(contract_error(
                error_code,
                format!("{label}包含不允许的符号链接 {}", path.display()),
            ));
        }
        let relative = normalized_relative_path(root, &path, label, error_code)?;
        if records.len() >= MAX_TREE_ENTRIES {
            return Err(contract_error(
                error_code,
                format!("{label}目录项数量超过安全上限"),
            ));
        }
        if metadata.is_dir() {
            records.push(TreeRecord::Directory(relative));
            collect_records(
                root,
                &path,
                label,
                error_code,
                depth + 1,
                records,
                is_canceled,
                deferred.as_mut().map(|enqueue| &mut **enqueue as &mut dyn FnMut(usize, PathBuf) -> Result<(), CommandError>),
            )?;
        } else if metadata.is_file() {
            let (byte_length, sha256) = if let Some(enqueue) = &mut deferred {
                enqueue(records.len(), path)?;
                (metadata.len(), [0; 32])
            } else {
                hash_file(&path, label, error_code, is_canceled)?
            };
            records.push(TreeRecord::File {
                path: relative,
                byte_length,
                sha256,
            });
        } else {
            return Err(contract_error(
                error_code,
                format!("{label}包含不支持的文件类型 {}", path.display()),
            ));
        }
    }
    Ok(())
}

pub(crate) fn normalized_relative_path(
    root: &Path,
    path: &Path,
    label: &str,
    error_code: &'static str,
) -> Result<String, CommandError> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| contract_error(error_code, format!("{label}目录项越出目标根")))?;
    let mut components = Vec::new();
    for component in relative.components() {
        let Component::Normal(value) = component else {
            return Err(contract_error(error_code, format!("{label}相对路径无效")));
        };
        let value = value
            .to_str()
            .ok_or_else(|| contract_error(error_code, format!("{label}包含非 UTF-8 路径")))?;
        components.push(value);
    }
    if components.is_empty() {
        return Err(contract_error(error_code, format!("{label}相对路径为空")));
    }
    let normalized = components.join("/");
    if normalized.len() > MAX_RELATIVE_PATH_BYTES {
        return Err(contract_error(
            error_code,
            format!("{label}相对路径超过安全上限"),
        ));
    }
    Ok(normalized)
}

pub(crate) fn hash_file(
    path: &Path,
    label: &str,
    error_code: &'static str,
    is_canceled: &dyn Fn() -> bool,
) -> Result<(u64, [u8; 32]), CommandError> {
    check_canceled(is_canceled)?;
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        contract_error(
            error_code,
            format!("无法读取{label}文件 {}：{error}", path.display()),
        )
    })?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(contract_error(
            error_code,
            format!("{label}文件类型在校验期间发生变化：{}", path.display()),
        ));
    }
    let mut file = fs::File::open(path).map_err(|error| {
        contract_error(
            error_code,
            format!("无法打开{label}文件 {}：{error}", path.display()),
        )
    })?;
    let mut hasher = Sha256::new();
    let mut observed = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check_canceled(is_canceled)?;
        let count = file.read(&mut buffer).map_err(|error| {
            contract_error(
                error_code,
                format!("无法读取{label}文件 {}：{error}", path.display()),
            )
        })?;
        if count == 0 {
            break;
        }
        observed = observed
            .checked_add(count as u64)
            .ok_or_else(|| contract_error(error_code, "目录树文件长度溢出"))?;
        hasher
            .write_all(&buffer[..count])
            .expect("SHA-256 写入不会失败");
    }
    if observed != metadata.len() {
        return Err(contract_error(
            error_code,
            format!("{label}文件在读取期间发生变化：{}", path.display()),
        ));
    }
    Ok((observed, hasher.finalize().into()))
}

fn record_path(record: &TreeRecord) -> &str {
    match record {
        TreeRecord::Directory(path) | TreeRecord::File { path, .. } => path,
    }
}

fn hash_field(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

fn contract_error(code: &'static str, message: impl Into<String>) -> CommandError {
    CommandError::new(code, message, true)
}

fn check_canceled(is_canceled: &dyn Fn() -> bool) -> Result<(), CommandError> {
    if is_canceled() {
        return Err(CommandError::new(
            "OPERATION_CANCELED",
            "操作已在目录扫描期间取消",
            false,
        )
        .localized("core.command-error.operation-canceled"));
    }
    Ok(())
}

#[cfg(test)]
mod pipeline_tests {
    use super::*;

    fn fixture() -> PathBuf {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("directory-pipeline-{}-{stamp}", std::process::id()));
        fs::create_dir_all(root.join("nested/empty")).unwrap();
        for index in 0..65 {
            fs::write(root.join(format!("nested/{index:03}.bin")),
                vec![index as u8; if index % 9 == 0 { 256 * 1024 + index } else { index * 37 }]).unwrap();
        }
        root
    }

    #[test]
    fn streaming_hash_matches_historical_digest_and_tracks_every_file() {
        let root = fixture();
        let original = contract_directory(&root, "test", "TEST").unwrap();
        assert_eq!(original.file_count, 65);
        assert_eq!(directory_tree_sha256(&root, "test", "TEST").unwrap(), original.sha256);
        fs::write(root.join("nested/064.bin"), b"changed").unwrap();
        let changed = directory_tree_sha256(&root, "test", "TEST").unwrap();
        assert_ne!(changed, original.sha256);
        assert_eq!(changed, contract_directory(&root, "test", "TEST").unwrap().sha256);
        fs::remove_file(root.join("nested/000.bin")).unwrap();
        assert_eq!(directory_tree_sha256(&root, "test", "TEST").unwrap(),
            contract_directory(&root, "test", "TEST").unwrap().sha256);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn streaming_hash_preserves_empty_directories() {
        let root = fixture();
        let before = directory_tree_sha256(&root, "test", "TEST").unwrap();
        fs::create_dir(root.join("another-empty")).unwrap();
        let after = directory_tree_sha256(&root, "test", "TEST").unwrap();
        assert_ne!(before, after);
        assert_eq!(after, contract_directory(&root, "test", "TEST").unwrap().sha256);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn streaming_hash_drains_queued_work_and_returns_unreadable_file_error() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = fixture();
        let locked = fs::OpenOptions::new().read(true).share_mode(0).open(root.join("nested/000.bin")).unwrap();
        assert!(directory_tree_sha256(&root, "test", "TEST").is_err());
        drop(locked);
        assert_eq!(directory_tree_sha256(&root, "test", "TEST").unwrap(),
            contract_directory(&root, "test", "TEST").unwrap().sha256);
        fs::remove_dir_all(root).unwrap();
    }
}
