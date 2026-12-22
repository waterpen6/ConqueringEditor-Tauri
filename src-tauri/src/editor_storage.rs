use std::{path::Path, sync::{Arc, Mutex, TryLockError}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use domain::CommandError;
use serde::Serialize;
use tauri::State;
use crate::{app_paths::AppPaths, app_logging::AppLogService, AppState};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorStorageUsage {
    physical_bytes: u64,
    skipped_entries: u64,
    directory: String,
    captured_at_unix_ms: u64,
}

#[derive(Default, Clone)]
pub struct EditorStorageService {
    cache: Arc<Mutex<Option<(Instant, EditorStorageUsage)>>>,
    cleanup: Arc<Mutex<()>>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorCleanupReceipt {
    removed_files: u64,
    removed_logical_bytes: u64,
    more_work: bool,
    warnings: Vec<String>,
}

impl EditorStorageService {
    fn usage(&self, root: &Path, refresh: bool) -> Result<EditorStorageUsage, CommandError> {
        let mut cache = self.cache.lock().map_err(|_| CommandError::internal("编辑器容量统计锁已损坏"))?;
        if !refresh {
            if let Some((_, usage)) = cache.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(300)) {
                return Ok(usage.clone());
            }
        }
        let (physical_bytes, skipped_entries) = crate::system_resources::read_editor_directory_physical_size(root)?;
        let usage = EditorStorageUsage {
            physical_bytes, skipped_entries, directory: root.to_string_lossy().into_owned(),
            captured_at_unix_ms: SystemTime::now().duration_since(UNIX_EPOCH)
                .map_err(|error| CommandError::internal(error.to_string()))?.as_millis().min(u64::MAX as u128) as u64,
        };
        *cache = Some((Instant::now(), usage.clone()));
        Ok(usage)
    }
}

#[tauri::command]
pub async fn get_editor_storage_usage(refresh: Option<bool>, paths: State<'_, AppPaths>,
    service: State<'_, EditorStorageService>) -> Result<EditorStorageUsage, CommandError> {
    let root = paths.install_directory().to_owned();
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.usage(&root, refresh.unwrap_or(false))).await
        .map_err(|error| CommandError::internal(format!("编辑器磁盘统计任务中断：{error}")))?
}

#[tauri::command]
pub async fn clean_editor_storage(state: State<'_, AppState>, service: State<'_, EditorStorageService>,
    logs: State<'_, AppLogService>) -> Result<EditorCleanupReceipt, CommandError> {
    let workspace = state.workspace.clone();
    let library = state.global_asset_library.clone();
    let simulations = state.simulations.clone();
    let service = service.inner().clone();
    let logs = logs.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = match service.cleanup.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::WouldBlock) => return Err(CommandError::new("EDITOR_CLEANUP_BUSY", "正在清理编辑器，请稍候", true)),
            Err(TryLockError::Poisoned(_)) => return Err(CommandError::internal("编辑器清理锁已损坏")),
        };
        let mut receipt = EditorCleanupReceipt::default();
        merge(&mut receipt, "公共缓存", workspace.clean_application_caches(true));
        merge(&mut receipt, "旧工作副本", workspace.retain_latest_storage());
        merge(&mut receipt, "素材库旧快照", crate::global_asset_library::retain_snapshots(&library));
        for (label, result) in [
            ("推演 APK 缓存", simulations.retain_worker_cache_status()),
            ("旧推演结果", simulations.retain_latest_completed_jobs_status()),
        ] {
            match result {
                Ok(Some(bytes)) => {
                    receipt.removed_logical_bytes = receipt.removed_logical_bytes.saturating_add(bytes);
                    
                    
                    receipt.more_work |= bytes > 0;
                }
                Ok(None) => receipt.more_work = true,
                Err(error) => receipt.warnings.push(format!("{label}：{}", error.message)),
            }
        }
        *service.cache.lock().map_err(|_| CommandError::internal("编辑器容量统计锁已损坏"))? = None;
        if let Err(error) = logs.append_backend("INFO", "editor-storage", "用户执行编辑器快速清理", serde_json::json!(&receipt)) {
            receipt.warnings.push(format!("清理记录写入失败：{}", error.message));
        }
        Ok(receipt)
    }).await.map_err(|error| CommandError::internal(format!("编辑器清理任务中断：{error}")))?
}

fn merge(receipt: &mut EditorCleanupReceipt, label: &str,
    result: Result<Option<storage::RetentionReceipt>, CommandError>) {
    match result {
        Ok(Some(part)) => {
            receipt.removed_files = receipt.removed_files.saturating_add(part.removed_files);
            receipt.removed_logical_bytes = receipt.removed_logical_bytes.saturating_add(part.removed_logical_bytes);
            receipt.more_work |= part.more_work;
        }
        Ok(None) => receipt.more_work = true,
        Err(error) => receipt.warnings.push(format!("{label}：{}", error.message)),
    }
}
