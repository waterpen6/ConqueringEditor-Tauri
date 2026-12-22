use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use domain::CommandError;
use serde::{Deserialize, Serialize};

use crate::{
    path_security::is_link_like, validate_operation_id, working_copy::validate_batch_member,
    write_atomic,
};

const BATCH_MANIFEST_FILE: &str = ".conquering-editor-batch.json";
const BATCH_MANIFEST_KIND: &str = "working-copy-batch";
const BATCH_MANIFEST_VERSION: u32 = 1;
const MAX_BATCH_MANIFEST_BYTES: u64 = 64 * 1024;
pub(super) const MAX_BATCH_MEMBERS: usize = 64;
const MAX_RECOVERY_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum BatchManifestState {
    Prepared,
    Committing,
    Committed,
    Adopted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BatchManifest {
    version: u32,
    kind: String,
    operation_id: String,
    owner_pid: u32,
    state: BatchManifestState,
    members: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingCopyRecoveryStatus {
    PendingPartial,
    PendingAdoption,
    Adopted,
    Legacy,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopyRecoveryEntry {
    pub operation_id: Option<String>,
    pub path: PathBuf,
    pub status: WorkingCopyRecoveryStatus,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkingCopyRecoveryReport {
    pub entries: Vec<WorkingCopyRecoveryEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopyQuarantineReceipt {
    pub path: PathBuf,
}

impl WorkingCopyRecoveryReport {
    pub fn requires_attention(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.status,
                WorkingCopyRecoveryStatus::PendingPartial
                    | WorkingCopyRecoveryStatus::PendingAdoption
                    | WorkingCopyRecoveryStatus::Legacy
                    | WorkingCopyRecoveryStatus::Invalid
            )
        })
    }
}

pub(crate) fn create_batch_manifest(
    root: &Path,
    operation_id: &str,
    members: &BTreeSet<String>,
    state: BatchManifestState,
) -> Result<(), CommandError> {
    if members.is_empty() {
        return Err(recovery_error("批事务恢复清单至少必须包含一个成员"));
    }
    validate_operation_id(operation_id)
        .map_err(|_| recovery_error("批事务恢复清单的操作 ID 无效"))?;
    for member in members {
        validate_batch_member(member)
            .map_err(|_| recovery_error("批事务恢复清单包含无效成员名"))?;
    }
    let manifest = BatchManifest {
        version: BATCH_MANIFEST_VERSION,
        kind: BATCH_MANIFEST_KIND.into(),
        operation_id: operation_id.into(),
        owner_pid: std::process::id(),
        state,
        members: members.iter().cloned().collect(),
    };
    write_batch_manifest(root, &manifest)
}

pub(crate) fn transition_batch_manifest(
    root: &Path,
    expected: BatchManifestState,
    next: BatchManifestState,
) -> Result<(), CommandError> {
    let mut manifest = read_batch_manifest(root)?;
    if manifest.state == next {
        return Ok(());
    }
    if manifest.state != expected {
        return Err(recovery_error(format!(
            "批事务恢复清单状态不允许从 {:?} 转换到 {:?}",
            manifest.state, next
        )));
    }
    manifest.state = next;
    write_batch_manifest(root, &manifest)
}

pub fn scan_working_copy_recovery(
    transactions_root: &Path,
) -> Result<WorkingCopyRecoveryReport, CommandError> {
    let metadata = match fs::symlink_metadata(transactions_root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(WorkingCopyRecoveryReport::default());
        }
        Err(error) => {
            return Err(recovery_error(format!("无法读取批事务恢复目录：{error}")));
        }
    };
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(recovery_error("批事务恢复根路径必须是非符号链接目录"));
    }
    let root = fs::canonicalize(transactions_root)
        .map_err(|error| recovery_error(format!("无法解析批事务恢复目录：{error}")))?;
    let mut entries = Vec::new();
    for entry in fs::read_dir(&root)
        .map_err(|error| recovery_error(format!("无法枚举批事务恢复目录：{error}")))?
    {
        if entries.len() >= MAX_RECOVERY_ENTRIES {
            return Err(recovery_error(format!(
                "批事务恢复项数量不能超过 {MAX_RECOVERY_ENTRIES}"
            )));
        }
        entries
            .push(entry.map_err(|error| recovery_error(format!("无法读取批事务恢复项：{error}")))?);
    }
    entries.sort_by_key(|entry| entry.file_name());

    let mut report = WorkingCopyRecoveryReport::default();
    for entry in entries {
        report.entries.push(classify_recovery_entry(&root, &entry)?);
    }
    Ok(report)
}

