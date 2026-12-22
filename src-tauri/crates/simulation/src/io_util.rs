use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::SimulationError;

pub(crate) fn canonical_directory(
    value: &str,
    label: &str,
) -> Result<PathBuf, SimulationError> {
    let path = PathBuf::from(value.trim());
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| SimulationError::io(&format!("无法读取{label}"), error))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(SimulationError::new(
            "SIMULATION_PATH_INVALID",
            format!("{label}必须是非链接目录：{}", path.to_string_lossy()),
            false,
        ));
    }
    let canonical = path
        .canonicalize()
        .map_err(|error| SimulationError::io(&format!("无法解析{label}"), error))?;
    if !canonical.is_dir() {
        return Err(SimulationError::new(
            "SIMULATION_PATH_INVALID",
            format!("{label}不是目录：{}", canonical.to_string_lossy()),
            false,
        ));
    }
    Ok(canonical)
}

pub(crate) fn canonical_file(value: &str, label: &str) -> Result<PathBuf, SimulationError> {
    let path = PathBuf::from(value.trim());
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| SimulationError::io(&format!("无法读取{label}"), error))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(SimulationError::new(
            "SIMULATION_PATH_INVALID",
            format!("{label}必须是非链接文件：{}", path.to_string_lossy()),
            false,
        ));
    }
    let canonical = path
        .canonicalize()
        .map_err(|error| SimulationError::io(&format!("无法解析{label}"), error))?;
    if !canonical.is_file() {
        return Err(SimulationError::new(
            "SIMULATION_PATH_INVALID",
            format!("{label}不是文件：{}", canonical.to_string_lossy()),
            false,
        ));
    }
    Ok(canonical)
}

pub(crate) fn is_link_like(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub(crate) fn write_json(
    path: &Path,
    value: &impl Serialize,
    context: &str,
) -> Result<(), SimulationError> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| {
        SimulationError::new(
            "SIMULATION_JSON_FAILED",
            format!("{context}：{error}"),
            false,
        )
    })?;
    let mut file = File::create(path).map_err(|error| SimulationError::io(context, error))?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| SimulationError::io(context, error))
}

pub(crate) fn write_json_atomic(
    path: &Path,
    value: &impl Serialize,
    context: &str,
) -> Result<(), SimulationError> {
    let temporary = path.with_extension("json.partial");
    write_json(&temporary, value, context)?;
    fs::rename(&temporary, path).map_err(|error| SimulationError::io(context, error))?;
    if let Some(parent) = path.parent() {
        File::open(parent)
            .and_then(|directory| directory.sync_all())
            .or_else(|error| {
                if cfg!(windows) {
                    Ok(())
                } else {
                    Err(error)
                }
            })
            .map_err(|error| SimulationError::io(context, error))?;
    }
    Ok(())
}

pub(crate) fn unix_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}
