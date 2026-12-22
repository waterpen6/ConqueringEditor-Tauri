use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use domain::CommandError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

const MAX_BATCH_ENTRIES: usize = 100;
const MAX_QUEUE_ENTRIES: usize = 500;
const MAX_ENTRY_BYTES: usize = 512 * 1024;
const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_FILES: usize = 8;
const MAX_TOTAL_BYTES: u64 = 80 * 1024 * 1024;
const DETAILS_BUDGET_BYTES: usize = 64 * 1024;
const LOG_FILE_PREFIX: &str = "editor_";
const LOG_FILE_EXTENSION: &str = ".jsonl";
const MAX_VIEW_ENTRIES: usize = 1_000;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientLogEntry {
    pub timestamp: String,
    pub level: String,
    pub module: String,
    pub message: String,
    #[serde(default)]
    pub details: Value,
    #[serde(default)]
    pub stack: String,
    #[serde(default = "default_thread")]
    pub thread: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogAppendReceipt {
    pub accepted_entries: usize,
    pub written_bytes: u64,
    pub active_file_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogStatus {
    pub directory_path: String,
    pub active_file_path: String,
    pub current_file_bytes: u64,
    pub max_entry_bytes: usize,
    pub max_file_bytes: u64,
    pub max_files: usize,
    pub max_queue_entries: usize,
    pub max_total_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogRecord {
    pub timestamp: String,
    pub received_at_unix_ms: u64,
    pub level: String,
    pub module: String,
    pub message: String,
    pub details: Value,
    pub stack: String,
    pub thread: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogOverview {
    pub entries: Vec<AppLogRecord>,
    pub total_entries: u64,
    pub skipped_entries: u64,
    pub file_count: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogExportReceipt {
    pub path: String,
    pub file_count: usize,
    pub entry_count: u64,
    pub total_bytes: u64,
    pub skipped_entries: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogClearReceipt {
    pub removed_files: usize,
    pub removed_bytes: u64,
    pub active_file_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredAppLogRecord {
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    received_at_unix_ms: u64,
    #[serde(default)]
    level: String,
    #[serde(default)]
    module: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    details: Value,
    #[serde(default)]
    stack: String,
    #[serde(default)]
    thread: String,
}

#[derive(Clone)]
pub struct AppLogService {
    inner: Arc<Mutex<LogWriter>>,
}

struct LogWriter {
    directory: PathBuf,
    session_id: String,
    segment: u32,
    active_path: PathBuf,
    active_file: BufWriter<File>,
    current_bytes: u64,
}

impl AppLogService {
    pub fn new(directory: PathBuf) -> Result<Self, CommandError> {
        ensure_log_directory(&directory)?;
        let directory = fs::canonicalize(&directory)
            .map_err(|error| logging_error(format!("无法解析应用日志目录：{error}")))?;
        let session_id = format!("{}-{}", unix_millis(), std::process::id());
        let (active_path, active_file) = create_log_file(&directory, &session_id, 0)?;
        let mut writer = LogWriter {
            directory,
            session_id,
            segment: 0,
            active_path,
            active_file: BufWriter::new(active_file),
            current_bytes: 0,
        };
        writer.enforce_retention()?;
        Ok(Self {
            inner: Arc::new(Mutex::new(writer)),
        })
    }

    pub fn append(
        &self,
        entries: Vec<ClientLogEntry>,
    ) -> Result<AppLogAppendReceipt, CommandError> {
        if entries.len() > MAX_BATCH_ENTRIES {
            return Err(CommandError::new(
                "APP_LOG_BATCH_TOO_LARGE",
                format!("单批应用日志不能超过 {MAX_BATCH_ENTRIES} 条"),
                false,
            )
            .field("entries"));
        }
        let mut writer = self
            .inner
            .lock()
            .map_err(|_| logging_error("应用日志写入锁已损坏"))?;
        let mut written_bytes = 0_u64;
        for entry in entries.iter().map(normalize_entry) {
            written_bytes += writer.append_entry(entry)?;
        }
        writer
            .active_file
            .flush()
            .map_err(|error| logging_error(format!("刷新应用日志失败：{error}")))?;
        writer
            .active_file
            .get_ref()
            .sync_data()
            .map_err(|error| logging_error(format!("同步应用日志失败：{error}")))?;
        Ok(AppLogAppendReceipt {
            accepted_entries: entries.len(),
            written_bytes,
            active_file_path: display_path(&writer.active_path),
        })
    }

    pub fn status(&self) -> Result<AppLogStatus, CommandError> {
        let writer = self
            .inner
            .lock()
            .map_err(|_| logging_error("应用日志状态锁已损坏"))?;
        Ok(writer.status())
    }

    pub fn overview(&self, limit: usize) -> Result<AppLogOverview, CommandError> {
        let mut writer = self
            .inner
            .lock()
            .map_err(|_| logging_error("应用日志读取锁已损坏"))?;
        writer.flush_and_sync()?;
        let mut files = collect_log_files(&writer.directory)?;
        files.sort_by_key(|entry| (entry.modified_millis, entry.path.clone()));
        let file_count = files.len();
        let total_bytes = files.iter().map(|entry| entry.bytes).sum();
        let mut entries = VecDeque::with_capacity(limit.min(MAX_VIEW_ENTRIES));
        let mut total_entries = 0_u64;
        let mut skipped_entries = 0_u64;
        let limit = limit.clamp(1, MAX_VIEW_ENTRIES);
        for retained in &files {
            let file = File::open(&retained.path)
                .map_err(|error| logging_error(format!("无法打开应用日志：{error}")))?;
            let file_name = retained
                .path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_owned();
            for line in BufReader::new(file).lines() {
                let line = match line {
                    Ok(line) => line,
                    Err(_) => {
                        skipped_entries = skipped_entries.saturating_add(1);
                        continue;
                    }
                };
                let stored = match serde_json::from_str::<StoredAppLogRecord>(&line) {
                    Ok(stored) => stored,
                    Err(_) => {
                        skipped_entries = skipped_entries.saturating_add(1);
                        continue;
                    }
                };
                total_entries = total_entries.saturating_add(1);
                if entries.len() == limit {
                    entries.pop_front();
                }
                entries.push_back(AppLogRecord {
                    timestamp: stored.timestamp,
                    received_at_unix_ms: stored.received_at_unix_ms,
                    level: normalize_level(&stored.level).into(),
                    module: stored.module,
                    message: stored.message,
                    details: stored.details,
                    stack: stored.stack,
                    thread: stored.thread,
                    file_name: file_name.clone(),
                });
            }
        }
        Ok(AppLogOverview {
            entries: entries.into_iter().rev().collect(),
            total_entries,
            skipped_entries,
            file_count,
            total_bytes,
        })
    }

    pub fn export(&self, path: &str, hours: u32) -> Result<AppLogExportReceipt, CommandError> {
        if ![1, 6, 12, 24, 360, 720].contains(&hours) {
            return Err(logging_error("日志导出范围必须为 1、6、12、24 小时或 15、30 天"));
        }
        let end = u64::try_from(unix_millis()).map_err(|_| logging_error("系统时间超出日志导出范围"))?;
        let start = end.saturating_sub(u64::from(hours) * 60 * 60 * 1000);
        let mut writer = self
            .inner
            .lock()
            .map_err(|_| logging_error("应用日志导出锁已损坏"))?;
        writer.flush_and_sync()?;
        let target = resolve_log_export_target(path, &writer.directory)?;
        let mut files = collect_log_files(&writer.directory)?;
        files.sort_by_key(|entry| (entry.modified_millis, entry.path.clone()));
        let capacity = files
            .iter()
            .map(|entry| entry.bytes)
            .sum::<u64>()
            .min(MAX_TOTAL_BYTES) as usize;
        let mut bytes = Vec::with_capacity(capacity);
        let mut entry_count = 0_u64;
        let mut file_count = 0;
        let mut skipped_entries = 0;
        for retained in &files {
            let file_bytes = fs::read(&retained.path)
                .map_err(|error| logging_error(format!("读取待导出的应用日志失败：{error}")))?;
            let before_count = entry_count;
            for line in file_bytes.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) {
                let record = serde_json::from_slice::<StoredAppLogRecord>(line).ok();
                let timestamp = record.and_then(|record| {
                    if record.received_at_unix_ms > 0 { return Some(record.received_at_unix_ms); }
                    if let Some(value) = record.timestamp.strip_prefix("unix-ms:") { return value.parse::<u64>().ok(); }
                    time::OffsetDateTime::parse(&record.timestamp, &time::format_description::well_known::Rfc3339)
                        .ok().and_then(|value| u64::try_from(value.unix_timestamp_nanos() / 1_000_000).ok())
                });
                let Some(timestamp) = timestamp else { skipped_entries += 1; continue; };
                if timestamp < start || timestamp > end { continue; }
                bytes.extend_from_slice(line);
                bytes.push(b'\n');
                entry_count += 1;
            }
            if entry_count > before_count { file_count += 1; }
        }
        storage::write_atomic(&target, &bytes).map_err(|error| {
            logging_error(format!("无法导出应用日志（{}）：{}", error.code, error.message))
        })?;
        Ok(AppLogExportReceipt {
            path: display_path(&target),
            file_count,
            entry_count,
            total_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            skipped_entries,
        })
    }

    pub fn clear(&self) -> Result<AppLogClearReceipt, CommandError> {
        let mut writer = self
            .inner
            .lock()
            .map_err(|_| logging_error("应用日志清理锁已损坏"))?;
        writer.flush_and_sync()?;
        writer.segment = writer.segment.saturating_add(1);
        let (active_path, active_file) =
            create_log_file(&writer.directory, &writer.session_id, writer.segment)?;
        writer.active_path = active_path;
        writer.active_file = BufWriter::new(active_file);
        writer.current_bytes = 0;
        let files = collect_log_files(&writer.directory)?;
        let mut removed_files = 0_usize;
        let mut removed_bytes = 0_u64;
        for retained in files {
            if retained.path == writer.active_path {
                continue;
            }
            fs::remove_file(&retained.path)
                .map_err(|error| logging_error(format!("清理应用日志失败：{error}")))?;
            removed_files = removed_files.saturating_add(1);
            removed_bytes = removed_bytes.saturating_add(retained.bytes);
        }
        Ok(AppLogClearReceipt {
            removed_files,
            removed_bytes,
            active_file_path: display_path(&writer.active_path),
        })
    }

    pub fn append_backend(
        &self,
        level: &str,
        module: &str,
        message: &str,
        details: Value,
    ) -> Result<(), CommandError> {
        let entry = ClientLogEntry {
            timestamp: format!("unix-ms:{}", unix_millis()),
            level: level.to_owned(),
            module: module.to_owned(),
            message: message.to_owned(),
            details,
            stack: String::new(),
            thread: "backend".into(),
        };
        self.append(vec![entry]).map(|_| ())
    }
}

pub fn install_panic_hook(logger: AppLogService) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let payload = panic_info
            .payload()
            .downcast_ref::<&str>()
            .map(|value| (*value).to_owned())
            .or_else(|| panic_info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "后端发生未知 panic".into());
        let location = panic_info.location().map(|location| {
            json!({
                "file": location.file(),
                "line": location.line(),
                "column": location.column(),
            })
        });
        let _ = logger.append_backend(
            "ERROR",
            "runtime",
            "Tauri 后端发生未捕获异常",
            json!({ "location": location, "payload": payload }),
        );
        previous(panic_info);
    }));
}

impl LogWriter {
    fn flush_and_sync(&mut self) -> Result<(), CommandError> {
        self.active_file
            .flush()
            .map_err(|error| logging_error(format!("刷新应用日志失败：{error}")))?;
        self.active_file
            .get_ref()
            .sync_data()
            .map_err(|error| logging_error(format!("同步应用日志失败：{error}")))
    }

    fn append_entry(&mut self, mut entry: Value) -> Result<u64, CommandError> {
        let mut line = serde_json::to_vec(&entry)
            .map_err(|error| logging_error(format!("序列化应用日志失败：{error}")))?;
        if line.len() + 1 > MAX_ENTRY_BYTES {
            if let Some(object) = entry.as_object_mut() {
                object.insert("details".into(), Value::String("[Truncated]".into()));
                object.insert("stack".into(), Value::String("[Truncated]".into()));
            }
            line = serde_json::to_vec(&entry)
                .map_err(|error| logging_error(format!("压缩应用日志失败：{error}")))?;
        }
        if line.len() + 1 > MAX_ENTRY_BYTES {
            return Err(CommandError::new(
                "APP_LOG_ENTRY_TOO_LARGE",
                "单条应用日志超过 512 KiB 限制",
                false,
            ));
        }
        line.push(b'\n');
        let line_bytes = u64::try_from(line.len()).unwrap_or(u64::MAX);
        if self.current_bytes > 0 && self.current_bytes.saturating_add(line_bytes) > MAX_FILE_BYTES
        {
            self.rotate()?;
        }
        self.active_file
            .write_all(&line)
            .map_err(|error| logging_error(format!("写入应用日志失败：{error}")))?;
        self.current_bytes = self.current_bytes.saturating_add(line_bytes);
        Ok(line_bytes)
    }

    fn rotate(&mut self) -> Result<(), CommandError> {
        self.active_file
            .flush()
            .map_err(|error| logging_error(format!("轮转前刷新应用日志失败：{error}")))?;
        self.segment = self.segment.saturating_add(1);
        let (path, file) = create_log_file(&self.directory, &self.session_id, self.segment)?;
        self.active_path = path;
        self.active_file = BufWriter::new(file);
        self.current_bytes = 0;
        self.enforce_retention()
    }

    fn status(&self) -> AppLogStatus {
        AppLogStatus {
            directory_path: display_path(&self.directory),
            active_file_path: display_path(&self.active_path),
            current_file_bytes: self.current_bytes,
            max_entry_bytes: MAX_ENTRY_BYTES,
            max_file_bytes: MAX_FILE_BYTES,
            max_files: MAX_FILES,
            max_queue_entries: MAX_QUEUE_ENTRIES,
            max_total_bytes: MAX_TOTAL_BYTES,
        }
    }

    fn enforce_retention(&mut self) -> Result<(), CommandError> {
        let mut files = collect_log_files(&self.directory)?;
        let mut total_bytes = files.iter().map(|entry| entry.bytes).sum::<u64>();
        files.sort_by_key(|entry| (entry.modified_millis, entry.path.clone()));
        let mut file_count = files.len();
        for entry in files {
            if file_count <= MAX_FILES && total_bytes <= MAX_TOTAL_BYTES {
                break;
            }
            if entry.path == self.active_path {
                continue;
            }
            fs::remove_file(&entry.path)
                .map_err(|error| logging_error(format!("清理过期应用日志失败：{error}")))?;
            file_count = file_count.saturating_sub(1);
            total_bytes = total_bytes.saturating_sub(entry.bytes);
        }
        Ok(())
    }
}

struct RetainedLogFile {
    path: PathBuf,
    bytes: u64,
    modified_millis: u128,
}

fn ensure_log_directory(directory: &Path) -> Result<(), CommandError> {
    if let Ok(metadata) = fs::symlink_metadata(directory) {
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(logging_error(
                "应用日志路径必须是普通目录，不能是符号链接或文件",
            ));
        }
    }
    fs::create_dir_all(directory)
        .map_err(|error| logging_error(format!("创建应用日志目录失败：{error}")))
}

fn create_log_file(
    directory: &Path,
    session_id: &str,
    segment: u32,
) -> Result<(PathBuf, File), CommandError> {
    for collision in 0..100_u32 {
        let segment_suffix = if segment == 0 {
            String::new()
        } else {
            format!("_{segment:03}")
        };
        let collision_suffix = if collision == 0 {
            String::new()
        } else {
            format!("_{collision:02}")
        };
        let path = directory.join(format!(
            "{LOG_FILE_PREFIX}{session_id}{segment_suffix}{collision_suffix}{LOG_FILE_EXTENSION}"
        ));
        match OpenOptions::new().create_new(true).append(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(logging_error(format!("创建应用日志文件失败：{error}"))),
        }
    }
    Err(logging_error("无法为本次会话分配唯一的应用日志文件"))
}

fn collect_log_files(directory: &Path) -> Result<Vec<RetainedLogFile>, CommandError> {
    let mut files = Vec::new();
    let entries = fs::read_dir(directory)
        .map_err(|error| logging_error(format!("读取应用日志目录失败：{error}")))?;
    for entry in entries {
        let entry = entry.map_err(|error| logging_error(format!("读取应用日志项失败：{error}")))?;
        let file_type = entry
            .file_type()
            .map_err(|error| logging_error(format!("读取应用日志类型失败：{error}")))?;
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(LOG_FILE_PREFIX) || !name.ends_with(LOG_FILE_EXTENSION) {
            continue;
        }
        let metadata = entry
            .metadata()
            .map_err(|error| logging_error(format!("读取应用日志元数据失败：{error}")))?;
        let modified_millis = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_millis());
        files.push(RetainedLogFile {
            path: entry.path(),
            bytes: metadata.len(),
            modified_millis,
        });
    }
    Ok(files)
}