pub fn mark_working_copy_recovery_adopted(
    transactions_root: &Path,
    operation_id: &str,
) -> Result<(), CommandError> {
    validate_operation_id(operation_id)
        .map_err(|_| resolution_error("待接管恢复项包含无效操作 ID"))?;
    let report = scan_working_copy_recovery(transactions_root)?;
    let entry = report
        .entries
        .iter()
        .find(|entry| {
            entry.operation_id.as_deref() == Some(operation_id)
                && entry.path.file_name().and_then(|name| name.to_str()) == Some(operation_id)
        })
        .ok_or_else(|| resolution_error("待接管批事务恢复项不存在或已移动"))?;
    match entry.status {
        WorkingCopyRecoveryStatus::Adopted => return Ok(()),
        WorkingCopyRecoveryStatus::PendingAdoption => {}
        _ => {
            return Err(resolution_error(
                "只有已提交且通过恢复清单复检的批事务才能确认接管",
            ));
        }
    }
    let manifest = read_batch_manifest(&entry.path)?;
    match manifest.state {
        BatchManifestState::Committing => {
            transition_batch_manifest(
                &entry.path,
                BatchManifestState::Committing,
                BatchManifestState::Committed,
            )?;
        }
        BatchManifestState::Committed => {}
        BatchManifestState::Adopted => return Ok(()),
        BatchManifestState::Prepared => {
            return Err(resolution_error("已启用批事务不能从 prepared 状态确认接管"));
        }
    }
    transition_batch_manifest(
        &entry.path,
        BatchManifestState::Committed,
        BatchManifestState::Adopted,
    )
    .map_err(|error| resolution_error(format!("无法持久化批事务接管状态：{}", error.message)))
}

pub fn quarantine_working_copy_recovery_entry(
    transactions_root: &Path,
    entry_name: &str,
    resolution_operation_id: &str,
) -> Result<WorkingCopyQuarantineReceipt, CommandError> {
    validate_operation_id(resolution_operation_id)
        .map_err(|_| resolution_error("恢复处置操作 ID 无效"))?;
    let (operation_id, phase) =
        recovery_entry_identity(entry_name).ok_or_else(|| resolution_error("恢复项名称无效"))?;
    let report = scan_working_copy_recovery(transactions_root)?;
    let entry = report
        .entries
        .iter()
        .find(|entry| entry.path.file_name().and_then(|name| name.to_str()) == Some(entry_name))
        .ok_or_else(|| resolution_error("恢复项不存在或已移动"))?;
    if matches!(
        entry.status,
        WorkingCopyRecoveryStatus::Invalid | WorkingCopyRecoveryStatus::Adopted
    ) {
        return Err(resolution_error(
            "无效或已接管的恢复项不能由自动处置接口移动",
        ));
    }

    let transactions_metadata = fs::symlink_metadata(transactions_root)
        .map_err(|error| resolution_error(format!("无法读取批事务恢复目录：{error}")))?;
    if is_link_like(&transactions_metadata) || !transactions_metadata.is_dir() {
        return Err(resolution_error("批事务恢复根路径必须是非符号链接目录"));
    }
    let transactions_root = fs::canonicalize(transactions_root)
        .map_err(|error| resolution_error(format!("无法解析批事务恢复目录：{error}")))?;
    let working_copy_root = transactions_root
        .parent()
        .ok_or_else(|| resolution_error("批事务恢复目录缺少工作副本父目录"))?;
    let quarantine_root = working_copy_root.join("quarantine");
    fs::create_dir_all(&quarantine_root)
        .map_err(|error| resolution_error(format!("无法创建工作副本隔离目录：{error}")))?;
    let quarantine_metadata = fs::symlink_metadata(&quarantine_root)
        .map_err(|error| resolution_error(format!("无法读取工作副本隔离目录：{error}")))?;
    if is_link_like(&quarantine_metadata) || !quarantine_metadata.is_dir() {
        return Err(resolution_error("工作副本隔离根路径必须是非符号链接目录"));
    }
    let quarantine_root = fs::canonicalize(&quarantine_root)
        .map_err(|error| resolution_error(format!("无法解析工作副本隔离目录：{error}")))?;
    if quarantine_root.parent() != Some(working_copy_root) {
        return Err(resolution_error("工作副本隔离目录越出受控根目录"));
    }
    let destination =
        quarantine_root.join(format!("{resolution_operation_id}-{operation_id}-{phase}"));
    if fs::symlink_metadata(&destination).is_ok() {
        return Err(resolution_error("恢复处置操作对应的隔离目标已存在"));
    }
    fs::rename(&entry.path, &destination)
        .map_err(|error| resolution_error(format!("无法将恢复项移入隔离目录：{error}")))?;
    Ok(WorkingCopyQuarantineReceipt { path: destination })
}

