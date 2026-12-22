use std::{
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

use domain::CommandError;

use crate::{
    directory_recovery::{
        write_manifest, DirectoryExchangeManifest, DIRECTORY_MANIFEST_FILE,
        DIRECTORY_MANIFEST_VERSION,
    },
    directory_tree::{
        contract_directory, contract_directory_with_cancel, DirectoryTreeContract,
    },
    path_security::{file_identity, is_link_like, FileIdentity},
    validate_operation_id, write_atomic,
};

#[derive(Debug)]
pub struct DirectoryExchange {
    _preparation_lock: crate::WorkingCopyRootLock,
    target: PathBuf,
    transaction: PathBuf,
    staging: PathBuf,
    backup: PathBuf,
    manifest: PathBuf,
    original: DirectoryTreeContract,
    transaction_identity: FileIdentity,
    staging_identity: FileIdentity,
    cleanup_on_drop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryExchangeResult {
    pub target_path: PathBuf,
    pub backup_path: PathBuf,
}

pub fn prepare_directory_exchange(
    target: &Path,
    transaction_root: &Path,
    operation_id: &str,
) -> Result<DirectoryExchange, CommandError> {
    prepare_directory_exchange_cancellable(target, transaction_root, operation_id, &|| false)
}

pub fn prepare_directory_exchange_cancellable(
    target: &Path,
    transaction_root: &Path,
    operation_id: &str,
    is_canceled: &dyn Fn() -> bool,
) -> Result<DirectoryExchange, CommandError> {
    check_canceled(is_canceled)?;
    validate_operation_id(operation_id)?;
    let target_metadata = fs::symlink_metadata(target)
        .map_err(|error| transaction_error(format!("无法读取目标目录：{error}")))?;
    if is_link_like(&target_metadata) || !target_metadata.is_dir() {
        return Err(transaction_error("部署目标必须是非符号链接目录"));
    }
    let target = fs::canonicalize(target)
        .map_err(|error| transaction_error(format!("无法读取目标目录：{error}")))?;
    fs::create_dir_all(transaction_root)
        .map_err(|error| transaction_error(format!("无法创建事务目录：{error}")))?;
    let transaction_metadata = fs::symlink_metadata(transaction_root)
        .map_err(|error| transaction_error(format!("无法读取事务目录：{error}")))?;
    if is_link_like(&transaction_metadata) || !transaction_metadata.is_dir() {
        return Err(transaction_error("事务目录必须是非符号链接目录"));
    }
    let transaction_root = fs::canonicalize(transaction_root)
        .map_err(|error| transaction_error(format!("无法解析事务目录：{error}")))?;
    if transaction_root.starts_with(&target) || target.starts_with(&transaction_root) {
        return Err(transaction_error("事务目录与部署目标不能互相包含"));
    }

    let transaction = transaction_root.join(operation_id);
    let preparation_lock = crate::transaction_preparation::lock_transaction_preparation(&transaction_root)?;
    fs::create_dir(&transaction).map_err(|error| {
        transaction_error(format!("无法创建独立事务目录，操作 ID 可能重复：{error}"))
    })?;
    let transaction_identity = file_identity(&transaction)
        .map_err(|error| transaction_error(format!("无法记录目录事务身份：{error}")))?;
    let staging = transaction.join("staging");
    let backup = transaction.join("backup");
    let original = match contract_directory_with_cancel(
        &target,
        "目录事务原目标",
        "DEPLOY_TRANSACTION_FAILED",
        is_canceled,
    ) {
        Ok(contract) => contract,
        Err(error) => {
            cleanup_owned_transaction(&transaction, transaction_identity);
            return Err(error);
        }
    };
    if let Err(error) = clone_directory(&target, &staging, is_canceled) {
        cleanup_owned_transaction(&transaction, transaction_identity);
        return Err(error);
    }
    let cloned = match contract_directory_with_cancel(
        &staging,
        "目录事务初始影子副本",
        "DEPLOY_TRANSACTION_FAILED",
        is_canceled,
    ) {
        Ok(contract) => contract,
        Err(error) => {
            cleanup_owned_transaction(&transaction, transaction_identity);
            return Err(error);
        }
    };
    if cloned != original {
        cleanup_owned_transaction(&transaction, transaction_identity);
        return Err(transaction_error(
            "部署目标在创建影子副本期间发生变化，拒绝继续",
        ));
    }
    let staging_identity = file_identity(&staging)
        .map_err(|error| transaction_error(format!("无法记录影子副本目录身份：{error}")))?;
    Ok(DirectoryExchange {
        _preparation_lock: preparation_lock,
        target,
        transaction,
        staging,
        backup,
        manifest: transaction_root
            .join(operation_id)
            .join(DIRECTORY_MANIFEST_FILE),
        original,
        transaction_identity,
        staging_identity,
        cleanup_on_drop: true,
    })
}

impl DirectoryExchange {
    pub fn stage_files(&self, files: &[(PathBuf, Vec<u8>)]) -> Result<(), CommandError> {
        let mut paths = std::collections::BTreeSet::new();
        for (path, _) in files {
            validate_relative_path(path)?;
            let key = path.to_string_lossy().replace('\\', "/");
            let key = if cfg!(windows) { key.to_lowercase() } else { key };
            if !paths.insert(key) { return Err(transaction_error("批量暂存路径重复")); }
        }
        let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1).min(8).min(files.len()).max(1);
        std::thread::scope(|scope| {
            let jobs = (0..workers).map(|worker| scope.spawn(move || {
                files.iter().skip(worker).step_by(workers).try_for_each(|(path, bytes)| self.stage_file(path, bytes))
            })).collect::<Vec<_>>();
            let results = jobs.into_iter().map(|job| job.join()
                .unwrap_or_else(|_| Err(transaction_error("批量暂存线程异常退出")))).collect::<Vec<_>>();
            results.into_iter().collect::<Result<Vec<_>, _>>().map(|_| ())
        })
    }

    pub fn stage_file(&self, relative: &Path, bytes: &[u8]) -> Result<(), CommandError> {
        let path = self.checked_staging_file_path(relative, true)?;
        reject_link_like_file(&path)?;
        write_atomic(&path, bytes).map_err(|error| {
            transaction_error(format!(
                "无法写入部署影子副本 {}：{}",
                relative.display(),
                error.message
            ))
        })?;
        self.verify_staging_file_path(relative, &path)
    }

    pub fn remove_staged_file(&self, relative: &Path) -> Result<bool, CommandError> {
        let path = self.checked_staging_file_path(relative, false)?;
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(transaction_error(format!("无法读取影子副本文件：{error}"))),
        };
        if is_link_like(&metadata) || !metadata.is_file() {
            return Err(transaction_error("只能从部署影子副本中删除文件"));
        }
        self.verify_staging_file_path(relative, &path)?;
        fs::remove_file(&path)
            .map_err(|error| transaction_error(format!("无法删除影子副本文件：{error}")))?;
        self.verify_staging_parent_path(relative)?;
        Ok(true)
    }

    pub fn staging_root(&self) -> &Path {
        &self.staging
    }

    pub fn backup_path(&self) -> &Path {
        &self.backup
    }

    pub fn commit(mut self) -> Result<DirectoryExchangeResult, CommandError> {
        self.verify_staging_root()?;
        if self.backup.exists() {
            return Err(transaction_error("事务备份目录已存在，拒绝覆盖"));
        }
        let previous =
            contract_directory(&self.target, "目录事务目标", "DEPLOY_TRANSACTION_FAILED")?;
        if previous != self.original {
            return Err(transaction_error(
                "部署目标在影子副本准备后被外部修改，拒绝覆盖",
            ));
        }
        let next = contract_directory(
            &self.staging,
            "目录事务影子副本",
            "DEPLOY_TRANSACTION_FAILED",
        )?;
        let mut manifest = DirectoryExchangeManifest {
            version: DIRECTORY_MANIFEST_VERSION,
            state: "prepared".into(),
            target_root: self.target.to_string_lossy().into_owned(),
            previous,
            next,
        };
        write_manifest(&self.manifest, &manifest).map_err(|error| {
            transaction_error(format!("无法准备目录事务清单：{}", error.message))
        })?;
        self.cleanup_on_drop = false;
        if let Err(error) = fs::rename(&self.target, &self.backup) {
            manifest.state = "rolledBack".into();
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(format!(
                "无法把当前目录移动到备份：{error}"
            )));
        }
        let backup_contract =
            contract_directory(&self.backup, "目录事务备份", "DEPLOY_TRANSACTION_FAILED");
        if !backup_contract
            .as_ref()
            .is_ok_and(|contract| contract == &manifest.previous)
        {
            let rollback = fs::rename(&self.backup, &self.target);
            manifest.state = if rollback.is_ok() {
                "rolledBack".into()
            } else {
                "recoveryRequired".into()
            };
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(format!(
                "部署目标在换出期间发生变化；回滚{}",
                if rollback.is_ok() { "成功" } else { "失败" }
            )));
        }
        manifest.state = "targetMoved".into();
        if let Err(error) = write_manifest(&self.manifest, &manifest) {
            let rollback = fs::rename(&self.backup, &self.target);
            manifest.state = if rollback.is_ok() {
                "rolledBack".into()
            } else {
                "recoveryRequired".into()
            };
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(format!(
                "无法记录目录目标已移动状态：{}；回滚{}",
                error.message,
                if rollback.is_ok() { "成功" } else { "失败" }
            )));
        }
        let staged_contract = contract_directory(
            &self.staging,
            "换入前目录事务影子副本",
            "DEPLOY_TRANSACTION_FAILED",
        );
        if !staged_contract
            .as_ref()
            .is_ok_and(|contract| contract == &manifest.next)
        {
            let rollback = fs::rename(&self.backup, &self.target);
            manifest.state = if rollback.is_ok() {
                "rolledBack".into()
            } else {
                "recoveryRequired".into()
            };
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(format!(
                "目录事务影子副本在换入前发生变化；回滚{}",
                if rollback.is_ok() { "成功" } else { "失败" }
            )));
        }
        if let Err(error) = self.verify_staging_root() {
            let rollback = fs::rename(&self.backup, &self.target);
            manifest.state = if rollback.is_ok() {
                "rolledBack".into()
            } else {
                "recoveryRequired".into()
            };
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(format!(
                "目录事务影子副本在换入前身份复检失败：{}；回滚{}",
                error.message,
                if rollback.is_ok() { "成功" } else { "失败" }
            )));
        }
        if let Err(error) = fs::rename(&self.staging, &self.target) {
            let rollback = fs::rename(&self.backup, &self.target);
            manifest.state = if rollback.is_ok() {
                "rolledBack".into()
            } else {
                "recoveryRequired".into()
            };
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(format!(
                "无法启用影子副本：{error}；回滚{}",
                if rollback.is_ok() { "成功" } else { "失败" }
            )));
        }
        let actual = contract_directory(
            &self.target,
            "目录事务提交目标",
            "DEPLOY_TRANSACTION_FAILED",
        );
        if !actual
            .as_ref()
            .is_ok_and(|contract| contract == &manifest.next)
        {
            manifest.state = "recoveryRequired".into();
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(
                "目录事务提交后目标树校验失败，必须显式恢复",
            ));
        }
        manifest.state = "committed".into();
        if let Err(error) = write_manifest(&self.manifest, &manifest) {
            manifest.state = "recoveryRequired".into();
            let _ = write_manifest(&self.manifest, &manifest);
            return Err(transaction_error(format!(
                "目录事务已换入影子副本，但无法确认提交状态：{}；必须显式恢复",
                error.message
            )));
        }
        Ok(DirectoryExchangeResult {
            target_path: self.target.clone(),
            backup_path: self.backup.clone(),
        })
    }

    fn checked_staging_file_path(
        &self,
        relative: &Path,
        create_parents: bool,
    ) -> Result<PathBuf, CommandError> {
        validate_relative_path(relative)?;
        self.verify_staging_root()?;
        let parent = relative
            .parent()
            .expect("已验证的相对文件路径始终具有父路径");
        let mut current = self.staging.clone();
        for component in parent.components() {
            let Component::Normal(component) = component else {
                unreachable!("相对路径已经通过组件校验")
            };
            current.push(component);
            match fs::symlink_metadata(&current) {
                Ok(metadata) => {
                    if is_link_like(&metadata) || !metadata.is_dir() {
                        return Err(transaction_error(format!(
                            "部署影子副本路径层级必须是普通目录：{}",
                            current.display()
                        )));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound && create_parents => {
                    fs::create_dir(&current).map_err(|error| {
                        transaction_error(format!("无法创建影子副本目录：{error}"))
                    })?;
                    let metadata = fs::symlink_metadata(&current).map_err(|error| {
                        transaction_error(format!("无法复检影子副本目录：{error}"))
                    })?;
                    if is_link_like(&metadata) || !metadata.is_dir() {
                        return Err(transaction_error(format!(
                            "新建影子副本路径层级不是普通目录：{}",
                            current.display()
                        )));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(self.staging.join(relative))
                }
                Err(error) => {
                    return Err(transaction_error(format!(
                        "无法检查影子副本路径层级：{error}"
                    )))
                }
            }
        }
        self.verify_staging_parent_path(relative)?;
        Ok(self.staging.join(relative))
    }

    fn verify_staging_file_path(
        &self,
        relative: &Path,
        expected: &Path,
    ) -> Result<(), CommandError> {
        self.verify_staging_parent_path(relative)?;
        let metadata = fs::symlink_metadata(expected)
            .map_err(|error| transaction_error(format!("无法复检影子副本文件：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_file() {
            return Err(transaction_error("部署影子副本写入结果不是普通文件"));
        }
        let canonical = fs::canonicalize(expected)
            .map_err(|error| transaction_error(format!("无法解析影子副本文件：{error}")))?;
        let root = self.canonical_staging_root()?;
        if canonical
            .parent()
            .is_none_or(|parent| !parent.starts_with(&root))
        {
            return Err(transaction_error("部署影子副本文件越出事务暂存根"));
        }
        Ok(())
    }

    fn verify_staging_parent_path(&self, relative: &Path) -> Result<(), CommandError> {
        self.verify_staging_root()?;
        let parent = self
            .staging
            .join(relative)
            .parent()
            .expect("已验证的相对文件路径始终具有父路径")
            .to_path_buf();
        let metadata = fs::symlink_metadata(&parent)
            .map_err(|error| transaction_error(format!("无法读取影子副本父目录：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(transaction_error("部署影子副本父路径必须是普通目录"));
        }
        let canonical = fs::canonicalize(&parent)
            .map_err(|error| transaction_error(format!("无法解析影子副本父目录：{error}")))?;
        let root = self.canonical_staging_root()?;
        if !canonical.starts_with(&root) {
            return Err(transaction_error("部署影子副本父路径越出事务暂存根"));
        }
        Ok(())
    }

    fn verify_staging_root(&self) -> Result<(), CommandError> {
        let metadata = fs::symlink_metadata(&self.staging)
            .map_err(|error| transaction_error(format!("无法读取部署影子副本根：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(transaction_error("部署影子副本根必须是普通目录"));
        }
        let canonical = fs::canonicalize(&self.staging)
            .map_err(|error| transaction_error(format!("无法解析部署影子副本根：{error}")))?;
        let identity = file_identity(&self.staging)
            .map_err(|error| transaction_error(format!("无法复检影子副本目录身份：{error}")))?;
        if identity != self.staging_identity {
            return Err(transaction_error("部署影子副本根已被外部替换"));
        }
        let transaction = fs::canonicalize(&self.transaction)
            .map_err(|error| transaction_error(format!("无法解析目录事务根：{error}")))?;
        let transaction_identity = file_identity(&self.transaction)
            .map_err(|error| transaction_error(format!("无法复检目录事务身份：{error}")))?;
        if transaction_identity != self.transaction_identity {
            return Err(transaction_error("目录事务已被外部替换"));
        }
        if canonical.parent() != Some(transaction.as_path()) {
            return Err(transaction_error("部署影子副本根不再属于当前事务"));
        }
        Ok(())
    }

    fn canonical_staging_root(&self) -> Result<PathBuf, CommandError> {
        self.verify_staging_root()?;
        fs::canonicalize(&self.staging)
            .map_err(|error| transaction_error(format!("无法解析部署影子副本根：{error}")))
    }
}

impl Drop for DirectoryExchange {
    fn drop(&mut self) {
        if self.cleanup_on_drop {
            cleanup_owned_transaction(&self.transaction, self.transaction_identity);
        }
    }
}

fn cleanup_owned_transaction(transaction: &Path, identity: FileIdentity) {
    if file_identity(transaction).is_ok_and(|current| current == identity) {
        let _ = fs::remove_dir_all(transaction);
    }
}

pub(crate) fn clone_directory(
    source: &Path,
    destination: &Path,
    is_canceled: &dyn Fn() -> bool,
) -> Result<(), CommandError> {
    check_canceled(is_canceled)?;
    fs::create_dir_all(destination)
        .map_err(|error| transaction_error(format!("无法创建影子副本目录：{error}")))?;
    let mut files = Vec::new();
    for entry in fs::read_dir(source)
        .map_err(|error| transaction_error(format!("无法读取部署目标：{error}")))?
    {
        check_canceled(is_canceled)?;
        let entry =
            entry.map_err(|error| transaction_error(format!("无法读取部署目标项：{error}")))?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        let metadata = fs::symlink_metadata(&source_path)
            .map_err(|error| transaction_error(format!("无法读取文件元数据：{error}")))?;
        if is_link_like(&metadata) {
            return Err(transaction_error(format!(
                "部署目标包含不允许的符号链接 {}",
                source_path.display()
            )));
        }
        if metadata.is_dir() {
            clone_directory(&source_path, &destination_path, is_canceled)?;
        } else if metadata.is_file() {
            files.push((source_path, destination_path, metadata));
            if files.len() >= 128 {
                copy_files_parallel(&files)?;
                files.clear();
            }
        } else {
            return Err(transaction_error(format!(
                "部署目标包含不支持的文件类型 {}",
                source_path.display()
            )));
        }
    }
    check_canceled(is_canceled)?;
    copy_files_parallel(&files)?;
    check_canceled(is_canceled)?;
    Ok(())
}

fn copy_files_parallel(files: &[(PathBuf, PathBuf, fs::Metadata)]) -> Result<(), CommandError> {
    let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1).min(8).min(files.len()).max(1);
    std::thread::scope(|scope| {
        let jobs = (0..workers).map(|worker| scope.spawn(move || {
            files.iter().skip(worker).step_by(workers).try_for_each(|(source, target, metadata)|
                copy_file_cancellable(source, target, metadata, &|| false))
        })).collect::<Vec<_>>();
        let results = jobs.into_iter().map(|job| job.join()
            .unwrap_or_else(|_| Err(transaction_error("影子副本复制线程异常退出")))).collect::<Vec<_>>();
        results.into_iter().collect::<Result<Vec<_>, _>>().map(|_| ())
    })
}

pub(crate) fn copy_file_cancellable(
    source: &Path,
    destination: &Path,
    source_metadata: &fs::Metadata,
    is_canceled: &dyn Fn() -> bool,
) -> Result<(), CommandError> {
    check_canceled(is_canceled)?;
    let mut input = fs::File::open(source).map_err(|error| {
        transaction_error(format!("无法打开待复制文件 {}：{error}", source.display()))
    })?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|error| {
            transaction_error(format!(
                "无法创建影子副本文件 {}：{error}",
                destination.display()
            ))
        })?;
    let mut copied = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check_canceled(is_canceled)?;
        let count = input.read(&mut buffer).map_err(|error| {
            transaction_error(format!("无法读取待复制文件 {}：{error}", source.display()))
        })?;
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count]).map_err(|error| {
            transaction_error(format!(
                "无法写入影子副本文件 {}：{error}",
                destination.display()
            ))
        })?;
        copied = copied
            .checked_add(count as u64)
            .ok_or_else(|| transaction_error("影子副本文件长度溢出"))?;
    }
    output.flush().map_err(|error| {
        transaction_error(format!(
            "无法刷新影子副本文件 {}：{error}",
            destination.display()
        ))
    })?;
    if copied != source_metadata.len() {
        return Err(transaction_error(format!(
            "待复制文件在复制期间发生变化：{}",
            source.display()
        )));
    }
    
    let modified = source_metadata.modified().map_err(|error| {
        transaction_error(format!("无法读取原文件修改时间：{error}"))
    })?;
    let times = fs::FileTimes::new().set_modified(modified);
    #[cfg(windows)]
    let times = {
        use std::os::windows::fs::FileTimesExt;
        let created = source_metadata.created().map_err(|error| {
            transaction_error(format!("无法读取原文件创建时间：{error}"))
        })?;
        times.set_created(created)
    };
    output.set_times(times).map_err(|error| {
        transaction_error(format!("无法保留影子副本文件时间：{error}"))
    })?;
    fs::set_permissions(destination, source_metadata.permissions()).map_err(|error| {
        transaction_error(format!(
            "无法保留影子副本文件权限 {}：{error}",
            destination.display()
        ))
    })?;
    Ok(())
}

fn check_canceled(is_canceled: &dyn Fn() -> bool) -> Result<(), CommandError> {
    if is_canceled() {
        return Err(CommandError::new(
            "OPERATION_CANCELED",
            "操作已在部署影子副本提交前取消",
            false,
        )
        .localized("core.command-error.operation-canceled"));
    }
    Ok(())
}

fn reject_link_like_file(path: &Path) -> Result<(), CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_link_like(&metadata) || !metadata.is_file() => Err(transaction_error(
            "部署影子副本目标必须是普通文件或尚不存在",
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(transaction_error(format!(
            "无法检查影子副本目标文件：{error}"
        ))),
    }
}

fn validate_relative_path(path: &Path) -> Result<(), CommandError> {
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            format!("部署相对路径无效：{}", path.display()),
            false,
        ));
    }
    Ok(())
}

fn transaction_error(message: impl Into<String>) -> CommandError {
    CommandError::new("DEPLOY_TRANSACTION_FAILED", message, true)
}
