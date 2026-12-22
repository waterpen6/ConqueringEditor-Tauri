use super::*;
use std::time::{Duration, SystemTime};

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCacheCleanupReceipt {
    pub groups: Vec<ProjectCleanupGroup>,
    #[serde(skip)]
    preview: bool,
    pub removed_files: u64,
    pub released_bytes: u64,
    pub skipped_files: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCleanupGroup {
    pub id: String,
    pub directory: String,
    pub bytes: u64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CleanupOptions {
    #[serde(default)]
    preview: bool,
    groups: Vec<String>,
}

const CLEANUP_GROUPS: &[(&str, &str)] = &[
    ("map", "工作副本 / map-render-cache"),
    (
        "gradle",
        ".gradle / 版本目录 / fileHashes、executionHistory、checksums",
    ),
    (".conquering-editor-build", ".conquering-editor-build"),
    ("app/build", "app/build"),
    ("app/.cxx", "app/.cxx"),
    ("apks", "apk-output（保留最新 APK）"),
    (
        "transactions",
        ".conquering-editor-directory-transactions/assets（已完成事务）",
    ),
    ("unpack", "mod_unpack_*（未引用的解包目录）"),
];

impl WorkspaceService {
    pub(super) fn prune_legacy_deployment_backups(&self) -> Vec<ValidationIssue> {
        let mut receipt = ProjectCacheCleanupReceipt::default();
        let cleanup = (|| -> Result<(), CommandError> {
            let Some(root) = &self.root else {
                return Ok(());
            };
            let project = fs::canonicalize(root)
                .map_err(|error| CommandError::internal(format!("无法读取工程目录：{error}")))?;
            let protected = self.cleanup_protected_paths(&project);
            for (scope, target) in [("assets", "app/src/main/assets"), ("main", "app/src/main")] {
                let transactions = project
                    .join(".conquering-editor-directory-transactions")
                    .join(scope);
                if !safe_directory(&project, &transactions) {
                    continue;
                }
                let target = project.join(target);
                let report = storage::scan_directory_exchange_recovery(&target, &transactions)?;
                if report.requires_attention() {
                    receipt.warnings.push(format!(
                        "{scope} 存在待恢复或状态不明的事务，已保留历史部署备份"
                    ));
                    continue;
                }
                for operation_prefix in ["apply-deploy-", "replace-project-map-"] {
                let mut completed = report
                    .entries
                    .iter()
                    .filter(|entry| {
                        entry.operation_id.starts_with(operation_prefix)
                            && matches!(
                                entry.state.as_str(),
                                "committed" | "recovered" | "rolledBack"
                            )
                    })
                    .map(|entry| {
                        fs::symlink_metadata(entry.transaction_path.join("manifest.json"))
                            .and_then(|metadata| metadata.modified())
                            .map(|modified| {
                                (
                                    entry.state == "committed",
                                    modified,
                                    entry.transaction_path.clone(),
                                )
                            })
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| {
                        CommandError::internal(format!(
                            "无法确定历史部署备份顺序，已停止清理：{error}"
                        ))
                    })?;
                if completed.len() <= 1 {
                    continue;
                }
                completed.sort_by(|left, right| right.cmp(left));
                clean_completed_transactions_at(
                    &project,
                    &target,
                    &transactions,
                    &protected,
                    &mut receipt,
                    Some((&completed[0].2, operation_prefix)),
                );
                }
            }
            Ok(())
        })();
        if let Err(error) = cleanup {
            receipt.warnings.push(error.message);
        }
        let mut issues = Vec::new();
        if receipt.removed_files > 0 {
            issues.push(ValidationIssue::info(
                "LEGACY_DEPLOYMENT_BACKUPS_CLEANED",
                format!("已自动清理冗余部署／地图替换备份，释放 {:.1} MiB；每个作用域各保留最近一份及仍被引用的备份", receipt.released_bytes as f64 / (1024.0 * 1024.0)),
            ));
        }
        if receipt.skipped_files > 0 {
            receipt.warnings.push(format!(
                "{} 个历史备份文件未能清理，将在下次打开工程或部署时重试",
                receipt.skipped_files
            ));
        }
        issues.extend(receipt.warnings.into_iter().map(|message| {
            ValidationIssue::warning("DEPLOYMENT_BACKUP_CLEANUP_INCOMPLETE", message)
        }));
        issues
    }

    pub(super) fn prune_deployment_backups(
        &self,
        deployment: &DeployResult,
    ) -> Vec<ValidationIssue> {
        let mut receipt = ProjectCacheCleanupReceipt::default();
        let cleanup = (|| -> Result<(), CommandError> {
            let Some(root) = &self.root else {
                return Ok(());
            };
            let (target, transactions) = match deployment.target_scope {
                DeployTargetScope::Assets => (
                    "app/src/main/assets",
                    ".conquering-editor-directory-transactions/assets",
                ),
                DeployTargetScope::Main => (
                    "app/src/main",
                    ".conquering-editor-directory-transactions/main",
                ),
                DeployTargetScope::App => return Ok(()),
            };
            let project = fs::canonicalize(root)
                .map_err(|error| CommandError::internal(format!("无法读取工程目录：{error}")))?;
            let transactions = project.join(transactions);
            let backup = fs::canonicalize(&deployment.backup_path).map_err(|error| {
                CommandError::internal(format!("无法确认最新部署备份：{error}"))
            })?;
            let current = backup
                .parent()
                .ok_or_else(|| CommandError::internal("最新部署备份缺少事务目录"))?;
            if !safe_directory(&project, &transactions)
                || !safe_directory(&project, current)
                || current.parent() != Some(transactions.as_path())
                || backup.file_name().is_none_or(|name| name != "backup")
            {
                return Err(CommandError::internal(
                    "最新部署备份不属于预期事务目录，已停止自动清理",
                ));
            }
            let protected = self.cleanup_protected_paths(&project);
            clean_completed_transactions_at(
                &project,
                &project.join(target),
                &transactions,
                &protected,
                &mut receipt,
                Some((current, "apply-deploy-")),
            );
            Ok(())
        })();
        if let Err(error) = cleanup {
            receipt.warnings.push(error.message);
        }
        if receipt.skipped_files > 0 {
            receipt.warnings.push(format!(
                "{} 个备份文件未能清理，将在后续部署时重试",
                receipt.skipped_files
            ));
        }
        receipt
            .warnings
            .into_iter()
            .map(|message| {
                ValidationIssue::warning("DEPLOYMENT_BACKUP_CLEANUP_INCOMPLETE", message)
            })
            .collect()
    }

    fn cleanup_protected_paths(&self, project: &Path) -> Vec<PathBuf> {
        self.imported_packages
            .values()
            .flat_map(|item| {
                [
                    &item.source_path,
                    &item.working_copy_path,
                    &item.saved_working_copy_path,
                    &item.deployed_working_copy_path,
                ]
            })
            .chain(self.imported_scenarios.values().flat_map(|item| {
                [
                    &item.source_path,
                    &item.working_copy_path,
                    &item.saved_working_copy_path,
                    &item.deployed_working_copy_path,
                ]
            }))
            .chain(self.imported_event_documents.values().flat_map(|item| {
                [
                    &item.source_path,
                    &item.working_copy_path,
                    &item.saved_working_copy_path,
                    &item.deployed_working_copy_path,
                ]
            }))
            .chain(self.working_copy_root.iter())
            .filter_map(|path| fs::canonicalize(path).ok())
            .filter(|path| path != project)
            .collect()
    }

    pub fn clean_project_caches(
        &mut self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<ProjectCacheCleanupReceipt>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let options: CleanupOptions = serde_json::from_value(request.payload).map_err(|error| {
            CommandError::new(
                "PROJECT_CLEANUP_OPTIONS",
                format!("清理选项无效：{error}"),
                false,
            )
        })?;
        if options
            .groups
            .iter()
            .any(|id| !CLEANUP_GROUPS.iter().any(|(known, _)| id == known))
        {
            return Err(CommandError::new(
                "PROJECT_CLEANUP_OPTIONS",
                "包含不支持的清理目录",
                false,
            ));
        }
        let summary = self.project_summary()?;
        if summary.dirty && !options.preview {
            return Err(CommandError::new(
                "PROJECT_CLEANUP_UNSAVED",
                "请先完成全局保存，再清理工程",
                false,
            ));
        }
        let project = fs::canonicalize(&summary.root_path)
            .map_err(|error| CommandError::internal(format!("无法读取工程目录：{error}")))?;
        let mut receipt = ProjectCacheCleanupReceipt {
            preview: options.preview,
            ..Default::default()
        };
        let protected = self.cleanup_protected_paths(&project);
        for &(group_id, directory) in CLEANUP_GROUPS {
            if !options.preview && !options.groups.iter().any(|id| id == group_id) {
                continue;
            }
            let initial_bytes = receipt.released_bytes;
            
            if group_id == "map" {
                if let Some(root) = &self.working_copy_root {
                    let root = fs::canonicalize(root).map_err(|error| {
                        CommandError::internal(format!("无法读取工作副本目录：{error}"))
                    })?;
                    clean_directory(
                        &root,
                        &root.join(MAP_AREA_MASK_CACHE_DIRECTORY),
                        CacheKind::Map,
                        &mut receipt,
                    );
                }
            }
            let gradle = project.join(".gradle");
            if group_id == "gradle" && safe_directory(&project, &gradle) {
                match fs::read_dir(&gradle) {
                    Ok(entries) => {
                        for (index, entry) in entries.enumerate() {
                            if index >= 256 {
                                receipt
                                    .warnings
                                    .push("Gradle 版本目录超过扫描上限，其余目录已保留".into());
                                break;
                            }
                            let Ok(entry) = entry else {
                                receipt.skipped_files += 1;
                                continue;
                            };
                            let name = entry.file_name().to_string_lossy().into_owned();
                            if name.is_empty()
                                || !name
                                    .bytes()
                                    .all(|byte| byte.is_ascii_digit() || byte == b'.')
                            {
                                continue;
                            }
                            let version = entry.path();
                            if !safe_directory(&project, &version) {
                                continue;
                            }
                            for directory in ["fileHashes", "executionHistory", "checksums"] {
                                clean_directory(
                                    &project,
                                    &version.join(directory),
                                    CacheKind::Gradle,
                                    &mut receipt,
                                );
                            }
                        }
                    }
                    Err(error) => receipt
                        .warnings
                        .push(format!("Gradle 缓存扫描失败：{error}")),
                }
            }
            for relative in [".conquering-editor-build", "app/build", "app/.cxx"] {
                if group_id != relative {
                    continue;
                }
                clean_owned_tree(
                    &project,
                    &project.join(relative),
                    &protected,
                    &mut receipt,
                    0,
                );
            }
            if group_id == "apks" {
                clean_old_apks(&project, &protected, &mut receipt);
            }
            if group_id == "transactions" {
                clean_completed_transactions(&project, &protected, &mut receipt);
            }
            if group_id == "unpack" {
                if let Ok(entries) = fs::read_dir(&project) {
                    for entry in entries.flatten().take(10_000) {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        if !name.starts_with("mod_unpack_") {
                            continue;
                        }
                        let path = entry.path();
                        if safe_directory(&project, &path)
                            && safe_directory(&project, &path.join("raw_apk"))
                        {
                            clean_owned_tree(&project, &path, &protected, &mut receipt, 0);
                        }
                    }
                }
            }
            receipt.groups.push(ProjectCleanupGroup {
                id: group_id.into(),
                directory: directory.into(),
                bytes: receipt.released_bytes - initial_bytes,
            });
        }
        if !options.preview {
            self.deploy_plans.clear();
        }
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: receipt,
            warnings: Vec::new(),
        })
    }
}

#[derive(Clone, Copy)]
enum CacheKind {
    Map,
    Gradle,
}

fn clean_owned_tree(
    root: &Path,
    directory: &Path,
    protected: &[PathBuf],
    receipt: &mut ProjectCacheCleanupReceipt,
    depth: usize,
) {
    if !directory.exists() {
        return;
    }
    if depth > 40 || !safe_directory(root, directory) {
        receipt.warnings.push(format!(
            "已保留不安全或层级过深的目录：{}",
            directory.display()
        ));
        return;
    }
    let Ok(resolved) = fs::canonicalize(directory) else {
        return;
    };
    if protected
        .iter()
        .any(|path| path.starts_with(&resolved) || resolved.starts_with(path))
    {
        receipt
            .warnings
            .push(format!("已保留当前工程引用的目录：{}", directory.display()));
        return;
    }
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            receipt
                .warnings
                .push(format!("无法读取 {}：{error}", directory.display()));
            return;
        }
    };
    for (index, entry) in entries.enumerate() {
        if index >= 100_000 {
            receipt
                .warnings
                .push("清理条目超过上限，其余内容已保留".into());
            break;
        }
        let Ok(entry) = entry else {
            receipt.skipped_files += 1;
            continue;
        };
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            receipt.skipped_files += 1;
            continue;
        };
        if is_link(&metadata) {
            receipt.skipped_files += 1;
            continue;
        }
        if metadata.is_dir() {
            clean_owned_tree(root, &path, protected, receipt, depth + 1);
        } else if metadata.is_file() {
            remove_owned_file(root, &path, protected, receipt);
        }
    }
    if !receipt.preview && safe_directory(root, directory) {
        let _ = fs::remove_dir(directory);
    }
}

