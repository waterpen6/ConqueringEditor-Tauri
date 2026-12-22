use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

use domain::CommandError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{path_security::is_link_like, validate_operation_id, write_atomic};

const MANIFEST_VERSION: u32 = 1;
const MAX_RELATIVE_PATH_BYTES: usize = 1024;
const MAX_FILE_BATCH_ENTRIES: usize = 100_000;
const MAX_FILE_BATCH_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct FileBatchExchange {
    _preparation_lock: crate::WorkingCopyRootLock,
    target_root: PathBuf,
    transaction: PathBuf,
    staging: PathBuf,
    backup: PathBuf,
    manifest: PathBuf,
    actions: BTreeMap<String, FileBatchAction>,
    expected_targets: BTreeMap<String, Option<String>>,
    cleanup_on_drop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileBatchExchangeResult {
    pub target_root: PathBuf,
    pub backup_path: PathBuf,
    pub manifest_path: PathBuf,
    pub applied_file_count: usize,
}

#[derive(Debug, Clone)]
pub struct CommittedFileChange {
    pub path: String,
    pub previous: Option<(u64, String)>,
    pub next: Option<(u64, String)>,
}

pub fn read_committed_file_batch_changes(target_root: &Path, transaction_root: &Path, operation_id: &str)
    -> Result<Vec<CommittedFileChange>, CommandError> {
    validate_operation_id(operation_id)?;
    let target = canonical_non_symlink_directory(target_root, "文件批事务目标")?;
    let transactions = canonical_non_symlink_directory(transaction_root, "文件批事务根")?;
    let transaction = canonical_non_symlink_directory(&transactions.join(operation_id), "文件批事务")?;
    if transaction.parent() != Some(transactions.as_path()) { return Err(recovery_error("文件批事务路径越界")); }
    let (manifest, _) = read_recovery_manifest(&transaction.join("manifest.json"))?;
    validate_recovery_manifest(operation_id, &transaction, &target, &manifest)?;
    if manifest.state != "committed" { return Err(recovery_error("文件批事务尚未提交")); }
    Ok(manifest.entries.into_iter().map(|entry| CommittedFileChange {
        path: entry.path,
        previous: entry.previous.map(|value| (value.byte_length, value.sha256)),
        next: entry.next.map(|value| (value.byte_length, value.sha256)),
    }).collect())
}

#[derive(Debug)]
struct FileBatchAction {
    relative_path: PathBuf,
    kind: FileBatchActionKind,
}

#[derive(Debug)]
enum FileBatchActionKind {
    Write(FileContract),
    Remove,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FileContract {
    byte_length: u64,
    sha256: String,
}

#[derive(Debug)]
struct PreparedEntry {
    relative_path: PathBuf,
    action: PreparedAction,
    previous: Option<FileContract>,
    move_backup: bool,
}

#[derive(Debug)]
enum PreparedAction {
    Write(FileContract),
    Remove,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FileBatchManifest {
    version: u32,
    state: String,
    target_root: String,
    entries: Vec<FileBatchManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FileBatchManifestEntry {
    path: String,
    action: String,
    previous: Option<FileContract>,
    next: Option<FileContract>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    move_backup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileBatchRecoveryEntry {
    pub operation_id: String,
    pub transaction_path: PathBuf,
    pub target_root: PathBuf,
    pub state: String,
    pub file_count: usize,
    pub manifest_sha256: Option<String>,
    pub recoverable: bool,
    pub requires_attention: bool,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileBatchRecoveryReport {
    pub entries: Vec<FileBatchRecoveryEntry>,
}

impl FileBatchRecoveryReport {
    pub fn requires_attention(&self) -> bool {
        self.entries.iter().any(|entry| entry.requires_attention)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileBatchRecoveryResult {
    pub operation_id: String,
    pub target_root: PathBuf,
    pub restored_file_count: usize,
    pub manifest_path: PathBuf,
}

pub fn prepare_file_batch_exchange(
    target_root: &Path,
    transaction_root: &Path,
    operation_id: &str,
) -> Result<FileBatchExchange, CommandError> {
    validate_operation_id(operation_id)?;
    let target_metadata = fs::symlink_metadata(target_root)
        .map_err(|error| transaction_error(format!("无法读取文件批事务目标：{error}")))?;
    if is_link_like(&target_metadata) || !target_metadata.is_dir() {
        return Err(transaction_error("文件批事务目标必须是非符号链接目录"));
    }
    let target_root = fs::canonicalize(target_root)
        .map_err(|error| transaction_error(format!("无法规范化文件批事务目标：{error}")))?;

    fs::create_dir_all(transaction_root)
        .map_err(|error| transaction_error(format!("无法创建文件批事务目录：{error}")))?;
    let transaction_metadata = fs::symlink_metadata(transaction_root)
        .map_err(|error| transaction_error(format!("无法读取文件批事务目录：{error}")))?;
    if is_link_like(&transaction_metadata) || !transaction_metadata.is_dir() {
        return Err(transaction_error("文件批事务目录必须是非符号链接目录"));
    }
    let transaction_root = fs::canonicalize(transaction_root)
        .map_err(|error| transaction_error(format!("无法规范化文件批事务目录：{error}")))?;
    if transaction_root.starts_with(&target_root) || target_root.starts_with(&transaction_root) {
        return Err(transaction_error("文件批事务目录与目标目录不能互相包含"));
    }

    let transaction = transaction_root.join(operation_id);
    let preparation_lock = crate::transaction_preparation::lock_transaction_preparation(&transaction_root)?;
    fs::create_dir(&transaction).map_err(|error| {
        transaction_error(format!("无法创建独立文件批事务，操作 ID 可能重复：{error}"))
    })?;
    let staging = transaction.join("staging");
    let backup = transaction.join("backup");
    if let Err(error) = fs::create_dir(&staging).and_then(|_| fs::create_dir(&backup)) {
        let _ = fs::remove_dir_all(&transaction);
        return Err(transaction_error(format!(
            "无法创建文件批事务暂存或备份目录：{error}"
        )));
    }

    Ok(FileBatchExchange {
        _preparation_lock: preparation_lock,
        target_root,
        manifest: transaction.join("manifest.json"),
        transaction,
        staging,
        backup,
        actions: BTreeMap::new(),
        expected_targets: BTreeMap::new(),
        cleanup_on_drop: true,
    })
}

impl FileBatchExchange {
    
    pub fn expect_target_sha256(&mut self, relative: &Path, expected: Option<&str>) -> Result<(), CommandError> {
        let (key, _) = normalized_relative_path(relative)?;
        if let Some(hash) = expected {
            validate_file_contract(&FileContract { byte_length: 0, sha256: hash.into() })?;
        }
        self.expected_targets.insert(key, expected.map(str::to_owned));
        Ok(())
    }

    pub fn stage_file(&mut self, relative: &Path, bytes: &[u8]) -> Result<(), CommandError> {
        let (key, relative_path) = normalized_relative_path(relative)?;
        if self
            .actions
            .get(&key)
            .is_some_and(|action| matches!(action.kind, FileBatchActionKind::Write(_)))
        {
            return Err(transaction_error(format!(
                "文件批事务重复写入路径 {}",
                relative_path.display()
            )));
        }
        if !self.actions.contains_key(&key) && self.actions.len() >= MAX_FILE_BATCH_ENTRIES {
            return Err(transaction_error(format!(
                "文件批事务条目数量超过 {MAX_FILE_BATCH_ENTRIES} 项"
            )));
        }
        let staging_path = self.staging.join(&relative_path);
        write_atomic(&staging_path, bytes).map_err(|error| {
            transaction_error(format!(
                "无法暂存文件批事务路径 {}：{}",
                relative_path.display(),
                error.message
            ))
        })?;
        self.actions.insert(
            key,
            FileBatchAction {
                relative_path,
                kind: FileBatchActionKind::Write(contract_bytes(bytes)),
            },
        );
        Ok(())
    }

    pub fn stage_files(&mut self, files: &[(PathBuf, Vec<u8>)]) -> Result<(), CommandError> {
        let mut staged = BTreeMap::new();
        for (relative, bytes) in files {
            let (key, relative_path) = normalized_relative_path(relative)?;
            if self.actions.contains_key(&key) || staged.contains_key(&key) {
                return Err(transaction_error("文件批事务重复暂存路径"));
            }
            staged.insert(key, FileBatchAction { relative_path, kind: FileBatchActionKind::Write(contract_bytes(bytes)) });
        }
        if self.actions.len() + staged.len() > MAX_FILE_BATCH_ENTRIES {
            return Err(transaction_error("文件批事务条目数量超过安全上限"));
        }
        
        
        run_file_batch(files, &|(relative, bytes)| {
            let path = checked_target_path(&self.staging, relative)?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|error| transaction_error(error.to_string()))?;
            }
            let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)
                .map_err(|error| transaction_error(error.to_string()))?;
            file.write_all(bytes).and_then(|_| file.sync_all())
                .map_err(|error| transaction_error(error.to_string()))
        })?;
        self.actions.extend(staged);
        Ok(())
    }

    pub fn stage_removal(&mut self, relative: &Path) -> Result<bool, CommandError> {
        let (key, relative_path) = normalized_relative_path(relative)?;
        if let Some(action) = self.actions.get(&key) {
            return match action.kind {
                FileBatchActionKind::Write(_) => Err(transaction_error(format!(
                    "文件批事务不能在写入后删除同一路径 {}",
                    relative_path.display()
                ))),
                FileBatchActionKind::Remove => Ok(false),
            };
        }
        let target = checked_target_path(&self.target_root, &relative_path)?;
        if !target.exists() {
            return Ok(false);
        }
        if self.actions.len() >= MAX_FILE_BATCH_ENTRIES {
            return Err(transaction_error(format!(
                "文件批事务条目数量超过 {MAX_FILE_BATCH_ENTRIES} 项"
            )));
        }
        self.actions.insert(
            key,
            FileBatchAction {
                relative_path,
                kind: FileBatchActionKind::Remove,
            },
        );
        Ok(true)
    }

    pub fn staging_root(&self) -> &Path {
        &self.staging
    }

    pub fn stage_removals(&mut self, paths: &[PathBuf]) -> Result<(), CommandError> {
        let mut staged = BTreeMap::new();
        for path in paths {
            let (key, relative_path) = normalized_relative_path(path)?;
            if self.actions.contains_key(&key) || staged.contains_key(&key) {
                return Err(transaction_error("文件批事务重复暂存删除路径"));
            }
            staged.insert(key, FileBatchAction { relative_path, kind: FileBatchActionKind::Remove });
        }
        if self.actions.len() + staged.len() > MAX_FILE_BATCH_ENTRIES {
            return Err(transaction_error("文件批事务条目数量超过安全上限"));
        }
        let actions = staged.values().collect::<Vec<_>>();
        run_file_batch(&actions, &|action| {
            let target = checked_target_path(&self.target_root, &action.relative_path)?;
            if !target.try_exists().map_err(|error| transaction_error(error.to_string()))? {
                return Err(transaction_error(format!("待删除文件已经消失：{}", action.relative_path.display())));
            }
            Ok(())
        })?;
        self.actions.extend(staged);
        Ok(())
    }

    pub fn commit(mut self) -> Result<FileBatchExchangeResult, CommandError> {
        let started = std::time::Instant::now();
        if self.actions.is_empty() {
            return Err(transaction_error("文件批事务没有任何受管文件操作"));
        }
        let entries = self.prepare_entries()?;
        trace_file_batch("prepared", started);
        
        
        self.write_manifest("preparing", &entries)?;
        self.cleanup_on_drop = false;
        self.back_up_entries(&entries)?;
        trace_file_batch("backed-up", started);
        self.write_manifest("prepared", &entries)?;

        let mut applied = Vec::with_capacity(entries.len());
        let mut first = 0;
        while first < entries.len() {
            let mut end = first;
            let mut bytes = 0u64;
            while end < entries.len() && end - first < 256 {
                let next = match &entries[end].action { PreparedAction::Write(file) => file.byte_length, PreparedAction::Remove => 0 };
                if end > first && bytes.saturating_add(next) > 32 * 1024 * 1024 { break; }
                bytes = bytes.saturating_add(next);
                end += 1;
            }
            
            
            applied.extend(first..end);
            if let Err(error) = run_file_batch(&entries[first..end], &|entry|
                self.apply_entry(entry).and_then(|_| self.verify_applied(entry))) {
                return Err(self.rollback_after_failure(&entries, &applied, error));
            }
            first = end;
        }
        if let Err(error) = self.write_manifest("committed", &entries) {
            return Err(self.rollback_after_failure(&entries, &applied, error));
        }
        trace_file_batch("committed", started);

        Ok(FileBatchExchangeResult {
            target_root: self.target_root.clone(),
            backup_path: self.backup.clone(),
            manifest_path: self.manifest.clone(),
            applied_file_count: entries.len(),
        })
    }

    fn prepare_entries(&self) -> Result<Vec<PreparedEntry>, CommandError> {
        if self.expected_targets.keys().any(|path| !self.actions.contains_key(path)) {
            return Err(transaction_error("基线校验路径没有对应的文件操作"));
        }
        let actions = self.actions.iter().collect::<Vec<_>>();
        run_file_batch(&actions, &|(key, action)| {
                let target = checked_target_path(&self.target_root, &action.relative_path)?;
                let previous = contract_optional_file(&target)?;
                if self.expected_targets.get(*key).is_some_and(|expected|
                    previous.as_ref().map(|value| &value.sha256) != expected.as_ref()) {
                    return Err(transaction_error(format!("受管文件在暂存后被外部修改，未应用事务：{}", action.relative_path.display())));
                }
                let prepared_action = match &action.kind {
                    FileBatchActionKind::Write(expected) => {
                        let staged = self.staging.join(&action.relative_path);
                        let actual = contract_required_file(&staged)?;
                        if &actual != expected {
                            return Err(transaction_error(format!(
                                "文件批事务暂存文件在提交前发生变化：{}",
                                action.relative_path.display()
                            )));
                        }
                        PreparedAction::Write(actual)
                    }
                    FileBatchActionKind::Remove => {
                        if previous.is_none() {
                            return Err(transaction_error(format!(
                                "待删除文件在提交前已经消失：{}",
                                action.relative_path.display()
                            )));
                        }
                        PreparedAction::Remove
                    }
                };
                Ok(PreparedEntry {
                    relative_path: action.relative_path.clone(),
                    action: prepared_action,
                    previous,
                    move_backup: false,
                })
            })
    }

    fn back_up_entries(&self, entries: &[PreparedEntry]) -> Result<(), CommandError> {
        back_up_prepared_entries(&self.target_root, &self.backup, entries)
    }

    fn apply_entry(&self, entry: &PreparedEntry) -> Result<(), CommandError> {
        let target = checked_target_path(&self.target_root, &entry.relative_path)?;
        if contract_optional_file(&target)? != entry.previous {
            return Err(transaction_error(format!(
                "受管文件在备份后被外部修改：{}",
                entry.relative_path.display()
            )));
        }
        match &entry.action {
            PreparedAction::Write(expected) => {
                let staged = self.staging.join(&entry.relative_path);
                let bytes = fs::read(&staged).map_err(|error| {
                    transaction_error(format!(
                        "无法读取文件批事务暂存文件 {}：{error}",
                        entry.relative_path.display()
                    ))
                })?;
                if contract_bytes(&bytes) != *expected {
                    return Err(transaction_error(format!(
                        "文件批事务暂存文件在应用前发生变化：{}",
                        entry.relative_path.display()
                    )));
                }
                write_atomic(&target, &bytes).map_err(|error| {
                    transaction_error(format!(
                        "无法原子替换受管文件 {}：{}",
                        entry.relative_path.display(),
                        error.message
                    ))
                })
            }
            PreparedAction::Remove => fs::remove_file(&target).map_err(|error| {
                transaction_error(format!(
                    "无法删除受管文件 {}：{error}",
                    entry.relative_path.display()
                ))
            }),
        }
    }

    fn verify_applied(&self, entry: &PreparedEntry) -> Result<(), CommandError> {
        if entry.move_backup && contract_optional_file(&self.backup.join(&entry.relative_path))? != entry.previous {
            return Err(transaction_error("移动删除后的原件备份校验失败"));
        }
        let target = checked_target_path(&self.target_root, &entry.relative_path)?;
        let actual = contract_optional_file(&target)?;
        let expected = match &entry.action {
            PreparedAction::Write(contract) => Some(contract.clone()),
            PreparedAction::Remove => None,
        };
        if actual != expected {
            return Err(transaction_error(format!(
                "受管文件应用后校验失败：{}",
                entry.relative_path.display()
            )));
        }
        Ok(())
    }

    fn rollback_after_failure(
        &self,
        entries: &[PreparedEntry],
        applied: &[usize],
        original: CommandError,
    ) -> CommandError {
        let mut rollback = Ok(());
        for index in applied.iter().rev() {
            if let Err(error) = self.restore_entry(&entries[*index]) {
                
                if rollback.is_ok() { rollback = Err(error); }
            }
        }
        let (state, detail, retryable) = match rollback {
            Ok(()) => (
                "rolledBack",
                format!("{}；已从独立备份逆序回滚", original.message),
                original.retryable,
            ),
            Err(rollback_error) => (
                "recoveryRequired",
                format!(
                    "{}；自动回滚失败：{}；必须从 {} 手工恢复",
                    original.message,
                    rollback_error.message,
                    self.backup.display()
                ),
                true,
            ),
        };
        let _ = self.write_manifest(state, entries);
        CommandError::new("DEPLOY_FILE_BATCH_FAILED", detail, retryable)
    }

    fn restore_entry(&self, entry: &PreparedEntry) -> Result<(), CommandError> {
        let target = checked_target_path(&self.target_root, &entry.relative_path)?;
        let actual = contract_optional_file(&target)?;
        if actual == entry.previous { return Ok(()); }
        if actual != recovery_next_contract(entry) {
            return Err(transaction_error(format!("回滚期间文件已被外部修改，保留该修改及备份：{}", entry.relative_path.display())));
        }
        if let Some(expected) = &entry.previous {
            let backup = self.backup.join(&entry.relative_path);
            let bytes = fs::read(&backup).map_err(|error| {
                transaction_error(format!(
                    "无法读取回滚备份 {}：{error}",
                    entry.relative_path.display()
                ))
            })?;
            if contract_bytes(&bytes) != *expected {
                return Err(transaction_error(format!(
                    "回滚备份校验失败：{}",
                    entry.relative_path.display()
                )));
            }
            write_atomic(&target, &bytes).map_err(|error| {
                transaction_error(format!(
                    "无法恢复受管文件 {}：{}",
                    entry.relative_path.display(),
                    error.message
                ))
            })?;
            if contract_required_file(&target)? != *expected {
                return Err(transaction_error(format!(
                    "受管文件回滚后校验失败：{}",
                    entry.relative_path.display()
                )));
            }
        } else if target.exists() {
            fs::remove_file(&target).map_err(|error| {
                transaction_error(format!(
                    "无法移除回滚前不存在的受管文件 {}：{error}",
                    entry.relative_path.display()
                ))
            })?;
        }
        Ok(())
    }

    fn write_manifest(&self, state: &str, entries: &[PreparedEntry]) -> Result<(), CommandError> {
        if entries.is_empty() || entries.len() > MAX_FILE_BATCH_ENTRIES {
            return Err(transaction_error(format!(
                "文件批事务清单条目数量必须在 1 到 {MAX_FILE_BATCH_ENTRIES} 之间"
            )));
        }
        let manifest = FileBatchManifest {
            version: MANIFEST_VERSION,
            state: state.to_owned(),
            target_root: self.target_root.to_string_lossy().into_owned(),
            entries: entries
                .iter()
                .map(|entry| FileBatchManifestEntry {
                    path: slash_path(&entry.relative_path),
                    action: match entry.action {
                        PreparedAction::Write(_) => "write".into(),
                        PreparedAction::Remove => "remove".into(),
                    },
                    previous: entry.previous.clone(),
                    move_backup: entry.move_backup,
                    next: match &entry.action {
                        PreparedAction::Write(contract) => Some(contract.clone()),
                        PreparedAction::Remove => None,
                    },
                })
                .collect(),
        };
        let mut bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|error| transaction_error(format!("无法编码文件批事务清单：{error}")))?;
        bytes.push(b'\n');
        if bytes.len() as u64 > MAX_FILE_BATCH_MANIFEST_BYTES {
            return Err(transaction_error(format!(
                "文件批事务清单超过 {} MiB 安全上限",
                MAX_FILE_BATCH_MANIFEST_BYTES / (1024 * 1024)
            )));
        }
        write_atomic(&self.manifest, &bytes).map_err(|error| {
            transaction_error(format!("无法写入文件批事务清单：{}", error.message))
        })
    }
}

fn trace_file_batch(phase: &str, started: std::time::Instant) {
    if let Some(path) = std::env::var_os("WC2_MAP_TRANSFER_TRACE") {
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "[file-batch] {phase} {}ms", started.elapsed().as_millis());
        }
    }
}

pub(crate) fn run_file_batch<T: Sync, R: Send>(items: &[T], operation: &(impl Fn(&T) -> Result<R, CommandError> + Sync)) -> Result<Vec<R>, CommandError> {
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(8).min(items.len());
    if workers <= 1 { return items.iter().map(operation).collect(); }
    std::thread::scope(|scope| {
        let handles = (0..workers).map(|worker| scope.spawn(move ||
            items.iter().enumerate().skip(worker).step_by(workers)
                .map(|(index, item)| operation(item).map(|value| (index, value)))
                .collect::<Result<Vec<_>, _>>())).collect::<Vec<_>>();
        let mut failure = None;
        let mut results = Vec::with_capacity(items.len());
        for handle in handles {
            match handle.join().unwrap_or_else(|_| Err(transaction_error("文件事务工作线程异常退出"))) {
                Ok(values) => results.extend(values),
                Err(error) => if failure.is_none() { failure = Some(error); },
            }
        }
        if let Some(error) = failure { return Err(error); }
        results.sort_unstable_by_key(|(index, _)| *index);
        Ok(results.into_iter().map(|(_, value)| value).collect())
    })
}

pub fn scan_file_batch_recovery(
    target_root: &Path,
    transaction_root: &Path,
) -> Result<FileBatchRecoveryReport, CommandError> {
    let target_root = canonical_non_symlink_directory(target_root, "文件批恢复目标")?;
    let transaction_root = match fs::symlink_metadata(transaction_root) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_dir() {
                return Err(recovery_error("文件批恢复事务根必须是非符号链接目录"));
            }
            fs::canonicalize(transaction_root)
                .map_err(|error| recovery_error(format!("无法规范化文件批恢复事务根：{error}")))?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(FileBatchRecoveryReport::default());
        }
        Err(error) => {
            return Err(recovery_error(format!("无法读取文件批恢复事务根：{error}")));
        }
    };
    if transaction_root.starts_with(&target_root) || target_root.starts_with(&transaction_root) {
        return Err(recovery_error("文件批恢复事务根与目标目录不能互相包含"));
    }

    let mut entries = Vec::new();
    for entry in fs::read_dir(&transaction_root)
        .map_err(|error| recovery_error(format!("无法扫描文件批恢复事务：{error}")))?
    {
        let entry =
            entry.map_err(|error| recovery_error(format!("无法读取恢复事务项：{error}")))?;
        let transaction_path = entry.path();
        let metadata = fs::symlink_metadata(&transaction_path)
            .map_err(|error| recovery_error(format!("无法读取恢复事务项元数据：{error}")))?;
        let operation_id = entry.file_name().to_string_lossy().into_owned();
        if !metadata.is_dir()
            || is_link_like(&metadata)
            || validate_operation_id(&operation_id).is_err()
        {
            entries.push(invalid_recovery_entry(
                operation_id,
                transaction_path,
                target_root.clone(),
                "invalid",
                "事务目录类型或操作 ID 无效",
            ));
            continue;
        }
        let manifest_path = transaction_path.join("manifest.json");
        match crate::transaction_preparation::quarantine_abandoned_preparation(
            &target_root, &transaction_root, &transaction_path, true,
        ) {
            Ok(Some(archived)) => {
                entries.push(FileBatchRecoveryEntry {
                    operation_id,
                    transaction_path: archived,
                    target_root: target_root.clone(),
                    state: "abandoned".into(),
                    file_count: 0,
                    manifest_sha256: None,
                    recoverable: false,
                    requires_attention: false,
                    message: "已自动隔离准备阶段中断的文件批事务，暂存文件完整保留，工程文件未改动".into(),
                });
                continue;
            },
            Ok(None) => {},
            Err(error) => {
                entries.push(invalid_recovery_entry(operation_id, transaction_path, target_root.clone(), "invalid", error.message));
                continue;
            },
        }
        let (manifest, manifest_sha256) = match read_recovery_manifest(&manifest_path) {
            Ok(result) => result,
            Err(error) => {
                entries.push(invalid_recovery_entry(
                    operation_id,
                    transaction_path,
                    target_root.clone(),
                    "invalid",
                    error.message,
                ));
                continue;
            }
        };
        let recoverable_state = matches!(manifest.state.as_str(), "preparing" | "prepared" | "recoveryRequired");
        let validation =
            validate_recovery_manifest(&operation_id, &transaction_path, &target_root, &manifest)
                .and_then(|_| {
                    if manifest.state == "preparing" {
                        audit_preparing_targets(&target_root, &recovery_prepared_entries(&manifest)?)
                    } else if recoverable_state {
                        audit_recovery_evidence(&target_root, &transaction_path, &manifest)
                    } else {
                        Ok(())
                    }
                });
        let validation_passed = validation.is_ok();
        let (recoverable, message) = match validation {
            Ok(()) if manifest.state == "preparing" => (
                true,
                "事务在备份阶段中断，已确认全部工程文件仍为原值，可安全结束或继续准备".into(),
            ),
            Ok(()) if recoverable_state => (
                true,
                "事务未确认提交完成，可在再次校验后恢复全部受管文件原值".into(),
            ),
            Ok(()) => (
                false,
                match manifest.state.as_str() {
                    "committed" => "事务已提交，仅保留审计备份".into(),
                    "rolledBack" => "事务已完成进程内回滚".into(),
                    "recovered" => "事务已恢复原值".into(),
                    _ => "事务状态未知，禁止自动处置".into(),
                },
            ),
            Err(error) => (false, error.message),
        };
        entries.push(FileBatchRecoveryEntry {
            operation_id,
            transaction_path,
            target_root: target_root.clone(),
            state: manifest.state,
            file_count: manifest.entries.len(),
            manifest_sha256: Some(manifest_sha256),
            recoverable,
            requires_attention: recoverable_state || !validation_passed,
            message,
        });
    }
    entries.sort_by(|left, right| left.operation_id.cmp(&right.operation_id));
    Ok(FileBatchRecoveryReport { entries })
}

