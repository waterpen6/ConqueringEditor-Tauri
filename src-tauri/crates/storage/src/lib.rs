use std::{
    fs,
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use domain::CommandError;

mod atomic_file;
mod directory_exchange;
mod directory_recovery;
mod directory_tree;
mod development_retention;
mod file_batch_exchange;
mod path_security;
mod portable_checkpoint;
mod recovery;
mod retention;
mod catalog_retention;
mod semantic_history;
mod session_checkpoint;
mod working_copy;
mod workspace_lock;
mod transaction_preparation;

pub use atomic_file::{prepare_atomic_file_write, AtomicFileTransaction};
pub use directory_exchange::{
    prepare_directory_exchange, prepare_directory_exchange_cancellable, DirectoryExchange,
    DirectoryExchangeResult,
};
pub use directory_tree::directory_tree_sha256;
pub use development_retention::{development_repository, plan_development_retention, DevelopmentRetentionPlan};
pub use retention::{plan_working_copy_retention, remove_retired_working_copy_data, RetentionReceipt, RetiredWorkingCopyData, WorkingCopyRetentionPlan};
pub use retention::{plan_indexed_snapshot_retention, IndexedSnapshotRetentionPlan};
pub use catalog_retention::{retain_project_catalog_cache, clear_project_catalog_cache};
pub use directory_recovery::{
    recover_directory_exchange, resume_directory_exchange, scan_directory_exchange_recovery, DirectoryRecoveryEntry,
    DirectoryRecoveryReport, DirectoryRecoveryResult,
};
pub use file_batch_exchange::{
    read_committed_file_batch_changes, CommittedFileChange,
    prepare_file_batch_exchange, recover_file_batch_exchange, resume_file_batch_exchange, scan_file_batch_recovery,
    FileBatchExchange, FileBatchExchangeResult, FileBatchRecoveryEntry, FileBatchRecoveryReport,
    FileBatchRecoveryResult,
};
pub use recovery::{
    mark_working_copy_recovery_adopted, quarantine_working_copy_recovery_entry,
    scan_working_copy_recovery, WorkingCopyQuarantineReceipt, WorkingCopyRecoveryEntry,
    WorkingCopyRecoveryReport, WorkingCopyRecoveryStatus,
};
pub use semantic_history::{
    create_semantic_history_session, prehash_semantic_history_resources,
    prehash_semantic_history_resources_with_observer,
    scan_semantic_history_session, SemanticHistoryAction, SemanticHistoryEvent,
    SemanticHistoryEventPayload, SemanticHistoryIssue, SemanticHistoryResourceChange,
    SemanticHistoryResourceContentHashes, SemanticHistoryScan, SemanticHistorySessionManifest,
    SemanticHistoryWriter, VerifiedSemanticHistoryHashes,
};
pub use session_checkpoint::{
    validate_project_session_resource_id,
    checkpoint_references_transaction, encode_project_session_resource_tombstone,
    encode_project_session_resource_tombstone_with_metadata,
    project_session_resource_version_presence, read_project_session_resource_tombstone,
    latest_project_session_checkpoint, resolve_working_copy_locator,
    scan_project_session_checkpoints, scan_relocatable_project_session_checkpoints,
    working_copy_locator, write_project_session_checkpoint,
    CountryVisualProjectionCheckpoint, ManagedResourceCheckpointCache,
    ProjectArtifactCapabilityCheckpoint, ProjectSessionCheckpoint, ProjectSessionCheckpointEntry,
    ProjectSessionCheckpointReport, ProjectSessionCheckpointStatus, ProjectSessionResource,
    ProjectSessionResourceKind, ProjectSessionResourceTombstone,
    ProjectSessionResourceVersionPresence, PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE,
};
pub use working_copy::{
    prepare_derived_working_copy, prepare_derived_working_copy_batch, prepare_derived_working_copy_with_changes,
    prepare_derived_working_copy_with_removals, prepare_working_copy,
    resolve_committed_working_copy, scan_working_copy_intents, WorkingCopyBatch,
    WorkingCopyBatchTransaction, WorkingCopyIntent, WorkingCopyIntentState,
    WorkingCopyTransaction,
};
pub use workspace_lock::{acquire_working_copy_root_lock, working_copy_root_is_locked, WorkingCopyRootLock};
pub use portable_checkpoint::{compact_portable_export, persist_portable_project_checkpoint, persist_portable_project_checkpoint_hashes, persist_portable_project_checkpoint_hashes_prepared, prepare_portable_checkpoint_object, prepare_derived_portable_checkpoint_object, restore_portable_project_checkpoint, retire_portable_checkpoint_objects, PreparedPortableCheckpointObject};

static TEMPORARY_FILE_COUNTER: AtomicU64 = AtomicU64::new(1);

pub(crate) fn validate_operation_id(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 80
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(CommandError::new(
            "INVALID_OPERATION_ID",
            "操作 ID 只能包含 ASCII 字母、数字、连字符和下划线",
            false,
        ));
    }
    Ok(())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CommandError> {
    let parent = path
        .parent()
        .ok_or_else(|| CommandError::new("UNSAFE_PATH", "目标文件缺少父目录", false))?;
    fs::create_dir_all(parent).map_err(|error| {
        CommandError::new("WRITE_FAILED", format!("无法创建目录：{error}"), true)
    })?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| CommandError::new("UNSAFE_PATH", "目标文件名无效", false))?;
    let counter = TEMPORARY_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(
        ".{file_name}.conquering-editor.{}.{counter}.tmp",
        std::process::id()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| {
            CommandError::new("WRITE_FAILED", format!("无法创建临时文件：{error}"), true)
        })?;
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let cleanup_error = fs::remove_file(&temporary).err();
        let message = match cleanup_error {
            Some(cleanup_error) => format!(
                "无法写入或刷新临时文件：{error}；临时文件清理失败：{cleanup_error}"
            ),
            None => format!("无法写入或刷新临时文件：{error}"),
        };
        return Err(CommandError::new("WRITE_FAILED", message, true));
    }
    drop(file);
    replace_file(&temporary, path)
        .map_err(|error| failed_replacement_error(path, &temporary, error))
}

