use crate::{
    acquire_working_copy_root_lock,
    path_security::is_link_like,
    retention::{checked_directory, path_key, plain_directory, retire_owned_directories},
    scan_project_session_checkpoints, RetiredWorkingCopyData, WorkingCopyRootLock,
};
use domain::CommandError;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub struct DevelopmentRetentionPlan {
    repository: PathBuf,
    obsolete: Vec<PathBuf>,
    _locks: Vec<WorkingCopyRootLock>,
}



pub fn development_repository(executable: &Path) -> Option<PathBuf> {
    executable
        .ancestors()
        .skip(1)
        .take(5)
        .find(|root| {
            root.join("src-tauri/tauri.conf.json").is_file()
                && root.join(".git").exists()
                && fs::read(root.join("package.json"))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                    .is_some_and(|value| value["name"] == "conquering-editor-tauri")
        })
        .map(Path::to_owned)
}

pub fn plan_development_retention(
    repository: &Path,
    owned_working_root: Option<&Path>,
    protected: &[PathBuf],
) -> Result<Option<DevelopmentRetentionPlan>, CommandError> {
    let repository = plain_directory(repository)?;
    if development_repository(&repository.join("src-tauri/target/release/conquering-editor.exe"))
        .as_deref()
        != Some(repository.as_path())
    {
        return Err(failure("开发清理目标不是可视化编辑器仓库"));
    }
    let output = repository.join("output");
    let reviews = output.join("quality-review");
    if !reviews.exists() {
        return Ok(None);
    }
    checked_directory(&repository, &reviews)?;
    let mut locks = vec![acquire_working_copy_root_lock(
        &output,
        "development-retention",
    )?];
    let mut pins = protected
        .iter()
        .map(|path| path_key(path))
        .collect::<Vec<_>>();
    for profile in ["debug", "release"] {
        let root = repository
            .join("src-tauri/target")
            .join(profile)
            .join("user-data/working-copies");
        if !root.exists() {
            continue;
        }
        let root = plain_directory(&root)?;
        if owned_working_root.is_none_or(|owned| path_key(owned) != path_key(&root)) {
            locks.push(acquire_working_copy_root_lock(
                &root,
                "development-retention",
            )?);
        }
        let checkpoints = scan_project_session_checkpoints(&root)?;
        if checkpoints
            .entries
            .iter()
            .any(|entry| entry.checkpoint.is_none())
        {
            return Err(failure("工作副本恢复记录不完整，历史验证副本已保留"));
        }
        for checkpoint in checkpoints.valid_checkpoints() {
            pins.push(path_key(Path::new(&checkpoint.project_root)));
            for resource in &checkpoint.resources {
                if let Some(source) = &resource.source_path {
                    pins.push(path_key(Path::new(source)));
                }
            }
        }
    }
    let mut obsolete = Vec::new();
    for entry in fs::read_dir(&reviews).map_err(io_error)? {
        let path = entry.map_err(io_error)?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.len() != 10
            || !name.bytes().enumerate().all(|(index, byte)| {
                if index == 4 || index == 7 {
                    byte == b'-'
                } else {
                    byte.is_ascii_digit()
                }
            })
        {
            continue;
        }
        checked_directory(&repository, &path)?;
        let key = path_key(&path);
        if pins.iter().any(|pin| {
            pin == &key
                || pin
                    .strip_prefix(&key)
                    .is_some_and(|tail| tail.starts_with('/'))
        }) {
            continue;
        }
        let marker = path.join("artifact-manifest.json");
        if !marker.is_file() {
            continue;
        }
        let metadata = fs::symlink_metadata(&marker).map_err(io_error)?;
        if is_link_like(&metadata) || metadata.len() > 1024 * 1024 {
            return Err(failure("历史验证清单不是受限普通文件"));
        }
        let mut bytes = Vec::new();
        fs::File::open(marker)
            .map_err(io_error)?
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        let manifest: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|error| failure(error.to_string()))?;
        if !manifest["artifacts"].is_array() || !manifest["capturedAt"].is_string() {
            continue;
        }
        if tree_is_expired(&path)? {
            obsolete.push(path);
        }
    }
    if obsolete.is_empty() {
        return Ok(None);
    }
    Ok(Some(DevelopmentRetentionPlan {
        repository,
        obsolete,
        _locks: locks,
    }))
}

impl DevelopmentRetentionPlan {
    pub fn retire(self) -> Result<RetiredWorkingCopyData, CommandError> {
        retire_owned_directories(&self.repository, &self.obsolete)
    }
}

fn tree_is_expired(path: &Path) -> Result<bool, CommandError> {
    let now = SystemTime::now();
    let mut stack = vec![path.to_owned()];
    while let Some(directory) = stack.pop() {
        for entry in fs::read_dir(directory).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            let metadata = fs::symlink_metadata(entry.path()).map_err(io_error)?;
            if is_link_like(&metadata) {
                return Err(failure("历史验证目录包含链接，已保留"));
            }
            if metadata.is_dir() {
                stack.push(entry.path());
            } else if metadata.is_file() {
                if !now
                    .duration_since(metadata.modified().map_err(io_error)?)
                    .is_ok_and(|age| age >= Duration::from_secs(7 * 86400))
                {
                    return Ok(false);
                }
            } else {
                return Err(failure("历史验证目录包含特殊文件，已保留"));
            }
        }
    }
    Ok(true)
}

fn failure(message: impl Into<String>) -> CommandError {
    CommandError::new("DEVELOPMENT_RETENTION_FAILED", message, true)
}
fn io_error(error: std::io::Error) -> CommandError {
    failure(error.to_string())
}
