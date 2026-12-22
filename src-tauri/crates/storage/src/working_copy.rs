use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use domain::CommandError;

use crate::{
    path_security::is_link_like,
    recovery::{
        create_batch_manifest, transition_batch_manifest, BatchManifestState, MAX_BATCH_MEMBERS,
    },
    validate_operation_id,
};

#[derive(Debug)]
pub struct WorkingCopyTransaction {
    staging: PathBuf,
    destination: PathBuf,
    cleanup_on_drop: bool,
}

#[derive(Debug)]
pub struct WorkingCopyBatchTransaction {
    transaction: WorkingCopyTransaction,
    members: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopyBatch {
    root: PathBuf,
    members: BTreeMap<String, PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingCopyIntentState {
    Partial,
    Committed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopyIntent {
    pub operation_id: String,
    pub state: WorkingCopyIntentState,
    pub path: PathBuf,
}

pub fn prepare_working_copy(
    root: &Path,
    operation_id: &str,
) -> Result<WorkingCopyTransaction, CommandError> {
    validate_operation_id(operation_id)?;
    fs::create_dir_all(root)
        .map_err(|error| working_copy_error(format!("无法创建工作副本根目录：{error}")))?;
    let root_metadata = fs::symlink_metadata(root)
        .map_err(|error| working_copy_error(format!("无法读取工作副本根目录：{error}")))?;
    if is_link_like(&root_metadata) || !root_metadata.is_dir() {
        return Err(working_copy_error("工作副本根路径必须是非符号链接目录"));
    }
    let root = fs::canonicalize(root)
        .map_err(|error| working_copy_error(format!("无法解析工作副本根目录：{error}")))?;
    let destination = root.join(operation_id);
    let staging = root.join(format!(".{operation_id}.partial"));
    if destination.exists() || staging.exists() {
        return Err(working_copy_error("操作 ID 对应的工作副本已存在"));
    }
    fs::create_dir(&staging)
        .map_err(|error| working_copy_error(format!("无法创建工作副本暂存目录：{error}")))?;
    Ok(WorkingCopyTransaction {
        staging,
        destination,
        cleanup_on_drop: true,
    })
}

pub fn resolve_committed_working_copy(
    root: &Path,
    operation_id: &str,
) -> Result<Option<PathBuf>, CommandError> {
    validate_operation_id(operation_id)?;
    let root_metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(working_copy_error(format!(
                "无法读取工作副本根目录：{error}"
            )))
        }
    };
    if is_link_like(&root_metadata) || !root_metadata.is_dir() {
        return Err(working_copy_error("工作副本根路径必须是非符号链接目录"));
    }
    let root = fs::canonicalize(root)
        .map_err(|error| working_copy_error(format!("无法解析工作副本根目录：{error}")))?;
    let destination = root.join(operation_id);
    let destination_metadata = match fs::symlink_metadata(&destination) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(working_copy_error(format!(
                "无法读取已提交工作副本：{error}"
            )))
        }
    };
    if is_link_like(&destination_metadata) || !destination_metadata.is_dir() {
        return Err(working_copy_error(
            "已提交工作副本必须是非符号链接目录",
        ));
    }
    let destination = fs::canonicalize(&destination)
        .map_err(|error| working_copy_error(format!("无法解析已提交工作副本：{error}")))?;
    if destination.parent() != Some(root.as_path()) {
        return Err(working_copy_error("已提交工作副本越出受控根目录"));
    }
    Ok(Some(destination))
}