fn remove_owned_file(
    root: &Path,
    path: &Path,
    protected: &[PathBuf],
    receipt: &mut ProjectCacheCleanupReceipt,
) {
    let Some(parent) = path.parent() else { return };
    let Ok(metadata) = fs::symlink_metadata(path) else {
        receipt.skipped_files += 1;
        return;
    };
    let Ok(resolved) = fs::canonicalize(path) else {
        receipt.skipped_files += 1;
        return;
    };
    if is_link(&metadata)
        || !metadata.is_file()
        || !safe_directory(root, parent)
        || !resolved.starts_with(root)
        || protected.iter().any(|item| resolved.starts_with(item))
    {
        receipt.skipped_files += 1;
        return;
    }
    if receipt.preview {
        receipt.removed_files += 1;
        receipt.released_bytes = receipt.released_bytes.saturating_add(metadata.len());
        return;
    }
    match fs::remove_file(path) {
        Ok(()) => {
            receipt.removed_files += 1;
            receipt.released_bytes = receipt.released_bytes.saturating_add(metadata.len());
        }
        Err(error) => {
            receipt.skipped_files += 1;
            receipt
                .warnings
                .push(format!("已保留 {}：{error}", path.display()));
        }
    }
}

fn clean_old_apks(root: &Path, protected: &[PathBuf], receipt: &mut ProjectCacheCleanupReceipt) {
    let directory = root.join("apk-output");
    if !safe_directory(root, &directory) {
        return;
    }
    let Ok(entries) = fs::read_dir(&directory) else {
        return;
    };
    let mut apks = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).ok()?;
            if is_link(&metadata)
                || !metadata.is_file()
                || !path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("apk"))
            {
                return None;
            }
            Some((metadata.modified().ok()?, path))
        })
        .collect::<Vec<_>>();
    apks.sort_by(|left, right| right.cmp(left));
    for (_, path) in apks.into_iter().skip(1) {
        remove_owned_file(root, &path, protected, receipt);
    }
}

