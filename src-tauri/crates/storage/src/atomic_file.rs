use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use domain::CommandError;

use crate::{path_security::is_link_like, validate_operation_id};

#[derive(Debug)]
pub struct AtomicFileTransaction {
    staging: PathBuf,
    target: PathBuf,
    cleanup_on_drop: bool,
}

pub fn prepare_atomic_file_write(
    target: &Path,
    operation_id: &str,
) -> Result<AtomicFileTransaction, CommandError> {
    validate_operation_id(operation_id)?;
    let file_name = target
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| export_error("导出目标缺少有效文件名", false))?;
    let parent = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| export_error("导出目标缺少父目录", false))?;
    let parent_metadata = fs::symlink_metadata(parent)
        .map_err(|error| export_error(format!("无法读取导出目录：{error}"), false))?;
    if is_link_like(&parent_metadata) || !parent_metadata.is_dir() {
        return Err(export_error("导出目录必须是非符号链接目录", false));
    }
    let parent = fs::canonicalize(parent)
        .map_err(|error| export_error(format!("无法解析导出目录：{error}"), false))?;
    let target = parent.join(file_name);
    if target.exists() {
        return Err(CommandError::new(
            "EXPORT_TARGET_EXISTS",
            "导出目标已存在；当前安全策略禁止隐式覆盖",
            false,
        )
        .field("targetPath"));
    }
    let staging = parent.join(format!(
        ".{}.{}.partial",
        file_name.to_string_lossy(),
        operation_id
    ));
    if staging.exists() {
        return Err(CommandError::new(
            "DUPLICATE_OPERATION",
            "该操作 ID 对应的导出暂存文件已存在",
            false,
        ));
    }
    Ok(AtomicFileTransaction {
        staging,
        target,
        cleanup_on_drop: true,
    })
}

impl AtomicFileTransaction {
    pub fn staging_path(&self) -> &Path {
        &self.staging
    }

    pub fn target_path(&self) -> &Path {
        &self.target
    }

    pub fn write_bytes(&self, bytes: &[u8]) -> Result<(), CommandError> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.staging)
            .map_err(|error| export_error(format!("无法创建导出暂存文件：{error}"), true))?;
        file.write_all(bytes)
            .map_err(|error| export_error(format!("无法写入导出暂存文件：{error}"), true))?;
        file.sync_all()
            .map_err(|error| export_error(format!("无法刷新导出暂存文件：{error}"), true))
    }

    pub fn commit(mut self) -> Result<PathBuf, CommandError> {
        let metadata = fs::symlink_metadata(&self.staging)
            .map_err(|error| export_error(format!("无法读取导出暂存文件：{error}"), true))?;
        if is_link_like(&metadata) || !metadata.is_file() {
            return Err(export_error("导出暂存目标不是普通文件", false));
        }
        if self.target.exists() {
            return Err(CommandError::new(
                "EXPORT_TARGET_EXISTS",
                "导出提交前目标已被其他进程创建，已停止提交",
                true,
            )
            .field("targetPath"));
        }
        commit_without_overwrite(&self.staging, &self.target)
            .map_err(|error| export_error(format!("无法提交导出文件：{error}"), true))?;
        self.cleanup_on_drop = false;
        Ok(self.target.clone())
    }
}

impl Drop for AtomicFileTransaction {
    fn drop(&mut self) {
        if self.cleanup_on_drop && self.staging.is_file() {
            let _ = fs::remove_file(&self.staging);
        }
    }
}

#[cfg(windows)]
fn commit_without_overwrite(staging: &Path, target: &Path) -> std::io::Result<()> {
    fs::rename(staging, target)
}

#[cfg(not(windows))]
fn commit_without_overwrite(staging: &Path, target: &Path) -> std::io::Result<()> {
    fs::hard_link(staging, target)?;
    fs::remove_file(staging)
}

fn export_error(message: impl Into<String>, retryable: bool) -> CommandError {
    CommandError::new("EXPORT_TRANSACTION_FAILED", message, retryable)
}