pub fn recover_file_batch_exchange(
    target_root: &Path,
    transaction_root: &Path,
    operation_id: &str,
    expected_manifest_sha256: &str,
) -> Result<FileBatchRecoveryResult, CommandError> {
    validate_operation_id(operation_id).map_err(|_| recovery_error("文件批恢复操作 ID 无效"))?;
    let _guard = crate::transaction_preparation::lock_transaction_preparation(transaction_root)?;
    let report = scan_file_batch_recovery(target_root, transaction_root)?;
    let entry = report
        .entries
        .iter()
        .find(|entry| entry.operation_id == operation_id)
        .ok_or_else(|| recovery_error("文件批恢复事务不存在或已由其他操作处理"))?;
    if !entry.recoverable {
        return Err(recovery_error(format!(
            "文件批恢复事务不可恢复：{}",
            entry.message
        )));
    }
    if entry.manifest_sha256.as_deref() != Some(expected_manifest_sha256) {
        return Err(recovery_error(
            "文件批恢复清单已变化，请刷新恢复清单并重新确认",
        ));
    }

    let target_root = canonical_non_symlink_directory(target_root, "文件批恢复目标")?;
    let transaction = entry.transaction_path.clone();
    let manifest_path = transaction.join("manifest.json");
    let (mut manifest, actual_manifest_sha256) = read_recovery_manifest(&manifest_path)?;
    if actual_manifest_sha256 != expected_manifest_sha256 {
        return Err(recovery_error("文件批恢复清单在确认后发生变化，拒绝执行"));
    }
    validate_recovery_manifest(operation_id, &transaction, &target_root, &manifest)?;
    let prepared = recovery_prepared_entries(&manifest)?;
    if manifest.state == "preparing" {
        audit_preparing_targets(&target_root, &prepared)?;
        if read_recovery_manifest(&manifest_path)?.1 != expected_manifest_sha256 {
            return Err(recovery_error("结束备份准备前清单已变化"));
        }
        manifest.state = "recovered".into();
        write_recovery_manifest(&manifest_path, &manifest)?;
        return Ok(FileBatchRecoveryResult {
            operation_id: operation_id.to_owned(), target_root,
            restored_file_count: 0, manifest_path,
        });
    }
    let backup_root =
        canonical_non_symlink_directory(&transaction.join("backup"), "文件批恢复备份目录")?;
    let canonical_transaction =
        canonical_non_symlink_directory(&transaction, "文件批恢复事务目录")?;
    if backup_root.parent() != Some(canonical_transaction.as_path()) {
        return Err(recovery_error("文件批恢复备份目录不属于目标事务"));
    }

    audit_prepared_recovery_evidence(&target_root, &backup_root, &prepared)?;

    for entry in prepared.iter().rev() {
        restore_recovery_entry(&target_root, &backup_root, entry)?;
    }
    for entry in &prepared {
        let target = checked_target_path(&target_root, &entry.relative_path)?;
        if contract_optional_file(&target)? != entry.previous {
            return Err(recovery_error(format!(
                "文件批恢复后校验失败：{}",
                entry.relative_path.display()
            )));
        }
    }

    manifest.state = "recovered".into();
    write_recovery_manifest(&manifest_path, &manifest)?;
    Ok(FileBatchRecoveryResult {
        operation_id: operation_id.to_owned(),
        target_root,
        restored_file_count: prepared.len(),
        manifest_path,
    })
}