fn clean_completed_transactions(
    root: &Path,
    protected: &[PathBuf],
    receipt: &mut ProjectCacheCleanupReceipt,
) {
    let transactions = root.join(".conquering-editor-directory-transactions/assets");
    clean_completed_transactions_at(
        root,
        &root.join("app/src/main/assets"),
        &transactions,
        protected,
        receipt,
        None,
    );
}

fn clean_completed_transactions_at(
    root: &Path,
    target: &Path,
    transactions: &Path,
    protected: &[PathBuf],
    receipt: &mut ProjectCacheCleanupReceipt,
    retained: Option<(&Path, &str)>,
) {
    if !safe_directory(root, transactions) {
        return;
    }
    match storage::scan_directory_exchange_recovery(target, transactions) {
        Ok(report) => {
            
            if retained.is_some() && report.requires_attention() {
                receipt
                    .warnings
                    .push("存在待恢复或状态不明的事务，已保留部署备份，未执行自动清理".into());
                return;
            }
            for entry in report.entries {
                if let Some((retained, operation_prefix)) = retained {
                    if !entry.operation_id.starts_with(operation_prefix)
                        || entry.transaction_path == retained
                    {
                        continue;
                    }
                }
                if !entry.requires_attention
                    && matches!(
                        entry.state.as_str(),
                        "committed" | "recovered" | "rolledBack"
                    )
                {
                    let directory = &entry.transaction_path;
                    if !safe_directory(root, directory) {
                        continue;
                    }
                    let Ok(resolved) = fs::canonicalize(directory) else {
                        continue;
                    };
                    if protected
                        .iter()
                        .any(|path| path.starts_with(&resolved) || resolved.starts_with(path))
                    {
                        receipt
                            .warnings
                            .push(format!("已保留当前工程引用的事务：{}", entry.operation_id));
                        continue;
                    }
                    
                    let children = match fs::read_dir(directory) {
                        Ok(children) => children,
                        Err(error) => {
                            receipt
                                .warnings
                                .push(format!("无法读取事务备份 {}：{error}", entry.operation_id));
                            continue;
                        }
                    };
                    for child in children.flatten() {
                        if child.file_name() == "manifest.json" {
                            continue;
                        }
                        let path = child.path();
                        if path.is_dir() {
                            clean_owned_tree(root, &path, protected, receipt, 0);
                        } else {
                            remove_owned_file(root, &path, protected, receipt);
                        }
                    }
                    let only_manifest = fs::read_dir(directory).is_ok_and(|mut children| {
                        children.all(|child| {
                            child.is_ok_and(|child| child.file_name() == "manifest.json")
                        })
                    });
                    if only_manifest || receipt.preview {
                        remove_owned_file(
                            root,
                            &directory.join("manifest.json"),
                            protected,
                            receipt,
                        );
                        if !receipt.preview && safe_directory(root, directory) {
                            let _ = fs::remove_dir(directory);
                        }
                    } else {
                        receipt.warnings.push(format!(
                            "事务 {} 的备份未完全清理，已保留清单供后续重试",
                            entry.operation_id
                        ));
                    }
                } else {
                    receipt.warnings.push(format!(
                        "已保留需要恢复或状态不明的事务 {}：{}",
                        entry.operation_id, entry.message
                    ));
                }
            }
        }
        Err(error) => receipt
            .warnings
            .push(format!("事务备份未清理：{}", error.message)),
    }
}

