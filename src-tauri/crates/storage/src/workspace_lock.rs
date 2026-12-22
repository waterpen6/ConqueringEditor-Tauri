use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use domain::CommandError;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{path_security::is_link_like, validate_operation_id};

const LOCK_FILE_NAME: &str = ".conquering-editor.lock";
const LOCK_KIND: &str = "working-copy-root-lock";
const LOCK_VERSION: u32 = 1;
const MAX_LOCK_METADATA_BYTES: u64 = 4 * 1024;
const MAX_SAFE_JSON_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Debug)]
pub struct WorkingCopyRootLock {
    file: File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WorkingCopyLockMetadata {
    version: u32,
    kind: String,
    acquisition_id: String,
    owner_pid: u32,
    acquired_at_unix_ms: u64,
}

pub fn acquire_working_copy_root_lock(
    root: &Path,
    acquisition_id: &str,
) -> Result<WorkingCopyRootLock, CommandError> {
    validate_operation_id(acquisition_id)?;
    let root = prepare_lock_root(root)?;
    let lock_path = root.join(LOCK_FILE_NAME);
    validate_existing_lock_file(&lock_path)?;
    let mut file = open_lock_file(&lock_path)
        .map_err(|error| lock_io_error(format!("无法打开工作副本锁文件：{error}")))?;
    let metadata = file
        .metadata()
        .map_err(|error| lock_io_error(format!("无法读取工作副本锁文件：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(unsafe_lock_path("工作副本锁路径必须是非链接普通文件"));
    }

    if let Err(error) = FileExt::try_lock_exclusive(&file) {
        let owner = read_lock_metadata(&mut file);
        return Err(lock_acquisition_error(&lock_path, owner, error));
    }

    let metadata = WorkingCopyLockMetadata {
        version: LOCK_VERSION,
        kind: LOCK_KIND.into(),
        acquisition_id: acquisition_id.into(),
        owner_pid: std::process::id(),
        acquired_at_unix_ms: current_unix_millis()?,
    };
    if let Err(error) = write_lock_metadata(&mut file, &metadata) {
        let _ = FileExt::unlock(&file);
        return Err(error);
    }
    Ok(WorkingCopyRootLock { file })
}

impl Drop for WorkingCopyRootLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.file);
    }
}

pub fn working_copy_root_is_locked(root: &Path) -> Result<bool, CommandError> {
    let path = root.join(LOCK_FILE_NAME);
    if !path.exists() { return Ok(false); }
    validate_existing_lock_file(&path)?;
    let file = match OpenOptions::new().read(true).open(&path) {
        Ok(file) => file,
        Err(error) if is_lock_contention(&error) => return Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(lock_io_error(format!("无法检查事务锁：{error}"))),
    };
    match FileExt::try_lock_shared(&file) {
        Ok(()) => { let _ = FileExt::unlock(&file); Ok(false) }
        Err(error) if is_lock_contention(&error) => Ok(true),
        Err(error) => Err(lock_io_error(format!("无法检查事务锁：{error}"))),
    }
}

fn prepare_lock_root(root: &Path) -> Result<PathBuf, CommandError> {
    fs::create_dir_all(root)
        .map_err(|error| lock_io_error(format!("无法创建工作副本根目录：{error}")))?;
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| lock_io_error(format!("无法读取工作副本根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(unsafe_lock_path("工作副本根路径必须是非链接目录"));
    }
    fs::canonicalize(root)
        .map_err(|error| lock_io_error(format!("无法解析工作副本根目录：{error}")))
}

fn validate_existing_lock_file(path: &Path) -> Result<(), CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_link_like(&metadata) || !metadata.is_file() => {
            Err(unsafe_lock_path("工作副本锁路径必须是非链接普通文件"))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(lock_io_error(format!("无法读取工作副本锁路径：{error}"))),
    }
}

fn open_lock_file(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;

        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
        };

        options
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;

        options.custom_flags(libc::O_NOFOLLOW);
    }
    options.open(path)
}

fn write_lock_metadata(
    file: &mut File,
    metadata: &WorkingCopyLockMetadata,
) -> Result<(), CommandError> {
    let mut bytes = serde_json::to_vec_pretty(metadata)
        .map_err(|error| lock_io_error(format!("无法编码工作副本锁元数据：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_LOCK_METADATA_BYTES {
        return Err(lock_io_error("工作副本锁元数据超过 4 KiB"));
    }
    file.set_len(0)
        .and_then(|_| file.seek(SeekFrom::Start(0)).map(|_| ()))
        .and_then(|_| file.write_all(&bytes))
        .and_then(|_| file.sync_all())
        .map_err(|error| lock_io_error(format!("无法持久化工作副本锁元数据：{error}")))
}

fn read_lock_metadata(file: &mut File) -> Option<WorkingCopyLockMetadata> {
    file.seek(SeekFrom::Start(0)).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_LOCK_METADATA_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_LOCK_METADATA_BYTES {
        return None;
    }
    let metadata: WorkingCopyLockMetadata = serde_json::from_slice(&bytes).ok()?;
    if metadata.version != LOCK_VERSION
        || metadata.kind != LOCK_KIND
        || metadata.owner_pid == 0
        || metadata.acquired_at_unix_ms > MAX_SAFE_JSON_INTEGER
        || validate_operation_id(&metadata.acquisition_id).is_err()
    {
        return None;
    }
    Some(metadata)
}

fn current_unix_millis() -> Result<u64, CommandError> {
    let value = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| lock_io_error(format!("系统时间早于 Unix epoch：{error}")))?
        .as_millis();
    let value = u64::try_from(value).map_err(|_| lock_io_error("系统时间无法表示为 u64 毫秒"))?;
    if value > MAX_SAFE_JSON_INTEGER {
        return Err(lock_io_error("系统时间超过 JSON 安全整数范围"));
    }
    Ok(value)
}

fn lock_acquisition_error(
    path: &Path,
    owner: Option<WorkingCopyLockMetadata>,
    error: std::io::Error,
) -> CommandError {
    if !is_lock_contention(&error) {
        return lock_io_error(format!("无法获取工作副本排他锁：{error}"));
    }
    let mut details = Map::from_iter([(
        "lockPath".into(),
        Value::String(path.to_string_lossy().into_owned()),
    )]);
    if let Some(owner) = owner.and_then(|value| serde_json::to_value(value).ok()) {
        details.insert("owner".into(), owner);
    }
    CommandError::new(
        "WORKING_COPY_IN_USE",
        "工作副本目录正被另一个编辑器实例使用；请关闭该实例后重试",
        true,
    )
    .field("workingCopyRoot")
    .details(Value::Object(details))
}

fn is_lock_contention(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::WouldBlock
        
        || cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))
}

fn unsafe_lock_path(message: impl Into<String>) -> CommandError {
    CommandError::new("UNSAFE_WORKING_COPY_ROOT", message, false).field("workingCopyRoot")
}

fn lock_io_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_LOCK_FAILED", message, true).field("workingCopyRoot")
}