pub fn resume_file_batch_exchange(
    target_root: &Path,
    transaction_root: &Path,
    operation_id: &str,
    expected_manifest_sha256: &str,
) -> Result<FileBatchRecoveryResult, CommandError> {
    validate_operation_id(operation_id)?;
    let _guard = crate::transaction_preparation::lock_transaction_preparation(transaction_root)?;
    let report = scan_file_batch_recovery(target_root, transaction_root)?;
    let entry = report.entries.iter().find(|entry| entry.operation_id == operation_id
        && entry.recoverable && entry.manifest_sha256.as_deref() == Some(expected_manifest_sha256))
        .ok_or_else(|| recovery_error("待继续的文件事务已变化或证据不完整"))?;
    let target_root = canonical_non_symlink_directory(target_root, "继续部署的目标")?;
    let manifest_path = entry.transaction_path.join("manifest.json");
    let (mut manifest, mut hash) = read_recovery_manifest(&manifest_path)?;
    if hash != expected_manifest_sha256 { return Err(recovery_error("继续部署前清单已变化")); }
    validate_recovery_manifest(operation_id, &entry.transaction_path, &target_root, &manifest)?;
    let prepared = recovery_prepared_entries(&manifest)?;
    if manifest.state == "preparing" {
        audit_preparing_targets(&target_root, &prepared)?;
        let backup = canonical_non_symlink_directory(&entry.transaction_path.join("backup"), "部署备份目录")?;
        back_up_prepared_entries(&target_root, &backup, &prepared)?;
        audit_preparing_targets(&target_root, &prepared)?;
        if read_recovery_manifest(&manifest_path)?.1 != hash {
            return Err(recovery_error("补齐部署备份期间清单已变化"));
        }
        manifest.state = "prepared".into();
        hash = write_recovery_manifest(&manifest_path, &manifest)?;
    }
    audit_recovery_evidence(&target_root, &entry.transaction_path, &manifest)?;
    let staging_path = entry.transaction_path.join("staging");
    for item in &prepared {
        let target = checked_target_path(&target_root, &item.relative_path)?;
        if contract_optional_file(&target)? == recovery_next_contract(item) { continue; }
        if let PreparedAction::Write(expected) = &item.action {
            let staging = canonical_non_symlink_directory(&staging_path, "部署暂存副本")?;
            let staged = checked_target_path(&staging, &item.relative_path)?;
            if contract_required_file(&staged)? != *expected {
                return Err(recovery_error(format!("待继续部署的暂存文件校验失败：{}", item.relative_path.display())));
            }
        }
    }
    if read_recovery_manifest(&manifest_path)?.1 != hash {
        return Err(recovery_error("继续部署证据复检期间清单已变化"));
    }
    for item in &prepared {
        let target = checked_target_path(&target_root, &item.relative_path)?;
        let actual = contract_optional_file(&target)?;
        if actual == recovery_next_contract(item) { continue; }
        if actual != item.previous { return Err(recovery_error("继续部署期间目标被外部修改")); }
        match &item.action {
            PreparedAction::Write(expected) => {
                let staging = canonical_non_symlink_directory(&staging_path, "部署暂存副本")?;
                let staged = checked_target_path(&staging, &item.relative_path)?;
                let bytes = fs::read(staged).map_err(|error| recovery_error(error.to_string()))?;
                if contract_bytes(&bytes) != *expected { return Err(recovery_error("部署暂存文件在读取期间发生变化")); }
                write_atomic(&target, &bytes)?;
            },
            PreparedAction::Remove => {
                if item.move_backup {
                    let backup = entry.transaction_path.join("backup").join(&item.relative_path);
                    if contract_optional_file(&backup)?.is_none() {
                        if let Some(parent) = backup.parent() { fs::create_dir_all(parent).map_err(|error| recovery_error(error.to_string()))?; }
                        fs::copy(&target, &backup).map_err(|error| recovery_error(error.to_string()))?;
                    }
                    if contract_optional_file(&backup)? != item.previous { return Err(recovery_error("继续删除前原件备份校验失败")); }
                    if contract_optional_file(&target)? != item.previous { return Err(recovery_error("继续删除备份期间目标被外部修改")); }
                }
                fs::remove_file(&target).map_err(|error| recovery_error(error.to_string()))?;
            },
        }
    }
    for item in &prepared {
        if contract_optional_file(&checked_target_path(&target_root, &item.relative_path)?)? != recovery_next_contract(item) {
            return Err(recovery_error("继续部署后的文件校验失败；事务和备份已保留"));
        }
    }
    if read_recovery_manifest(&manifest_path)?.1 != hash { return Err(recovery_error("继续部署期间清单已变化")); }
    audit_recovery_evidence(&target_root, &entry.transaction_path, &manifest)?;
    manifest.state = "committed".into();
    write_recovery_manifest(&manifest_path, &manifest)?;
    Ok(FileBatchRecoveryResult { operation_id: operation_id.into(), target_root,
        restored_file_count: prepared.len(), manifest_path })
}

