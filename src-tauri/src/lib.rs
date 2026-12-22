use std::{collections::BTreeMap, path::Path, process::Command};

use commands::{
    CommanderBundleImportResult, CommanderBundleInspectPayload, CommanderBundleInspection,
    MapEditorHandoffImportIdentity, WorkspaceHistorySnapshot, WorkspaceOperationProgressUpdate,
    WorkspaceService,
    DEPLOY_TOTAL_STEPS, EXPORT_TOTAL_STEPS, IMPORT_TOTAL_STEPS, OPEN_PROJECT_TOTAL_STEPS,
    SESSION_RESTORE_TOTAL_STEPS,
};
use domain::{
    AssetLibraryItemPayload, BuildEnvironmentInspection, BuildRequest, CancelOperationRequest,
    CanonicalScenarioMode, ChangeSet, CommandEnvelope, CommandError, CommandResult,
    CountryVisualAtlasTexturePayload, DeployApplyRequest, DeployPlan, DeployPlanRequest,
    DeployResult, DeploymentRecoveryOverview, DeploymentRecoveryResult, EditorCommand,
    EventAssetPreviewPayload, EventRuntimePreviewPayload, ExportAssetLibraryItemPayload,
    ExportImportedMapResourcesPayload, ExportManagedImagePreviewPayload,
    ExportProjectMapResourcesPayload, ExportRequest, ExportResult,
    ImportArtifactPayload, ImportPreview, ManagedAudioPreviewPayload, ManagedImagePreviewPayload,
    MapAnnotationAssetPayload, MapVisualAreaMaskPayload, MapVisualAssetPayload,
    MapVisualManifest, MapVisualManifestPayload,
    ModOrphanRemovalReceipt,
    ModOrphanResourceScan, ModOrphanScanRequest, MumuDeviceList, MumuDeviceQuery,
    ApplyProjectMapReplacementPayload, OpenProjectPayload, OperationAccepted, OperationProgress,
    OperationState, PrepareProjectMapReplacementPayload, ProjectMapReplacementPlan,
    ProjectMapReplacementResult, ProjectOpenResult,
    ProjectMapResourceState, ProjectSessionOverview, ProjectSessionRestoreResult, ProjectSummary,
    RecoverDeploymentPayload,
    RemoveModOrphanResourcesRequest, ResolveWorkingCopyRecoveryPayload,
    RestoreProjectSessionPayload, ScanDeploymentRecoveryPayload, ScenarioTaxTablePage,
    ScenarioTaxTableQuery, ValidationIssue, ViewportQuery, WorkingCopyRecoveryOverview,
};
use serde::Deserialize;
use simulation::{
    EngineChoicePolicy, EngineProbeRequest, EngineScenarioInput, SimulationAccepted,
    SimulationAssetOverlay, SimulationAttachment, SimulationBackend, SimulationEngineStatus,
    SimulationError, SimulationEvent, SimulationStartRequest, SimulationSupervisor,
};
use tauri::{
    ipc::{Channel, Response},
    AppHandle, Emitter, Manager, State,
};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

mod app_logging;
mod app_paths;
mod global_asset_library;
#[cfg(windows)]
mod installer_backup_cleanup;
mod keybinding_files;
mod map_editor_handoff;
mod operation_registry;
mod system_resources;
mod editor_storage;
mod project_export;
mod workspace_executor;

use app_logging::{
    install_panic_hook, AppLogAppendReceipt, AppLogClearReceipt, AppLogExportReceipt,
    AppLogOverview, AppLogService, AppLogStatus, ClientLogEntry,
};
use app_paths::{AppPaths, AppStorageStatus};
use keybinding_files::{read_keybinding_profile_file, write_keybinding_profile_file};
use map_editor_handoff::{
    is_map_editor_handoff_uri, parse_and_verify_handoff_uri, verify_handoff_file, HandoffRegistry,
    MapEditorHandoffIngressErrorV1, MapEditorHandoffV1, PendingMapEditorHandoffV1,
};
use operation_registry::OperationRegistry;
use system_resources::{SystemResourceService, SystemResourceSnapshot};
use workspace_executor::WorkspaceExecutor;

struct AppState {
    workspace: WorkspaceExecutor,
    global_asset_library: std::sync::Arc<std::sync::Mutex<commands::GlobalAssetLibrary>>,
    operations: OperationRegistry,
    simulations: SimulationSupervisor,
    handoffs: HandoffRegistry,
}

const MAP_EDITOR_HANDOFF_PENDING_EVENT: &str = "map-editor-handoff-pending";
const MAP_EDITOR_HANDOFF_ERROR_EVENT: &str = "map-editor-handoff-error";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SimulationProbePayload {
    #[serde(default)]
    backend: SimulationBackend,
    executable_path: Option<String>,
    mumu_install_directory: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartSimulationPayload {
    #[serde(default)]
    backend: SimulationBackend,
    executable_path: Option<String>,
    environment_root: Option<String>,
    mumu_install_directory: Option<String>,
    #[serde(default)]
    mumu_target_ids: Vec<String>,
    scenario_resource_id: String,
    run_count: u32,
    concurrency: u16,
    max_rounds: u32,
    root_seed: String,
    run_timeout_seconds: u32,
    heartbeat_timeout_seconds: u32,
    choice_policy: EngineChoicePolicy,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CancelSimulationPayload {
    target_job_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResumeSimulationPayload {
    #[serde(default)]
    after_sequence: u64,
}

#[tauri::command]
async fn inspect_build_environment(
    environment_root: String,
    project_root: Option<String>,
) -> Result<BuildEnvironmentInspection, CommandError> {
    let environment_root = environment_root.trim().to_owned();
    if environment_root.is_empty() && project_root.is_none() {
        return Err(CommandError::new(
            "INVALID_BUILD_ENVIRONMENT",
            "构建环境根目录不能为空",
            false,
        )
        .field("environmentRoot"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(project_root) = project_root {
            commands::resolve_build_environment(
                (!environment_root.is_empty()).then(|| std::path::Path::new(&environment_root)),
                Some(std::path::Path::new(project_root.trim())),
            )
        } else {
            commands::inspect_build_environment(std::path::Path::new(&environment_root))
        }
    })
    .await
    .map_err(|error| CommandError::internal(format!("构建环境检查任务异常终止：{error}")))?
}

#[tauri::command]
async fn migrate_project_data(
    request: CommandEnvelope<commands::MigrateProjectDataRequest>,
    state: State<'_, AppState>,
) -> Result<CommandResult<commands::ProjectDataMigrationResult>, CommandError> {
    let operations = state.operations.clone();
    state.workspace.clone().run_blocking_task("迁移游戏工程数据", move |executor| {
        operations.with_idle(|| executor.with_lock(|workspace| workspace.migrate_project_data(request)))
    }).await
}

#[tauri::command]
async fn inspect_project_root(root_path: String) -> Result<String, CommandError> {
    let root_path = root_path.trim().to_owned();
    if root_path.is_empty() {
        return Err(
            CommandError::new("INVALID_REMAKE_PROJECT", "游戏工程目录不能为空", false)
                .field("rootPath"),
        );
    }
    tauri::async_runtime::spawn_blocking(move || commands::inspect_project_root(&root_path))
        .await
        .map_err(|error| CommandError::internal(format!("游戏工程检查任务异常终止：{error}")))?
}

#[tauri::command]
async fn inspect_project_map_resources(
    root_path: String,
) -> Result<ProjectMapResourceState, CommandError> {
    let root_path = root_path.trim().to_owned();
    if root_path.is_empty() {
        return Err(
            CommandError::new("INVALID_REMAKE_PROJECT", "游戏工程目录不能为空", false)
                .field("rootPath"),
        );
    }
    tauri::async_runtime::spawn_blocking(move || {
        commands::inspect_project_map_resources(&root_path)
    })
    .await
    .map_err(|error| CommandError::internal(format!("地图资源检查任务异常终止：{error}")))?
}

#[tauri::command]
async fn validate_project_map_resources(
    root_path: String,
    expected_fingerprint: String,
) -> Result<ProjectMapResourceState, CommandError> {
    let root_path = root_path.trim().to_owned();
    if root_path.is_empty() {
        return Err(
            CommandError::new("INVALID_REMAKE_PROJECT", "游戏工程目录不能为空", false)
                .field("rootPath"),
        );
    }
    tauri::async_runtime::spawn_blocking(move || {
        commands::validate_project_map_resources(&root_path, expected_fingerprint.trim())
    })
    .await
    .map_err(|error| CommandError::internal(format!("地图资源完整性校验任务异常终止：{error}")))?
}

#[tauri::command]
async fn reveal_native_path(path: String) -> Result<(), CommandError> {
    let path = path.trim().to_owned();
    if path.is_empty() {
        return Err(
            CommandError::new("PATH_REVEAL_FAILED", "要打开的位置不能为空", false).field("path"),
        );
    }
    tauri::async_runtime::spawn_blocking(move || reveal_path(Path::new(&path)))
        .await
        .map_err(|error| CommandError::internal(format!("打开文件位置任务异常终止：{error}")))?
}

#[tauri::command]
async fn refresh_project_maps(
    request: CommandEnvelope<commands::RefreshProjectMapsPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<commands::RefreshProjectMapsResult>, CommandError> {
    state.workspace.clone().run_blocking("更新外部地图资源", move |workspace|
        workspace.refresh_project_maps(request)).await
}

#[tauri::command]
async fn read_import_image(path: String) -> Result<Response, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        commands::read_import_image(Path::new(&path)).map(Response::new)
    }).await.map_err(|error| CommandError::internal(format!("图片即时预览任务异常：{error}")))?
}


#[tauri::command]
async fn append_app_logs(
    entries: Vec<ClientLogEntry>,
    logger: State<'_, AppLogService>,
) -> Result<AppLogAppendReceipt, CommandError> {
    let logger = logger.inner().clone();
    tauri::async_runtime::spawn_blocking(move || logger.append(entries))
        .await
        .map_err(|error| CommandError::internal(format!("应用日志任务异常终止：{error}")))?
}

#[tauri::command]
async fn get_app_log_status(
    logger: State<'_, AppLogService>,
) -> Result<AppLogStatus, CommandError> {
    let logger = logger.inner().clone();
    tauri::async_runtime::spawn_blocking(move || logger.status())
        .await
        .map_err(|error| CommandError::internal(format!("应用日志状态任务异常终止：{error}")))?
}

#[tauri::command]
async fn list_app_logs(
    limit: Option<usize>,
    logger: State<'_, AppLogService>,
) -> Result<AppLogOverview, CommandError> {
    let logger = logger.inner().clone();
    tauri::async_runtime::spawn_blocking(move || logger.overview(limit.unwrap_or(500)))
        .await
        .map_err(|error| CommandError::internal(format!("应用日志读取任务异常终止：{error}")))?
}

#[tauri::command]
async fn export_app_logs(
    path: String,
    hours: Option<u32>,
    logger: State<'_, AppLogService>,
) -> Result<AppLogExportReceipt, CommandError> {
    let logger = logger.inner().clone();
    tauri::async_runtime::spawn_blocking(move || logger.export(&path, hours.unwrap_or(24)))
        .await
        .map_err(|error| CommandError::internal(format!("应用日志导出任务异常终止：{error}")))?
}

#[tauri::command]
async fn clear_app_logs(
    logger: State<'_, AppLogService>,
) -> Result<AppLogClearReceipt, CommandError> {
    let logger = logger.inner().clone();
    tauri::async_runtime::spawn_blocking(move || logger.clear())
        .await
        .map_err(|error| CommandError::internal(format!("应用日志清理任务异常终止：{error}")))?
}

#[tauri::command]
fn get_app_storage_status(paths: State<'_, AppPaths>) -> AppStorageStatus {
    paths.status()
}

#[tauri::command]
fn close_saved_application_window(window: tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        
        
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
        let hwnd = window.hwnd().map_err(|error| error.to_string())?;
        if unsafe { PostMessageW(hwnd.0 as _, WM_CLOSE, 0, 0) } == 0 {
            return Err(format!("无法关闭已保存的窗口：{}", std::io::Error::last_os_error()));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    window.destroy().map_err(|error| error.to_string())
}

#[tauri::command]
async fn get_system_resource_snapshot(
    root_path: Option<String>,
    resources: State<'_, SystemResourceService>,
) -> Result<SystemResourceSnapshot, CommandError> {
    let root_path = root_path
        .map(|path| path.trim().to_owned())
        .filter(|path| !path.is_empty())
        .map(std::path::PathBuf::from);
    let resources = resources.inner().clone();
    tauri::async_runtime::spawn_blocking(move || resources.snapshot(root_path.as_deref()))
        .await
        .map_err(|error| CommandError::internal(format!("系统资源采样任务异常终止：{error}")))?
}

fn reveal_path(path: &Path) -> Result<(), CommandError> {
    let canonical = std::fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "PATH_REVEAL_FAILED",
            format!("无法解析要打开的位置：{error}"),
            false,
        )
        .field("path")
    })?;
    let metadata = std::fs::metadata(&canonical).map_err(|error| {
        CommandError::new(
            "PATH_REVEAL_FAILED",
            format!("无法读取要打开的位置：{error}"),
            false,
        )
        .field("path")
    })?;
    if !metadata.is_file() && !metadata.is_dir() {
        return Err(
            CommandError::new("PATH_REVEAL_FAILED", "只能打开普通文件或目录的位置", false)
                .field("path"),
        );
    }

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        if metadata.is_file() {
            command.arg(format!("/select,{}", canonical.to_string_lossy()));
        } else {
            command.arg(&canonical);
        }
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        if metadata.is_file() {
            command.arg("-R");
        }
        command.arg(&canonical);
        command
    };
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(if metadata.is_dir() {
            canonical.as_path()
        } else {
            canonical.parent().unwrap_or(canonical.as_path())
        });
        command
    };
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return Err(CommandError::new(
        "PATH_REVEAL_UNSUPPORTED",
        "当前平台不支持在系统文件管理器中定位路径",
        false,
    ));

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    command.spawn().map(|_| ()).map_err(|error| {
        CommandError::new(
            "PATH_REVEAL_FAILED",
            format!("无法启动系统文件管理器：{error}"),
            true,
        )
        .field("path")
    })
}