fn is_link(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}

fn safe_directory(root: &Path, directory: &Path) -> bool {
    let Ok(relative) = directory.strip_prefix(root) else {
        return false;
    };
    let mut current = root.to_path_buf();
    for part in relative.components() {
        if !matches!(part, std::path::Component::Normal(_)) {
            return false;
        }
        current.push(part);
        let Ok(metadata) = fs::symlink_metadata(&current) else {
            return false;
        };
        if is_link(&metadata) || !metadata.is_dir() {
            return false;
        }
    }
    fs::canonicalize(directory).is_ok_and(|path| path.starts_with(root) && path != root)
}

fn cache_name(name: &str, kind: CacheKind) -> bool {
    match kind {
        CacheKind::Map => {
            let Some(stem) = name
                .strip_suffix(".rg16")
                .or_else(|| name.strip_suffix(".sha256"))
            else {
                return false;
            };
            let Some((version, hash)) = stem
                .strip_prefix("area-mask-v")
                .and_then(|value| value.split_once('-'))
            else {
                return false;
            };
            !version.is_empty()
                && version.bytes().all(|byte| byte.is_ascii_digit())
                && hash.len() == 64
                && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        }
        CacheKind::Gradle => matches!(
            name,
            "fileHashes.bin"
                | "resourceHashesCache.bin"
                | "executionHistory.bin"
                | "md5-checksums.bin"
                | "sha1-checksums.bin"
        ),
    }
}