fn canonical_non_symlink_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| recovery_error(format!("无法读取{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(recovery_error(format!("{label}必须是非符号链接目录")));
    }
    fs::canonicalize(path).map_err(|error| recovery_error(format!("无法规范化{label}：{error}")))
}

fn invalid_recovery_entry(
    operation_id: String,
    transaction_path: PathBuf,
    target_root: PathBuf,
    state: &str,
    message: impl Into<String>,
) -> FileBatchRecoveryEntry {
    FileBatchRecoveryEntry {
        operation_id,
        transaction_path,
        target_root,
        state: state.into(),
        file_count: 0,
        manifest_sha256: None,
        recoverable: false,
        requires_attention: true,
        message: message.into(),
    }
}

fn read_recovery_manifest(path: &Path) -> Result<(FileBatchManifest, String), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| recovery_error(format!("无法读取文件批恢复清单：{error}")))?;
    if is_link_like(&metadata)
        || !metadata.is_file()
        || metadata.len() > MAX_FILE_BATCH_MANIFEST_BYTES
    {
        return Err(recovery_error(format!(
            "文件批恢复清单必须是 {} MiB 以内的普通文件",
            MAX_FILE_BATCH_MANIFEST_BYTES / (1024 * 1024)
        )));
    }
    let bytes = fs::read(path)
        .map_err(|error| recovery_error(format!("无法读取文件批恢复清单：{error}")))?;
    let sha256 = contract_bytes(&bytes).sha256;
    let manifest = serde_json::from_slice(&bytes)
        .map_err(|error| recovery_error(format!("文件批恢复清单 JSON 无效：{error}")))?;
    Ok((manifest, sha256))
}

