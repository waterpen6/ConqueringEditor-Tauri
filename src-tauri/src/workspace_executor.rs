use std::sync::{Arc, Mutex, RwLock};

use commands::{ManagedImagePreviewCatalog, WorkspaceService};
use domain::CommandError;

#[derive(Clone)]
pub struct WorkspaceExecutor {
    inner: Arc<Mutex<WorkspaceService>>,
    image_catalog: Arc<RwLock<ManagedImagePreviewCatalog>>,
    storage_readers: Arc<RwLock<()>>,
    retention_gate: Arc<Mutex<()>>,
}

impl WorkspaceExecutor {
    pub fn start_storage_retention(&self, logs: crate::app_logging::AppLogService, simulations: simulation::SimulationSupervisor) {
        let executor = self.clone();
        let worker_logs = logs.clone();
        if let Err(error) = std::thread::Builder::new().name("workspace-retention".into()).spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(30));
            let mut last_error = String::new();
            let mut last_simulation_error = String::new();
            let mut last_cache_error = String::new();
            let mut last_worker_error = String::new();
            loop {
                let mut next_delay = 300;
                match executor.retain_application_caches() {
                    Ok(Some(receipt)) => {
                        last_cache_error.clear();
                        if receipt.more_work { next_delay = 5; }
                        if receipt.removed_files > 0 {
                            if let Err(error) = worker_logs.append_backend("INFO", "storage-retention", "已按全软件预算回收旧工程目录缓存", serde_json::json!(receipt)) { eprintln!("清理日志写入失败：{}", error.message); }
                        }
                    }
                    Ok(None) => { next_delay = next_delay.min(30); }
                    Err(error) => {
                        if last_cache_error != error.message {
                            last_cache_error = error.message.clone();
                            if let Err(error) = worker_logs.append_backend("WARN", "storage-retention", "公共目录缓存暂未清理", serde_json::json!({"message": error.message})) { eprintln!("清理日志写入失败：{}", error.message); }
                        }
                    }
                }
                match simulations.retain_worker_cache() {
                    Ok(bytes) => {
                        last_worker_error.clear();
                        if bytes > 0 {
                            next_delay = 5;
                            if let Err(error) = worker_logs.append_backend("INFO", "storage-retention", "已按全软件预算回收旧推演 APK 缓存", serde_json::json!({"removedLogicalBytes": bytes})) { eprintln!("清理日志写入失败：{}", error.message); }
                        }
                    }
                    Err(error) => {
                        if last_worker_error != error.message {
                            last_worker_error = error.message.clone();
                            if let Err(error) = worker_logs.append_backend("WARN", "storage-retention", "推演 APK 缓存暂未清理", serde_json::json!({"message": error.message})) { eprintln!("清理日志写入失败：{}", error.message); }
                        }
                    }
                }
                match simulations.retain_latest_completed_jobs() {
                    Ok(bytes) => {
                        last_simulation_error.clear();
                        if bytes > 0 {
                            if let Err(error) = worker_logs.append_backend("INFO", "storage-retention", "已清理旧推演结果，保留各剧本最近结果", serde_json::json!({"removedLogicalBytes": bytes})) { eprintln!("清理日志写入失败：{}", error.message); }
                        }
                    }
                    Err(error) => {
                        if last_simulation_error != error.message {
                            last_simulation_error = error.message.clone();
                            if let Err(error) = worker_logs.append_backend("WARN", "storage-retention", "旧推演结果暂未清理", serde_json::json!({"message": error.message})) { eprintln!("清理日志写入失败：{}", error.message); }
                        }
                    }
                }
                match executor.retain_latest_storage() {
                    Ok(Some(receipt)) => {
                        if receipt.more_work { next_delay = 5; }
                        last_error.clear();
                        if receipt.removed_files > 0 || receipt.retired_sessions > 0 {
                            if let Err(error) = worker_logs.append_backend("INFO", "storage-retention", "后台已回收无引用的旧工作副本", serde_json::json!(receipt)) {
                                eprintln!("清理回执写入失败：{}", error.message);
                            }
                        }
                    }
                    Ok(None) => { next_delay = next_delay.min(30); },
                    Err(error) => {
                        if error.message != last_error {
                            last_error = error.message.clone();
                            if let Err(logging_error) = worker_logs.append_backend("WARN", "storage-retention", "后台清理已保留待确认数据", serde_json::json!({"code": error.code, "message": error.message})) {
                                eprintln!("清理日志写入失败：{}", logging_error.message);
                            }
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(next_delay));
            }
        }) {
            if let Err(logging_error) = logs.append_backend("WARN", "storage-retention", "后台清理未能启动，现有数据已保留", serde_json::json!({"message": error.to_string()})) {
                eprintln!("清理日志写入失败：{}", logging_error.message);
            }
        }
    }

    pub(super) fn retain_application_caches(&self) -> Result<Option<storage::RetentionReceipt>, CommandError> {
        self.clean_application_caches(false)
    }

    pub(super) fn clean_application_caches(&self, clear: bool) -> Result<Option<storage::RetentionReceipt>, CommandError> {
        let _maintenance = match self.retention_gate.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("工作区维护锁已损坏")),
        };
        let root = match self.inner.try_lock() {
            Ok(mut workspace) => workspace.storage_maintenance_root()?,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("工作区锁已损坏")),
        };
        let _idle = match self.storage_readers.try_write() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("资源读取租约锁已损坏")),
        };
        if clear { storage::clear_project_catalog_cache(&root).map(Some) }
        else { storage::retain_project_catalog_cache(&root).map(Some) }
    }

    pub(super) fn retain_latest_storage(&self) -> Result<Option<storage::RetentionReceipt>, CommandError> {
        let _maintenance = match self.retention_gate.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("工作区维护锁已损坏")),
        };
        let snapshot = match self.inner.try_lock() {
            Ok(mut workspace) => workspace.prepare_storage_retention()?,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("工作区锁已损坏")),
        };
        let Some(snapshot) = snapshot else { return Ok(None); };
        let mut receipt = storage::remove_retired_working_copy_data(&snapshot.root)?;
        if receipt.more_work { return Ok(Some(receipt)); }
        let plan = storage::plan_working_copy_retention(&snapshot.root, snapshot.session_id.as_deref(), &snapshot.protected_paths)?;
        if !plan.is_empty() {
            let _idle = match self.storage_readers.try_write() {
                Ok(guard) => guard,
                Err(std::sync::TryLockError::WouldBlock) => { receipt.more_work = true; return Ok(Some(receipt)); }
                Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("资源读取租约锁已损坏")),
            };
            let retired = match self.inner.try_lock() {
                Ok(mut workspace) => workspace.accept_storage_retention(&snapshot, plan)?,
                Err(std::sync::TryLockError::WouldBlock) => { receipt.more_work = true; return Ok(Some(receipt)); }
                Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("工作区锁已损坏")),
            };
            drop(_idle);
            if let Some(retired) = retired { merge_retention_receipt(&mut receipt, retired.remove()?); }
            else { receipt.more_work = true; }
        }
        if let Some(project) = &snapshot.project {
            match storage::retire_portable_checkpoint_objects(project) {
                Ok(Some(retired)) => merge_retention_receipt(&mut receipt, retired.remove()?),
                Ok(None) => {},
                Err(error) if error.code == "WORKING_COPY_IN_USE" => { receipt.more_work = true; },
                Err(error) => return Err(error),
            }
        }
        if let Some(repository) = std::env::current_exe().ok().and_then(|path| storage::development_repository(&path)) {
            let plan = match storage::plan_development_retention(&repository, Some(&snapshot.root), &snapshot.protected_paths) {
                Ok(plan) => plan,
                Err(error) if error.code == "WORKING_COPY_IN_USE" => { receipt.more_work = true; None },
                Err(error) => return Err(error),
            };
            if let Some(plan) = plan {
                let _idle = match self.storage_readers.try_write() {
                    Ok(guard) => guard,
                    Err(std::sync::TryLockError::WouldBlock) => { receipt.more_work = true; return Ok(Some(receipt)); }
                    Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("资源读取租约锁已损坏")),
                };
                let retired = match self.inner.try_lock() {
                    Ok(mut workspace) => workspace.accept_development_retention(&snapshot, plan)?,
                    Err(std::sync::TryLockError::WouldBlock) => { receipt.more_work = true; return Ok(Some(receipt)); }
                    Err(std::sync::TryLockError::Poisoned(_)) => return Err(CommandError::internal("工作区锁已损坏")),
                };
                drop(_idle);
                if let Some(retired) = retired { merge_retention_receipt(&mut receipt, retired.remove()?); }
                else { receipt.more_work = true; }
            }
        }
        Ok(Some(receipt))
    }

    pub fn new(service: WorkspaceService) -> Self {
        Self {
            image_catalog: Arc::new(RwLock::new(service.managed_image_preview_catalog(None))),
            inner: Arc::new(Mutex::new(service)),
            storage_readers: Arc::new(RwLock::new(())),
            retention_gate: Arc::new(Mutex::new(())),
        }
    }

    pub fn with_lock<T, Action>(&self, action: Action) -> Result<T, CommandError>
    where
        Action: FnOnce(&mut WorkspaceService) -> Result<T, CommandError>,
    {
        let mut workspace = self
            .inner
            .lock()
            .map_err(|_| CommandError::internal("工作区锁已损坏"))?;
        let result = action(&mut workspace);
        let mut catalog = self.image_catalog.write()
            .map_err(|_| CommandError::internal("图片资源目录锁已损坏"))?;
        *catalog = workspace.managed_image_preview_catalog(Some(&catalog));
        result
    }

    pub fn try_with_lock<T, Action>(&self, action: Action) -> Option<T>
    where
        Action: FnOnce(&mut WorkspaceService) -> T,
    {
        self.inner
            .try_lock()
            .ok()
            .map(|mut workspace| {
                let result = action(&mut workspace);
                let mut catalog = self.image_catalog.write().unwrap_or_else(|poisoned| poisoned.into_inner());
                *catalog = workspace.managed_image_preview_catalog(Some(&catalog));
                result
            })
    }

    pub fn with_image_catalog<T>(&self, prepare: impl FnOnce(&ManagedImagePreviewCatalog) -> Result<T, CommandError>) -> Result<T, CommandError> {
        let catalog = self.image_catalog.read()
            .map_err(|_| CommandError::internal("图片资源目录锁已损坏"))?;
        prepare(&catalog)
    }

    pub async fn run_blocking<T, Action>(
        self,
        task_label: &'static str,
        action: Action,
    ) -> Result<T, CommandError>
    where
        T: Send + 'static,
        Action: FnOnce(&mut WorkspaceService) -> Result<T, CommandError> + Send + 'static,
    {
        self.run_blocking_task(task_label, move |executor| executor.with_lock(action))
            .await
    }

    pub async fn run_blocking_task<T, Action>(
        self,
        task_label: &'static str,
        action: Action,
    ) -> Result<T, CommandError>
    where
        T: Send + 'static,
        Action: FnOnce(&WorkspaceExecutor) -> Result<T, CommandError> + Send + 'static,
    {
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = self.storage_readers.read().map_err(|_| CommandError::internal("资源读取租约锁已损坏"))?;
            action(&self)
        })
            .await
            .map_err(|error| {
                CommandError::internal(format!("{task_label}后台任务异常终止：{error}"))
            })?
    }
}

fn merge_retention_receipt(total: &mut storage::RetentionReceipt, receipt: storage::RetentionReceipt) {
    total.retired_sessions += receipt.retired_sessions;
    total.retired_directories += receipt.retired_directories;
    total.removed_files += receipt.removed_files;
    total.removed_logical_bytes += receipt.removed_logical_bytes;
    total.retained_recovery_sessions = total.retained_recovery_sessions.max(receipt.retained_recovery_sessions);
    total.more_work |= receipt.more_work;
}