fn clean_directory(
    root: &Path,
    directory: &Path,
    kind: CacheKind,
    receipt: &mut ProjectCacheCleanupReceipt,
) {
    if !safe_directory(root, directory) {
        return;
    }
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            receipt.warnings.push(format!("缓存目录扫描失败：{error}"));
            return;
        }
    };
    for (index, entry) in entries.enumerate() {
        if index >= 20_000 {
            receipt
                .warnings
                .push("缓存条目超过扫描上限，其余文件已保留".into());
            break;
        }
        let Ok(entry) = entry else {
            receipt.skipped_files += 1;
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if !cache_name(&name, kind) {
            receipt.skipped_files += 1;
            continue;
        }
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            receipt.skipped_files += 1;
            continue;
        };
        if is_link(&metadata)
            || !metadata.is_file()
            || !safe_directory(root, directory)
            || !fs::canonicalize(&path).is_ok_and(|resolved| {
                resolved.starts_with(root) && resolved.parent() == Some(directory)
            })
        {
            receipt.skipped_files += 1;
            continue;
        }
        
        let old_enough = metadata
            .modified()
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age > Duration::from_secs(24 * 60 * 60));
        if !old_enough {
            receipt.skipped_files += 1;
            continue;
        }
        if receipt.preview {
            receipt.removed_files += 1;
            receipt.released_bytes = receipt.released_bytes.saturating_add(metadata.len());
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => {
                receipt.removed_files += 1;
                receipt.released_bytes = receipt.released_bytes.saturating_add(metadata.len());
            }
            Err(_) => receipt.skipped_files += 1,
        }
    }
}