fn write_recovery_manifest(path: &Path, manifest: &FileBatchManifest) -> Result<String, CommandError> {
    let mut bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|error| recovery_error(format!("无法编码文件批恢复清单：{error}")))?;
    bytes.push(b'\n');
    write_atomic(path, &bytes)
        .map_err(|error| recovery_error(format!("无法更新文件批恢复清单：{}", error.message)))?;
    Ok(contract_bytes(&bytes).sha256)
}

fn validate_recovery_manifest(
    operation_id: &str,
    transaction: &Path,
    target_root: &Path,
    manifest: &FileBatchManifest,
) -> Result<(), CommandError> {
    if manifest.version != MANIFEST_VERSION {
        return Err(recovery_error("文件批恢复清单版本不受支持"));
    }
    if !matches!(
        manifest.state.as_str(),
        "preparing" | "prepared" | "recoveryRequired" | "committed" | "rolledBack" | "recovered"
    ) {
        return Err(recovery_error("文件批恢复清单状态无效"));
    }
    if transaction.file_name().and_then(|name| name.to_str()) != Some(operation_id) {
        return Err(recovery_error("文件批恢复事务目录与操作 ID 不一致"));
    }
    crate::transaction_preparation::validate_deployment_target(
        &manifest.target_root, target_root, transaction,
    )?;
    if manifest.entries.is_empty() || manifest.entries.len() > MAX_FILE_BATCH_ENTRIES {
        return Err(recovery_error(format!(
            "文件批恢复清单条目数必须在 1 到 {MAX_FILE_BATCH_ENTRIES} 之间"
        )));
    }
    let mut paths = BTreeMap::new();
    for entry in &manifest.entries {
        if entry.move_backup && (entry.action != "remove" || entry.previous.is_none()) {
            return Err(recovery_error("移动备份只能用于删除已有文件"));
        }
        let (key, _) = normalized_relative_path(Path::new(&entry.path))?;
        if paths.insert(key, ()).is_some() {
            return Err(recovery_error("文件批恢复清单包含重复路径"));
        }
        match entry.action.as_str() {
            "write" if entry.next.is_some() => {}
            "remove" if entry.next.is_none() => {}
            _ => return Err(recovery_error("文件批恢复清单动作与 next 合同不一致")),
        }
        if let Some(contract) = &entry.previous {
            validate_file_contract(contract)?;
        }
        if let Some(contract) = &entry.next {
            validate_file_contract(contract)?;
        }
    }
    Ok(())
}

