use std::{collections::BTreeMap, fs, io::{Read, Write}, path::{Path, PathBuf}, time::SystemTime};

use commands::{ExportGameProjectPayload, GameProjectExportSnapshot};
use domain::{CommandEnvelope, CommandError, CommandResult, ExportResult, OperationState};
use sha2::{Digest, Sha256};
use tauri::{ipc::Channel, State};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

use crate::{operation_registry::CancellationToken, progress_event, AppState, OperationProgress};

const PORTABLE: &str = ".conquering-editor-workspace";

#[tauri::command]
pub async fn export_game_project(
    request: CommandEnvelope<ExportGameProjectPayload>,
    on_progress: Channel<OperationProgress>,
    state: State<'_, AppState>,
) -> Result<CommandResult<ExportResult>, CommandError> {
    let operation_id = request.operation_id.clone();
    let operations = state.operations.clone();
    state.workspace.clone().run_blocking_task("导出游戏工程", move |executor| {
        let (lease, ()) = operations.register_with(&operation_id, || Ok(()))?;
        let cancellation = lease.cancellation_token();
        let report = |phase: &str, completed: u64, message: &str| {
            let _ = on_progress.send(progress_event(&operation_id, OperationState::Running,
                phase, completed, 5, message, None, BTreeMap::new(), true, None, None));
        };
        report("preparing", 0, "正在准备当前游戏工程");
        let result = (|| {
            let (snapshot, policy, source) = executor.with_lock(|workspace| {
                let snapshot = workspace.prepare_game_project_export(request)?;
                let policy = ExportPolicy::new(&snapshot)?;
                let source = inventory(&snapshot.project_root, Some(&policy), &cancellation)?;
                Ok((snapshot, policy, source))
            })?;
            write_archive(snapshot, policy, source, &cancellation, &report)
        })();
        let canceled = lease.finish();
        let (status, message, output, error) = match &result {
            Ok(value) => (OperationState::Succeeded,
                "游戏工程已导出；在另一台电脑解压后，选择工程文件夹即可继续编辑。".to_owned(),
                Some(value.value.artifact_path.clone()), None),
            Err(error) if canceled || error.code == "OPERATION_CANCELED" =>
                (OperationState::Canceled, "游戏工程导出已取消".to_owned(), None, Some(error.code.clone())),
            Err(error) => (OperationState::Failed, error.message.clone(), None, Some(error.code.clone())),
        };
        let (phase, completed) = match &status {
            OperationState::Succeeded => ("completed", 5),
            OperationState::Canceled => ("canceled", 0),
            _ => ("failed", 0),
        };
        let _ = on_progress.send(progress_event(&operation_id, status, phase, completed, 5,
            &message, None, BTreeMap::new(), false, output, error));
        result
    }).await
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    path: PathBuf,
    directory: bool,
    bytes: u64,
    modified: SystemTime,
}

