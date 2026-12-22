use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use domain::CommandError;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemResourceSnapshot {
    pub captured_at_unix_ms: u64,
    pub process_cpu_percent: f64,
    pub process_physical_memory_bytes: u64,
    pub process_working_set_bytes: u64,
    pub system_memory_used_bytes: u64,
    pub system_memory_total_bytes: u64,
    pub disk_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub disk_available_bytes: u64,
    pub disk_path: String,
    pub project_directory_physical_bytes: Option<u64>,
}

#[derive(Clone)]
pub struct SystemResourceService {
    fallback_disk_path: PathBuf,
    cpu_history: Arc<Mutex<CpuSampleHistory>>,
    project_size_cache: Arc<Mutex<Option<ProjectDirectorySizeCache>>>,
}

#[derive(Default)]
struct CpuSampleHistory {
    system_ticks: Option<u64>,
    process_ticks_by_id: BTreeMap<u32, u64>,
}

struct ProjectDirectorySizeCache {
    path: PathBuf,
    physical_bytes: u64,
    sampled_at: Instant,
}



const PROJECT_SIZE_CACHE_TTL: Duration = Duration::from_secs(300);

impl SystemResourceService {
    pub fn invalidate_project_size_cache(&self) {
        if let Ok(mut cache) = self.project_size_cache.lock() { *cache = None; }
    }

    pub fn new(fallback_disk_path: PathBuf) -> Self {
        Self {
            fallback_disk_path,
            cpu_history: Arc::new(Mutex::new(CpuSampleHistory::default())),
            project_size_cache: Arc::new(Mutex::new(None)),
        }
    }

    pub fn snapshot(
        &self,
        requested_disk_path: Option<&Path>,
    ) -> Result<SystemResourceSnapshot, CommandError> {
        #[cfg(target_os = "windows")]
        {
            self.snapshot_windows(requested_disk_path)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = requested_disk_path;
            Err(CommandError::new(
                "SYSTEM_RESOURCE_UNSUPPORTED",
                "当前平台尚未实现系统资源采样",
                false,
            ))
        }
    }

    #[cfg(target_os = "windows")]
    fn snapshot_windows(
        &self,
        requested_disk_path: Option<&Path>,
    ) -> Result<SystemResourceSnapshot, CommandError> {
        let process_ids = current_process_tree_ids()?;
        let system_ticks = read_system_cpu_ticks()?;
        let (process_ticks_by_id, process_physical_memory_bytes, process_working_set_bytes) =
            read_process_tree_usage(&process_ids)?;
        let process_cpu_percent = {
            let mut history = self
                .cpu_history
                .lock()
                .map_err(|_| resource_error("CPU 采样状态锁已损坏"))?;
            let value = match history.system_ticks {
                Some(previous_system) => {
                    let system_delta = system_ticks.saturating_sub(previous_system);
                    let process_delta =
                        process_ticks_by_id
                            .iter()
                            .fold(0u64, |total, (process_id, current)| {
                                total.saturating_add(
                                    history
                                        .process_ticks_by_id
                                        .get(process_id)
                                        .map(|previous| current.saturating_sub(*previous))
                                        .unwrap_or(0),
                                )
                            });
                    if system_delta == 0 {
                        0.0
                    } else {
                        (process_delta as f64 / system_delta as f64 * 100.0).clamp(0.0, 100.0)
                    }
                }
                _ => 0.0,
            };
            history.system_ticks = Some(system_ticks);
            history.process_ticks_by_id = process_ticks_by_id;
            value
        };
        let (system_memory_used_bytes, system_memory_total_bytes) = read_system_memory_usage()?;
        let requested_path = requested_disk_path.unwrap_or(&self.fallback_disk_path);
        let disk_path = fs::canonicalize(requested_path).map_err(|error| {
            resource_error(format!(
                "无法解析工程目录 {}：{error}",
                requested_path.display()
            ))
        })?;
        if !disk_path.is_dir() {
            return Err(resource_error(format!(
                "工程目录不是文件夹：{}",
                disk_path.display()
            )));
        }
        let (disk_used_bytes, disk_total_bytes, disk_available_bytes) =
            read_disk_usage(&disk_path)?;
        let project_directory_physical_bytes = requested_disk_path
            .map(|_| self.project_directory_physical_size(&disk_path))
            .transpose()?;

        Ok(SystemResourceSnapshot {
            captured_at_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .min(u64::MAX as u128) as u64,
            process_cpu_percent,
            process_physical_memory_bytes,
            process_working_set_bytes,
            system_memory_used_bytes,
            system_memory_total_bytes,
            disk_used_bytes,
            disk_total_bytes,
            disk_available_bytes,
            disk_path: disk_path.to_string_lossy().into_owned(),
            project_directory_physical_bytes,
        })
    }

