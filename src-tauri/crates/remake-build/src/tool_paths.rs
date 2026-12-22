use super::*;



pub(super) fn tool_path(path: &Path) -> Result<String, CommandError> {
    let original = normalize_gradle_path(path)?;
    #[cfg(windows)]
    if path.is_absolute() {
        return windows::alias(path).and_then(|path| normalize_gradle_path(&path));
    }
    Ok(original)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use fs2::FileExt;
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt, io::{AsRawHandle, FromRawHandle}};
    use windows_sys::Win32::{
        Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{CreateFileW, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING},
        System::IO::DeviceIoControl,
    };

    fn failure(error: impl std::fmt::Display) -> CommandError {
        CommandError::new("BUILD_PATH_ALIAS_FAILED",
            format!("无法准备工具链路径兼容入口，原工程保持不变：{error}"), true)
    }

    fn needs_alias(value: &std::ffi::OsStr) -> bool {
        value.encode_wide().any(|c| c > 127 || matches!(c, 32 | 37 | 33 | 38 | 40 | 41 | 94))
    }

    pub(super) fn alias(path: &Path) -> Result<PathBuf, CommandError> {
        
        
        let Some(directory) = path.ancestors().find(|part| {
            part.file_name().is_some_and(needs_alias) && part.is_dir()
        }) else { return Ok(path.to_path_buf()); };
        let target = fs::canonicalize(directory).map_err(failure)?;
        let suffix = path.strip_prefix(directory).map_err(failure)?;
        let profile = env::var_os("USERPROFILE").ok_or_else(|| failure("缺少用户目录"))?;
        let program_data = env::var_os("ProgramData").ok_or_else(|| failure("缺少公共应用数据目录"))?;
        let profile_hash = format!("{:x}", Sha256::digest(profile.to_string_lossy().as_bytes()));
        
        
        let root = PathBuf::from(program_data).join(format!("CE-paths-v1-{}", &profile_hash[..16]));
        if !root.as_os_str().as_encoded_bytes().is_ascii() {
            return Err(failure("系统公共应用数据目录不能作为英文工具链入口"));
        }
        fs::create_dir_all(&root).map_err(failure)?;
        let metadata = fs::symlink_metadata(&root).map_err(failure)?;
        if metadata.file_attributes() & 0x400 != 0 || !metadata.is_dir() {
            return Err(failure("工具链入口容器不是普通目录"));
        }
        let lock_path = root.join("aliases.lock");
        if let Ok(metadata) = fs::symlink_metadata(&lock_path) {
            if metadata.file_attributes() & 0x400 != 0 || !metadata.is_file() {
                return Err(failure("工具链入口锁必须是普通文件"));
            }
        }
        let lock = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true)
            .open(lock_path).map_err(failure)?;
        lock.lock_exclusive().map_err(failure)?;
        let identity = normalize_gradle_path(&target)?.to_lowercase();
        let name = format!("{:x}", Sha256::digest(identity.as_bytes()));
        let link = root.join(&name[..24]);
        match fs::symlink_metadata(&link) {
            Ok(metadata) if metadata.file_attributes() & 0x400 != 0 => {},
            Ok(_) => return Err(failure("工具链入口已被普通文件或目录占用")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => create_junction(&link, &target)?,
            Err(error) => return Err(failure(error)),
        }
        if fs::canonicalize(&link).map_err(failure)? != target {
            return Err(failure("工具链入口指向与原工程不一致"));
        }
        Ok(link.join(suffix))
    }

    fn create_junction(link: &Path, target: &Path) -> Result<(), CommandError> {
        
        
        let portable = native_path_string(target);
        let substitute = if let Some(unc) = portable.strip_prefix(r"\\") {
            format!(r"\??\UNC\{unc}")
        } else { format!(r"\??\{portable}") };
        let substitute = substitute.encode_utf16().collect::<Vec<_>>();
        let print = portable.encode_utf16().collect::<Vec<_>>();
        let data_bytes = 8 + (substitute.len() + print.len() + 2) * 2;
        if data_bytes + 8 > 16 * 1024 { return Err(failure("工具链入口路径过长")); }
        let mut record = Vec::with_capacity(data_bytes + 8);
        record.extend_from_slice(&0xA0000003_u32.to_le_bytes()); 
        for value in [data_bytes as u16, 0, 0, (substitute.len() * 2) as u16,
            ((substitute.len() + 1) * 2) as u16, (print.len() * 2) as u16] {
            record.extend_from_slice(&value.to_le_bytes());
        }
        for value in substitute.into_iter().chain([0]).chain(print).chain([0]) {
            record.extend_from_slice(&value.to_le_bytes());
        }
        fs::create_dir(link).map_err(failure)?;
        let result = (|| {
            let wide = link.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            let handle = unsafe { CreateFileW(wide.as_ptr(), GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS, std::ptr::null_mut()) };
            if handle == INVALID_HANDLE_VALUE { return Err(failure(io::Error::last_os_error())); }
            let file = unsafe { fs::File::from_raw_handle(handle) };
            let mut returned = 0;
            let success = unsafe { DeviceIoControl(file.as_raw_handle(), 0x000900A4,
                record.as_ptr().cast(), record.len() as u32, std::ptr::null_mut(), 0,
                &mut returned, std::ptr::null_mut()) };
            if success == 0 { return Err(failure(io::Error::last_os_error())); }
            Ok(())
        })();
        if result.is_err() {
            
            let _ = fs::remove_dir(link);
        }
        result
    }
}
