use super::*;
use crate::io_util::is_link_like;
use std::{
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom},
    time::{SystemTime, UNIX_EPOCH},
};

static RETENTION_GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl SimulationSupervisor {
    
    pub fn retain_worker_cache(&self) -> Result<u64, SimulationError> {
        self.retain_worker_cache_status().map(|bytes| bytes.unwrap_or(0))
    }

    pub fn retain_worker_cache_status(&self) -> Result<Option<u64>, SimulationError> {
        let _maintenance = match RETENTION_GATE.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(retention_error("推演维护锁已损坏")),
        };
        let start = match self.inner.start_gate.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(retention_error("推演启动锁已损坏")),
        };
        if !lock(&self.inner.jobs, "推演作业注册表")?.is_empty()
            || read_active_job_pointer(&self.inner.jobs_root)?.is_some() { return Ok(None); }
        let build = match self.inner.build_gate.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(retention_error("推演构建锁已损坏")),
        };
        if !self.inner.cache_root.try_exists().map_err(cache_io)? { return Ok(Some(0)); }
        let root = canonical_directory(&self.inner.cache_root.to_string_lossy(), "推演 APK 缓存目录")?;
        let trash = root.join(".retired-workers");
        
        let mut removed = drain_worker_trash(&root, &trash)?;
        let mut candidates = Vec::new();
        for entry in fs::read_dir(&root).map_err(cache_io)? {
            let path = entry.map_err(cache_io)?.path();
            let Some(id) = path.file_name().and_then(|name| name.to_str()) else { continue; };
            if id.len() != 64 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) { continue; }
            let metadata = fs::symlink_metadata(&path).map_err(cache_io)?;
            if is_link_like(&metadata) || !metadata.is_dir() { continue; }
            let mut known = true;
            let mut size = 0u64;
            for child in fs::read_dir(&path).map_err(cache_io)? {
                let child = child.map_err(cache_io)?;
                let metadata = fs::symlink_metadata(child.path()).map_err(cache_io)?;
                if is_link_like(&metadata) || !metadata.is_file()
                    || !matches!(child.file_name().to_str(), Some("manifest.json" | "remake-simulation.apk")) {
                    known = false;
                    break;
                }
                size = size.saturating_add(metadata.len());
            }
            if !known { continue; }
            let manifest = path.join("manifest.json");
            if !manifest.try_exists().map_err(cache_io)? || !path.join("remake-simulation.apk").try_exists().map_err(cache_io)? { continue; }
            let metadata = fs::symlink_metadata(&manifest).map_err(cache_io)?;
            if metadata.len() > 64 * 1024 { continue; }
            let value: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).map_err(cache_io)?)
                .map_err(|error| retention_error(error.to_string()))?;
            if value["protocol"] != SIMULATION_PROTOCOL || value["buildFingerprint"] != id { continue; }
            candidates.push((metadata.modified().map_err(cache_io)?, path, size));
        }
        candidates.sort_by(|left, right| right.cmp(left));
        let mut bytes = 0u64;
        let mut obsolete = Vec::new();
        for (index, (modified, path, size)) in candidates.into_iter().enumerate() {
            bytes = bytes.saturating_add(size);
            let expired = SystemTime::now().duration_since(modified).is_ok_and(|age| age.as_secs() >= 14 * 86400);
            
            if index > 0 && (index >= 4 || bytes > 2 * 1024 * 1024 * 1024 || expired) {
                obsolete.push(path);
                if obsolete.len() == 16 { break; }
            }
        }
        if !obsolete.is_empty() {
            fs::create_dir_all(&trash).map_err(cache_io)?;
            canonical_directory(&trash.to_string_lossy(), "推演 APK 回收目录")?;
            prepare_retirement_marker(&root, &trash)?;
            for path in obsolete {
                let target = trash.join(path.file_name().ok_or_else(|| retention_error("推演缓存名称无效"))?);
                if target.try_exists().map_err(cache_io)? { return Err(retention_error("推演缓存回收目标冲突")); }
                fs::rename(path, target).map_err(cache_io)?;
            }
        }
        drop(build);
        drop(start);
        removed = removed.saturating_add(drain_worker_trash(&root, &trash)?);
        Ok(Some(removed))
    }

    pub fn retain_latest_completed_jobs(&self) -> Result<u64, SimulationError> {
        self.retain_latest_completed_jobs_status().map(|bytes| bytes.unwrap_or(0))
    }

    pub fn retain_latest_completed_jobs_status(&self) -> Result<Option<u64>, SimulationError> {
        let _maintenance = match RETENTION_GATE.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => return Err(retention_error("推演维护锁已损坏")),
        };
        let start_guard = match self.inner.start_gate.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err(retention_error("推演启动锁已损坏"))
            }
        };
        if !lock(&self.inner.jobs, "推演作业注册表")?.is_empty()
            || read_active_job_pointer(&self.inner.jobs_root)?.is_some()
        {
            return Ok(None);
        }
        if !self.inner.jobs_root.exists() {
            return Ok(Some(0));
        }
        let root = canonical_directory(&self.inner.jobs_root.to_string_lossy(), "推演数据目录")?;
        let trash = root.join(".retired-jobs");
        let mut groups: BTreeMap<(String, String), Vec<(u64, PathBuf)>> = BTreeMap::new();
        for entry in
            fs::read_dir(&root).map_err(|error| SimulationError::io("无法读取推演历史", error))?
        {
            let entry = entry.map_err(|error| SimulationError::io("无法读取推演历史项", error))?;
            let id = entry.file_name().to_string_lossy().into_owned();
            if validate_job_id(&id).is_err() {
                continue;
            }
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)
                .map_err(|error| SimulationError::io("无法读取推演目录", error))?;
            if is_link_like(&metadata) || !metadata.is_dir() {
                return Err(retention_error("推演历史目录不是独立目录"));
            }
            let Some(event) = last_event(&path.join(EVENT_JOURNAL_FILE))? else {
                continue;
            };
            let SimulationEventPayload::JobFinished {
                completed_runs,
                failed_runs,
                canceled_runs,
                ..
            } = event.payload
            else {
                continue;
            };
            if event.protocol != SIMULATION_PROTOCOL || event.job_id != id {
                return Err(retention_error("推演结束记录身份不符"));
            }
            let request: SimulationStartRequest = read_request(&path.join("job.json"))?;
            if u64::from(completed_runs) + u64::from(failed_runs) + u64::from(canceled_runs)
                != u64::from(request.run_count)
            {
                return Err(retention_error("推演结束记录不完整，结果已保留"));
            }
            let project = request.project_root.replace('\\', "/");
            let key = (
                if cfg!(windows) {
                    project.to_lowercase()
                } else {
                    project
                },
                request.scenario.relative_path,
            );
            groups
                .entry(key)
                .or_default()
                .push((event.emitted_at_ms, path));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| retention_error(error.to_string()))?
            .as_millis();
        let mut obsolete = Vec::new();
        for jobs in groups.values_mut() {
            jobs.sort_by(|left, right| right.cmp(left));
            for (finished, path) in jobs.iter().skip(1) {
                if now.saturating_sub(u128::from(*finished)) >= 24 * 3600 * 1000 {
                    obsolete.push(path.clone());
                }
            }
        }
        if !obsolete.is_empty() {
            fs::create_dir_all(&trash)
                .map_err(|error| SimulationError::io("无法创建推演回收目录", error))?;
            canonical_directory(&trash.to_string_lossy(), "推演回收目录")?;
            prepare_retirement_marker(&root, &trash)?;
            for path in obsolete.into_iter().take(16) {
                let target = trash.join(
                    path.file_name()
                        .ok_or_else(|| retention_error("推演目录名称无效"))?,
                );
                if target.exists() {
                    return Err(retention_error("推演回收目标已存在"));
                }
                fs::rename(path, target)
                    .map_err(|error| SimulationError::io("无法退役旧推演结果", error))?;
            }
        }
        drop(start_guard);
        if trash.exists() {
            verify_retirement_marker(&root, &trash)?;
            let mut removed = 0;
            for entry in fs::read_dir(&trash)
                .map_err(|error| SimulationError::io("无法读取推演回收目录", error))?
            {
                let entry =
                    entry.map_err(|error| SimulationError::io("无法读取推演回收项", error))?;
                if entry.file_name() != ".retention.json" {
                    removed += remove_retired_tree(&entry.path())?;
                }
            }
            Ok(Some(removed))
        } else {
            Ok(Some(0))
        }
    }
}