fn display_path(path: &Path) -> String {
    let serialized = path.to_string_lossy().into_owned();
    let folded = serialized.to_ascii_uppercase();
    if folded.starts_with(r"\\?\UNC\") {
        return format!(r"\\{}", &serialized[r"\\?\UNC\".len()..]);
    }
    if let Some(stripped) = serialized.strip_prefix(r"\\?\") {
        return stripped.to_owned();
    }
    if folded.starts_with("//?/UNC/") {
        return format!("//{}", &serialized["//?/UNC/".len()..]);
    }
    if let Some(stripped) = serialized.strip_prefix("//?/") {
        return stripped.to_owned();
    }
    serialized
}

fn resolve_log_export_target(value: &str, log_directory: &Path) -> Result<PathBuf, CommandError> {
    let requested = PathBuf::from(value.trim());
    if value.trim().is_empty() || !requested.is_absolute() {
        return Err(CommandError::new(
            "APP_LOG_EXPORT_PATH_INVALID",
            "日志导出路径必须是绝对路径",
            false,
        )
        .field("path"));
    }
    let valid_extension = requested
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("jsonl"));
    if !valid_extension {
        return Err(CommandError::new(
            "APP_LOG_EXPORT_PATH_INVALID",
            "日志导出文件必须使用 .jsonl 扩展名",
            false,
        )
        .field("path"));
    }
    let file_name = requested
        .file_name()
        .ok_or_else(|| logging_error("日志导出路径缺少文件名"))?
        .to_owned();
    let parent = requested
        .parent()
        .ok_or_else(|| logging_error("日志导出路径缺少父目录"))?;
    let metadata = fs::symlink_metadata(parent)
        .map_err(|error| logging_error(format!("无法检查日志导出目录：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "APP_LOG_EXPORT_PATH_INVALID",
            "日志导出父路径必须是普通目录，不能是符号链接",
            false,
        )
        .field("path"));
    }
    let parent = fs::canonicalize(parent)
        .map_err(|error| logging_error(format!("无法解析日志导出目录：{error}")))?;
    if parent == log_directory {
        return Err(CommandError::new(
            "APP_LOG_EXPORT_PATH_INVALID",
            "日志导出文件不能写回应用日志管理目录",
            false,
        )
        .field("path"));
    }
    let target = parent.join(file_name);
    if let Ok(metadata) = fs::symlink_metadata(&target) {
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(CommandError::new(
                "APP_LOG_EXPORT_PATH_INVALID",
                "日志导出目标必须是普通文件，不能是符号链接或目录",
                false,
            )
            .field("path"));
        }
    }
    Ok(target)
}