fn recovery_prepared_entries(
    manifest: &FileBatchManifest,
) -> Result<Vec<PreparedEntry>, CommandError> {
    manifest
        .entries
        .iter()
        .map(|entry| {
            let (_, relative_path) = normalized_relative_path(Path::new(&entry.path))?;
            let action = match entry.action.as_str() {
                "write" => PreparedAction::Write(
                    entry
                        .next
                        .clone()
                        .ok_or_else(|| recovery_error("写入动作缺少 next 合同"))?,
                ),
                "remove" => PreparedAction::Remove,
                _ => return Err(recovery_error("文件批恢复动作无效")),
            };
            Ok(PreparedEntry {
                relative_path,
                action,
                previous: entry.previous.clone(),
                move_backup: entry.move_backup,
            })
        })
        .collect()
}

fn audit_recovery_evidence(
    target_root: &Path,
    transaction: &Path,
    manifest: &FileBatchManifest,
) -> Result<(), CommandError> {
    let canonical_transaction = canonical_non_symlink_directory(transaction, "文件批恢复事务目录")?;
    let backup_root =
        canonical_non_symlink_directory(&transaction.join("backup"), "文件批恢复备份目录")?;
    if backup_root.parent() != Some(canonical_transaction.as_path()) {
        return Err(recovery_error("文件批恢复备份目录不属于目标事务"));
    }
    let prepared = recovery_prepared_entries(manifest)?;
    audit_prepared_recovery_evidence(target_root, &backup_root, &prepared)
}