#[tauri::command]
async fn open_project(
    request: CommandEnvelope<OpenProjectPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<ProjectOpenResult, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("打开工程", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                OPEN_PROJECT_TOTAL_STEPS,
                "打开工程操作已排队",
                Some("deployment.open.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = executor.with_lock(|workspace| {
                workspace.open_project_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &|| cancellation.begin_commit(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    OPEN_PROJECT_TOTAL_STEPS,
                    OPEN_PROJECT_TOTAL_STEPS,
                    "工程已打开",
                    Some("deployment.open.progress.completed"),
                    BTreeMap::from([
                        (
                            "scenarioCount".into(),
                            value.scenario_resources.len().to_string(),
                        ),
                        (
                            "resourceCount".into(),
                            value.managed_resources.len().to_string(),
                        ),
                    ]),
                    false,
                    Some(value.summary.root_path.clone()),
                    None,
                ),
                Ok(_) => canceled_progress(
                    &operation_id,
                    OPEN_PROJECT_TOTAL_STEPS,
                    "打开工程操作已取消",
                    "deployment.open.progress.canceled",
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    canceled_progress(
                        &operation_id,
                        OPEN_PROJECT_TOTAL_STEPS,
                        "打开工程操作已取消",
                        "deployment.open.progress.canceled",
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    OPEN_PROJECT_TOTAL_STEPS,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "打开工程操作已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn get_project_summary(
    request: CommandEnvelope<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ProjectSummary>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking("读取工程摘要", move |workspace| {
            workspace.query_project_summary(request)
        })
        .await
}

#[tauri::command]
async fn clean_project_caches(
    request: CommandEnvelope<serde_json::Value>,
    state: State<'_, AppState>,
    resources: State<'_, SystemResourceService>,
) -> Result<CommandResult<commands::ProjectCacheCleanupReceipt>, CommandError> {
    let operations = state.operations.clone();
    let result = state.workspace.clone().run_blocking_task("清理工程缓存", move |executor| {
        operations.with_idle(|| executor.with_lock(|workspace| workspace.clean_project_caches(request)))
    }).await?;
    resources.invalidate_project_size_cache();
    Ok(result)
}

#[tauri::command]
async fn get_managed_resource_catalog(
    request: CommandEnvelope<String>,
    state: State<'_, AppState>,
) -> Result<CommandResult<Vec<domain::ManagedProjectResourceDescriptor>>, CommandError> {
    state.workspace.clone().run_blocking("读取受管资源目录", move |workspace| {
        workspace.query_managed_resource_catalog(request)
    }).await
}

#[tauri::command]
async fn get_workspace_history(
    request: CommandEnvelope<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<CommandResult<WorkspaceHistorySnapshot>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking("读取工作区历史", move |workspace| {
            workspace.query_workspace_history(request)
        })
        .await
}

#[tauri::command]
async fn query_country_select_source_content(
    request: CommandEnvelope<u32>,
    state: State<'_, AppState>,
) -> Result<CommandResult<Vec<commands::CountrySelectSourceContent>>, CommandError> {
    state.workspace.clone().run_blocking("读取国家介绍", move |workspace| {
        workspace.query_country_select_source_content(request)
    }).await
}

#[tauri::command]
async fn import_artifact(
    request: CommandEnvelope<ImportArtifactPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ImportPreview>, CommandError> {
    run_artifact_import(
        request,
        on_progress,
        state.workspace.clone(),
        state.operations.clone(),
        None,
    )
    .await
}

struct MapEditorHandoffImportContext<'a> {
    handoff: MapEditorHandoffV1,
    registry: &'a HandoffRegistry,
}

struct ArtifactImportExecution {
    result: Result<CommandResult<ImportPreview>, CommandError>,
    cancellation_won: bool,
}

async fn run_artifact_import<'a>(
    request: CommandEnvelope<ImportArtifactPayload>,
    on_progress: Channel<OperationProgress>,
    workspace: WorkspaceExecutor,
    operations: OperationRegistry,
    handoff_context: Option<MapEditorHandoffImportContext<'a>>,
) -> Result<CommandResult<ImportPreview>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let worker_operation_id = operation_id.clone();
    let worker_progress = on_progress.clone();
    let (handoff, handoff_completion) = match handoff_context {
        Some(context) => {
            let request_id = context.handoff.request_id.clone();
            (Some(context.handoff), Some((context.registry, request_id)))
        }
        None => (None, None),
    };
    let execution = match workspace
        .run_blocking_task("导入制品", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = worker_progress.send(progress_event(
                &worker_operation_id,
                OperationState::Queued,
                "queued",
                0,
                IMPORT_TOTAL_STEPS,
                "导入操作已排队",
                Some("deployment.import.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = (|| {
                if let Some(handoff) = handoff.as_ref() {
                    let _ = worker_progress.send(progress_event(
                        &worker_operation_id,
                        OperationState::Running,
                        "handoff-verifying",
                        0,
                        IMPORT_TOTAL_STEPS,
                        "正在再次复核地图交付文件",
                        None,
                        BTreeMap::new(),
                        true,
                        None,
                        None,
                    ));
                    verify_handoff_file(handoff)?;
                    if cancellation.is_canceled() {
                        return Err(CommandError::new(
                            "OPERATION_CANCELED",
                            "导入操作已取消",
                            false,
                        )
                        .localized("core.command-error.operation-canceled"));
                    }
                }
                let handoff_identity = handoff
                    .as_ref()
                    .map(|handoff| {
                        MapEditorHandoffImportIdentity::new(
                            &handoff.request_id,
                            handoff.artifact_bytes,
                            &handoff.sha256,
                            &handoff.format,
                        )
                    })
                    .transpose()?;
                executor.with_lock(|workspace| {
                    let mut publish_progress = |update: WorkspaceOperationProgressUpdate| {
                        let _ = worker_progress.send(progress_event(
                            &worker_operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    };
                    if let Some(identity) = handoff_identity.as_ref() {
                        workspace.import_map_editor_handoff_with_control(
                            request,
                            identity,
                            &|| cancellation.is_canceled(),
                            &|| cancellation.begin_commit(),
                            &mut publish_progress,
                        )
                    } else {
                        workspace.import_artifact_with_control(
                            request,
                            &|| cancellation.is_canceled(),
                            &|| cancellation.begin_commit(),
                            &mut publish_progress,
                        )
                    }
                })
            })();
            let cancellation_won = lease.finish();
            Ok(ArtifactImportExecution {
                result,
                cancellation_won,
            })
        })
        .await
    {
        Ok(execution) => execution,
        Err(error) => ArtifactImportExecution {
            result: Err(error),
            cancellation_won: false,
        },
    };
    let mut result = execution.result;
    let mut cancellation_won = execution.cancellation_won;
    if let Some((registry, request_id)) = handoff_completion {
        if let Err(error) =
            finalize_map_editor_handoff_import(registry, &request_id, &result, cancellation_won)
        {
            result = Err(error);
            cancellation_won = false;
        }
    }
    let terminal = match &result {
        Ok(value) if !cancellation_won => progress_event(
            &operation_id,
            OperationState::Succeeded,
            "completed",
            IMPORT_TOTAL_STEPS,
            IMPORT_TOTAL_STEPS,
            "导入操作已完成",
            Some("deployment.import.progress.completed"),
            BTreeMap::from([
                ("artifactKind".into(), value.value.artifact_kind.clone()),
                ("mapCount".into(), value.value.map_count.to_string()),
            ]),
            false,
            Some(value.value.working_copy_path.clone()),
            None,
        ),
        Ok(_) => canceled_progress(
            &operation_id,
            IMPORT_TOTAL_STEPS,
            "导入操作已取消",
            "deployment.import.progress.canceled",
        ),
        Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => canceled_progress(
            &operation_id,
            IMPORT_TOTAL_STEPS,
            "导入操作已取消",
            "deployment.import.progress.canceled",
        ),
        Err(error) => progress_event(
            &operation_id,
            OperationState::Failed,
            "failed",
            0,
            IMPORT_TOTAL_STEPS,
            &error.message,
            error.message_key.as_deref(),
            error.message_params.clone(),
            false,
            None,
            Some(error.code.clone()),
        ),
    };
    let _ = on_progress.send(terminal);
    if cancellation_won {
        return Err(
            CommandError::new("OPERATION_CANCELED", "导入操作已取消", false)
                .localized("core.command-error.operation-canceled"),
        );
    }
    result
}

fn finalize_map_editor_handoff_import(
    registry: &HandoffRegistry,
    request_id: &str,
    import_result: &Result<CommandResult<ImportPreview>, CommandError>,
    cancellation_won: bool,
) -> Result<(), CommandError> {
    if import_result.is_ok() && !cancellation_won {
        if let Err(complete_error) = registry.complete(request_id) {
            let release_error = registry.release(request_id).err();
            let message = if let Some(release_error) = release_error {
                format!(
                    "地图已经无重复地完成导入，但无法持久化交付回执（{}），且无法解除当前占用（{}）；重启后可重试同一请求",
                    complete_error.message, release_error.message
                )
            } else {
                format!(
                    "地图已经无重复地完成导入，但无法持久化交付回执：{}；可直接重试同一请求",
                    complete_error.message
                )
            };
            return Err(CommandError::new(
                "HANDOFF_COMPLETION_UNCERTAIN",
                message,
                true,
            ));
        }
        return Ok(());
    }

    if let Err(release_error) = registry.release(request_id) {
        let import_message = if cancellation_won {
            "地图导入已取消".to_owned()
        } else if let Err(import_error) = import_result {
            format!("地图导入失败（{}）", import_error.message)
        } else {
            "地图导入未进入可提交状态".to_owned()
        };
        return Err(CommandError::new(
            "HANDOFF_RELEASE_FAILED",
            format!(
                "{import_message}；同时无法解除交付占用：{}",
                release_error.message
            ),
            true,
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AcceptMapEditorHandoffPayload {
    request_id: String,
}

#[tauri::command]
fn list_pending_map_editor_handoffs(
    state: State<'_, AppState>,
) -> Result<Vec<PendingMapEditorHandoffV1>, CommandError> {
    state.handoffs.list()
}

#[tauri::command]
fn reject_map_editor_handoff(
    request_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    state.handoffs.reject(&request_id)
}

#[tauri::command]
fn take_map_editor_handoff_ingress_errors(
    state: State<'_, AppState>,
) -> Result<Vec<MapEditorHandoffIngressErrorV1>, CommandError> {
    state.handoffs.take_ingress_errors()
}

#[tauri::command]
async fn accept_map_editor_handoff(
    request: CommandEnvelope<AcceptMapEditorHandoffPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ImportPreview>, CommandError> {
    request.validate_api_version()?;
    let request_id = request.payload.request_id;
    let handoff = state.handoffs.claim(&request_id)?;
    let format_hint = match handoff.format.as_str() {
        "native-package-v4" => "native-v4",
        _ => "native-v3",
    };
    let import_request = CommandEnvelope {
        api_version: request.api_version,
        operation_id: request.operation_id,
        expected_revision: request.expected_revision,
        payload: ImportArtifactPayload {
            artifact_path: handoff.artifact_path.clone(),
            format_hint: Some(format_hint.into()),
        },
    };
    run_artifact_import(
        import_request,
        on_progress,
        state.workspace.clone(),
        state.operations.clone(),
        Some(MapEditorHandoffImportContext {
            handoff,
            registry: &state.handoffs,
        }),
    )
    .await
}

#[tauri::command]
async fn execute_command(
    request: CommandEnvelope<EditorCommand>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ChangeSet>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking("执行编辑命令", move |workspace| {
            workspace.execute_command(request)
        })
        .await
}

#[tauri::command]
async fn undo(
    request: CommandEnvelope<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ChangeSet>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking("撤销编辑命令", move |workspace| {
            workspace.undo(request)
        })
        .await
}

#[tauri::command]
async fn redo(
    request: CommandEnvelope<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ChangeSet>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking("重做编辑命令", move |workspace| {
            workspace.redo(request)
        })
        .await
}

#[tauri::command]
async fn validate_project(
    request: CommandEnvelope<serde_json::Value>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<Vec<ValidationIssue>>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("校验工程", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                1,
                "工程校验已排队",
                Some("validation.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let mut total = 1u64;
            let result = executor.with_lock(|workspace| {
                workspace.validate_project_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        total = update.total;
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    total,
                    total,
                    "工程校验已完成",
                    Some("validation.progress.completed"),
                    BTreeMap::from([("issueCount".into(), value.value.len().to_string())]),
                    false,
                    None,
                    None,
                ),
                Ok(_) => canceled_progress(
                    &operation_id,
                    total,
                    "工程校验已取消",
                    "validation.progress.canceled",
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    canceled_progress(
                        &operation_id,
                        total,
                        "工程校验已取消",
                        "validation.progress.canceled",
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    total,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "工程校验已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn get_working_copy_recovery(
    request: CommandEnvelope<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<CommandResult<WorkingCopyRecoveryOverview>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("扫描工作副本恢复状态", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_working_copy_recovery(request))?;
            prepared.run()
        })
        .await
}

#[tauri::command]
async fn get_project_sessions(
    request: CommandEnvelope<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ProjectSessionOverview>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("扫描工程会话", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_project_sessions(request))?;
            prepared.run()
        })
        .await
}

#[tauri::command]
async fn restore_project_session(
    request: CommandEnvelope<RestoreProjectSessionPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ProjectSessionRestoreResult>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("恢复工程会话", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                SESSION_RESTORE_TOTAL_STEPS,
                "历史会话恢复已排队",
                Some("deployment.session-restore.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = executor.with_lock(|workspace| {
                workspace.restore_project_session_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &|| cancellation.begin_commit(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    SESSION_RESTORE_TOTAL_STEPS,
                    SESSION_RESTORE_TOTAL_STEPS,
                    "历史会话恢复已完成",
                    Some("deployment.session-restore.progress.completed"),
                    BTreeMap::from([
                        (
                            "undoCount".into(),
                            value.value.recovered_undo_count.to_string(),
                        ),
                        (
                            "redoCount".into(),
                            value.value.recovered_redo_count.to_string(),
                        ),
                    ]),
                    false,
                    None,
                    None,
                ),
                Ok(_) => canceled_progress(
                    &operation_id,
                    SESSION_RESTORE_TOTAL_STEPS,
                    "历史会话恢复已取消",
                    "deployment.session-restore.progress.canceled",
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    canceled_progress(
                        &operation_id,
                        SESSION_RESTORE_TOTAL_STEPS,
                        "历史会话恢复已取消",
                        "deployment.session-restore.progress.canceled",
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    SESSION_RESTORE_TOTAL_STEPS,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "历史会话恢复已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn resolve_working_copy_recovery(
    request: CommandEnvelope<ResolveWorkingCopyRecoveryPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<WorkingCopyRecoveryOverview>, CommandError> {
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("处理工作副本恢复", move |executor| {
            operations.with_idle(|| {
                executor.with_lock(|workspace| workspace.resolve_working_copy_recovery(request))
            })
        })
        .await
}

#[tauri::command]
async fn scan_deployment_recovery(
    request: CommandEnvelope<ScanDeploymentRecoveryPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<DeploymentRecoveryOverview>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("扫描部署恢复状态", move |executor| {
            let prepared = executor
                .with_lock(|workspace| workspace.prepare_deployment_recovery_scan(request))?;
            prepared.run()
        })
        .await
}

#[tauri::command]
async fn recover_deployment(
    request: CommandEnvelope<RecoverDeploymentPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<DeploymentRecoveryResult>, CommandError> {
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("恢复部署事务", move |executor| {
            operations
                .with_idle(|| executor.with_lock(|workspace| workspace.recover_deployment(request)))
        })
        .await
}

#[tauri::command]
async fn prepare_map_visual_compatibility(request: commands::MapVisualCompatibilityRequest, state: State<'_, AppState>) -> Result<Response, CommandError> {
    let bytes = state.workspace.clone().run_blocking_task("准备旧地图自动兼容", move |executor| {
        let job = executor.with_lock(|workspace| workspace.prepare_map_visual_compatibility(request))?;
        Ok(job.input()?.unwrap_or_default())
    }).await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn write_map_visual_compatibility_blob(request: tauri::ipc::Request<'_>, state: State<'_, AppState>) -> Result<String, CommandError> {
    let token = request.headers().get("x-map-compatibility-token").and_then(|value| value.to_str().ok())
        .ok_or_else(|| CommandError::internal("缺少地图兼容事务标识"))?.to_owned();
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err(CommandError::internal("地图兼容资源须使用二进制传输")); };
    let bytes = bytes.clone();
    state.workspace.clone().run_blocking_task("备份地图兼容资源", move |executor| {
        executor.with_lock(|workspace| workspace.map_visual_compatibility_job(&token))?.put(&bytes)
    }).await
}

#[tauri::command]
async fn read_map_visual_compatibility_blob(token: String, hash: String, state: State<'_, AppState>) -> Result<Response, CommandError> {
    let bytes = state.workspace.clone().run_blocking_task("回读地图兼容资源", move |executor| {
        executor.with_lock(|workspace| workspace.map_visual_compatibility_job(&token))?.read(&hash)
    }).await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn verify_map_visual_compatibility(token: String, receipt: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    state.workspace.clone().run_blocking_task("校验地图兼容结果", move |executor| {
        executor.with_lock(|workspace| workspace.map_visual_compatibility_job(&token))?.verify(receipt)
    }).await
}

#[tauri::command]
async fn adopt_map_visual_compatibility(token: String, state: State<'_, AppState>) -> Result<CommandResult<commands::MapVisualCompatibilityResult>, CommandError> {
    state.workspace.clone().run_blocking("接纳地图兼容结果", move |workspace| workspace.adopt_map_visual_compatibility(&token)).await
}

#[tauri::command]
async fn finish_map_visual_compatibility(token: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    state.workspace.clone().run_blocking("释放地图兼容事务", move |workspace| workspace.finish_map_visual_compatibility(&token)).await
}

#[tauri::command]
async fn query_viewport(
    query: ViewportQuery,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("查询地图视口", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_viewport_query(query))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_map_visual_manifest(
    request: CommandEnvelope<MapVisualManifestPayload>,
    state: State<'_, AppState>,
) -> Result<MapVisualManifest, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("读取地图视觉清单", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_map_visual_manifest(request))?;
            prepared.run()
        })
        .await
}

#[tauri::command]
async fn query_map_object_layout(query: domain::ViewportQuery, state: State<'_, AppState>) -> Result<Response, CommandError> {
    let bytes = state.workspace.clone().run_blocking_task("读取全图微调对象", move |executor| {
        let prepared = executor.with_lock(|workspace| workspace.prepare_map_object_layout_query(query))?;
        prepared.run()
    }).await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_map_area_anchor(
    request: CommandEnvelope<domain::MapAreaAnchorPayload>,
    state: State<'_, AppState>,
) -> Result<domain::CanonicalPoint, CommandError> {
    state.workspace.clone().run_blocking("定位链接目标地块", move |workspace| workspace.query_map_area_anchor(request)).await
}

#[tauri::command]
async fn query_map_visual_asset(
    request: CommandEnvelope<MapVisualAssetPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("读取地图视觉纹理", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_map_visual_asset(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_map_annotation_asset(
    request: CommandEnvelope<MapAnnotationAssetPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("读取地图图标素材", move |executor| {
            let prepared = executor
                .with_lock(|workspace| workspace.prepare_map_annotation_asset(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_map_visual_area_mask(
    request: CommandEnvelope<MapVisualAreaMaskPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("生成地图真实地块蒙版", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_map_visual_area_mask(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_country_visual_atlas_texture(
    request: CommandEnvelope<CountryVisualAtlasTexturePayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("读取地图对象 Atlas 纹理", move |executor| {
            let prepared = executor
                .with_lock(|workspace| workspace.prepare_country_visual_atlas_texture(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_scenario_tax_table(
    request: CommandEnvelope<ScenarioTaxTableQuery>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ScenarioTaxTablePage>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("查询场景收入表", move |executor| {
            let prepared = executor
                .with_lock(|workspace| workspace.prepare_scenario_tax_table_query(request))?;
            prepared.run()
        })
        .await
}

#[tauri::command]
async fn query_managed_image_preview(
    request: CommandEnvelope<ManagedImagePreviewPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("读取受管图片预览", move |executor| {
            let prepared = executor.with_image_catalog(|catalog| catalog.prepare(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn export_managed_image_preview(
    request: CommandEnvelope<ExportManagedImagePreviewPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ExportResult>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("另存受管图片预览", move |executor| {
            let prepared = executor.with_lock(|workspace| {
                workspace.prepare_managed_image_preview_export(request)
            })?;
            prepared.run()
        })
        .await
}

#[tauri::command]
async fn export_commander_bundle(
    request: CommandEnvelope<ExportRequest>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ExportResult>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("导出将领素材整包", move |executor| {
            executor.with_lock(|workspace| workspace.export_commander_bundle(request))
        })
        .await
}

#[tauri::command]
async fn inspect_commander_bundle(
    request: CommandEnvelope<CommanderBundleInspectPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<CommanderBundleInspection>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("检查将领素材整包", move |executor| {
            executor.with_lock(|workspace| workspace.inspect_commander_bundle(request))
        })
        .await
}

#[tauri::command]
async fn import_commander_bundle(
    request: CommandEnvelope<CommanderBundleInspectPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<CommanderBundleImportResult>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("导入将领素材整包", move |executor| {
            executor.with_lock(|workspace| workspace.import_commander_bundle(request))
        })
        .await
}

#[tauri::command]
async fn query_managed_audio_preview(
    request: CommandEnvelope<ManagedAudioPreviewPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("读取受管音频预览", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_managed_audio_preview(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_asset_library_item(
    request: CommandEnvelope<AssetLibraryItemPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let content = state
        .workspace
        .clone()
        .run_blocking_task("读取素材库原始媒体", move |executor| {
            let prepared = executor.with_image_catalog(|catalog| catalog.prepare_asset_library_item(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(content.bytes))
}

#[tauri::command]
async fn resolve_asset_library_item_source(
    request: CommandEnvelope<AssetLibraryItemPayload>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    let source = state
        .workspace
        .clone()
        .run_blocking_task("解析素材库复用源文件", move |executor| {
            let prepared =
                executor.with_lock(|workspace| workspace.prepare_asset_library_item(request))?;
            prepared.resolve_source_path()
        })
        .await?;
    source.into_os_string().into_string().map_err(|_| {
        CommandError::new(
            "INVALID_ASSET_LIBRARY",
            "素材库复用源文件路径必须是有效 UTF-8",
            false,
        )
        .field("assetId")
    })
}

#[tauri::command]
async fn export_asset_library_item(
    request: CommandEnvelope<ExportAssetLibraryItemPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ExportResult>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking_task("另存素材库原始媒体", move |executor| {
            let prepared = executor
                .with_lock(|workspace| workspace.prepare_asset_library_item_export(request))?;
            prepared.run()
        })
        .await
}

#[tauri::command]
async fn query_event_asset_preview(
    request: CommandEnvelope<EventAssetPreviewPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("读取事件资产预览", move |executor| {
            let prepared = executor.with_image_catalog(|catalog| catalog.prepare_event_asset(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn query_event_runtime_preview(
    request: CommandEnvelope<EventRuntimePreviewPayload>,
    state: State<'_, AppState>,
) -> Result<Response, CommandError> {
    let bytes = state
        .workspace
        .clone()
        .run_blocking_task("读取事件运行时界面预览", move |executor| {
            let prepared = executor.with_image_catalog(|catalog| catalog.prepare_event_runtime(request))?;
            prepared.run()
        })
        .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn export_artifact(
    request: CommandEnvelope<ExportRequest>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ExportResult>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("导出制品", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                EXPORT_TOTAL_STEPS,
                "导出操作已排队",
                Some("deployment.export.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = executor.with_lock(|workspace| {
                workspace.export_artifact_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &|| cancellation.begin_commit(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    EXPORT_TOTAL_STEPS,
                    EXPORT_TOTAL_STEPS,
                    "导出操作已完成",
                    Some("deployment.export.progress.completed"),
                    BTreeMap::from([
                        ("entryCount".into(), value.value.entry_count.to_string()),
                        ("archiveBytes".into(), value.value.archive_bytes.to_string()),
                    ]),
                    false,
                    Some(value.value.artifact_path.clone()),
                    None,
                ),
                Ok(_) => canceled_progress(
                    &operation_id,
                    EXPORT_TOTAL_STEPS,
                    "导出操作已取消",
                    "deployment.export.progress.canceled",
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    canceled_progress(
                        &operation_id,
                        EXPORT_TOTAL_STEPS,
                        "导出操作已取消",
                        "deployment.export.progress.canceled",
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    EXPORT_TOTAL_STEPS,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "导出操作已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn prepare_project_map_replacement(
    request: CommandEnvelope<PrepareProjectMapReplacementPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ProjectMapReplacementPlan>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking("生成地图资源替换计划", move |workspace| {
            workspace.prepare_project_map_replacement(request)
        })
        .await
}

#[tauri::command]
async fn check_map_import_prerequisites(
    revision: u64,
    import_id: Option<String>,
    source_map_ids: Vec<u32>,
    state: State<'_, AppState>,
) -> Result<commands::ProjectMapCatalog, CommandError> {
    state.workspace.clone().run_blocking("检查地图导入前置条件", move |workspace| {
        workspace.check_map_import_prerequisites(revision, import_id.as_deref(), &source_map_ids)
    }).await
}

#[tauri::command]
async fn list_map_management_blockers(state: State<'_, AppState>) -> Result<Vec<commands::MapManagementBlocker>, CommandError> {
    state.workspace.clone().run_blocking("读取地图管理待处理项", move |workspace| {
        workspace.map_management_blockers(None)
    }).await
}

#[tauri::command]
async fn list_project_maps(state: State<'_, AppState>, summary_only: Option<bool>) -> Result<commands::ProjectMapCatalog, CommandError> {
    state.workspace.clone().run_blocking("读取工程地图目录", move |workspace| {
        if summary_only == Some(true) { workspace.list_project_map_summaries() }
        else { workspace.list_project_maps() }
    }).await
}

#[tauri::command]
async fn manage_project_map(
    request: CommandEnvelope<commands::ManageProjectMapPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
    state.workspace.clone().run_blocking("管理工程地图", move |workspace| workspace.manage_project_map(request)).await
}

#[tauri::command]
async fn apply_project_map_replacement(
    request: CommandEnvelope<ApplyProjectMapReplacementPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("替换当前工程地图资源", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                DEPLOY_TOTAL_STEPS,
                "地图资源替换已排队",
                Some("deployment.map-replacement.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = executor.with_lock(|workspace| {
                workspace.apply_project_map_replacement_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &|| cancellation.begin_commit(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    DEPLOY_TOTAL_STEPS,
                    DEPLOY_TOTAL_STEPS,
                    "地图资源替换已完成",
                    Some("deployment.map-replacement.progress.completed"),
                    BTreeMap::from([
                        ("mapCount".into(), value.value.map_ids.len().to_string()),
                        (
                            "removedCount".into(),
                            (
                                value.value.removed_map_file_count
                                    + value.value.removed_scenario_file_count
                                    + value.value.removed_event_file_count
                                    + value.value.removed_related_file_count
                            )
                            .to_string(),
                        ),
                    ]),
                    false,
                    Some(value.value.backup_path.clone()),
                    None,
                ),
                Ok(_) => canceled_progress(
                    &operation_id,
                    DEPLOY_TOTAL_STEPS,
                    "地图资源替换已取消",
                    "deployment.map-replacement.progress.canceled",
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    canceled_progress(
                        &operation_id,
                        DEPLOY_TOTAL_STEPS,
                        "地图资源替换已取消",
                        "deployment.map-replacement.progress.canceled",
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    DEPLOY_TOTAL_STEPS,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "地图资源替换已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn export_imported_map_resources(
    request: CommandEnvelope<ExportImportedMapResourcesPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ExportResult>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("另存提取的地图资源", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                EXPORT_TOTAL_STEPS,
                "提取地图资源另存任务已排队",
                Some("deployment.map-resource-save.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = executor.with_lock(|workspace| {
                workspace.export_imported_map_resources_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &|| cancellation.begin_commit(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    EXPORT_TOTAL_STEPS,
                    EXPORT_TOTAL_STEPS,
                    "提取的地图资源已另存",
                    Some("deployment.map-resource-save.progress.completed"),
                    BTreeMap::from([
                        ("entryCount".into(), value.value.entry_count.to_string()),
                        ("archiveBytes".into(), value.value.archive_bytes.to_string()),
                    ]),
                    false,
                    Some(value.value.artifact_path.clone()),
                    None,
                ),
                Ok(_) => canceled_progress(
                    &operation_id,
                    EXPORT_TOTAL_STEPS,
                    "提取地图资源另存已取消",
                    "deployment.map-resource-save.progress.canceled",
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    canceled_progress(
                        &operation_id,
                        EXPORT_TOTAL_STEPS,
                        "提取地图资源另存已取消",
                        "deployment.map-resource-save.progress.canceled",
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    EXPORT_TOTAL_STEPS,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "提取地图资源另存已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn export_project_map_resources(
    request: CommandEnvelope<ExportProjectMapResourcesPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ExportResult>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("导出当前工程地图资源", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                EXPORT_TOTAL_STEPS,
                "当前工程地图资源导出已排队",
                Some("deployment.map-export.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = executor.with_lock(|workspace| {
                workspace.export_project_map_resources_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &|| cancellation.begin_commit(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    EXPORT_TOTAL_STEPS,
                    EXPORT_TOTAL_STEPS,
                    "当前工程地图资源导出已完成",
                    Some("deployment.map-export.progress.completed"),
                    BTreeMap::from([
                        ("entryCount".into(), value.value.entry_count.to_string()),
                        ("archiveBytes".into(), value.value.archive_bytes.to_string()),
                    ]),
                    false,
                    Some(value.value.artifact_path.clone()),
                    None,
                ),
                Ok(_) => canceled_progress(
                    &operation_id,
                    EXPORT_TOTAL_STEPS,
                    "当前工程地图资源导出已取消",
                    "deployment.map-export.progress.canceled",
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    canceled_progress(
                        &operation_id,
                        EXPORT_TOTAL_STEPS,
                        "当前工程地图资源导出已取消",
                        "deployment.map-export.progress.canceled",
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    EXPORT_TOTAL_STEPS,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "当前工程地图资源导出已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn plan_deploy(
    request: CommandEnvelope<DeployPlanRequest>,
    state: State<'_, AppState>,
) -> Result<CommandResult<DeployPlan>, CommandError> {
    state
        .workspace
        .clone()
        .run_blocking("生成部署计划", move |workspace| {
            workspace.plan_deploy(request)
        })
        .await
}

#[tauri::command]
async fn apply_deploy(
    request: CommandEnvelope<DeployApplyRequest>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<DeployResult>, CommandError> {
    let operation_id = request.operation_id.clone();
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("应用部署计划", move |executor| {
            let (lease, ()) = operations.register_with(&registration_operation_id, || Ok(()))?;
            let cancellation = lease.cancellation_token();
            let _ = on_progress.send(progress_event(
                &operation_id,
                OperationState::Queued,
                "queued",
                0,
                DEPLOY_TOTAL_STEPS,
                "部署操作已排队",
                Some("deployment.apply.progress.queued"),
                BTreeMap::new(),
                true,
                None,
                None,
            ));
            let result = executor.with_lock(|workspace| {
                workspace.apply_deploy_with_control(
                    request,
                    &|| cancellation.is_canceled(),
                    &|| cancellation.begin_commit(),
                    &mut |update: WorkspaceOperationProgressUpdate| {
                        let _ = on_progress.send(progress_event(
                            &operation_id,
                            OperationState::Running,
                            update.phase,
                            update.completed,
                            update.total,
                            update.message,
                            Some(update.message_key),
                            update.message_params,
                            update.cancelable,
                            None,
                            None,
                        ));
                    },
                )
            });
            let cancellation_won = lease.finish();
            let terminal = match &result {
                Ok(value) if !cancellation_won => progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    DEPLOY_TOTAL_STEPS,
                    DEPLOY_TOTAL_STEPS,
                    "部署操作已完成",
                    Some("deployment.apply.progress.completed"),
                    BTreeMap::new(),
                    false,
                    Some(value.value.backup_path.clone()),
                    None,
                ),
                Ok(_) => progress_event(
                    &operation_id,
                    OperationState::Canceled,
                    "canceled",
                    0,
                    DEPLOY_TOTAL_STEPS,
                    "部署操作已取消",
                    Some("deployment.apply.progress.canceled"),
                    BTreeMap::new(),
                    false,
                    None,
                    Some("OPERATION_CANCELED".into()),
                ),
                Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => {
                    progress_event(
                        &operation_id,
                        OperationState::Canceled,
                        "canceled",
                        0,
                        DEPLOY_TOTAL_STEPS,
                        "部署操作已取消",
                        Some("deployment.apply.progress.canceled"),
                        BTreeMap::new(),
                        false,
                        None,
                        Some("OPERATION_CANCELED".into()),
                    )
                }
                Err(error) => progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    DEPLOY_TOTAL_STEPS,
                    &error.message,
                    error.message_key.as_deref(),
                    error.message_params.clone(),
                    false,
                    None,
                    Some(error.code.clone()),
                ),
            };
            let _ = on_progress.send(terminal);
            if cancellation_won {
                return Err(
                    CommandError::new("OPERATION_CANCELED", "部署操作已取消", false)
                        .localized("core.command-error.operation-canceled"),
                );
            }
            result
        })
        .await
}

#[tauri::command]
async fn inspect_mumu_installation(
    installation_directory: String,
) -> Result<MumuDeviceList, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        commands::inspect_mumu_installation(std::path::Path::new(&installation_directory))
    })
    .await
    .map_err(|error| CommandError::internal(format!("MuMu 目录检查任务失败：{error}")))?
}

#[tauri::command]
async fn list_mumu_devices(
    request: CommandEnvelope<MumuDeviceQuery>,
    state: State<'_, AppState>,
) -> Result<CommandResult<MumuDeviceList>, CommandError> {
    let prepared = state
        .workspace
        .clone()
        .run_blocking("准备 MuMu 设备发现", move |workspace| {
            workspace.prepare_mumu_device_discovery(request)
        })
        .await?;
    tauri::async_runtime::spawn_blocking(move || prepared.run())
        .await
        .map_err(|error| CommandError::internal(format!("MuMu 设备发现任务异常终止：{error}")))?
}

#[tauri::command]
async fn scan_mod_orphan_resources(
    request: CommandEnvelope<ModOrphanScanRequest>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ModOrphanResourceScan>, CommandError> {
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("扫描 Mod 未引用资源", move |executor| {
            operations.with_idle(|| {
                executor.with_lock(|workspace| workspace.scan_mod_orphan_resources(request))
            })
        })
        .await
}

#[tauri::command]
async fn remove_mod_orphan_resources(
    request: CommandEnvelope<RemoveModOrphanResourcesRequest>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ModOrphanRemovalReceipt>, CommandError> {
    let operations = state.operations.clone();
    state
        .workspace
        .clone()
        .run_blocking_task("清理 Mod 未引用资源", move |executor| {
            operations.with_idle(|| {
                executor.with_lock(|workspace| workspace.remove_mod_orphan_resources(request))
            })
        })
        .await
}

#[tauri::command]
async fn manage_mod_release(
    request: CommandEnvelope<commands::ReleaseRequest>,
    state: State<'_, AppState>,
) -> Result<CommandResult<commands::ReleaseView>, CommandError> {
    let operations = state.operations.clone();
    state.workspace.clone().run_blocking_task("管理 MOD 发布身份", move |executor| {
        operations.with_idle(|| executor.with_lock(|workspace| workspace.manage_mod_release(request)))
    }).await
}

#[tauri::command]
async fn build_remake_apk(
    request: CommandEnvelope<BuildRequest>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
    logger: State<'_, AppLogService>,
) -> Result<CommandResult<OperationAccepted>, CommandError> {
    let logger = logger.inner().clone();
    let operation_id = request.operation_id.clone();
    if let Err(error) = logger.append_backend("INFO", "apk.build", "收到 APK 构建请求", serde_json::json!({
        "operationId": operation_id, "variant": request.payload.variant,
        "targetAbi": request.payload.target_abi, "installToMumu": request.payload.install_to_mumu,
    })) { eprintln!("[apk-build-log] {}", error.message); }
    let registration_operation_id = operation_id.clone();
    let operations = state.operations.clone();
    let (lease, prepared) = state
        .workspace
        .clone()
        .run_blocking_task("准备 APK 构建", move |executor| {
            operations.register_with(&registration_operation_id, || {
                executor.with_lock(|workspace| workspace.prepare_remake_apk_build(request))
            })
        })
        .await.map_err(|error| {
            if let Err(log_error) = logger.append_backend("ERROR", "apk.build", &error.message,
                serde_json::json!({ "operationId": operation_id, "phase": "preparing", "code": error.code, "details": error.details })) {
                eprintln!("[apk-build-log] {}", log_error.message);
            }
            error
        })?;
    let accepted = prepared.accepted();
    let total_steps = prepared.total_steps();
    let variant_name = prepared.variant_name();
    let target_abi_name = prepared.target_abi_name();
    let target_name = prepared.mumu_target_name().map(str::to_owned);
    let cancellation = lease.cancellation_token();
    let queued_message = if target_name.is_some() {
        format!("{variant_name} / {target_abi_name} APK 构建与 MuMu 验收已排队")
    } else {
        format!("{variant_name} / {target_abi_name} APK 构建已排队")
    };
    let _ = on_progress.send(progress_event(
        &operation_id,
        OperationState::Queued,
        "queued",
        0,
        total_steps,
        &queued_message,
        Some(if target_name.is_some() {
            "deployment.build.message.mumu-queued"
        } else {
            "deployment.build.message.queued"
        }),
        BTreeMap::from([
            ("variant".into(), variant_name.into()),
            ("targetAbi".into(), target_abi_name.into()),
        ]),
        true,
        None,
        None,
    ));

    let _build_task = tauri::async_runtime::spawn(async move {
        let worker_id = operation_id.clone();
        let worker_channel = on_progress.clone();
        let worker_logger = logger.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
        let mut failed_phase = "preparing";
        let mut last_completed = 0;
        prepared.run(
            || cancellation.is_canceled(),
            |update| {
                if failed_phase != update.phase {
                    if let Err(error) = worker_logger.append_backend("INFO", "apk.build", &update.message,
                        serde_json::json!({ "operationId": worker_id, "phase": update.phase })) {
                        eprintln!("[apk-build-log] {}", error.message);
                    }
                }
                failed_phase = update.phase;
                last_completed = update.completed;
                let _ = worker_channel.send(progress_event(
                    &worker_id,
                    OperationState::Running,
                    update.phase,
                    update.completed,
                    update.total,
                    &update.message,
                    update.message_key,
                    update.message_params,
                    true,
                    None,
                    None,
                ));
            },
        ).map_err(|mut error| {
            let details = error.details.get_or_insert_with(|| serde_json::json!({}));
            if let Some(details) = details.as_object_mut() {
                details.insert("failedPhase".into(), serde_json::json!(failed_phase));
                details.insert("completedSteps".into(), serde_json::json!(last_completed));
            }
            error
        })
        }).await.unwrap_or_else(|error| Err(CommandError::new("BUILD_WORKER_FAILED",
            format!("APK 构建后台任务异常终止：{error}；请查看应用日志中的崩溃记录"), true)));
        let cancellation_won = lease.finish();
        let terminal = match result {
            Ok(artifact) if !cancellation_won => {
                let (message, message_key, params) = match artifact.mumu_acceptance.as_ref() {
                    Some(receipt) => (
                        format!(
                            "{variant_name} / {target_abi_name} APK 构建、MuMu 安装与运行验收完成，共 {} 字节",
                            artifact.bytes,
                        ),
                        Some("deployment.build.message.mumu-completed"),
                        BTreeMap::from([
                            ("bytes".into(), artifact.bytes.to_string()),
                            ("variant".into(), variant_name.into()),
                            ("targetAbi".into(), target_abi_name.into()),
                            ("target".into(), receipt.target_name.clone()),
                            (
                                "reportPath".into(),
                                receipt.report_path.to_string_lossy().into_owned(),
                            ),
                        ]),
                    ),
                    None => (
                        format!(
                            "{variant_name} / {target_abi_name} APK 构建完成，共 {} 字节",
                            artifact.bytes
                        ),
                        Some("deployment.build.message.completed"),
                        BTreeMap::from([
                            ("bytes".into(), artifact.bytes.to_string()),
                            ("variant".into(), variant_name.into()),
                            ("targetAbi".into(), target_abi_name.into()),
                        ]),
                    ),
                };
                let mut terminal = progress_event(
                    &operation_id,
                    OperationState::Succeeded,
                    "completed",
                    total_steps,
                    total_steps,
                    &message,
                    message_key,
                    params,
                    false,
                    Some(artifact.path.to_string_lossy().into_owned()),
                    None,
                );
                terminal.build_report = artifact.slimming_report;
                terminal
            }
            Ok(_) => progress_event(
                &operation_id,
                OperationState::Canceled,
                "canceled",
                0,
                total_steps,
                "构建操作已取消",
                Some("deployment.build.message.canceled"),
                BTreeMap::new(),
                false,
                None,
                Some("OPERATION_CANCELED".into()),
            ),
            Err(error) if cancellation_won || error.code == "OPERATION_CANCELED" => progress_event(
                &operation_id,
                OperationState::Canceled,
                "canceled",
                0,
                total_steps,
                "构建操作已取消",
                Some("deployment.build.message.canceled"),
                BTreeMap::new(),
                false,
                None,
                Some("OPERATION_CANCELED".into()),
            ),
            Err(error) => {
                let mut terminal = progress_event(
                    &operation_id,
                    OperationState::Failed,
                    "failed",
                    0,
                    total_steps,
                    &error.message,
                    None,
                    BTreeMap::new(),
                    false,
                    None,
                    Some(error.code),
                );
                terminal.error_details = error.details;
                terminal
            },
        };
        if let Err(error) = logger.append_backend(
            if terminal.state == OperationState::Failed { "ERROR" } else { "INFO" },
            "apk.build", &terminal.message, serde_json::json!({
                "operationId": operation_id, "state": terminal.state, "phase": terminal.phase,
                "code": terminal.error_code, "details": terminal.error_details, "outputPath": terminal.output_path,
            })) { eprintln!("[apk-build-log] {}", error.message); }
        let _ = on_progress.send(terminal);
    });
    Ok(accepted)
}

#[tauri::command]
fn cancel_operation(
    request: CommandEnvelope<CancelOperationRequest>,
    state: State<'_, AppState>,
) -> Result<CommandResult<bool>, CommandError> {
    request.validate_api_version()?;
    let accepted = state
        .operations
        .request_cancel(&request.payload.target_operation_id)?;
    let revision = state
        .workspace
        .try_with_lock(|workspace| workspace.project_summary().ok())
        .flatten()
        .map(|summary| summary.revision)
        .or(request.expected_revision)
        .unwrap_or(0);
    Ok(CommandResult {
        operation_id: request.operation_id,
        revision,
        value: accepted,
        warnings: Vec::new(),
    })
}

#[tauri::command]
async fn probe_simulation_engine(
    request: CommandEnvelope<SimulationProbePayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<SimulationEngineStatus>, CommandError> {
    request.validate_api_version()?;
    let operation_id = request.operation_id;
    let payload = request.payload;
    let summary = state
        .workspace
        .clone()
        .run_blocking("读取推演工程上下文", move |workspace| {
            workspace.project_summary()
        })
        .await?;
    let revision = summary.revision;
    let probe = EngineProbeRequest {
        project_root: summary.root_path,
        backend: payload.backend,
        executable_path: payload.executable_path,
        mumu_install_directory: payload.mumu_install_directory,
    };
    let simulations = state.simulations.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        simulations
            .probe_engine(probe)
            .map_err(simulation_command_error)
    })
    .await
    .map_err(|error| CommandError::internal(format!("无头引擎能力探测异常终止：{error}")))??;
    Ok(CommandResult {
        operation_id,
        revision,
        value: status,
        warnings: Vec::new(),
    })
}

#[tauri::command]
async fn start_simulation(
    request: CommandEnvelope<StartSimulationPayload>,
    on_event: Channel<SimulationEvent>,
    state: State<'_, AppState>,
) -> Result<CommandResult<SimulationAccepted>, CommandError> {
    request.validate_api_version()?;
    let job_id = request.operation_id;
    let expected_revision = request.expected_revision;
    let payload = request.payload;
    let scenario_resource_id = payload.scenario_resource_id.clone();
    let simulations = state.simulations.clone();
    let (revision, accepted) = state
        .workspace
        .clone()
        .run_blocking("冻结推演工程上下文", move |workspace| {
            let summary = workspace.project_summary()?;
            ensure_simulation_revision(&summary, expected_revision)?;
            let resource = workspace.scenario_resource(&scenario_resource_id)?;
            let overlays = workspace.simulation_resource_overlays(&scenario_resource_id)?;
            let revision = summary.revision;
            let mode = match resource.mode {
                CanonicalScenarioMode::Conquest => "conquest",
                CanonicalScenarioMode::Battle => "battle",
            };
            let project_root = summary.root_path;
            let simulation_request = SimulationStartRequest {
                asset_root: std::path::Path::new(&project_root)
                    .join("app/src/main/assets")
                    .to_string_lossy()
                    .into_owned(),
                project_root,
                backend: payload.backend,
                executable_path: payload.executable_path,
                environment_root: payload.environment_root,
                mumu_install_directory: payload.mumu_install_directory,
                mumu_target_ids: payload.mumu_target_ids,
                scenario: EngineScenarioInput {
                    resource_id: resource.resource_id,
                    relative_path: resource.relative_path,
                    source_path: resource.artifact_path,
                    mode: mode.into(),
                },
                asset_overlays: overlays
                    .into_iter()
                    .map(|overlay| SimulationAssetOverlay {
                        relative_path: overlay.relative_path,
                        bytes: overlay.bytes,
                        remove: overlay.remove,
                    })
                    .collect(),
                run_count: payload.run_count,
                concurrency: payload.concurrency,
                max_rounds: payload.max_rounds,
                root_seed: payload.root_seed,
                run_timeout_seconds: payload.run_timeout_seconds,
                heartbeat_timeout_seconds: payload.heartbeat_timeout_seconds,
                choice_policy: payload.choice_policy,
            };
            let accepted = simulations
                .start(job_id, simulation_request, move |event| {
                    let _ = on_event.send(event);
                })
                .map_err(simulation_command_error)?;
            Ok((revision, accepted))
        })
        .await?;
    Ok(CommandResult {
        operation_id: accepted.job_id.clone(),
        revision,
        value: accepted,
        warnings: Vec::new(),
    })
}

#[tauri::command]
async fn resume_simulation(
    request: CommandEnvelope<ResumeSimulationPayload>,
    on_event: Channel<SimulationEvent>,
    state: State<'_, AppState>,
) -> Result<CommandResult<Option<SimulationAttachment>>, CommandError> {
    request.validate_api_version()?;
    let operation_id = request.operation_id;
    let after_sequence = request.payload.after_sequence;
    let simulations = state.simulations.clone();
    let attachment = tauri::async_runtime::spawn_blocking(move || {
        simulations
            .resume(after_sequence, move |event| {
                let _ = on_event.send(event);
            })
            .map_err(simulation_command_error)
    })
    .await
    .map_err(|error| CommandError::internal(format!("推演恢复任务异常终止：{error}")))??;
    let revision = state
        .workspace
        .try_with_lock(|workspace| workspace.project_summary().ok())
        .flatten()
        .map(|summary| summary.revision)
        .or(request.expected_revision)
        .unwrap_or(0);
    Ok(CommandResult {
        operation_id,
        revision,
        value: attachment,
        warnings: Vec::new(),
    })
}

#[tauri::command]
fn cancel_simulation(
    request: CommandEnvelope<CancelSimulationPayload>,
    state: State<'_, AppState>,
) -> Result<CommandResult<bool>, CommandError> {
    request.validate_api_version()?;
    let accepted = state
        .simulations
        .cancel(&request.payload.target_job_id)
        .map_err(simulation_command_error)?;
    let revision = state
        .workspace
        .try_with_lock(|workspace| workspace.project_summary().ok())
        .flatten()
        .map(|summary| summary.revision)
        .or(request.expected_revision)
        .unwrap_or(0);
    Ok(CommandResult {
        operation_id: request.operation_id,
        revision,
        value: accepted,
        warnings: Vec::new(),
    })
}

fn ensure_simulation_revision(
    summary: &ProjectSummary,
    expected_revision: Option<u64>,
) -> Result<(), CommandError> {
    if expected_revision.is_some_and(|expected| expected != summary.revision) {
        return Err(CommandError::new(
            "REVISION_CONFLICT",
            format!("推演请求 revision 与当前 {} 不一致", summary.revision),
            true,
        ));
    }
    Ok(())
}

fn simulation_command_error(error: SimulationError) -> CommandError {
    CommandError::new(error.code, error.message, error.retryable)
}

#[allow(clippy::too_many_arguments)]
fn progress_event(
    operation_id: &str,
    state: OperationState,
    phase: &str,
    completed: u64,
    total: u64,
    message: &str,
    message_key: Option<&str>,
    message_params: BTreeMap<String, String>,
    cancelable: bool,
    output_path: Option<String>,
    error_code: Option<String>,
) -> OperationProgress {
    OperationProgress {
        operation_id: operation_id.to_owned(),
        state,
        phase: phase.to_owned(),
        completed,
        total,
        message: message.to_owned(),
        message_key: message_key.map(str::to_owned),
        message_params,
        cancelable,
        output_path,
        error_code,
        error_details: None,
        build_report: None,
    }
}

fn canceled_progress(
    operation_id: &str,
    total: u64,
    message: &str,
    message_key: &str,
) -> OperationProgress {
    progress_event(
        operation_id,
        OperationState::Canceled,
        "canceled",
        0,
        total,
        message,
        Some(message_key),
        BTreeMap::new(),
        false,
        None,
        Some("OPERATION_CANCELED".into()),
    )
}

fn queue_map_editor_handoff_uri(app: AppHandle, uri: String) {
    if !is_map_editor_handoff_uri(&uri) {
        return;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = parse_and_verify_handoff_uri(&uri).and_then(|handoff| {
            let state = app.state::<AppState>();
            state.handoffs.register(handoff)
        });
        match outcome {
            Ok(pending) => {
                let _ = app.emit(MAP_EDITOR_HANDOFF_PENDING_EVENT, pending);
            }
            Err(error) => {
                let state = app.state::<AppState>();
                if let Ok(entry) = state
                    .handoffs
                    .record_ingress_error(error.code, error.message)
                {
                    let _ = app.emit(MAP_EDITOR_HANDOFF_ERROR_EVENT, entry);
                }
            }
        }
    });
}

fn focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let repair_only = std::env::args_os().any(|argument| argument == "--repair-user-data");
    let mut context = tauri::generate_context!();
    let main_window_config = {
        let config = context
            .config_mut()
            .app
            .windows
            .first_mut()
            .expect("tauri.conf.json 必须声明主窗口");
        let original = config.clone();
        config.create = false;
        original
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            if arguments.iter().any(|argument| argument == "--repair-user-data") { return; }
            
            if app.try_state::<AppState>().is_none() {
                return;
            }
            for argument in arguments {
                queue_map_editor_handoff_uri(app.clone(), argument);
            }
            focus_main_window(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let legacy_local_data_root = app.path().app_local_data_dir()?;
            let legacy_roaming_data_root = app.path().app_data_dir()?;
            let app_paths = match AppPaths::initialize(
                &legacy_local_data_root,
                &legacy_roaming_data_root,
            ) {
                Ok(paths) => paths,
                Err(error) => {
                    eprintln!("无法初始化应用数据目录：{error}");
                    if repair_only { std::process::exit(1); }
                    let handle = app.handle().clone();
                    app.dialog()
                        .message(format!("无法初始化应用数据目录：\n{error}\n\n请检查数据目录配置和访问权限后重新启动。"))
                        .title("ConqueringEditor 启动失败")
                        .kind(MessageDialogKind::Error)
                        .show(move |_| {
                            
                            handle.cleanup_before_exit();
                            std::process::exit(1);
                        });
                    return Ok(());
                }
            };
            let app_logs = AppLogService::new(app_paths.logs().to_path_buf()).map_err(|error| {
                std::io::Error::other(format!("{}: {}", error.code, error.message))
            })?;
            if repair_only {
                let mut library = commands::GlobalAssetLibrary::new(app_paths.global_asset_library());
                let repair = library.repair_legacy_checkpoints(app_paths.working_copies());
                let (level, details, exit_code) = match repair {
                    Ok(report) => {
                        let has_issues = report.has_issues();
                        (if has_issues { "WARN" } else { "INFO" }, serde_json::json!(report), if has_issues { 2 } else { 0 })
                    },
                    Err(error) => ("ERROR", serde_json::json!({ "code": error.code, "message": error.message, "originalsPreserved": true }), 1),
                };
                let _ = app_logs.append_backend(level, "upgrade.repair", "安装升级兼容修复", details);
                drop(library);
                
                std::process::exit(exit_code);
            }
            let handoffs = HandoffRegistry::open(app_paths.handoffs()).map_err(|error| {
                std::io::Error::other(format!("{}: {}", error.code, error.message))
            })?;
            install_panic_hook(app_logs.clone());
            let storage_status = app_paths.status();
            app_logs
                .append_backend(
                    "INFO",
                    "startup",
                    "ConqueringEditor 后端已启动",
                    serde_json::json!({
                        "dataLayoutVersion": storage_status.data_layout_version,
                        "dataRoot": storage_status.data_root,
                        "installDirectory": storage_status.install_directory,
                        "migratedSources": storage_status.migrated_sources,
                        "version": app.package_info().version.to_string(),
                        "executablePath": std::env::current_exe().ok(),
                    }),
                )
                .map_err(|error| {
                    std::io::Error::other(format!("{}: {}", error.code, error.message))
                })?;
            app.manage(AppState {
                global_asset_library: std::sync::Arc::new(std::sync::Mutex::new(commands::GlobalAssetLibrary::new(app_paths.global_asset_library()))),
                workspace: WorkspaceExecutor::new(WorkspaceService::new(
                    app_paths.working_copies().to_path_buf(),
                )),
                operations: OperationRegistry::default(),
                simulations: SimulationSupervisor::new(app_paths.simulation_jobs().to_path_buf()),
                handoffs,
            });
            app.manage(app_logs);
            app.manage(editor_storage::EditorStorageService::default());
            app.manage(SystemResourceService::new(
                app_paths.working_copies().to_path_buf(),
            ));
            let webview_data_directory = app_paths.webview().to_path_buf();
            app.manage(app_paths);
            let mut window = tauri::WebviewWindowBuilder::from_config(app.handle(), &main_window_config)?
                .data_directory(webview_data_directory);
            if let Ok(request) = std::env::var("CE_MAP_LOAD_BENCHMARK") {
                let mut request: serde_json::Value = serde_json::from_str(&request)?;
                request["startedAtUnixMs"] = serde_json::json!(std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?.as_millis());
                window = window.initialization_script(format!(
                    "window.__CE_MAP_LOAD_BENCHMARK__ = {};", serde_json::to_string(&request)?));
            }
            window.build()?;
            #[cfg(windows)]
            installer_backup_cleanup::start(app.state::<AppLogService>().inner().clone());
            app.state::<AppState>().workspace.start_storage_retention(app.state::<AppLogService>().inner().clone(), app.state::<AppState>().simulations.clone());
            global_asset_library::start_retention(app.state::<AppState>().global_asset_library.clone(), app.state::<AppLogService>().inner().clone());

            #[cfg(all(
                debug_assertions,
                any(target_os = "windows", target_os = "linux", target_os = "macos")
            ))]
            app.deep_link().register_all()?;

            let deep_link_app = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    queue_map_editor_handoff_uri(deep_link_app.clone(), url.as_str().to_owned());
                }
                focus_main_window(&deep_link_app);
            });
            for argument in std::env::args().skip(1) {
                queue_map_editor_handoff_uri(app.handle().clone(), argument);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inspect_build_environment,
            inspect_project_root,
            migrate_project_data,
            inspect_project_map_resources,
            validate_project_map_resources,
            refresh_project_maps,
            reveal_native_path,
            read_import_image,
            clean_project_caches,
            query_country_select_source_content,
            append_app_logs,
            get_app_log_status,
            list_app_logs,
            export_app_logs,
            clear_app_logs,
            get_app_storage_status,
            editor_storage::get_editor_storage_usage,
            editor_storage::clean_editor_storage,
            close_saved_application_window,
            get_system_resource_snapshot,
            read_keybinding_profile_file,
            write_keybinding_profile_file,
            open_project,
            import_artifact,
            list_pending_map_editor_handoffs,
            reject_map_editor_handoff,
            take_map_editor_handoff_ingress_errors,
            accept_map_editor_handoff,
            get_project_summary,
            get_managed_resource_catalog,
            get_workspace_history,
            execute_command,
            undo,
            redo,
            validate_project,
            get_working_copy_recovery,
            get_project_sessions,
            restore_project_session,
            resolve_working_copy_recovery,
            scan_deployment_recovery,
            recover_deployment,
            query_viewport,
            query_map_visual_manifest,
            query_map_area_anchor,
            query_map_object_layout,
            query_map_visual_asset,
            prepare_map_visual_compatibility,
            write_map_visual_compatibility_blob,
            read_map_visual_compatibility_blob,
            verify_map_visual_compatibility,
            adopt_map_visual_compatibility,
            finish_map_visual_compatibility,
            query_map_annotation_asset,
            query_map_visual_area_mask,
            query_country_visual_atlas_texture,
            query_scenario_tax_table,
            query_managed_image_preview,
            export_managed_image_preview,
            export_commander_bundle,
            inspect_commander_bundle,
            import_commander_bundle,
            query_managed_audio_preview,
            query_asset_library_item,
            global_asset_library::get_global_asset_library,
            global_asset_library::mutate_global_asset_library,
            global_asset_library::history_global_asset_library,
            global_asset_library::adopt_legacy_asset_library,
            global_asset_library::query_global_asset_library_item,
            global_asset_library::query_global_asset_library_thumbnail,
            global_asset_library::resolve_global_asset_library_item_source,
            global_asset_library::export_global_asset_library_item,
            global_asset_library::export_global_asset_library,
            resolve_asset_library_item_source,
            export_asset_library_item,
            query_event_asset_preview,
            query_event_runtime_preview,
            export_artifact,
            project_export::export_game_project,
            prepare_project_map_replacement,
            list_project_maps,
            check_map_import_prerequisites,
            list_map_management_blockers,
            manage_project_map,
            apply_project_map_replacement,
            export_imported_map_resources,
            export_project_map_resources,
            plan_deploy,
            apply_deploy,
            scan_mod_orphan_resources,
            remove_mod_orphan_resources,
            list_mumu_devices,
            inspect_mumu_installation,
            build_remake_apk,
            manage_mod_release,
            cancel_operation,
            probe_simulation_engine,
            start_simulation,
            resume_simulation,
            cancel_simulation
        ])
        .run(context)
        .expect("无法启动 ConqueringEditor");
}
