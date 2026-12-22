
use std::{fs, path::{Path, PathBuf}, time::{Duration, SystemTime}};
use domain::CommandError;
use crate::{path_security::is_link_like, retention::{checked_directory, plain_directory}};

const MAX_BYTES: u64 = 128 * 1024 * 1024;
const MAX_FILES: usize = 64;
const MAX_AGE: Duration = Duration::from_secs(30 * 86400);

pub fn retain_project_catalog_cache(root: &Path) -> Result<crate::RetentionReceipt, CommandError> {
    clean_catalog_cache(root, false)
}

pub fn clear_project_catalog_cache(root: &Path) -> Result<crate::RetentionReceipt, CommandError> {
    clean_catalog_cache(root, true)
}

fn clean_catalog_cache(root: &Path, clear: bool) -> Result<crate::RetentionReceipt, CommandError> {
    let root = plain_directory(root)?;
    let directory = root.join("project-map-catalog-cache");
    let mut receipt = crate::RetentionReceipt::default();
    if !directory.try_exists().map_err(error)? { return Ok(receipt); }
    checked_directory(&root, &directory)?;
    let mut entries: Vec<(SystemTime, PathBuf, u64)> = Vec::new();
    for entry in fs::read_dir(&directory).map_err(error)? {
        let entry = entry.map_err(error)?;
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|name| name.to_str()) else { continue; };
        if path.extension().and_then(|extension| extension.to_str()) != Some("json")
            || stem.len() != 64 || !stem.bytes().all(|byte| byte.is_ascii_hexdigit()) { continue; }
        let metadata = fs::symlink_metadata(&path).map_err(error)?;
        if is_link_like(&metadata) || !metadata.is_file() { continue; }
        entries.push((metadata.modified().map_err(error)?, path, metadata.len()));
    }
    entries.sort_by(|left, right| right.cmp(left));
    let mut bytes = 0u64;
    let now = SystemTime::now();
    for (index, (modified, path, size)) in entries.into_iter().enumerate() {
        bytes = bytes.saturating_add(size);
        let expired = now.duration_since(modified).is_ok_and(|age| age >= MAX_AGE);
        if !clear && !expired && index < MAX_FILES && bytes <= MAX_BYTES { continue; }
        
        
        if receipt.removed_files >= 64 { receipt.more_work = true; break; }
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => continue,
            Err(cause) => return Err(error(cause)),
        };
        if is_link_like(&metadata) || !metadata.is_file()
            || metadata.len() != size || metadata.modified().map_err(error)? != modified { continue; }
        match fs::remove_file(&path) {
            Ok(()) => {
                receipt.removed_files += 1;
                receipt.removed_logical_bytes = receipt.removed_logical_bytes.saturating_add(size);
            }
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
            Err(cause) => return Err(error(cause)),
        }
    }
    Ok(receipt)
}

fn error(cause: std::io::Error) -> CommandError {
    CommandError::new("CATALOG_RETENTION_FAILED", format!("地图目录缓存回收未完成：{cause}"), true)
}