fn audit_prepared_recovery_evidence(
    target_root: &Path,
    backup_root: &Path,
    entries: &[PreparedEntry],
) -> Result<(), CommandError> {
    for entry in entries {
        let target = checked_target_path(target_root, &entry.relative_path)?;
        let actual = contract_optional_file(&target)?;
        if actual != entry.previous && actual != recovery_next_contract(entry) {
            return Err(recovery_error(format!(
                "受管文件既不匹配事务前值也不匹配事务目标值，拒绝覆盖：{}",
                entry.relative_path.display()
            )));
        }
        if let Some(expected) = &entry.previous {
            let backup = checked_target_path(backup_root, &entry.relative_path)?;
            if entry.move_backup && actual == entry.previous && contract_optional_file(&backup)?.is_none() {
                continue;
            }
            if contract_required_file(&backup)? != *expected {
                return Err(recovery_error(format!(
                    "文件批恢复备份校验失败：{}",
                    entry.relative_path.display()
                )));
            }
        }
    }
    Ok(())
}

fn audit_preparing_targets(target_root: &Path, entries: &[PreparedEntry]) -> Result<(), CommandError> {
    for entry in entries {
        let target = checked_target_path(target_root, &entry.relative_path)?;
        if contract_optional_file(&target)? != entry.previous {
            return Err(recovery_error(format!(
                "备份阶段的工程文件已变化，保留现有内容与事务：{}", entry.relative_path.display()
            )));
        }
    }
    Ok(())
}

fn back_up_prepared_entries(target_root: &Path, backup_root: &Path, entries: &[PreparedEntry]) -> Result<(), CommandError> {
    let parents = entries.iter().filter(|entry| entry.previous.is_some())
        .map(|entry| backup_root.join(&entry.relative_path).parent().unwrap().to_path_buf())
        .collect::<std::collections::BTreeSet<_>>();
    for parent in parents {
        fs::create_dir_all(parent).map_err(|error| transaction_error(error.to_string()))?;
    }
    run_file_batch(entries, &|entry| {
        let Some(expected) = &entry.previous else { return Ok(()); };
        let source = checked_target_path(target_root, &entry.relative_path)?;
        let backup = checked_target_path(backup_root, &entry.relative_path)?;
        let existing = contract_optional_file(&backup)?;
        if existing.as_ref() == Some(expected) {
            fs::OpenOptions::new().write(true).open(&backup).and_then(|file| file.sync_all())
                .map_err(|error| transaction_error(format!("无法刷新受管文件备份：{error}")))?;
            return Ok(());
        }
        if existing.is_some() {
            
            
            let bytes = fs::read(&source).map_err(|error| transaction_error(error.to_string()))?;
            if contract_bytes(&bytes) != *expected {
                return Err(transaction_error(format!("补齐备份时工程文件已变化：{}", entry.relative_path.display())));
            }
            write_atomic(&backup, &bytes)?;
        } else {
            let mut source_file = fs::File::open(&source)
                .map_err(|error| transaction_error(error.to_string()))?;
            let mut backup_file = fs::OpenOptions::new().write(true).create_new(true).open(&backup)
                .map_err(|error| transaction_error(error.to_string()))?;
            std::io::copy(&mut source_file, &mut backup_file).and_then(|_| backup_file.sync_all())
                .map_err(|error| transaction_error(format!(
                "无法备份受管文件 {}：{error}", entry.relative_path.display()
            )))?;
        }
        if contract_required_file(&backup)? != *expected {
            return Err(transaction_error(format!("受管文件备份校验失败：{}", entry.relative_path.display())));
        }
        Ok(())
    }).map(drop)
}