fn failed_replacement_error(path: &Path, temporary: &Path, error: std::io::Error) -> CommandError {
    let recovery = if path.is_file() {
        match fs::remove_file(temporary) {
            Ok(()) => String::new(),
            Err(cleanup) if cleanup.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(cleanup) => format!("；临时文件 {} 清理失败：{cleanup}", temporary.display()),
        }
    } else {
        format!("；目标不可读，恢复文件保留于 {}", temporary.display())
    };
    CommandError::new("WRITE_FAILED", format!("无法替换目标文件 {}：{error}{recovery}", path.display()), true)
}

#[cfg(windows)]
fn replace_file(replacement: &Path, target: &Path) -> std::io::Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr};

    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

    if !target.exists() {
        return fs::rename(replacement, target);
    }
    let backup = replacement.with_extension("backup");
    match fs::symlink_metadata(&backup) {
        Ok(_) => return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "原子替换备份路径已存在")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let target_wide = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let replacement_wide = replacement
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let backup_wide = backup.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<_>>();
    let delays = [10, 40, 100];
    for attempt in 0..=delays.len() {
        let replaced = unsafe {
            ReplaceFileW(
                target_wide.as_ptr(), replacement_wide.as_ptr(), backup_wide.as_ptr(),
                0, ptr::null_mut(), ptr::null_mut(),
            )
        };
        if replaced != 0 { break; }
        let error = std::io::Error::last_os_error();
        if matches!(error.raw_os_error(), Some(32 | 1175)) && attempt < delays.len() {
            std::thread::sleep(std::time::Duration::from_millis(delays[attempt]));
            continue;
        }
        
        
        if !target.exists() && backup.is_file() {
            fs::rename(&backup, target).map_err(|restore| {
                std::io::Error::new(error.kind(), format!("{error}；恢复备份 {} 失败：{restore}", backup.display()))
            })?;
        }
        return Err(error);
    }
    fs::remove_file(&backup).map_err(|error| {
        std::io::Error::new(error.kind(), format!("目标已替换，但备份 {} 清理失败：{error}", backup.display()))
    })?;
    Ok(())
}

#[cfg(not(windows))]
fn replace_file(replacement: &Path, target: &Path) -> std::io::Result<()> {
    fs::rename(replacement, target)
}