fn write_archive(
    snapshot: GameProjectExportSnapshot,
    policy: ExportPolicy,
    source: BTreeMap<String, Entry>,
    cancellation: &CancellationToken,
    report: &impl Fn(&str, u64, &str),
) -> Result<CommandResult<ExportResult>, CommandError> {
    check_cancel(cancellation)?;
    let project_name = snapshot.project_root.file_name().and_then(|name| name.to_str())
        .ok_or_else(|| failure("工程目录名称不是有效的 UTF-8 名称"))?;
    let stage = tempfile::Builder::new().prefix("conquering-project-export-")
        .tempdir_in(snapshot.transaction.target_path().parent().unwrap()).map_err(io_error)?;
    report("checkpoint", 1, "正在收集最新工作副本和继续编辑所需的资源");
    let mut source_hashes = BTreeMap::new();
    for (name, entry) in &source {
        if entry.directory { continue; }
        verify_metadata(entry)?;
        let mut input = fs::File::open(&entry.path).map_err(io_error)?;
        let fingerprint = copy_hashed(&mut input, &mut std::io::sink(), cancellation)?;
        if fingerprint.0 != entry.bytes { return Err(source_changed()); }
        verify_metadata(entry)?;
        source_hashes.insert(name.clone(), fingerprint);
    }
    storage::persist_portable_project_checkpoint(stage.path(), &snapshot.working_copy_root, &snapshot.checkpoint)?;
    storage::compact_portable_export(stage.path(), &source_hashes, &|| cancellation.is_canceled())?;
    let portable = inventory(stage.path(), None, cancellation)?;
    let mut entries = source.clone();
    for (name, entry) in portable {
        if entries.insert(name, entry).is_some() { return Err(failure("导出目录出现重复资源")); }
    }
    check_cancel(cancellation)?;
    report("packing", 2, "正在打包源码、地图、剧本和资源");
    let file = fs::OpenOptions::new().write(true).create_new(true)
        .open(snapshot.transaction.staging_path()).map_err(io_error)?;
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
        .compression_level(Some(9)).large_file(true);
    archive.add_directory(format!("{project_name}/"), options).map_err(zip_error)?;
    let mut hashes = BTreeMap::new();
    for (name, entry) in &entries {
        check_cancel(cancellation)?;
        let archive_name = format!("{project_name}/{name}");
        if entry.directory {
            archive.add_directory(format!("{archive_name}/"), options).map_err(zip_error)?;
            continue;
        }
        verify_metadata(entry)?;
        let mode = if name == "gradlew" { 0o755 } else { 0o644 };
        archive.start_file(&archive_name, options.unix_permissions(mode)).map_err(zip_error)?;
        let mut input = fs::File::open(&entry.path).map_err(io_error)?;
        let (size, hash) = copy_hashed(&mut input, &mut archive, cancellation)?;
        if size != entry.bytes { return Err(source_changed()); }
        if source_hashes.get(name).is_some_and(|expected| expected.0 != size || expected.1 != hash) {
            return Err(source_changed());
        }
        verify_metadata(entry)?;
        hashes.insert(archive_name, (size, hash));
    }
    archive.finish().map_err(zip_error)?.sync_all().map_err(io_error)?;

    report("verifying", 3, "正在回读压缩包并校验资源完整性");
    let mut archive = ZipArchive::new(fs::File::open(snapshot.transaction.staging_path()).map_err(io_error)?)
        .map_err(zip_error)?;
    if archive.len() != entries.len() + 1 { return Err(failure("导出压缩包的文件数量校验失败")); }
    for (name, expected) in &hashes {
        let mut entry = archive.by_name(name).map_err(zip_error)?;
        if copy_hashed(&mut entry, &mut std::io::sink(), cancellation)? != *expected {
            return Err(failure(format!("导出压缩包回读校验失败：{name}")));
        }
    }
    drop(archive);
    if inventory(&snapshot.project_root, Some(&policy), cancellation)? != source { return Err(source_changed()); }
    for (name, entry) in &source {
        if entry.directory { continue; }
        let mut input = fs::File::open(&entry.path).map_err(io_error)?;
        let expected = &hashes[&format!("{project_name}/{name}")];
        if copy_hashed(&mut input, &mut std::io::sink(), cancellation)? != *expected {
            return Err(source_changed());
        }
    }
    report("committing", 4, "正在完成工程导出");
    if !cancellation.begin_commit() { return Err(canceled()); }
    let archive_bytes = fs::metadata(snapshot.transaction.staging_path()).map_err(io_error)?.len();
    let target = snapshot.transaction.commit()?;
    Ok(CommandResult {
        operation_id: snapshot.operation_id,
        revision: snapshot.checkpoint.revision,
        value: ExportResult {
            import_id: "game-project".into(), format: "game-project-zip".into(),
            artifact_path: target.to_string_lossy().into_owned(), entry_count: (entries.len() + 1) as u64,
            archive_bytes,
        },
        warnings: Vec::new(),
    })
}

fn inventory(root: &Path, policy: Option<&ExportPolicy>, cancellation: &CancellationToken) -> Result<BTreeMap<String, Entry>, CommandError> {
    if let Some(policy) = policy { policy.verify_transactions(cancellation)?; }
    let mut result = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        check_cancel(cancellation)?;
        for item in fs::read_dir(&directory).map_err(io_error)? {
            let path = item.map_err(io_error)?.path();
            let relative = path.strip_prefix(root).map_err(|_| failure("导出文件越出工程目录"))?;
            let name = relative.to_str().ok_or_else(|| failure("工程包含无法携带的文件名称"))?.replace('\\', "/");
            if name.rsplit('/').next() == Some(".conquering-editor.lock")
                || policy.is_some_and(|policy| policy.excluded(&name)) { continue; }
            let metadata = fs::symlink_metadata(&path).map_err(io_error)?;
            if link_like(&metadata) || (!metadata.is_file() && !metadata.is_dir()) {
                return Err(failure(format!("工程资源不是独立普通文件或目录：{name}")));
            }
            let directory = metadata.is_dir();
            if directory { pending.push(path.clone()); }
            result.insert(name, Entry { path, directory,
                bytes: if directory { 0 } else { metadata.len() },
                modified: if directory { SystemTime::UNIX_EPOCH } else { metadata.modified().map_err(io_error)? },
            });
        }
    }
    Ok(result)
}

struct ExportPolicy {
    protected: Vec<String>,
    completed_transactions: BTreeMap<String, (PathBuf, String)>,
}

impl ExportPolicy {
    fn new(snapshot: &GameProjectExportSnapshot) -> Result<Self, CommandError> {
        let root = path_key(&fs::canonicalize(&snapshot.project_root).map_err(io_error)?);
        let mut protected = Vec::new();
        let references = snapshot.checkpoint.resources.iter().flat_map(|resource| {
            resource.source_path.iter().map(String::as_str)
                .chain(resource.migration_report.iter().map(|report| report.source_root.as_str()))
        });
        for reference in references {
            
            
            if !under(&path_key(Path::new(reference)), &root) { continue; }
            let path = match fs::canonicalize(reference) {
                Ok(path) => path,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(io_error(error)),
            };
            let path = path_key(&path);
            if path == root { protected.push(String::new()); }
            else if let Some(relative) = path.strip_prefix(&format!("{root}/")) {
                protected.push(relative.to_owned());
            }
        }
        let mut completed_transactions = BTreeMap::new();
        for (path, hash) in &snapshot.completed_transactions {
            let key = path_key(path);
            let name = key.strip_prefix(&format!("{root}/"))
                .ok_or_else(|| failure("导出事务备份不属于当前工程"))?;
            if !protected.iter().any(|reference| under(reference, name)) {
                completed_transactions.insert(name.to_owned(), (path.join("manifest.json"), hash.clone()));
            }
        }
        Ok(Self { protected, completed_transactions })
    }