    #[cfg(target_os = "windows")]
    fn project_directory_physical_size(&self, path: &Path) -> Result<u64, CommandError> {
        {
            let cache = self
                .project_size_cache
                .lock()
                .map_err(|_| resource_error("工程目录占用缓存锁已损坏"))?;
            if let Some(cached) = cache.as_ref() {
                if cached.path == path && cached.sampled_at.elapsed() < PROJECT_SIZE_CACHE_TTL {
                    return Ok(cached.physical_bytes);
                }
            }
        }

        let physical_bytes = read_project_directory_physical_size(path)?;
        let mut cache = self
            .project_size_cache
            .lock()
            .map_err(|_| resource_error("工程目录占用缓存锁已损坏"))?;
        *cache = Some(ProjectDirectorySizeCache {
            path: path.to_path_buf(),
            physical_bytes,
            sampled_at: Instant::now(),
        });
        Ok(physical_bytes)
    }
}

#[cfg(target_os = "windows")]
fn read_system_cpu_ticks() -> Result<u64, CommandError> {
    use std::mem::zeroed;
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};

    unsafe {
        let mut idle: FILETIME = zeroed();
        let mut system_kernel: FILETIME = zeroed();
        let mut system_user: FILETIME = zeroed();
        if GetSystemTimes(&mut idle, &mut system_kernel, &mut system_user) == 0 {
            return Err(last_os_resource_error("无法读取系统 CPU 时间"));
        }

        Ok(filetime_ticks(system_kernel).saturating_add(filetime_ticks(system_user)))
    }
}

#[cfg(target_os = "windows")]
fn current_process_tree_ids() -> Result<Vec<u32>, CommandError> {
    use std::{
        collections::BTreeSet,
        mem::{size_of, zeroed},
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
    };

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(last_os_resource_error("无法枚举编辑器进程树"));
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut parents = Vec::new();
        if Process32FirstW(snapshot, &mut entry) == 0 {
            CloseHandle(snapshot);
            return Err(last_os_resource_error("无法读取编辑器进程树"));
        }
        loop {
            parents.push((entry.th32ProcessID, entry.th32ParentProcessID));
            if Process32NextW(snapshot, &mut entry) == 0 {
                break;
            }
        }
        CloseHandle(snapshot);

        let mut ids = BTreeSet::from([std::process::id()]);
        loop {
            let before = ids.len();
            for (process_id, parent_id) in &parents {
                if ids.contains(parent_id) {
                    ids.insert(*process_id);
                }
            }
            if ids.len() == before {
                break;
            }
        }
        Ok(ids.into_iter().collect())
    }
}

#[cfg(target_os = "windows")]
fn read_process_tree_usage(
    process_ids: &[u32],
) -> Result<(BTreeMap<u32, u64>, u64, u64), CommandError> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::{
            ProcessStatus::{
                GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
            },
            Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ},
        },
    };

    unsafe {
        let mut ticks_by_id = BTreeMap::new();
        let mut total_private_working_set = 0u64;
        let mut total_working_set = 0u64;
        let mut sampled = 0usize;
        for process_id in process_ids {
            let process_handle =
                OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, *process_id);
            if process_handle.is_null() {
                continue;
            }
            let mut creation: FILETIME = zeroed();
            let mut exit: FILETIME = zeroed();
            let mut kernel: FILETIME = zeroed();
            let mut user: FILETIME = zeroed();
            let times_available = GetProcessTimes(
                process_handle,
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            ) != 0;
            let mut memory: PROCESS_MEMORY_COUNTERS_EX2 = zeroed();
            memory.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            let memory_available = GetProcessMemoryInfo(
                process_handle,
                (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX2)
                    .cast::<PROCESS_MEMORY_COUNTERS>(),
                memory.cb,
            ) != 0;
            CloseHandle(process_handle);
            if times_available {
                ticks_by_id.insert(
                    *process_id,
                    filetime_ticks(kernel).saturating_add(filetime_ticks(user)),
                );
            }
            if memory_available {
                total_private_working_set = total_private_working_set
                    .saturating_add(memory.PrivateWorkingSetSize as u64);
                total_working_set =
                    total_working_set.saturating_add(memory.WorkingSetSize as u64);
            }
            if times_available || memory_available {
                sampled += 1;
            }
        }
        if sampled == 0 {
            return Err(last_os_resource_error("无法读取编辑器进程树资源"));
        }
        Ok((ticks_by_id, total_private_working_set, total_working_set))
    }
}

#[cfg(target_os = "windows")]
fn read_system_memory_usage() -> Result<(u64, u64), CommandError> {
    use std::mem::zeroed;
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    unsafe {
        let mut system: MEMORYSTATUSEX = zeroed();
        system.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut system) == 0 {
            return Err(last_os_resource_error("无法读取系统内存"));
        }
        Ok((
            system.ullTotalPhys.saturating_sub(system.ullAvailPhys),
            system.ullTotalPhys,
        ))
    }
}

#[cfg(target_os = "windows")]
fn read_disk_usage(path: &Path) -> Result<(u64, u64, u64), CommandError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide_path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut available_to_process = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(
            wide_path.as_ptr(),
            &mut available_to_process,
            &mut total,
            &mut total_free,
        ) == 0
        {
            return Err(last_os_resource_error("无法读取工程所在磁盘空间"));
        }
    }
    Ok((
        total.saturating_sub(total_free),
        total,
        available_to_process,
    ))
}