fn cache_io(error: std::io::Error) -> SimulationError {
    SimulationError::io("推演 APK 缓存回收未完成", error)
}

fn drain_worker_trash(root: &Path, trash: &Path) -> Result<u64, SimulationError> {
    if !trash.try_exists().map_err(cache_io)? { return Ok(0); }
    verify_retirement_marker(root, trash)?;
    let mut removed = 0u64;
    for entry in fs::read_dir(trash).map_err(cache_io)?.take(17) {
        let entry = entry.map_err(cache_io)?;
        if entry.file_name() != ".retention.json" {
            removed = removed.saturating_add(remove_retired_tree(&entry.path())?);
        }
    }
    Ok(removed)
}

fn read_request(path: &Path) -> Result<SimulationStartRequest, SimulationError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| SimulationError::io("无法读取推演清单", error))?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 {
        return Err(retention_error("推演清单不是受限普通文件"));
    }
    let bytes = fs::read(path).map_err(|error| SimulationError::io("无法读取推演清单", error))?;
    serde_json::from_slice(&bytes).map_err(|error| retention_error(error.to_string()))
}

fn last_event(path: &Path) -> Result<Option<SimulationEvent>, SimulationError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(SimulationError::io("无法读取推演结束记录", error)),
    };
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(retention_error("推演事件记录不是普通文件"));
    }
    let mut file =
        File::open(path).map_err(|error| SimulationError::io("无法打开推演记录", error))?;
    let offset = metadata.len().saturating_sub(64 * 1024);
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| SimulationError::io("无法定位推演结束记录", error))?;
    let mut bytes = Vec::new();
    file.take(64 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|error| SimulationError::io("无法读取推演结束记录", error))?;
    let Some(line) = bytes
        .split(|byte| *byte == b'\n')
        .rfind(|line| line.iter().any(|byte| !byte.is_ascii_whitespace()))
    else {
        return Ok(None);
    };
    if offset != 0 && line.len() == bytes.len() {
        return Err(retention_error("推演末条记录超过清理读取上限"));
    }
    serde_json::from_slice(line)
        .map(Some)
        .map_err(|error| retention_error(error.to_string()))
}

