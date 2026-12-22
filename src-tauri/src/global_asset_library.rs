use std::{path::Path, sync::{Arc, Mutex, RwLock, TryLockError}};
use commands::{GlobalAssetLibrary, GlobalAssetLibrarySnapshot};
use domain::{AssetLibraryItemPayload, AssetLibraryMutation, CommandEnvelope, CommandError, CommandResult,
    ExportAssetLibraryItemPayload, ExportResult, ManagedImagePreviewPayload};
use tauri::{ipc::Response, State};
use super::AppState;

type Library = Arc<Mutex<GlobalAssetLibrary>>;
static LIBRARY_READERS: RwLock<()> = RwLock::new(());
static RETENTION_GATE: Mutex<()> = Mutex::new(());

fn access<T>(library: &Library, operation: impl FnOnce(&mut GlobalAssetLibrary) -> Result<T, CommandError>) -> Result<T, CommandError> {
    let mut guard = library.lock().map_err(|_| CommandError::internal("全局素材库工作线程已中断，原文件已保留"))?;
    operation(&mut guard)
}
async fn run<T: Send + 'static>(library: Library, operation: impl FnOnce(Library) -> Result<T, CommandError> + Send + 'static) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = LIBRARY_READERS.read().map_err(|_| CommandError::internal("素材库读取租约锁已损坏"))?;
        operation(library)
    }).await
        .map_err(|error| CommandError::internal(format!("全局素材库后台任务失败：{error}")))?
}
fn result(operation_id: String, value: GlobalAssetLibrarySnapshot) -> CommandResult<GlobalAssetLibrarySnapshot> {
    CommandResult { operation_id, revision: value.revision, value, warnings: Vec::new() }
}
fn check_revision(library: &mut GlobalAssetLibrary, expected: Option<u64>) -> Result<(), CommandError> {
    if let Some(expected) = expected {
        if library.snapshot()?.revision != expected {
            return Err(CommandError::new("GLOBAL_ASSET_LIBRARY_REVISION_CONFLICT", "全局素材库已更新，修改尚未写入，请刷新后重试", true));
        }
    }
    Ok(())
}
fn check_item_request<T>(request: &CommandEnvelope<T>, import_id: &str) -> Result<(), CommandError> {
    request.validate_api_version()?;
    if import_id != "global-asset-library" { return Err(CommandError::internal("全局素材库资源标识无效")); }
    Ok(())
}

#[tauri::command]
pub(super) async fn get_global_asset_library(request: CommandEnvelope<serde_json::Value>, state: State<'_, AppState>, paths: State<'_, super::app_paths::AppPaths>) -> Result<CommandResult<GlobalAssetLibrarySnapshot>, CommandError> {
    request.validate_api_version()?;
    let working_root = paths.working_copies().to_path_buf();
    run(state.global_asset_library.clone(), move |library| access(&library, |library| {
        library.repair_legacy_checkpoints(&working_root)?;
        library.snapshot()
    })
        .map(|value| result(request.operation_id, value))).await
}

#[tauri::command]
pub(super) async fn mutate_global_asset_library(request: CommandEnvelope<AssetLibraryMutation>, state: State<'_, AppState>) -> Result<CommandResult<GlobalAssetLibrarySnapshot>, CommandError> {
    request.validate_api_version()?;
    run(state.global_asset_library.clone(), move |library| access(&library, |library| {
        check_revision(library, request.expected_revision)?;
        library.mutate(&request.operation_id, &request.payload)
    }).map(|value| result(request.operation_id, value))).await
}

#[tauri::command]
pub(super) async fn history_global_asset_library(request: CommandEnvelope<bool>, state: State<'_, AppState>) -> Result<CommandResult<GlobalAssetLibrarySnapshot>, CommandError> {
    request.validate_api_version()?;
    run(state.global_asset_library.clone(), move |library| access(&library, |library| {
        check_revision(library, request.expected_revision)?;
        library.history(request.payload)
    }).map(|value| result(request.operation_id, value))).await
}

#[tauri::command]
pub(super) async fn adopt_legacy_asset_library(request: CommandEnvelope<String>, state: State<'_, AppState>) -> Result<CommandResult<GlobalAssetLibrarySnapshot>, CommandError> {
    request.validate_api_version()?;
    let workspace = state.workspace.clone();
    run(state.global_asset_library.clone(), move |library| {
        let legacy = workspace.with_lock(|workspace| workspace.legacy_asset_library(&request.payload))?;
        access(&library, |library| library.adopt(&request.operation_id, legacy)).map(|value| result(request.operation_id, value))
    }).await
}

#[tauri::command]
pub(super) async fn query_global_asset_library_item(request: CommandEnvelope<AssetLibraryItemPayload>, state: State<'_, AppState>) -> Result<Response, CommandError> {
    check_item_request(&request, &request.payload.import_id)?;
    run(state.global_asset_library.clone(), move |library| {
        let prepared = access(&library, |library| library.prepare_item(request.payload.asset_id))?;
        prepared.run().map(|content| Response::new(content.bytes))
    }).await
}

