use std::{fs, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

use domain::CommandError;

use crate::{
    acquire_working_copy_root_lock,
    path_security::{file_identity, is_link_like},
    validate_operation_id, write_atomic, WorkingCopyRootLock,
};


pub(crate) fn lock_transaction_preparation(root: &Path) -> Result<WorkingCopyRootLock, CommandError> {
    let guard = sibling_root(root, "preparation-guard")?;
    acquire_working_copy_root_lock(&guard, "transaction-preparation")
}

pub(crate) fn validate_deployment_target(
    recorded: &str,
    target: &Path,
    transaction: &Path,
) -> Result<(), CommandError> {
    if Path::new(recorded) == target || fs::canonicalize(recorded).is_ok_and(|path| path == target) {
        return Ok(());
    }
    
    
    let transactions = transaction.parent().ok_or_else(|| repair_error("事务目录缺少父目录"))?;
    let scopes = [
        (".conquering-editor-transactions", "app"),
        (".conquering-editor-directory-transactions/main", "app/src/main"),
        (".conquering-editor-directory-transactions/assets", "app/src/main/assets"),
    ];
    let origin = recorded.replace('\\', "/");
    for (layout, scope) in scopes {
        let mut project = transactions.to_path_buf();
        for _ in layout.split('/') { project.pop(); }
        if transactions != project.join(layout) || target != project.join(scope) {
            continue;
        }
        if Path::new(recorded).is_absolute()
            && !origin.split('/').any(|part| matches!(part, "." | ".."))
            && origin.ends_with(&format!("/{scope}"))
        {
            return Ok(());
        }
    }
    Err(repair_error("部署清单目标不属于当前工程的原有相对布局"))
}

pub(crate) fn quarantine_abandoned_preparation(
    target: &Path,
    root: &Path,
    transaction: &Path,
    allow_empty_backup: bool,
) -> Result<Option<PathBuf>, CommandError> {
    if !missing(&transaction.join("manifest.json"))? {
        return Ok(None);
    }
    let _guard = match lock_transaction_preparation(root) {
        Ok(guard) => guard,
        Err(error) if error.code == "WORKING_COPY_IN_USE" => return Ok(None),
        Err(error) => return Err(error),
    };
    let target = plain_directory(target)?;
    let root = plain_directory(root)?;
    let transaction = plain_directory(transaction)?;
    if transaction.parent() != Some(root.as_path()) || root.starts_with(&target) || target.starts_with(&root) {
        return Err(repair_error("事务隔离路径越出指定事务根"));
    }
    let operation_id = transaction.file_name().and_then(|name| name.to_str())
        .ok_or_else(|| repair_error("事务操作 ID 无效"))?;
    validate_operation_id(operation_id)?;
    let identity = file_identity(&transaction).map_err(|error| repair_error(error.to_string()))?;
    if !only_preparation_files(&transaction, allow_empty_backup)? {
        return Ok(None);
    }

    
    
    let archive = sibling_root(&root, "abandoned-preparations")?;
    fs::create_dir_all(&archive).map_err(|error| repair_error(error.to_string()))?;
    let archive = plain_directory(&archive)?;
    if archive.parent() != root.parent() || archive.starts_with(&target) || target.starts_with(&archive) {
        return Err(repair_error("事务隔离目录与工程目标不能互相包含"));
    }
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(|error| repair_error(error.to_string()))?.as_nanos();
    let receipt_root = archive.join(format!("{operation_id}-{timestamp}"));
    fs::create_dir(&receipt_root).map_err(|error| repair_error(format!("无法创建独立事务隔离目录：{error}")))?;
    let destination = receipt_root.join("transaction");
    let receipt = serde_json::json!({
        "version": 1,
        "reason": "manifest-missing-before-target-write",
        "operationId": operation_id,
        "targetRoot": target,
        "originalTransactionPath": transaction,
        "archivedTransactionPath": destination,
    });
    let bytes = serde_json::to_vec_pretty(&receipt).map_err(|error| repair_error(error.to_string()))?;
    write_atomic(&receipt_root.join("receipt.json"), &bytes)?;
    if file_identity(&transaction).map_err(|error| repair_error(error.to_string()))? != identity
        || !only_preparation_files(&transaction, allow_empty_backup)? {
        return Err(repair_error("事务在自动隔离前发生变化，已停止处理"));
    }
    fs::rename(&transaction, &destination)
        .map_err(|error| repair_error(format!("无法隔离未提交事务：{error}")))?;
    Ok(Some(destination))
}

fn only_preparation_files(transaction: &Path, allow_empty_backup: bool) -> Result<bool, CommandError> {
    for entry in fs::read_dir(transaction).map_err(|error| repair_error(error.to_string()))? {
        let entry = entry.map_err(|error| repair_error(error.to_string()))?;
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| repair_error(error.to_string()))?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Ok(false);
        }
        match entry.file_name().to_str() {
            Some("staging") => {},
            Some("backup") if allow_empty_backup => {
                if fs::read_dir(entry.path()).map_err(|error| repair_error(error.to_string()))?.next().is_some() {
                    return Ok(false);
                }
            },
            _ => return Ok(false),
        }
    }
    Ok(true)
}

fn sibling_root(root: &Path, suffix: &str) -> Result<PathBuf, CommandError> {
    let parent = root.parent().ok_or_else(|| repair_error("事务根缺少父目录"))?;
    let name = root.file_name().and_then(|name| name.to_str()).ok_or_else(|| repair_error("事务根目录名无效"))?;
    Ok(parent.join(format!("{name}.{suffix}")))
}

fn plain_directory(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| repair_error(error.to_string()))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(repair_error("事务自动处理路径必须是非链接普通目录"));
    }
    fs::canonicalize(path).map_err(|error| repair_error(error.to_string()))
}

fn missing(path: &Path) -> Result<bool, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(repair_error(error.to_string())),
    }
}

fn repair_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOY_PREPARATION_REPAIR_FAILED", message, true)
}