fn remove_retired_tree(path: &Path) -> Result<u64, SimulationError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| SimulationError::io("无法读取推演回收项", error))?;
    if is_link_like(&metadata) {
        return Err(retention_error("推演回收项包含链接，已停止删除"));
    }
    if metadata.is_dir() {
        let mut removed = 0;
        for entry in fs::read_dir(path)
            .map_err(|error| SimulationError::io("无法读取推演回收目录", error))?
        {
            removed += remove_retired_tree(
                &entry
                    .map_err(|error| SimulationError::io("无法读取推演回收项", error))?
                    .path(),
            )?;
        }
        fs::remove_dir(path).map_err(|error| SimulationError::io("无法删除推演回收目录", error))?;
        Ok(removed)
    } else if metadata.is_file() {
        fs::remove_file(path)
            .map_err(|error| SimulationError::io("无法删除推演回收文件", error))?;
        Ok(metadata.len())
    } else {
        Err(retention_error("推演回收项类型未知"))
    }
}

fn retention_error(message: impl Into<String>) -> SimulationError {
    SimulationError::new("SIMULATION_RETENTION_FAILED", message, true)
}

fn prepare_retirement_marker(root: &Path, trash: &Path) -> Result<(), SimulationError> {
    let marker = trash.join(".retention.json");
    if !marker.exists() {
        if fs::read_dir(trash)
            .map_err(|error| SimulationError::io("无法确认回收目录", error))?
            .next()
            .is_some()
        {
            return Err(retention_error("推演回收目录没有所有权记录，已保留"));
        }
        write_json(
            &marker,
            &serde_json::json!({"version": 1, "kind": "simulation-retirement", "root": root}),
            "无法记录推演回收目录身份",
        )?;
    }
    verify_retirement_marker(root, trash)
}

fn verify_retirement_marker(root: &Path, trash: &Path) -> Result<(), SimulationError> {
    canonical_directory(&trash.to_string_lossy(), "推演回收目录")?;
    let marker = trash.join(".retention.json");
    let metadata = fs::symlink_metadata(&marker)
        .map_err(|error| SimulationError::io("无法读取推演回收记录", error))?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 4096 {
        return Err(retention_error("推演回收记录无效"));
    }
    let value: serde_json::Value = serde_json::from_slice(
        &fs::read(marker).map_err(|error| SimulationError::io("无法读取推演回收记录", error))?,
    )
    .map_err(|error| retention_error(error.to_string()))?;
    if value["version"] != 1
        || value["kind"] != "simulation-retirement"
        || value["root"].as_str() != root.to_str()
    {
        return Err(retention_error("推演回收目录不属于当前数据目录"));
    }
    Ok(())
}