fn classify_recovery_entry(
    root: &Path,
    entry: &fs::DirEntry,
) -> Result<WorkingCopyRecoveryEntry, CommandError> {
    let path = entry.path();
    let file_name = entry.file_name();
    let Some(file_name) = file_name.to_str() else {
        return Ok(invalid_entry(path, None, "恢复项名称不是有效 UTF-8"));
    };
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| recovery_error(format!("无法读取批事务恢复项元数据：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Ok(invalid_entry(
            path,
            None,
            "批事务恢复项必须是非符号链接目录",
        ));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| recovery_error(format!("无法解析批事务恢复项：{error}")))?;
    if canonical.parent() != Some(root) {
        return Ok(invalid_entry(path, None, "批事务恢复项越出受控根目录"));
    }

    if let Some(operation_id) = partial_operation_id(file_name) {
        return classify_partial(path, operation_id);
    }
    if validate_operation_id(file_name).is_err() {
        return Ok(invalid_entry(path, None, "批事务恢复项名称不是有效操作 ID"));
    }
    classify_committed(path, file_name)
}

fn classify_partial(
    path: PathBuf,
    operation_id: &str,
) -> Result<WorkingCopyRecoveryEntry, CommandError> {
    if validate_operation_id(operation_id).is_err() {
        return Ok(invalid_entry(
            path,
            Some(operation_id.into()),
            "批事务暂存目录包含无效操作 ID",
        ));
    }
    let manifest = match read_optional_manifest(&path) {
        Ok(Some(manifest)) => manifest,
        Ok(None) => {
            return Ok(WorkingCopyRecoveryEntry {
                operation_id: Some(operation_id.into()),
                path,
                status: WorkingCopyRecoveryStatus::PendingPartial,
                message: "发现尚未写入恢复清单的批事务暂存目录；内容已保留，等待显式恢复或清理"
                    .into(),
            });
        }
        Err(error) => {
            return Ok(invalid_entry(
                path,
                Some(operation_id.into()),
                error.message,
            ));
        }
    };
    if let Err(message) = validate_manifest_location(&path, operation_id, &manifest, true) {
        return Ok(invalid_entry(path, Some(operation_id.into()), message));
    }
    Ok(WorkingCopyRecoveryEntry {
        operation_id: Some(operation_id.into()),
        path,
        status: WorkingCopyRecoveryStatus::PendingPartial,
        message: format!(
            "发现状态为 {:?} 的未完成批事务暂存目录；内容已保留",
            manifest.state
        ),
    })
}

fn classify_committed(
    path: PathBuf,
    operation_id: &str,
) -> Result<WorkingCopyRecoveryEntry, CommandError> {
    let manifest = match read_optional_manifest(&path) {
        Ok(Some(manifest)) => manifest,
        Ok(None) => {
            return Ok(WorkingCopyRecoveryEntry {
                operation_id: Some(operation_id.into()),
                path,
                status: WorkingCopyRecoveryStatus::Legacy,
                message: "发现旧版批事务目录；没有恢复清单，已保留且不会自动接管".into(),
            });
        }
        Err(error) => {
            return Ok(invalid_entry(
                path,
                Some(operation_id.into()),
                error.message,
            ));
        }
    };
    if let Err(message) = validate_manifest_location(&path, operation_id, &manifest, false) {
        return Ok(invalid_entry(path, Some(operation_id.into()), message));
    }
    let (status, message) = match manifest.state {
        BatchManifestState::Committing | BatchManifestState::Committed => (
            WorkingCopyRecoveryStatus::PendingAdoption,
            format!(
                "发现已启用但尚未确认接管的批事务（状态 {:?}）；内容已保留",
                manifest.state
            ),
        ),
        BatchManifestState::Adopted => (
            WorkingCopyRecoveryStatus::Adopted,
            "批事务已由命令层接管".into(),
        ),
        BatchManifestState::Prepared => {
            return Ok(invalid_entry(
                path,
                Some(operation_id.into()),
                "已启用批事务不能停留在 prepared 状态",
            ));
        }
    };
    Ok(WorkingCopyRecoveryEntry {
        operation_id: Some(operation_id.into()),
        path,
        status,
        message,
    })
}

