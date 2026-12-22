
use std::{fs, io::Write, path::Path};

use domain::CommandError;

pub(super) const MAX_IMAGE_DIMENSION: u32 = 4096;
pub(super) const MAX_IMAGE_PIXELS: u64 = 16_777_216;

pub(super) fn write_new_file(path: &Path, bytes: &[u8]) -> Result<(), CommandError> {
    let parent = path
        .parent()
        .ok_or_else(|| invalid(format!("目标文件缺少父目录：{}", path.display())))?;
    fs::create_dir_all(parent)
        .map_err(|error| output_error(format!("无法创建目标目录 {}：{error}", parent.display())))?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| output_error(format!("无法创建目标文件 {}：{error}", path.display())))?;
    file.write_all(bytes)
        .and_then(|()| file.flush())
        .and_then(|()| file.sync_all())
        .map_err(|error| output_error(format!("无法刷新目标文件 {}：{error}", path.display())))
}

fn output_error(message: String) -> CommandError {
    CommandError::new("NATIVE_SOURCE_IO_FAILED", message, true)
}

pub(super) fn verify_child_path(root: &Path, child: &Path) -> Result<(), CommandError> {
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法解析工作副本根目录：{error}")))?;
    let canonical_child =
        fs::canonicalize(child).map_err(|error| invalid(format!("无法解析暂存子目录：{error}")))?;
    if canonical_child.parent() != Some(canonical_root.as_path()) {
        return Err(invalid("原生资源暂存目录越过工作副本根目录"));
    }
    Ok(())
}

pub(super) fn reject_unsafe_xml(source: &str, label: &str) -> Result<(), CommandError> {
    let lowered = source.to_ascii_lowercase();
    if lowered.contains("<!doctype") || lowered.contains("<!entity") {
        return Err(invalid(format!("{label} 不允许 DTD 或实体声明")));
    }
    Ok(())
}

pub(super) fn decode_utf8_xml<'a>(bytes: &'a [u8], label: &str) -> Result<&'a str, CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|error| invalid(format!("{label} 不是 UTF-8：{error}")))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    Ok(source.trim_start_matches(|value: char| value.is_ascii_whitespace()))
}

pub(super) fn read_i32_le(bytes: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

pub(super) fn replace_i32_le(bytes: &mut [u8], offset: usize, value: i32) -> Result<(), CommandError> {
    let target = bytes
        .get_mut(offset..offset.saturating_add(4))
        .ok_or_else(|| invalid("area 数据被截断"))?;
    target.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

#[cfg(unix)]
pub(super) fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
pub(super) fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

pub(super) fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_SOURCE", message, false)
}

pub(super) fn limit(message: impl Into<String>) -> CommandError {
    CommandError::new("NATIVE_SOURCE_LIMIT_EXCEEDED", message, false)
}
