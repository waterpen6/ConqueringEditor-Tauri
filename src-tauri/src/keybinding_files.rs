use std::{fs, io::Read, path::PathBuf};

use domain::CommandError;

const MAX_PROFILE_BYTES: u64 = 512 * 1024;

#[tauri::command]
pub fn read_keybinding_profile_file(path: String) -> Result<String, CommandError> {
    let path = resolve_existing_json_file(&path)?;
    let metadata = fs::metadata(&path)
        .map_err(|error| profile_error(format!("无法读取快捷键配置文件元数据：{error}")))?;
    if metadata.len() > MAX_PROFILE_BYTES {
        return Err(CommandError::new(
            "KEYBINDING_PROFILE_TOO_LARGE",
            "快捷键配置文件不能超过 512 KiB",
            false,
        )
        .field("path"));
    }
    let file = fs::File::open(&path)
        .map_err(|error| profile_error(format!("无法打开快捷键配置文件：{error}")))?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_PROFILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| profile_error(format!("无法读取快捷键配置文件：{error}")))?;
    if bytes.len() as u64 > MAX_PROFILE_BYTES {
        return Err(CommandError::new(
            "KEYBINDING_PROFILE_TOO_LARGE",
            "快捷键配置文件不能超过 512 KiB",
            false,
        )
        .field("path"));
    }
    let content = String::from_utf8(bytes).map_err(|error| {
        CommandError::new(
            "KEYBINDING_PROFILE_ENCODING_INVALID",
            format!("快捷键配置文件必须使用 UTF-8 编码：{error}"),
            false,
        )
        .field("path")
    })?;
    serde_json::from_str::<serde_json::Value>(&content).map_err(|error| {
        CommandError::new(
            "KEYBINDING_PROFILE_JSON_INVALID",
            format!("快捷键配置文件不是有效的 JSON：{error}"),
            false,
        )
        .field("path")
    })?;
    Ok(content)
}

#[tauri::command]
pub fn write_keybinding_profile_file(
    path: String,
    contents: String,
) -> Result<String, CommandError> {
    if contents.len() as u64 > MAX_PROFILE_BYTES {
        return Err(CommandError::new(
            "KEYBINDING_PROFILE_TOO_LARGE",
            "快捷键配置文件不能超过 512 KiB",
            false,
        )
        .field("contents"));
    }
    let value = serde_json::from_str::<serde_json::Value>(&contents).map_err(|error| {
        CommandError::new(
            "KEYBINDING_PROFILE_JSON_INVALID",
            format!("拒绝写入无效的快捷键 JSON：{error}"),
            false,
        )
        .field("contents")
    })?;
    if !value.is_object() {
        return Err(CommandError::new(
            "KEYBINDING_PROFILE_JSON_INVALID",
            "快捷键配置 JSON 根节点必须是对象",
            false,
        )
        .field("contents"));
    }

    let target = resolve_json_export_target(&path)?;
    storage::write_atomic(&target, contents.as_bytes()).map_err(|error| {
        profile_error(format!(
            "无法原子写入快捷键配置文件（{}）：{}",
            error.code, error.message
        ))
    })?;
    Ok(target.to_string_lossy().into_owned())
}

fn resolve_existing_json_file(value: &str) -> Result<PathBuf, CommandError> {
    let requested = parse_absolute_json_path(value)?;
    let metadata = fs::symlink_metadata(&requested)
        .map_err(|error| profile_error(format!("无法检查快捷键配置文件：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(CommandError::new(
            "KEYBINDING_PROFILE_PATH_INVALID",
            "快捷键配置路径必须是普通 JSON 文件，不能是符号链接或目录",
            false,
        )
        .field("path"));
    }
    fs::canonicalize(&requested)
        .map_err(|error| profile_error(format!("无法解析快捷键配置文件：{error}")))
}

fn resolve_json_export_target(value: &str) -> Result<PathBuf, CommandError> {
    let requested = parse_absolute_json_path(value)?;
    let file_name = requested
        .file_name()
        .ok_or_else(|| invalid_profile_path("快捷键配置文件缺少文件名"))?
        .to_owned();
    let parent = requested
        .parent()
        .ok_or_else(|| invalid_profile_path("快捷键配置文件缺少父目录"))?;
    let parent_metadata = fs::symlink_metadata(parent)
        .map_err(|error| profile_error(format!("无法检查快捷键配置父目录：{error}")))?;
    if parent_metadata.file_type().is_symlink() || !parent_metadata.is_dir() {
        return Err(invalid_profile_path(
            "快捷键配置父路径必须是普通目录，不能是符号链接",
        ));
    }
    let parent = fs::canonicalize(parent)
        .map_err(|error| profile_error(format!("无法解析快捷键配置父目录：{error}")))?;
    let target = parent.join(file_name);
    if target.exists() {
        let metadata = fs::symlink_metadata(&target)
            .map_err(|error| profile_error(format!("无法检查已有快捷键配置文件：{error}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(invalid_profile_path(
                "已有快捷键配置目标必须是普通文件，不能是符号链接或目录",
            ));
        }
    }
    Ok(target)
}

fn parse_absolute_json_path(value: &str) -> Result<PathBuf, CommandError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(invalid_profile_path("快捷键配置路径不能为空"));
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err(invalid_profile_path("快捷键配置路径必须是绝对路径"));
    }
    let is_json = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    if !is_json {
        return Err(invalid_profile_path("快捷键配置文件必须使用 .json 扩展名"));
    }
    Ok(path)
}

fn invalid_profile_path(message: impl Into<String>) -> CommandError {
    CommandError::new("KEYBINDING_PROFILE_PATH_INVALID", message, false).field("path")
}

fn profile_error(message: impl Into<String>) -> CommandError {
    CommandError::new("KEYBINDING_PROFILE_IO_FAILED", message, true)
}