fn validate_manifest_location(
    root: &Path,
    operation_id: &str,
    manifest: &BatchManifest,
    partial: bool,
) -> Result<(), String> {
    validate_batch_manifest(manifest)?;
    if manifest.operation_id != operation_id {
        return Err("批事务恢复清单的操作 ID 与目录名称不一致".into());
    }
    let state_matches = if partial {
        matches!(
            manifest.state,
            BatchManifestState::Prepared | BatchManifestState::Committing
        )
    } else {
        matches!(
            manifest.state,
            BatchManifestState::Committing
                | BatchManifestState::Committed
                | BatchManifestState::Adopted
        )
    };
    if !state_matches {
        return Err("批事务恢复清单状态与目录阶段不一致".into());
    }
    for member in &manifest.members {
        let member_path = root.join(member);
        let metadata = fs::symlink_metadata(&member_path)
            .map_err(|error| format!("无法读取批事务成员 {member}：{error}"))?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(format!("批事务成员 {member} 必须是非符号链接目录"));
        }
    }
    Ok(())
}

fn read_optional_manifest(root: &Path) -> Result<Option<BatchManifest>, CommandError> {
    match fs::symlink_metadata(root.join(BATCH_MANIFEST_FILE)) {
        Ok(_) => read_batch_manifest(root).map(Some),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(recovery_error(format!(
            "无法读取批事务恢复清单元数据：{error}"
        ))),
    }
}

fn read_batch_manifest(root: &Path) -> Result<BatchManifest, CommandError> {
    let path = root.join(BATCH_MANIFEST_FILE);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| recovery_error(format!("无法读取批事务恢复清单：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() > MAX_BATCH_MANIFEST_BYTES {
        return Err(recovery_error("批事务恢复清单不是受限大小的普通文件"));
    }
    let bytes = fs::read(&path)
        .map_err(|error| recovery_error(format!("无法读取批事务恢复清单：{error}")))?;
    if bytes.len() as u64 > MAX_BATCH_MANIFEST_BYTES {
        return Err(recovery_error("批事务恢复清单超过大小上限"));
    }
    let manifest = serde_json::from_slice::<BatchManifest>(&bytes)
        .map_err(|error| recovery_error(format!("批事务恢复清单 JSON 无效：{error}")))?;
    validate_batch_manifest(&manifest).map_err(recovery_error)?;
    Ok(manifest)
}

fn write_batch_manifest(root: &Path, manifest: &BatchManifest) -> Result<(), CommandError> {
    validate_batch_manifest(manifest).map_err(recovery_error)?;
    let mut bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|error| recovery_error(format!("无法编码批事务恢复清单：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_BATCH_MANIFEST_BYTES {
        return Err(recovery_error("批事务恢复清单超过大小上限"));
    }
    write_atomic(&root.join(BATCH_MANIFEST_FILE), &bytes)
        .map_err(|error| recovery_error(format!("无法持久化批事务恢复清单：{}", error.message)))
}

fn validate_batch_manifest(manifest: &BatchManifest) -> Result<(), String> {
    if manifest.version != BATCH_MANIFEST_VERSION || manifest.kind != BATCH_MANIFEST_KIND {
        return Err("批事务恢复清单版本或类型不受支持".into());
    }
    if manifest.owner_pid == 0 || validate_operation_id(&manifest.operation_id).is_err() {
        return Err("批事务恢复清单的进程或操作身份无效".into());
    }
    if manifest.members.is_empty() || manifest.members.len() > MAX_BATCH_MEMBERS {
        return Err("批事务恢复清单成员数量无效".into());
    }
    for member in &manifest.members {
        if validate_batch_member(member).is_err() {
            return Err("批事务恢复清单包含无效成员名".into());
        }
    }
    if manifest
        .members
        .windows(2)
        .any(|members| members[0] >= members[1])
    {
        return Err("批事务恢复清单成员必须严格排序且唯一".into());
    }
    Ok(())
}

fn partial_operation_id(file_name: &str) -> Option<&str> {
    file_name.strip_prefix('.')?.strip_suffix(".partial")
}

fn recovery_entry_identity(entry_name: &str) -> Option<(&str, &'static str)> {
    if let Some(operation_id) = partial_operation_id(entry_name) {
        return validate_operation_id(operation_id)
            .is_ok()
            .then_some((operation_id, "partial"));
    }
    validate_operation_id(entry_name)
        .is_ok()
        .then_some((entry_name, "committed"))
}

fn invalid_entry(
    path: PathBuf,
    operation_id: Option<String>,
    message: impl Into<String>,
) -> WorkingCopyRecoveryEntry {
    WorkingCopyRecoveryEntry {
        operation_id,
        path,
        status: WorkingCopyRecoveryStatus::Invalid,
        message: message.into(),
    }
}

fn recovery_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_RECOVERY_FAILED", message, true)
}

fn resolution_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_RECOVERY_RESOLUTION_FAILED", message, true)
}