fn normalize_entry(entry: &ClientLogEntry) -> Value {
    let mut details_budget = DETAILS_BUDGET_BYTES;
    json!({
        "timestamp": truncate_text(&entry.timestamp, 64),
        "receivedAtUnixMs": unix_millis(),
        "level": normalize_level(&entry.level),
        "module": sanitize_module(&entry.module),
        "message": truncate_text(&entry.message, 64 * 1024),
        "details": sanitize_json(&entry.details, 0, &mut details_budget),
        "stack": truncate_text(&entry.stack, 256 * 1024),
        "thread": truncate_text(&entry.thread, 32),
    })
}

fn sanitize_json(value: &Value, depth: usize, budget: &mut usize) -> Value {
    if *budget == 0 {
        return Value::String("[Truncated]".into());
    }
    if depth >= 6 {
        return Value::String("[MaxDepth]".into());
    }
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => {
            *budget = budget.saturating_sub(16);
            value.clone()
        }
        Value::String(text) => {
            let limit = (*budget).min(32 * 1024);
            let text = truncate_text(text, limit);
            *budget = budget.saturating_sub(text.len());
            Value::String(text)
        }
        Value::Array(values) => Value::Array(
            values
                .iter()
                .take(100)
                .map(|value| sanitize_json(value, depth + 1, budget))
                .collect(),
        ),
        Value::Object(values) => {
            let mut sanitized = Map::new();
            for (key, value) in values.iter().take(100) {
                if *budget == 0 {
                    break;
                }
                let key = truncate_text(key, 256);
                *budget = budget.saturating_sub(key.len());
                sanitized.insert(
                    key.clone(),
                    if is_sensitive_key(&key) {
                        Value::String("[REDACTED]".into())
                    } else {
                        sanitize_json(value, depth + 1, budget)
                    },
                );
            }
            Value::Object(sanitized)
        }
    }
}

fn normalize_level(level: &str) -> &'static str {
    match level.trim().to_ascii_uppercase().as_str() {
        "DEBUG" => "DEBUG",
        "WARN" => "WARN",
        "ERROR" => "ERROR",
        _ => "INFO",
    }
}

fn sanitize_module(module: &str) -> String {
    let value = module
        .trim()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let value = value.trim_matches('-');
    if value.is_empty() {
        "general".into()
    } else {
        truncate_text(value, 80)
    }
}

fn is_sensitive_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    [
        "password",
        "passwd",
        "token",
        "secret",
        "authorization",
        "cookie",
        "credential",
    ]
    .iter()
    .any(|candidate| key.contains(candidate))
}

fn truncate_text(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut boundary = max_bytes;
    while boundary > 0 && !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    value[..boundary].to_owned()
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

fn default_thread() -> String {
    "renderer".into()
}

fn logging_error(message: impl Into<String>) -> CommandError {
    CommandError::new("APP_LOG_IO_FAILED", message, true)
}