pub fn scan_working_copy_intents(
    root: &Path,
    operation_id_prefix: &str,
) -> Result<Vec<WorkingCopyIntent>, CommandError> {
    const MAX_WORKING_COPY_ENTRIES: usize = 10_000;

    validate_operation_id(operation_id_prefix)?;
    let root_metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(working_copy_error(format!(
                "无法读取工作副本根目录：{error}"
            )))
        }
    };
    if is_link_like(&root_metadata) || !root_metadata.is_dir() {
        return Err(working_copy_error("工作副本根路径必须是非符号链接目录"));
    }
    let root = fs::canonicalize(root)
        .map_err(|error| working_copy_error(format!("无法解析工作副本根目录：{error}")))?;
    let mut entries = fs::read_dir(&root)
        .map_err(|error| working_copy_error(format!("无法枚举工作副本根目录：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| working_copy_error(format!("无法读取工作副本目录项：{error}")))?;
    if entries.len() > MAX_WORKING_COPY_ENTRIES {
        return Err(working_copy_error(format!(
            "工作副本根目录项数量不能超过 {MAX_WORKING_COPY_ENTRIES}"
        )));
    }
    entries.sort_by_key(|entry| entry.file_name());
    let mut intents = Vec::new();
    for entry in entries {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let (operation_id, state) = if let Some(operation_id) = name
            .strip_prefix('.')
            .and_then(|value| value.strip_suffix(".partial"))
            .filter(|value| value.starts_with(operation_id_prefix))
        {
            (operation_id, WorkingCopyIntentState::Partial)
        } else if name.starts_with(operation_id_prefix) {
            (name.as_str(), WorkingCopyIntentState::Committed)
        } else {
            continue;
        };
        validate_operation_id(operation_id)
            .map_err(|_| working_copy_error("工作副本意图包含无效操作 ID"))?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            working_copy_error(format!("无法读取工作副本意图元数据：{error}"))
        })?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(working_copy_error(
                "工作副本意图必须是非符号链接目录",
            ));
        }
        let path = fs::canonicalize(&path)
            .map_err(|error| working_copy_error(format!("无法解析工作副本意图：{error}")))?;
        if path.parent() != Some(root.as_path()) {
            return Err(working_copy_error("工作副本意图越出受控根目录"));
        }
        intents.push(WorkingCopyIntent {
            operation_id: operation_id.into(),
            state,
            path,
        });
    }
    Ok(intents)
}

pub fn prepare_derived_working_copy(
    source: &Path,
    root: &Path,
    operation_id: &str,
) -> Result<WorkingCopyTransaction, CommandError> {
    let source_metadata = fs::symlink_metadata(source)
        .map_err(|error| working_copy_error(format!("无法读取源工作副本：{error}")))?;
    if is_link_like(&source_metadata) || !source_metadata.is_dir() {
        return Err(working_copy_error("源工作副本必须是非符号链接目录"));
    }
    let source = fs::canonicalize(source)
        .map_err(|error| working_copy_error(format!("无法解析源工作副本：{error}")))?;
    let transaction = prepare_working_copy(root, operation_id)?;
    clone_directory_tree(&source, transaction.staging_root())?;
    Ok(transaction)
}

pub fn prepare_derived_working_copy_batch(
    sources: &[(&str, &Path)],
    root: &Path,
    operation_id: &str,
) -> Result<WorkingCopyBatchTransaction, CommandError> {
    if sources.is_empty() {
        return Err(working_copy_error("批量派生工作副本至少必须包含一个成员"));
    }
    if sources.len() > MAX_BATCH_MEMBERS {
        return Err(working_copy_error(format!(
            "批量派生工作副本成员数量不能超过 {MAX_BATCH_MEMBERS}"
        )));
    }
    let transaction = prepare_working_copy(root, operation_id)?;
    let mut members = BTreeSet::new();
    for (member, source) in sources {
        validate_batch_member(member)?;
        if !members.insert((*member).to_owned()) {
            return Err(working_copy_error(format!(
                "批量派生工作副本包含重复成员：{member}"
            )));
        }
        let source_metadata = fs::symlink_metadata(source)
            .map_err(|error| working_copy_error(format!("无法读取源工作副本：{error}")))?;
        if is_link_like(&source_metadata) || !source_metadata.is_dir() {
            return Err(working_copy_error("源工作副本必须是非符号链接目录"));
        }
        let source = fs::canonicalize(source)
            .map_err(|error| working_copy_error(format!("无法解析源工作副本：{error}")))?;
        let destination = transaction.staging_root().join(member);
        fs::create_dir(&destination).map_err(|error| {
            working_copy_error(format!("无法创建批量工作副本成员目录：{error}"))
        })?;
        clone_directory_tree(&source, &destination)?;
    }
    create_batch_manifest(
        transaction.staging_root(),
        operation_id,
        &members,
        BatchManifestState::Prepared,
    )?;
    Ok(WorkingCopyBatchTransaction {
        transaction,
        members,
    })
}