fn recovery_next_contract(entry: &PreparedEntry) -> Option<FileContract> {
    match &entry.action {
        PreparedAction::Write(contract) => Some(contract.clone()),
        PreparedAction::Remove => None,
    }
}

fn restore_recovery_entry(
    target_root: &Path,
    backup_root: &Path,
    entry: &PreparedEntry,
) -> Result<(), CommandError> {
    let target = checked_target_path(target_root, &entry.relative_path)?;
    let actual = contract_optional_file(&target)?;
    if actual == entry.previous { return Ok(()); }
    if actual != entry.previous && actual != recovery_next_contract(entry) {
        return Err(recovery_error(format!(
            "受管文件在恢复期间被外部修改，拒绝覆盖：{}",
            entry.relative_path.display()
        )));
    }
    if let Some(expected) = &entry.previous {
        let backup = checked_target_path(backup_root, &entry.relative_path)?;
        let bytes = fs::read(&backup)
            .map_err(|error| recovery_error(format!("无法读取文件批恢复备份：{error}")))?;
        if contract_bytes(&bytes) != *expected {
            return Err(recovery_error(format!(
                "文件批恢复备份校验失败：{}",
                entry.relative_path.display()
            )));
        }
        write_atomic(&target, &bytes).map_err(|error| {
            recovery_error(format!(
                "无法恢复受管文件 {}：{}",
                entry.relative_path.display(),
                error.message
            ))
        })?;
    } else if target.exists() {
        fs::remove_file(&target).map_err(|error| {
            recovery_error(format!(
                "无法移除事务前不存在的受管文件 {}：{error}",
                entry.relative_path.display()
            ))
        })?;
    }
    Ok(())
}

fn validate_file_contract(contract: &FileContract) -> Result<(), CommandError> {
    if contract.sha256.len() != 64
        || !contract
            .sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(recovery_error("文件批恢复清单包含无效 SHA-256"));
    }
    Ok(())
}

fn recovery_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOY_FILE_BATCH_RECOVERY_FAILED", message, true)
}

impl Drop for FileBatchExchange {
    fn drop(&mut self) {
        if self.cleanup_on_drop && self.transaction.is_dir() {
            let _ = fs::remove_dir_all(&self.transaction);
        }
    }
}

fn normalized_relative_path(path: &Path) -> Result<(String, PathBuf), CommandError> {
    if path.as_os_str().is_empty() || path.is_absolute() {
        return Err(unsafe_path(path));
    }
    let mut relative = PathBuf::new();
    let mut normalized = Vec::new();
    for component in path.components() {
        let Component::Normal(value) = component else {
            return Err(unsafe_path(path));
        };
        let value = value.to_str().ok_or_else(|| unsafe_path(path))?;
        if value.is_empty() || value.contains(':') {
            return Err(unsafe_path(path));
        }
        relative.push(value);
        normalized.push(value.to_lowercase());
    }
    if normalized.is_empty() || slash_path(&relative).len() > MAX_RELATIVE_PATH_BYTES {
        return Err(unsafe_path(path));
    }
    Ok((normalized.join("/"), relative))
}

fn checked_target_path(root: &Path, relative: &Path) -> Result<PathBuf, CommandError> {
    let (_, normalized) = normalized_relative_path(relative)?;
    let components = normalized.components().collect::<Vec<_>>();
    let mut current = root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if is_link_like(&metadata) {
                    return Err(transaction_error(format!(
                        "受管文件路径包含符号链接：{}",
                        current.display()
                    )));
                }
                let is_last = index + 1 == components.len();
                if (is_last && !metadata.is_file()) || (!is_last && !metadata.is_dir()) {
                    return Err(transaction_error(format!(
                        "受管文件路径类型无效：{}",
                        current.display()
                    )));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(transaction_error(format!(
                    "无法检查受管文件路径 {}：{error}",
                    current.display()
                )));
            }
        }
    }
    Ok(root.join(normalized))
}

fn contract_optional_file(path: &Path) -> Result<Option<FileContract>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_file() {
                return Err(transaction_error(format!(
                    "受管路径必须是非符号链接普通文件：{}",
                    path.display()
                )));
            }
            contract_file_with_metadata(path, metadata.len()).map(Some)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(transaction_error(format!(
            "无法读取受管文件 {}：{error}",
            path.display()
        ))),
    }
}

fn contract_required_file(path: &Path) -> Result<FileContract, CommandError> {
    contract_optional_file(path)?
        .ok_or_else(|| transaction_error(format!("受管文件不存在：{}", path.display())))
}

fn contract_file_with_metadata(
    path: &Path,
    byte_length: u64,
) -> Result<FileContract, CommandError> {
    let mut file = fs::File::open(path).map_err(|error| {
        transaction_error(format!("无法打开受管文件 {}：{error}", path.display()))
    })?;
    let mut hasher = Sha256::new();
    let mut observed = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| {
            transaction_error(format!("无法读取受管文件 {}：{error}", path.display()))
        })?;
        if count == 0 {
            break;
        }
        observed = observed
            .checked_add(count as u64)
            .ok_or_else(|| transaction_error("受管文件长度溢出"))?;
        hasher
            .write_all(&buffer[..count])
            .expect("SHA-256 写入不会失败");
    }
    if observed != byte_length {
        return Err(transaction_error(format!(
            "受管文件在读取期间发生变化：{}",
            path.display()
        )));
    }
    Ok(FileContract {
        byte_length,
        sha256: format!("{:x}", hasher.finalize()),
    })
}

fn contract_bytes(bytes: &[u8]) -> FileContract {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    FileContract {
        byte_length: bytes.len() as u64,
        sha256: format!("{:x}", hasher.finalize()),
    }
}

fn slash_path(path: &Path) -> String {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(value) => value.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn unsafe_path(path: &Path) -> CommandError {
    CommandError::new(
        "UNSAFE_PATH",
        format!("文件批事务相对路径无效：{}", path.display()),
        false,
    )
}

fn transaction_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOY_FILE_BATCH_FAILED", message, true)
}
