use std::{
    fs,
    path::{Path, PathBuf},
};

use domain::CommandError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    directory_tree::{
        contract_directory, is_sha256, optional_directory_contract,
        resolve_expected_directory_path, validate_contract, DirectoryTreeContract,
    },
    path_security::is_link_like,
    validate_operation_id, write_atomic,
};

pub(crate) const DIRECTORY_MANIFEST_VERSION: u32 = 1;
pub(crate) const DIRECTORY_MANIFEST_FILE: &str = "manifest.json";
const RECOVERY_ERROR_CODE: &str = "DEPLOY_DIRECTORY_RECOVERY_FAILED";
const MAX_RECOVERY_TRANSACTIONS: usize = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DirectoryExchangeManifest {
    pub(crate) version: u32,
    pub(crate) state: String,
    pub(crate) target_root: String,
    pub(crate) previous: DirectoryTreeContract,
    pub(crate) next: DirectoryTreeContract,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryRecoveryEntry {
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
pub struct DirectoryRecoveryReport {
    pub entries: Vec<DirectoryRecoveryEntry>,
}

impl DirectoryRecoveryReport {
    pub fn requires_attention(&self) -> bool {
        self.entries.iter().any(|entry| entry.requires_attention)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryRecoveryResult {
    pub operation_id: String,
    pub target_root: PathBuf,
    pub restored_file_count: usize,
    pub manifest_path: PathBuf,
}

pub fn scan_directory_exchange_recovery(
    target_root: &Path,
    transaction_root: &Path,
) -> Result<DirectoryRecoveryReport, CommandError> {
    let expected_target =
        resolve_expected_directory_path(target_root, "目录恢复目标", RECOVERY_ERROR_CODE)?;
    let transaction_root = match canonical_optional_transaction_root(transaction_root)? {
        Some(root) => root,
        None => return Ok(DirectoryRecoveryReport::default()),
    };
    ensure_roots_separate(&expected_target, &transaction_root)?;

    let mut entries = Vec::new();
    for entry in fs::read_dir(&transaction_root)
        .map_err(|error| recovery_error(format!("无法扫描目录恢复事务：{error}")))?
    {
        let entry =
            entry.map_err(|error| recovery_error(format!("无法读取目录恢复事务项：{error}")))?;
        if entries.len() >= MAX_RECOVERY_TRANSACTIONS {
            return Err(recovery_error("目录恢复事务数量超过安全上限"));
        }
        let transaction_path = entry.path();
        let operation_id = entry.file_name().to_string_lossy().into_owned();
        let file_type = entry
            .file_type()
            .map_err(|error| recovery_error(format!("无法读取目录恢复事务项类型：{error}")))?;
        if file_type.is_symlink()
            || is_link_like(&fs::symlink_metadata(&transaction_path).map_err(|error| recovery_error(error.to_string()))?)
            || !file_type.is_dir()
            || validate_operation_id(&operation_id).is_err()
        {
            entries.push(invalid_entry(
                operation_id,
                transaction_path,
                expected_target.clone(),
                "事务目录类型或操作 ID 无效",
            ));
            continue;
        }

        let manifest_path = transaction_path.join(DIRECTORY_MANIFEST_FILE);
        match crate::transaction_preparation::quarantine_abandoned_preparation(
            &expected_target, &transaction_root, &transaction_path, false,
        ) {
            Ok(Some(archived)) => {
                entries.push(DirectoryRecoveryEntry {
                    operation_id,
                    transaction_path: archived,
                    target_root: expected_target.clone(),
                    state: "abandoned".into(),
                    file_count: 0,
                    manifest_sha256: None,
                    recoverable: false,
                    requires_attention: false,
                    message: "已自动隔离准备阶段中断的事务，暂存文件完整保留，工程文件未改动".into(),
                });
                continue;
            },
            Ok(None) => {},
            Err(error) => {
                entries.push(invalid_entry(operation_id, transaction_path, expected_target.clone(), error.message));
                continue;
            },
        }
        let (manifest, manifest_sha256) = match read_manifest(&manifest_path) {
            Ok(value) => value,
            Err(error) => {
                entries.push(invalid_entry(
                    operation_id,
                    transaction_path,
                    expected_target.clone(),
                    error.message,
                ));
                continue;
            }
        };
        let recoverable_state = matches!(
            manifest.state.as_str(),
            "prepared" | "targetMoved" | "recoveryRequired" | "recovering"
        );
        let validation = validate_manifest(
            &operation_id,
            &transaction_path,
            &expected_target,
            &manifest,
        )
        .and_then(|_| {
            if recoverable_state {
                audit_recovery_evidence(&expected_target, &transaction_path, &manifest)
            } else {
                Ok(())
            }
        });
        let validation_passed = validation.is_ok();
        let (recoverable, message) = match validation {
            Ok(()) if recoverable_state => (
                true,
                "目录事务未确认提交完成，可在再次校验后恢复事务前目录".into(),
            ),
            Ok(()) => (
                false,
                match manifest.state.as_str() {
                    "committed" => "目录事务已提交，仅保留审计备份".into(),
                    "rolledBack" => "目录事务已完成进程内回滚".into(),
                    "recovered" => "目录事务已完成显式崩溃恢复".into(),
                    _ => "目录事务状态未知，禁止自动处置".into(),
                },
            ),
            Err(error) => (false, error.message),
        };
        entries.push(DirectoryRecoveryEntry {
            operation_id,
            transaction_path,
            target_root: expected_target.clone(),
            state: manifest.state,
            file_count: usize::try_from(manifest.previous.file_count).unwrap_or(usize::MAX),
            manifest_sha256: Some(manifest_sha256),
            recoverable,
            requires_attention: recoverable_state || !validation_passed,
            message,
        });
    }
    entries.sort_by(|left, right| left.operation_id.cmp(&right.operation_id));
    Ok(DirectoryRecoveryReport { entries })
}

pub fn recover_directory_exchange(
    target_root: &Path,
    transaction_root: &Path,
    operation_id: &str,
    expected_manifest_sha256: &str,
) -> Result<DirectoryRecoveryResult, CommandError> {
    validate_operation_id(operation_id).map_err(|_| recovery_error("目录恢复操作 ID 无效"))?;
    let _guard = crate::transaction_preparation::lock_transaction_preparation(transaction_root)?;
    if !is_sha256(expected_manifest_sha256) {
        return Err(recovery_error("目录恢复清单 SHA-256 无效"));
    }
    let report = scan_directory_exchange_recovery(target_root, transaction_root)?;
    let entry = report
        .entries
        .iter()
        .find(|entry| entry.operation_id == operation_id)
        .ok_or_else(|| recovery_error("目录恢复事务不存在或已由其他操作处理"))?;
    if !entry.recoverable {
        return Err(recovery_error(format!(
            "目录事务不可恢复：{}",
            entry.message
        )));
    }
    if entry.manifest_sha256.as_deref() != Some(expected_manifest_sha256) {
        return Err(recovery_error("目录恢复清单已变化，请刷新并重新确认"));
    }

    let expected_target =
        resolve_expected_directory_path(target_root, "目录恢复目标", RECOVERY_ERROR_CODE)?;
    let transaction = entry.transaction_path.clone();
    let manifest_path = transaction.join(DIRECTORY_MANIFEST_FILE);
    let (mut manifest, actual_manifest_sha256) = read_manifest(&manifest_path)?;
    if actual_manifest_sha256 != expected_manifest_sha256 {
        return Err(recovery_error("目录恢复清单在确认后发生变化，拒绝执行"));
    }
    validate_manifest(operation_id, &transaction, &expected_target, &manifest)?;
    audit_recovery_evidence(&expected_target, &transaction, &manifest)?;
    let (_, final_manifest_sha256) = read_manifest(&manifest_path)?;
    if final_manifest_sha256 != expected_manifest_sha256 {
        return Err(recovery_error(
            "目录恢复清单在证据复检期间发生变化，拒绝执行",
        ));
    }
    if manifest.state != "recovering" {
        manifest.state = "recovering".into();
        write_manifest(&manifest_path, &manifest)?;
    }

    let backup = transaction.join("backup");
    let target_before =
        optional_directory_contract(&expected_target, "恢复前目标目录", RECOVERY_ERROR_CODE)?;
    let displaced = transaction.join("recovery-displaced-target");
    if !backup.exists() {
        if target_before.as_ref() != Some(&manifest.previous) {
            return Err(recovery_error("目录恢复缺少事务前目录来源"));
        }
        validate_displaced_evidence(&displaced, &manifest)?;
        manifest.state = "recovered".into();
        write_manifest(&manifest_path, &manifest)?;
        return Ok(DirectoryRecoveryResult {
            operation_id: operation_id.to_owned(),
            target_root: expected_target,
            restored_file_count: usize::try_from(manifest.previous.file_count)
                .unwrap_or(usize::MAX),
            manifest_path,
        });
    }
    if displaced.exists() {
        if expected_target.exists() {
            return Err(recovery_error(
                "目录恢复隔离路径和当前目标同时存在，拒绝推断覆盖顺序",
            ));
        }
        validate_displaced_evidence(&displaced, &manifest)?;
    } else if expected_target.exists() {
        fs::rename(&expected_target, &displaced)
            .map_err(|error| recovery_error(format!("无法隔离当前目录以执行恢复：{error}")))?;
        let displaced_contract =
            optional_directory_contract(&displaced, "已隔离的恢复前目标目录", RECOVERY_ERROR_CODE);
        if displaced_contract
            .as_ref()
            .ok()
            .and_then(|value| value.as_ref())
            != target_before.as_ref()
        {
            let rollback = fs::rename(&displaced, &expected_target);
            return Err(recovery_error(format!(
                "当前目标目录在恢复隔离期间发生变化；原目录放回{}",
                if rollback.is_ok() { "成功" } else { "失败" }
            )));
        }
    }
    let backup_before_swap = contract_directory(&backup, "换入前目录恢复备份", RECOVERY_ERROR_CODE);
    if !backup_before_swap
        .as_ref()
        .is_ok_and(|contract| contract == &manifest.previous)
    {
        if displaced.exists() {
            let _ = fs::rename(&displaced, &expected_target);
        }
        return Err(recovery_error("目录恢复备份在最终换入前发生变化，拒绝执行"));
    }
    let (current_manifest, _) = read_manifest(&manifest_path)?;
    if current_manifest != manifest || current_manifest.state != "recovering" {
        if displaced.exists() {
            let _ = fs::rename(&displaced, &expected_target);
        }
        return Err(recovery_error("目录恢复清单在最终换入前发生变化，拒绝执行"));
    }
    if let Err(error) = fs::rename(&backup, &expected_target) {
        if displaced.exists() {
            let _ = fs::rename(&displaced, &expected_target);
        }
        return Err(recovery_error(format!("无法启用目录事务备份：{error}")));
    }
    let restored = contract_directory(&expected_target, "恢复后的目标目录", RECOVERY_ERROR_CODE);
    if !restored
        .as_ref()
        .is_ok_and(|contract| contract == &manifest.previous)
    {
        let restore_current = fs::rename(&expected_target, &backup).and_then(|_| {
            if displaced.exists() {
                fs::rename(&displaced, &expected_target)
            } else {
                Ok(())
            }
        });
        return Err(recovery_error(format!(
            "目录恢复后校验失败；恢复当前目录{}",
            if restore_current.is_ok() {
                "成功"
            } else {
                "失败"
            }
        )));
    }

    manifest.state = "recovered".into();
    if let Err(error) = write_manifest(&manifest_path, &manifest) {
        let rollback = fs::rename(&expected_target, &backup).and_then(|_| {
            if displaced.exists() {
                fs::rename(&displaced, &expected_target)
            } else {
                Ok(())
            }
        });
        return Err(recovery_error(format!(
            "无法确认目录恢复完成：{}；恢复前状态回滚{}",
            error.message,
            if rollback.is_ok() { "成功" } else { "失败" }
        )));
    }
    Ok(DirectoryRecoveryResult {
        operation_id: operation_id.to_owned(),
        target_root: expected_target,
        restored_file_count: usize::try_from(manifest.previous.file_count).unwrap_or(usize::MAX),
        manifest_path,
    })
}

pub(crate) fn write_manifest(
    path: &Path,
    manifest: &DirectoryExchangeManifest,
) -> Result<(), CommandError> {
    let mut bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|error| recovery_error(format!("无法编码目录事务清单：{error}")))?;
    bytes.push(b'\n');
    write_atomic(path, &bytes)
        .map_err(|error| recovery_error(format!("无法写入目录事务清单：{}", error.message)))
}

fn read_manifest(path: &Path) -> Result<(DirectoryExchangeManifest, String), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| recovery_error(format!("无法读取目录恢复清单：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 1024 * 1024 {
        return Err(recovery_error("目录恢复清单必须是 1 MiB 以内的普通文件"));
    }
    let bytes =
        fs::read(path).map_err(|error| recovery_error(format!("无法读取目录恢复清单：{error}")))?;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    let manifest = serde_json::from_slice(&bytes)
        .map_err(|error| recovery_error(format!("目录恢复清单 JSON 无效：{error}")))?;
    Ok((manifest, sha256))
}

pub fn resume_directory_exchange(
    target_root: &Path,
    transaction_root: &Path,
    operation_id: &str,
    expected_manifest_sha256: &str,
) -> Result<DirectoryRecoveryResult, CommandError> {
    validate_operation_id(operation_id)?;
    let _guard = crate::transaction_preparation::lock_transaction_preparation(transaction_root)?;
    let report = scan_directory_exchange_recovery(target_root, transaction_root)?;
    let entry = report.entries.iter().find(|entry| entry.operation_id == operation_id
        && entry.recoverable && entry.manifest_sha256.as_deref() == Some(expected_manifest_sha256))
        .ok_or_else(|| recovery_error("待继续的目录事务已变化或证据不完整"))?;
    let target = resolve_expected_directory_path(target_root, "继续部署的目标", RECOVERY_ERROR_CODE)?;
    let transaction = &entry.transaction_path;
    let manifest_path = transaction.join(DIRECTORY_MANIFEST_FILE);
    let (mut manifest, hash) = read_manifest(&manifest_path)?;
    if hash != expected_manifest_sha256 || manifest.state == "recovering" {
        return Err(recovery_error("目录事务正在恢复或清单已变化，不能继续提交"));
    }
    validate_manifest(operation_id, transaction, &target, &manifest)?;
    audit_recovery_evidence(&target, transaction, &manifest)?;
    let current = optional_directory_contract(&target, "继续部署前目标", RECOVERY_ERROR_CODE)?;
    if current.as_ref() != Some(&manifest.next) {
        let staging = canonical_non_symlink_directory(&transaction.join("staging"), "待继续部署的影子副本")?;
        if contract_directory(&staging, "待继续部署的影子副本", RECOVERY_ERROR_CODE)? != manifest.next {
            return Err(recovery_error("待继续部署的影子副本不完整；原件和备份已保留"));
        }
        let backup = transaction.join("backup");
        let displaced = transaction.join("resume-displaced-target");
        if displaced.exists() {
            if current.is_some() || contract_directory(&displaced, "继续部署隔离副本", RECOVERY_ERROR_CODE)? != manifest.previous {
                return Err(recovery_error("继续部署隔离副本与当前目标的证据不一致"));
            }
        }
        if read_manifest(&manifest_path)?.1 != hash { return Err(recovery_error("继续部署前清单已变化")); }
        if optional_directory_contract(&target, "继续部署目标复检", RECOVERY_ERROR_CODE)? != current {
            return Err(recovery_error("继续部署目标在准备期间发生变化"));
        }
        manifest.state = "targetMoved".into();
        write_manifest(&manifest_path, &manifest)?;
        if current.is_some() {
            let destination = if backup.exists() { &displaced } else { &backup };
            fs::rename(&target, destination).map_err(|error| recovery_error(error.to_string()))?;
            if contract_directory(destination, "继续部署前隔离目标", RECOVERY_ERROR_CODE)? != manifest.previous {
                let _ = fs::rename(destination, &target);
                return Err(recovery_error("隔离期间目标发生变化；原目录已保留"));
            }
        }
        if contract_directory(&staging, "启用前影子副本", RECOVERY_ERROR_CODE)? != manifest.next {
            return Err(recovery_error("启用前影子副本发生变化；事务已保留供继续恢复"));
        }
        fs::rename(&staging, &target).map_err(|error| recovery_error(error.to_string()))?;
    } else if read_manifest(&manifest_path)?.1 != hash {
        return Err(recovery_error("确认部署前清单已变化"));
    }
    if contract_directory(&target, "继续部署后的目标", RECOVERY_ERROR_CODE)? != manifest.next {
        return Err(recovery_error("继续部署后的目录校验失败；原件和备份已保留"));
    }
    if read_manifest(&manifest_path)?.0 != manifest { return Err(recovery_error("继续部署期间清单发生变化")); }
    audit_recovery_evidence(&target, transaction, &manifest)?;
    manifest.state = "committed".into();
    write_manifest(&manifest_path, &manifest)?;
    Ok(DirectoryRecoveryResult { operation_id: operation_id.into(), target_root: target,
        restored_file_count: usize::try_from(manifest.next.file_count).unwrap_or(usize::MAX), manifest_path })
}

fn validate_manifest(
    operation_id: &str,
    transaction: &Path,
    expected_target: &Path,
    manifest: &DirectoryExchangeManifest,
) -> Result<(), CommandError> {
    if manifest.version != DIRECTORY_MANIFEST_VERSION {
        return Err(recovery_error("目录恢复清单版本不受支持"));
    }
    if !matches!(
        manifest.state.as_str(),
        "prepared"
            | "targetMoved"
            | "recoveryRequired"
            | "recovering"
            | "committed"
            | "rolledBack"
            | "recovered"
    ) {
        return Err(recovery_error("目录恢复清单状态无效"));
    }
    if transaction.file_name().and_then(|value| value.to_str()) != Some(operation_id) {
        return Err(recovery_error("目录事务目录与操作 ID 不一致"));
    }
    validate_contract(&manifest.previous, RECOVERY_ERROR_CODE)?;
    validate_contract(&manifest.next, RECOVERY_ERROR_CODE)?;
    crate::transaction_preparation::validate_deployment_target(
        &manifest.target_root, expected_target, transaction,
    )?;
    Ok(())
}

fn audit_recovery_evidence(
    expected_target: &Path,
    transaction: &Path,
    manifest: &DirectoryExchangeManifest,
) -> Result<(), CommandError> {
    let canonical_transaction = canonical_non_symlink_directory(transaction, "目录恢复事务")?;
    let backup_path = transaction.join("backup");
    let backup_contract = match fs::symlink_metadata(&backup_path) {
        Ok(_) => {
            let backup = canonical_non_symlink_directory(&backup_path, "目录恢复备份")?;
            if backup.parent() != Some(canonical_transaction.as_path()) {
                return Err(recovery_error("目录恢复备份不属于目标事务"));
            }
            let contract = contract_directory(&backup, "目录恢复备份", RECOVERY_ERROR_CODE)?;
            if contract != manifest.previous {
                return Err(recovery_error("目录恢复备份树合同校验失败"));
            }
            Some(contract)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(recovery_error(format!("无法读取目录恢复备份：{error}"))),
    };
    let target_contract =
        optional_directory_contract(expected_target, "当前目录恢复目标", RECOVERY_ERROR_CODE)?;
    if target_contract.as_ref() != Some(&manifest.previous)
        && target_contract.as_ref() != Some(&manifest.next)
        && target_contract.is_some()
    {
        return Err(recovery_error(
            "当前目标目录既不匹配事务前树也不匹配事务目标树，拒绝覆盖",
        ));
    }
    let displaced_path = transaction.join("recovery-displaced-target");
    if manifest.state == "recovering" {
        let displaced_contract =
            optional_directory_contract(&displaced_path, "目录恢复隔离目标", RECOVERY_ERROR_CODE)?;
        if displaced_contract.is_some()
            && displaced_contract.as_ref() != Some(&manifest.previous)
            && displaced_contract.as_ref() != Some(&manifest.next)
        {
            return Err(recovery_error(
                "目录恢复隔离目标既不匹配事务前树也不匹配事务目标树",
            ));
        }
        let backup_is_previous = backup_contract.as_ref() == Some(&manifest.previous);
        let target_is_known = target_contract.as_ref() == Some(&manifest.previous)
            || target_contract.as_ref() == Some(&manifest.next);
        let valid_before_swap = backup_is_previous
            && ((target_contract.is_none()) || (target_is_known && displaced_contract.is_none()));
        let valid_after_swap =
            backup_contract.is_none() && target_contract.as_ref() == Some(&manifest.previous);
        if !valid_before_swap && !valid_after_swap {
            return Err(recovery_error(
                "recovering 目录事务的目标、备份和隔离证据组合无效",
            ));
        }
    } else if displaced_path.exists() {
        return Err(recovery_error(
            "非 recovering 目录事务包含恢复隔离目标，拒绝自动处置",
        ));
    } else if backup_contract.is_none() {
        if !matches!(
            manifest.state.as_str(),
            "prepared" | "targetMoved" | "recoveryRequired"
        ) || target_contract.as_ref() != Some(&manifest.previous)
        {
            return Err(recovery_error("目录事务缺少经验证的事务前目录来源"));
        }
        let staging =
            canonical_non_symlink_directory(&transaction.join("staging"), "目录事务影子副本")?;
        if staging.parent() != Some(canonical_transaction.as_path())
            || contract_directory(&staging, "目录事务影子副本", RECOVERY_ERROR_CODE)?
                != manifest.next
        {
            return Err(recovery_error("prepared 目录事务影子树合同校验失败"));
        }
    } else if manifest.state == "targetMoved" || manifest.state == "recoveryRequired" {
        
    }
    Ok(())
}

fn canonical_optional_transaction_root(path: &Path) -> Result<Option<PathBuf>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_dir() {
                return Err(recovery_error("目录恢复事务根必须是非符号链接目录"));
            }
            fs::canonicalize(path)
                .map(Some)
                .map_err(|error| recovery_error(format!("无法规范化目录恢复事务根：{error}")))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(recovery_error(format!("无法读取目录恢复事务根：{error}"))),
    }
}

fn canonical_non_symlink_directory(path: &Path, label: &str) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| recovery_error(format!("无法读取{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(recovery_error(format!("{label}必须是非符号链接目录")));
    }
    fs::canonicalize(path).map_err(|error| recovery_error(format!("无法规范化{label}：{error}")))
}

fn ensure_roots_separate(target: &Path, transaction_root: &Path) -> Result<(), CommandError> {
    if transaction_root.starts_with(target) || target.starts_with(transaction_root) {
        return Err(recovery_error("目录恢复事务根与目标目录不能互相包含"));
    }
    Ok(())
}

fn validate_displaced_evidence(
    displaced: &Path,
    manifest: &DirectoryExchangeManifest,
) -> Result<(), CommandError> {
    let contract = optional_directory_contract(displaced, "目录恢复隔离目标", RECOVERY_ERROR_CODE)?;
    if contract.is_some()
        && contract.as_ref() != Some(&manifest.previous)
        && contract.as_ref() != Some(&manifest.next)
    {
        return Err(recovery_error(
            "目录恢复隔离目标既不匹配事务前树也不匹配事务目标树",
        ));
    }
    Ok(())
}

fn invalid_entry(
    operation_id: String,
    transaction_path: PathBuf,
    target_root: PathBuf,
    message: impl Into<String>,
) -> DirectoryRecoveryEntry {
    DirectoryRecoveryEntry {
        operation_id,
        transaction_path,
        target_root,
        state: "invalid".into(),
        file_count: 0,
        manifest_sha256: None,
        recoverable: false,
        requires_attention: true,
        message: message.into(),
    }
}

fn recovery_error(message: impl Into<String>) -> CommandError {
    CommandError::new(RECOVERY_ERROR_CODE, message, true)
}