pub fn prepare_derived_working_copy_with_changes(
    source: &Path,
    root: &Path,
    operation_id: &str,
    changed_files: &BTreeSet<String>,
) -> Result<WorkingCopyTransaction, CommandError> {
    prepare_derived_working_copy_with_removals(source, root, operation_id, changed_files, &BTreeSet::new())
}


pub fn prepare_derived_working_copy_with_removals(
    source: &Path,
    root: &Path,
    operation_id: &str,
    changed_files: &BTreeSet<String>,
    removed_files: &BTreeSet<String>,
) -> Result<WorkingCopyTransaction, CommandError> {
    let mut writable = BTreeSet::new();
    let mut removed = BTreeSet::new();
    for name in changed_files.iter().chain(removed_files) {
        let path = Path::new(name);
        if name.is_empty() || !path.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
            return Err(working_copy_error("派生工作副本的可变文件必须是安全相对路径"));
        }
        writable.insert(path_key(path).ok_or_else(|| working_copy_error("工作副本文件路径编码无效"))?);
    }
    for name in removed_files {
        removed.insert(path_key(Path::new(name)).ok_or_else(|| working_copy_error("工作副本文件路径编码无效"))?);
    }
    let metadata = fs::symlink_metadata(source)
        .map_err(|error| working_copy_error(format!("无法读取源工作副本：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(working_copy_error("源工作副本必须是非符号链接目录"));
    }
    let source = fs::canonicalize(source)
        .map_err(|error| working_copy_error(format!("无法解析源工作副本：{error}")))?;
    let transaction = prepare_working_copy(root, operation_id)?;
    clone_directory_tree_inner(&source, transaction.staging_root(), Path::new(""), Some(&writable), Some(&removed))?;
    Ok(transaction)
}

fn path_key(path: &Path) -> Option<String> {
    let key = path.to_str()?.replace('\\', "/");
    Some(if cfg!(windows) { key.to_lowercase() } else { key })
}

fn clone_directory_tree(source: &Path, destination: &Path) -> Result<(), CommandError> {
    clone_directory_tree_inner(source, destination, Path::new(""), None, None)
}

fn clone_directory_tree_inner(
    source: &Path, destination: &Path, relative: &Path, writable: Option<&BTreeSet<String>>,
    removed: Option<&BTreeSet<String>>,
) -> Result<(), CommandError> {
    let mut entries = fs::read_dir(source)
        .map_err(|error| working_copy_error(format!("无法读取源工作副本目录：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| working_copy_error(format!("无法读取源工作副本项：{error}")))?;
    entries.sort_by_key(|entry| entry.file_name());

    let copy_entry = |entry: &fs::DirEntry| {
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        let relative_path = relative.join(entry.file_name());
        let metadata = fs::symlink_metadata(&source_path)
            .map_err(|error| working_copy_error(format!("无法读取源工作副本项元数据：{error}")))?;
        if is_link_like(&metadata) {
            return Err(working_copy_error("源工作副本不能包含符号链接"));
        }
        if metadata.is_dir() {
            fs::create_dir(&destination_path).map_err(|error| {
                working_copy_error(format!("无法创建派生工作副本目录：{error}"))
            })?;
            clone_directory_tree_inner(&source_path, &destination_path, &relative_path, writable, removed)?;
        } else if metadata.is_file() {
            if removed.is_some_and(|paths| path_key(&relative_path).is_some_and(|key| paths.contains(&key))) {
                return Ok(());
            }
            let share = writable.is_some_and(|paths| path_key(&relative_path).is_some_and(|key| !paths.contains(&key)));
            clone_regular_file(&source_path, &destination_path, share)?;
        } else {
            return Err(working_copy_error("源工作副本包含不支持的文件类型"));
        }
        Ok(())
    };
    if relative.as_os_str().is_empty() && entries.len() > 32 {
        crate::file_batch_exchange::run_file_batch(&entries, &copy_entry).map(drop)
    } else {
        entries.iter().try_for_each(copy_entry)
    }
}

fn clone_regular_file(source: &Path, destination: &Path, share_unchanged: bool) -> Result<(), CommandError> {
    if share_unchanged && fs::hard_link(source, destination).is_ok() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        
        
        
        retry_working_copy_io(|| fs::copy(source, destination)).map_err(|error| {
            working_copy_error(format!("无法复制派生工作副本文件：{error}"))
        })?;
    }
    #[cfg(not(windows))]
    {
        if fs::hard_link(source, destination).is_err() {
            fs::copy(source, destination).map_err(|error| {
                working_copy_error(format!("无法复制派生工作副本文件：{error}"))
            })?;
        }
    }
    Ok(())
}


fn retry_working_copy_io<T>(mut operation: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    #[cfg(windows)]
    for delay in [20, 80, 200] {
        match operation() {
            Err(error) if matches!(error.raw_os_error(), Some(32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            result => return result,
        }
    }
    operation()
}

impl WorkingCopyTransaction {
    pub fn staging_root(&self) -> &Path {
        &self.staging
    }

    pub fn commit(mut self) -> Result<PathBuf, CommandError> {
        retry_working_copy_io(|| fs::rename(&self.staging, &self.destination)).map_err(|error| {
            working_copy_error(format!("无法启用工作副本：{error}")).details(serde_json::json!({
                "operation": "rename-working-copy",
                "stagingPath": self.staging,
                "destinationPath": self.destination,
                "osError": error.raw_os_error(),
                "errorKind": format!("{:?}", error.kind()),
            }))
        })?;
        self.cleanup_on_drop = false;
        Ok(self.destination.clone())
    }
}

impl WorkingCopyBatchTransaction {
    pub fn staging_member(&self, member: &str) -> Result<PathBuf, CommandError> {
        if !self.members.contains(member) {
            return Err(working_copy_error(format!(
                "批量工作副本不包含成员：{member}"
            )));
        }
        Ok(self.transaction.staging_root().join(member))
    }

    pub fn commit(self) -> Result<WorkingCopyBatch, CommandError> {
        transition_batch_manifest(
            self.transaction.staging_root(),
            BatchManifestState::Prepared,
            BatchManifestState::Committing,
        )?;
        let members = self.members.clone();
        let root = self.transaction.commit()?;
        transition_batch_manifest(
            &root,
            BatchManifestState::Committing,
            BatchManifestState::Committed,
        )?;
        Ok(WorkingCopyBatch {
            members: members
                .into_iter()
                .map(|member| {
                    let path = root.join(&member);
                    (member, path)
                })
                .collect(),
            root,
        })
    }
}

impl WorkingCopyBatch {
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn member(&self, member: &str) -> Result<&Path, CommandError> {
        self.members
            .get(member)
            .map(PathBuf::as_path)
            .ok_or_else(|| working_copy_error(format!("批量工作副本不包含成员：{member}")))
    }

    pub fn mark_adopted(&self) -> Result<(), CommandError> {
        transition_batch_manifest(
            &self.root,
            BatchManifestState::Committed,
            BatchManifestState::Adopted,
        )
    }
}

pub(crate) fn validate_batch_member(member: &str) -> Result<(), CommandError> {
    let mut bytes = member.bytes();
    let Some(first) = bytes.next() else {
        return Err(working_copy_error("批量工作副本成员名不能为空"));
    };
    if !first.is_ascii_lowercase()
        || member.len() > 64
        || !bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(working_copy_error(format!(
            "批量工作副本成员名无效：{member}"
        )));
    }
    Ok(())
}

impl Drop for WorkingCopyTransaction {
    fn drop(&mut self) {
        if self.cleanup_on_drop && self.staging.is_dir() {
            let _ = fs::remove_dir_all(&self.staging);
        }
    }
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_FAILED", message, true)
}