#[cfg(target_os = "windows")]
fn read_project_directory_physical_size(root: &Path) -> Result<u64, CommandError> {
    let mut pending_directories = vec![root.to_path_buf()];
    let mut physical_bytes = 0u64;

    while let Some(directory) = pending_directories.pop() {
        let entries = fs::read_dir(&directory).map_err(|error| {
            resource_error(format!("无法读取工程目录 {}：{error}", directory.display()))
        })?;
        for entry in entries {
            let entry = entry.map_err(|error| {
                resource_error(format!("无法枚举工程目录 {}：{error}", directory.display()))
            })?;
            let entry_path = entry.path();
            let metadata = match fs::symlink_metadata(&entry_path) {
                Ok(value) => value,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(resource_error(format!(
                        "无法读取工程条目 {}：{error}",
                        entry_path.display()
                    )))
                }
            };
            if is_windows_link_like(&metadata) {
                continue;
            }
            let file_type = metadata.file_type();
            if file_type.is_dir() {
                pending_directories.push(entry_path);
                continue;
            }
            if file_type.is_file() {
                physical_bytes =
                    physical_bytes.saturating_add(read_file_physical_size(&entry_path)?);
            }
        }
    }

    Ok(physical_bytes)
}



pub(super) fn read_editor_directory_physical_size(root: &Path) -> Result<(u64, u64), CommandError> {
    #[cfg(not(windows))]
    {
        let _ = root;
        Err(resource_error("当前平台尚未实现编辑器磁盘占用统计"))
    }
    #[cfg(windows)]
    {
        use std::collections::BTreeSet;
        let metadata = fs::symlink_metadata(root).map_err(|error| resource_error(error.to_string()))?;
        if !metadata.is_dir() || is_windows_link_like(&metadata) {
            return Err(resource_error("编辑器安装位置不是独立目录"));
        }
        let mut directories = vec![root.to_path_buf()];
        let mut identities = BTreeSet::new();
        let mut total = 0u64;
        let mut skipped = 0u64;
        let mut entries_seen = 0usize;
        while let Some(directory) = directories.pop() {
            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) if directory == root => return Err(resource_error(error.to_string())),
                Err(_) => { skipped += 1; continue; }
            };
            for entry in entries {
                entries_seen += 1;
                if entries_seen > 1_000_000 { return Ok((total, skipped + 1)); }
                let entry = match entry { Ok(entry) => entry, Err(_) => { skipped += 1; continue; } };
                let path = entry.path();
                let metadata = match fs::symlink_metadata(&path) {
                    Ok(metadata) => metadata,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(_) => { skipped += 1; continue; }
                };
                if is_windows_link_like(&metadata) { continue; }
                if metadata.is_dir() { directories.push(path); continue; }
                if !metadata.is_file() { continue; }
                let identity = match disk_file_identity(&path) {
                    Ok(identity) => identity,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(_) => { skipped += 1; continue; }
                };
                if identities.contains(&identity) { continue; }
                match read_file_physical_size(&path) {
                    Ok(bytes) => { identities.insert(identity); total = total.saturating_add(bytes); }
                    Err(_) => { skipped += 1; }
                }
            }
        }
        Ok((total, skipped))
    }
}

#[cfg(windows)]
fn disk_file_identity(path: &Path) -> std::io::Result<(u32, u64)> {
    use std::{mem::MaybeUninit, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}};
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_SHARE_DELETE, FILE_FLAG_OPEN_REPARSE_POINT};
    let file = fs::OpenOptions::new().access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    let mut info = MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::zeroed();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, info.as_mut_ptr()) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let info = unsafe { info.assume_init() };
    Ok((info.dwVolumeSerialNumber, (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)))
}

#[cfg(target_os = "windows")]
fn is_windows_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(target_os = "windows")]
fn read_file_physical_size(path: &Path) -> Result<u64, CommandError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{GetLastError, SetLastError},
        Storage::FileSystem::{GetCompressedFileSizeW, INVALID_FILE_SIZE},
    };

    let wide_path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut high = 0u32;
    unsafe {
        SetLastError(0);
        let low = GetCompressedFileSizeW(wide_path.as_ptr(), &mut high);
        let error_code = GetLastError();
        if low == INVALID_FILE_SIZE && error_code != 0 {
            let error = std::io::Error::from_raw_os_error(error_code as i32);
            if error.kind() == std::io::ErrorKind::NotFound {
                return Ok(0);
            }
            return Err(resource_error(format!(
                "无法读取文件物理占用 {}：{error}",
                path.display()
            )));
        }
        Ok((u64::from(high) << 32) | u64::from(low))
    }
}

#[cfg(target_os = "windows")]
fn filetime_ticks(value: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime)
}

#[cfg(target_os = "windows")]
fn last_os_resource_error(context: &str) -> CommandError {
    resource_error(format!("{context}：{}", std::io::Error::last_os_error()))
}

fn resource_error(message: impl Into<String>) -> CommandError {
    CommandError::new("SYSTEM_RESOURCE_SAMPLE_FAILED", message, true)
}