    fn excluded(&self, name: &str) -> bool {
        let name = path_key(Path::new(name));
        if under(&name, PORTABLE) { return true; }
        
        
        [".git", ".gradle", ".idea", ".codegraph", "build", "apk-output",
            ".conquering-map-exchange", ".conquering-editor-build",
            ".conquering-editor-reports", ".conquering-editor/logs",
            "app/build", "app/.cxx", "app/.externalNativeBuild"]
            .iter().map(|prefix| path_key(Path::new(prefix)))
            .any(|prefix| under(&name, &prefix) && !self.retains_reference(&name, &prefix))
            || self.completed_transactions.keys().any(|prefix| under(&name, prefix))
            
            
            || (name.starts_with("outputs/") && !self.retains_reference(&name, "outputs")
                && (name.ends_with(".apk") || name.ends_with(".aab")
                    || name.ends_with(".log") || name.ends_with(".jsonl")
                    || name.ends_with("/output-metadata.json")))
            || (name.starts_with("app/release/") && name["app/release/".len()..].find('/').is_none()
                && !self.retains_reference(&name, "app/release")
                && (name.ends_with(".apk") || name.ends_with(".aab") || name == "app/release/output-metadata.json"))
    }

    fn retains_reference(&self, name: &str, generated_root: &str) -> bool {
        
        
        self.protected.iter().any(|reference| under(reference, generated_root) && paths_overlap(reference, name))
    }

    fn verify_transactions(&self, cancellation: &CancellationToken) -> Result<(), CommandError> {
        for (path, expected) in self.completed_transactions.values() {
            let metadata = fs::symlink_metadata(path).map_err(io_error)?;
            if link_like(&metadata) || !metadata.is_file() { return Err(source_changed()); }
            let mut file = fs::File::open(path).map_err(io_error)?;
            if copy_hashed(&mut file, &mut std::io::sink(), cancellation)?.1 != *expected {
                return Err(source_changed());
            }
        }
        Ok(())
    }
}

fn under(path: &str, parent: &str) -> bool {
    parent.is_empty() || path == parent || path.strip_prefix(parent).is_some_and(|tail| tail.starts_with('/'))
}

fn paths_overlap(left: &str, right: &str) -> bool { under(left, right) || under(right, left) }

fn path_key(path: &Path) -> String {
    let value = path.to_string_lossy().replace('\\', "/");
    #[cfg(windows)]
    {
        let value = value.to_lowercase();
        let value = if let Some(unc) = value.strip_prefix("//?/unc/") { format!("//{unc}") }
            else { value.strip_prefix("//?/").unwrap_or(&value).to_owned() };
        value.trim_end_matches('/').to_owned()
    }
    #[cfg(not(windows))]
    { value.trim_end_matches('/').to_owned() }
}

fn verify_metadata(entry: &Entry) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(&entry.path).map_err(io_error)?;
    if link_like(&metadata) || !metadata.is_file() || metadata.len() != entry.bytes
        || metadata.modified().map_err(io_error)? != entry.modified { return Err(source_changed()); }
    Ok(())
}

fn copy_hashed(input: &mut impl Read, output: &mut impl Write, cancellation: &CancellationToken) -> Result<(u64, String), CommandError> {
    let mut buffer = [0u8; 64 * 1024];
    let mut digest = Sha256::new();
    let mut size = 0;
    loop {
        check_cancel(cancellation)?;
        let read = input.read(&mut buffer).map_err(io_error)?;
        if read == 0 { break; }
        output.write_all(&buffer[..read]).map_err(io_error)?;
        digest.update(&buffer[..read]);
        size += read as u64;
    }
    Ok((size, format!("{:x}", digest.finalize())))
}

fn check_cancel(token: &CancellationToken) -> Result<(), CommandError> {
    if token.is_canceled() { Err(canceled()) } else { Ok(()) }
}
fn canceled() -> CommandError { CommandError::new("OPERATION_CANCELED", "游戏工程导出已取消", true) }
fn failure(message: impl Into<String>) -> CommandError { CommandError::new("GAME_PROJECT_EXPORT_FAILED", message, true) }
fn source_changed() -> CommandError { failure("导出期间工程文件发生变化，未生成不完整的压缩包。请在当前保存完成后重试。") }
fn io_error(error: std::io::Error) -> CommandError { failure(format!("无法读写工程导出文件：{error}")) }
fn zip_error(error: zip::result::ZipError) -> CommandError { failure(format!("无法处理工程压缩包：{error}")) }

fn link_like(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_type().is_symlink() || metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    { metadata.file_type().is_symlink() }
}