#[tauri::command]
pub(super) async fn query_global_asset_library_thumbnail(request: CommandEnvelope<ManagedImagePreviewPayload>, state: State<'_, AppState>) -> Result<Response, CommandError> {
    check_item_request(&request, &request.payload.resource_id)?;
    let id = request.payload.selector.get("assetId").and_then(|id| id.as_str())
        .ok_or_else(|| CommandError::internal("素材缩略图缺少身份"))?.to_owned();
    run(state.global_asset_library.clone(), move |library| {
        let prepared = access(&library, |library| library.thumbnail(&id))?;
        prepared.run().map(Response::new)
    }).await
}

#[tauri::command]
pub(super) async fn resolve_global_asset_library_item_source(request: CommandEnvelope<AssetLibraryItemPayload>, state: State<'_, AppState>) -> Result<String, CommandError> {
    check_item_request(&request, &request.payload.import_id)?;
    run(state.global_asset_library.clone(), move |library| {
        access(&library, |library| library.resolve_item_source(request.payload.asset_id))
            .map(|path| path.to_string_lossy().into_owned())
    }).await
}

pub(super) fn start_retention(library: Library, logs: super::app_logging::AppLogService) {
    let worker_logs = logs.clone();
    if let Err(error) = std::thread::Builder::new().name("asset-library-retention".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(30));
        let mut last_error = String::new();
        loop {
            let mut delay = 300;
            match retain_snapshots(&library) {
                Ok(Some(receipt)) => {
                    last_error.clear();
                    if receipt.more_work { delay = 5; }
                    if receipt.removed_files > 0 || receipt.retired_directories > 0 {
                        log_retention(&worker_logs, "INFO", "已回收素材库无引用旧快照，保留当前素材和撤销记录", serde_json::json!(receipt));
                    }
                }
                Ok(None) => { delay = 30; }
                Err(error) => {
                    if last_error != error.message {
                        last_error = error.message.clone();
                        log_retention(&worker_logs, "WARN", "素材库后台清理暂未完成，原件保留", serde_json::json!({"code": error.code, "message": error.message}));
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(delay));
        }
    }) {
        log_retention(&logs, "WARN", "素材库后台清理未能启动", serde_json::json!({"message": error.to_string()}));
    }
}

pub(super) fn retain_snapshots(library: &Library) -> Result<Option<storage::RetentionReceipt>, CommandError> {
    let _maintenance = match RETENTION_GATE.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Poisoned(_)) => return Err(CommandError::internal("素材库维护锁已损坏")),
    };
    let snapshot = match library.try_lock() {
        Ok(library) => library.prepare_retention()?,
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Poisoned(_)) => return Err(CommandError::internal("素材库锁已损坏")),
    };
    let Some(snapshot) = snapshot else { return Ok(None); };
    
    let mut receipt = storage::remove_retired_working_copy_data(&snapshot.root)?;
    if receipt.more_work { return Ok(Some(receipt)); }
    let plan = storage::plan_indexed_snapshot_retention(&snapshot.root, &snapshot.index_bytes, &snapshot.retained)?;
    let readers = match LIBRARY_READERS.try_write() {
        Ok(guard) => guard,
        Err(TryLockError::WouldBlock) => { receipt.more_work = true; return Ok(Some(receipt)); }
        Err(TryLockError::Poisoned(_)) => return Err(CommandError::internal("素材库读取租约锁已损坏")),
    };
    let retired = match library.try_lock() {
        Ok(library) => library.accept_retention(&snapshot, plan)?,
        Err(TryLockError::WouldBlock) => { receipt.more_work = true; return Ok(Some(receipt)); }
        Err(TryLockError::Poisoned(_)) => return Err(CommandError::internal("素材库锁已损坏")),
    };
    drop(readers);
    if let Some(retired) = retired {
        let removed = retired.remove()?;
        receipt.retired_directories += removed.retired_directories;
        receipt.removed_files += removed.removed_files;
        receipt.removed_logical_bytes += removed.removed_logical_bytes;
        receipt.more_work |= removed.more_work;
    } else {
        receipt.more_work = true;
    }
    Ok(Some(receipt))
}

fn log_retention(logs: &super::app_logging::AppLogService, level: &str, message: &str, details: serde_json::Value) {
    if let Err(error) = logs.append_backend(level, "asset-library-retention", message, details) {
        eprintln!("素材库清理日志写入失败：{}", error.message);
    }
}

#[tauri::command]
pub(super) async fn export_global_asset_library_item(request: CommandEnvelope<ExportAssetLibraryItemPayload>, state: State<'_, AppState>) -> Result<CommandResult<ExportResult>, CommandError> {
    check_item_request(&request, &request.payload.import_id)?;
    run(state.global_asset_library.clone(), move |library| {
        let prepared = access(&library, |library| library.prepare_export_item(request.operation_id, request.payload.asset_id, request.payload.target_path))?;
        prepared.run().map(|mut result| { result.value.import_id = "global-asset-library".into(); result })
    }).await
}

#[tauri::command]
pub(super) async fn export_global_asset_library(request: CommandEnvelope<String>, state: State<'_, AppState>) -> Result<CommandResult<ExportResult>, CommandError> {
    request.validate_api_version()?;
    run(state.global_asset_library.clone(), move |library| access(&library, |library| {
        let value = library.export(&request.operation_id, Path::new(&request.payload))?;
        Ok(CommandResult { operation_id: request.operation_id, revision: library.snapshot()?.revision, value, warnings: Vec::new() })
    })).await
}
