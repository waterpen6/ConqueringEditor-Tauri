use std::{fs, io, os::windows::fs::MetadataExt, path::Path, time::Duration};

use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
};

use crate::app_logging::AppLogService;

pub fn start(logs: AppLogService) {
    let worker_logs = logs.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("installer-backup-cleanup".into())
        .spawn(move || run(&worker_logs))
    {
        report(&logs, &error);
    }
}

fn run(logs: &AppLogService) {
    let executable = match std::env::current_exe().and_then(fs::canonicalize) {
        Ok(path) => path,
        Err(error) => {
            report(logs, &error);
            return;
        }
    };
    let Some(install_directory) = executable.parent() else {
        return;
    };
    let directory = install_directory.join(".conquering-editor-update-backup");
    let mut last_error = String::new();
    loop {
        match clean(&directory) {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                let message = error.to_string();
                if message != last_error {
                    report(logs, &error);
                    last_error = message;
                }
                if error.kind() == io::ErrorKind::InvalidInput {
                    return;
                }
            }
        }
        std::thread::sleep(Duration::from_secs(60));
    }
}

fn clean(directory: &Path) -> io::Result<bool> {
    let metadata = match fs::symlink_metadata(directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error),
    };
    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "更新备份目录不是独立目录，已停止自动清理",
        ));
    }
    let Some(_guard) = InstallerMutex::acquire()? else {
        return Ok(false);
    };
    
    let mut unknown_entries = false;
    let mut first_error = None;
    for (index, entry) in fs::read_dir(directory)?.enumerate() {
        if index >= 256 {
            return Ok(false);
        }
        let path = entry?.path();
        let metadata = fs::symlink_metadata(&path)?;
        if !metadata.is_file()
            || metadata.file_attributes() & 0x400 != 0
            || path.extension().is_none_or(|extension| extension != "tmp")
        {
            unknown_entries = true;
            continue;
        }
        if let Err(error) = fs::remove_file(&path) {
            if error.kind() != io::ErrorKind::NotFound && first_error.is_none() {
                first_error = Some(error);
            }
        }
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    if !unknown_entries {
        fs::remove_dir(directory)?;
    }
    Ok(true)
}

struct InstallerMutex(HANDLE);

impl InstallerMutex {
    fn acquire() -> io::Result<Option<Self>> {
        let name: Vec<u16> = "Local\\ConqueringEditor-Installer\0"
            .encode_utf16()
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        match unsafe { WaitForSingleObject(handle, 0) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Some(Self(handle))),
            result => {
                let error = io::Error::last_os_error();
                unsafe { CloseHandle(handle) };
                if result == WAIT_TIMEOUT {
                    Ok(None)
                } else {
                    Err(error)
                }
            }
        }
    }
}

impl Drop for InstallerMutex {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn report(logs: &AppLogService, error: &io::Error) {
    if let Err(logging_error) = logs.append_backend(
        "WARN",
        "installer-cleanup",
        "更新备份暂未清理，原件保留；文件解除占用后会自动重试",
        serde_json::json!({ "error": error.to_string() }),
    ) {
        eprintln!("更新备份清理日志写入失败：{}", logging_error.message);
    }
}
