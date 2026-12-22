use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

const DATA_LAYOUT_VERSION: u32 = 1;
const DATA_DIRECTORY_NAME: &str = "user-data";
const PREVIOUS_DATA_ROOT_MARKER: &str = ".conquering-editor-previous-data-root";
const MAX_MARKER_BYTES: u64 = 32 * 1024;
const MAX_LAYOUT_MANIFEST_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone)]
pub struct AppPaths {
    install_directory: PathBuf,
    data_root: PathBuf,
    working_copies: PathBuf,
    simulation_jobs: PathBuf,
    handoffs: PathBuf,
    logs: PathBuf,
    webview: PathBuf,
    migrated_sources: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStorageStatus {
    pub data_layout_version: u32,
    pub install_directory: String,
    pub data_root: String,
    pub working_copies_directory: String,
    pub simulation_jobs_directory: String,
    pub handoff_directory: String,
    pub log_directory: String,
    pub webview_directory: String,
    pub migrated_sources: Vec<String>,
    pub migration_keeps_source_data: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DataLayoutManifest {
    version: u32,
    created_at_unix_ms: u128,
    install_directory: String,
}

impl AppPaths {
    pub fn initialize(
        legacy_local_data_root: &Path,
        legacy_roaming_data_root: &Path,
    ) -> io::Result<Self> {
        let install_directory = resolve_install_directory()?;
        let data_root = install_directory.join(DATA_DIRECTORY_NAME);
        ensure_regular_directory(&data_root)?;
        let initialized = read_layout_manifest(&data_root)?.is_some();

        let mut migrated_sources = Vec::new();
        let marker_path = install_directory.join(PREVIOUS_DATA_ROOT_MARKER);
        if marker_path.exists() {
            if let Some(previous_data_root) = read_previous_data_root(&marker_path)? {
                if previous_data_root.exists()
                    && !paths_refer_to_same_location(&previous_data_root, &data_root)
                {
                    migrate_directory(&previous_data_root, &data_root)?;
                    migrated_sources.push(previous_data_root);
                }
            }
            remove_owned_marker(&marker_path)?;
        }

        let working_copies = data_root.join("working-copies");
        let simulation_jobs = data_root.join("simulation-jobs");
        let handoffs = data_root.join("handoffs");
        let logs = data_root.join("logs");
        let webview = data_root.join("webview");

        
        
        if !initialized && read_layout_manifest(&data_root)?.is_none() {
            migrate_legacy_root(
                legacy_local_data_root,
                &working_copies,
                &simulation_jobs,
                &logs,
                &webview,
                &mut migrated_sources,
            )?;
            if !paths_refer_to_same_location(legacy_roaming_data_root, legacy_local_data_root) {
                migrate_legacy_root(
                    legacy_roaming_data_root,
                    &working_copies,
                    &simulation_jobs,
                    &logs,
                    &webview,
                    &mut migrated_sources,
                )?;
            }
        }

        for directory in [
            &working_copies,
            &simulation_jobs,
            &handoffs,
            &logs,
            &webview,
        ] {
            ensure_regular_directory(directory)?;
        }
        write_layout_manifest(&data_root, &install_directory)?;

        Ok(Self {
            install_directory,
            data_root,
            working_copies,
            simulation_jobs,
            handoffs,
            logs,
            webview,
            migrated_sources,
        })
    }

    pub fn working_copies(&self) -> &Path {
        &self.working_copies
    }

    pub fn install_directory(&self) -> &Path {
        &self.install_directory
    }

    pub fn global_asset_library(&self) -> PathBuf {
        self.data_root.join("asset-library")
    }

    pub fn simulation_jobs(&self) -> &Path {
        &self.simulation_jobs
    }

    pub fn handoffs(&self) -> &Path {
        &self.handoffs
    }

    pub fn logs(&self) -> &Path {
        &self.logs
    }

    pub fn webview(&self) -> &Path {
        &self.webview
    }

    pub fn status(&self) -> AppStorageStatus {
        AppStorageStatus {
            data_layout_version: DATA_LAYOUT_VERSION,
            install_directory: display_path(&self.install_directory),
            data_root: display_path(&self.data_root),
            working_copies_directory: display_path(&self.working_copies),
            simulation_jobs_directory: display_path(&self.simulation_jobs),
            handoff_directory: display_path(&self.handoffs),
            log_directory: display_path(&self.logs),
            webview_directory: display_path(&self.webview),
            migrated_sources: self
                .migrated_sources
                .iter()
                .map(|path| display_path(path))
                .collect(),
            migration_keeps_source_data: true,
        }
    }
}

fn resolve_install_directory() -> io::Result<PathBuf> {
    let executable = std::env::current_exe()
        .map_err(|error| path_error("无法确定应用程序可执行文件位置", error))?;
    let executable_metadata = fs::symlink_metadata(&executable)
        .map_err(|error| path_error("无法检查应用程序可执行文件", error))?;
    if executable_metadata.file_type().is_symlink() || !executable_metadata.is_file() {
        return Err(io::Error::other(
            "应用程序可执行文件必须是普通文件，不能通过符号链接启动",
        ));
    }
    let install_directory = executable
        .parent()
        .ok_or_else(|| io::Error::other("应用程序可执行文件没有可用的安装目录"))?;
    let metadata = fs::symlink_metadata(install_directory)
        .map_err(|error| path_error("无法检查应用程序安装目录", error))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(io::Error::other(
            "应用程序安装目录必须是普通目录，不能是符号链接或文件",
        ));
    }
    fs::canonicalize(install_directory)
        .map_err(|error| path_error("无法解析应用程序安装目录", error))
}

fn migrate_legacy_root(
    legacy_root: &Path,
    working_copies: &Path,
    simulation_jobs: &Path,
    logs: &Path,
    webview: &Path,
    migrated_sources: &mut Vec<PathBuf>,
) -> io::Result<()> {
    let candidates = [
        (legacy_root.join("working-copies"), working_copies),
        (legacy_root.join("simulation-jobs"), simulation_jobs),
        (legacy_root.join("logs"), logs),
        (legacy_root.join("EBWebView"), webview),
    ];
    for (source, target) in candidates {
        if !source.exists() || paths_refer_to_same_location(&source, target) {
            continue;
        }
        migrate_directory(&source, target)?;
        migrated_sources.push(source);
    }
    Ok(())
}

fn migrate_directory(source: &Path, target: &Path) -> io::Result<()> {
    ensure_existing_regular_directory(source, "迁移源")?;
    if paths_refer_to_same_location(source, target) {
        return Ok(());
    }
    if target.exists() {
        ensure_existing_regular_directory(target, "迁移目标")?;
        merge_directory(source, target)
    } else {
        copy_directory_atomically(source, target)
    }
}

fn merge_directory(source: &Path, target: &Path) -> io::Result<()> {
    ensure_existing_regular_directory(source, "迁移源")?;
    ensure_existing_regular_directory(target, "迁移目标")?;
    for entry in fs::read_dir(source).map_err(|error| path_error("无法读取迁移源目录", error))?
    {
        let entry = entry.map_err(|error| path_error("无法读取迁移源目录项", error))?;
        let source_path = entry.path();
        let target_path = target.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|error| path_error("无法检查迁移源目录项", error))?;
        if file_type.is_symlink() {
            return Err(io::Error::other(format!(
                "迁移源包含不允许的符号链接：{}",
                source_path.display()
            )));
        }
        if file_type.is_dir() {
            if target_path.exists() {
                ensure_existing_regular_directory(&target_path, "迁移目标")?;
                merge_directory(&source_path, &target_path)?;
            } else {
                copy_directory_atomically(&source_path, &target_path)?;
            }
        } else if file_type.is_file() {
            copy_file_if_missing(&source_path, &target_path)?;
        } else {
            return Err(io::Error::other(format!(
                "迁移源包含不支持的文件类型：{}",
                source_path.display()
            )));
        }
    }
    Ok(())
}

fn copy_directory_atomically(source: &Path, target: &Path) -> io::Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("迁移目标目录没有父目录"))?;
    ensure_regular_directory(parent)?;
    let staging = allocate_sibling_path(target, "migrating")?;
    if let Err(error) = copy_directory_tree(source, &staging) {
        let _ = remove_owned_staging_directory(&staging, parent);
        return Err(error);
    }
    match fs::rename(&staging, target) {
        Ok(()) => Ok(()),
        Err(_error) if target.exists() => {
            merge_directory(&staging, target)?;
            remove_owned_staging_directory(&staging, parent)
        }
        Err(error) => {
            let _ = remove_owned_staging_directory(&staging, parent);
            Err(path_error("无法提交迁移目录", error))
        }
    }
}

fn copy_directory_tree(source: &Path, target: &Path) -> io::Result<()> {
    ensure_existing_regular_directory(source, "迁移源")?;
    fs::create_dir(target).map_err(|error| path_error("无法创建迁移暂存目录", error))?;
    for entry in fs::read_dir(source).map_err(|error| path_error("无法读取迁移源目录", error))?
    {
        let entry = entry.map_err(|error| path_error("无法读取迁移源目录项", error))?;
        let source_path = entry.path();
        let target_path = target.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|error| path_error("无法检查迁移源目录项", error))?;
        if file_type.is_symlink() {
            return Err(io::Error::other(format!(
                "迁移源包含不允许的符号链接：{}",
                source_path.display()
            )));
        }
        if file_type.is_dir() {
            copy_directory_tree(&source_path, &target_path)?;
        } else if file_type.is_file() {
            fs::copy(&source_path, &target_path)
                .map_err(|error| path_error("无法复制迁移文件", error))?;
        } else {
            return Err(io::Error::other(format!(
                "迁移源包含不支持的文件类型：{}",
                source_path.display()
            )));
        }
    }
    Ok(())
}

fn copy_file_if_missing(source: &Path, target: &Path) -> io::Result<()> {
    if target.exists() {
        let metadata = fs::symlink_metadata(target)
            .map_err(|error| path_error("无法检查已有迁移目标文件", error))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(io::Error::other(format!(
                "已有迁移目标不是普通文件：{}",
                target.display()
            )));
        }
        return Ok(());
    }
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("迁移目标文件没有父目录"))?;
    ensure_regular_directory(parent)?;
    let staging = allocate_sibling_path(target, "copying")?;
    fs::copy(source, &staging).map_err(|error| path_error("无法复制迁移文件", error))?;
    match fs::rename(&staging, target) {
        Ok(()) => Ok(()),
        Err(_error) if target.exists() => {
            fs::remove_file(&staging)
                .map_err(|cleanup_error| path_error("无法清理迁移暂存文件", cleanup_error))?;
            let metadata = fs::symlink_metadata(target).map_err(|metadata_error| {
                path_error("无法检查并发创建的迁移目标", metadata_error)
            })?;
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(io::Error::other(format!(
                    "并发创建的迁移目标不是普通文件：{}",
                    target.display()
                )));
            }
            Ok(())
        }
        Err(error) => {
            let _ = fs::remove_file(&staging);
            Err(path_error("无法提交迁移文件", error))
        }
    }
}

fn ensure_regular_directory(path: &Path) -> io::Result<()> {
    if path.exists() {
        return ensure_existing_regular_directory(path, "应用数据");
    }
    if let Some(parent) = path.parent() {
        if parent.exists() {
            ensure_existing_regular_directory(parent, "应用数据父目录")?;
        }
    }
    fs::create_dir_all(path).map_err(|error| path_error("无法创建应用数据目录", error))?;
    ensure_existing_regular_directory(path, "应用数据")
}

fn ensure_existing_regular_directory(path: &Path, label: &str) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| path_error(&format!("无法检查{label}目录"), error))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(io::Error::other(format!(
            "{label}路径必须是普通目录，不能是符号链接或文件：{}",
            path.display()
        )));
    }
    Ok(())
}

fn allocate_sibling_path(target: &Path, purpose: &str) -> io::Result<PathBuf> {
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("无法为迁移目标分配暂存路径"))?;
    let name = target
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| io::Error::other("迁移目标名称不是有效的 Unicode"))?;
    for collision in 0..100_u32 {
        let candidate = parent.join(format!(
            ".{name}.{purpose}-{}-{}-{collision}",
            std::process::id(),
            unix_millis()
        ));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(io::Error::other("无法分配唯一的迁移暂存路径"))
}

fn remove_owned_staging_directory(staging: &Path, expected_parent: &Path) -> io::Result<()> {
    if staging.parent() != Some(expected_parent) {
        return Err(io::Error::other("拒绝清理不属于迁移目标的暂存目录"));
    }
    let name = staging
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if !name.starts_with('.') || !name.contains(".migrating-") {
        return Err(io::Error::other("拒绝清理名称不符合约束的暂存目录"));
    }
    if staging.exists() {
        let metadata = fs::symlink_metadata(staging)
            .map_err(|error| path_error("无法检查迁移暂存目录", error))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(io::Error::other("迁移暂存路径不是普通目录"));
        }
        fs::remove_dir_all(staging).map_err(|error| path_error("无法清理迁移暂存目录", error))?;
    }
    Ok(())
}

fn read_previous_data_root(marker: &Path) -> io::Result<Option<PathBuf>> {
    if !marker.exists() {
        return Ok(None);
    }
    let metadata = fs::symlink_metadata(marker)
        .map_err(|error| path_error("无法检查旧数据目录标记", error))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > MAX_MARKER_BYTES
    {
        return Err(io::Error::other("旧数据目录标记必须是大小受限的普通文件"));
    }
    let bytes = fs::read(marker).map_err(|error| path_error("无法读取旧数据目录标记", error))?;
    let value = decode_marker(&bytes)?;
    let value =
        value.trim_matches(|character: char| character.is_whitespace() || character == '\0');
    if value.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err(io::Error::other("旧数据目录标记必须包含绝对路径"));
    }
    Ok(Some(path))
}

fn decode_marker(bytes: &[u8]) -> io::Result<String> {
    if bytes.starts_with(&[0xff, 0xfe]) {
        return decode_utf16(&bytes[2..], true);
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        return decode_utf16(&bytes[2..], false);
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|error| io::Error::other(format!("旧数据目录标记不是有效的 UTF-8：{error}")))
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> io::Result<String> {
    if bytes.len() % 2 != 0 {
        return Err(io::Error::other("旧数据目录标记包含不完整的 UTF-16 数据"));
    }
    let units = bytes
        .chunks_exact(2)
        .map(|chunk| {
            if little_endian {
                u16::from_le_bytes([chunk[0], chunk[1]])
            } else {
                u16::from_be_bytes([chunk[0], chunk[1]])
            }
        })
        .collect::<Vec<_>>();
    String::from_utf16(&units)
        .map_err(|error| io::Error::other(format!("旧数据目录标记不是有效的 UTF-16：{error}")))
}

fn remove_owned_marker(marker: &Path) -> io::Result<()> {
    if !marker.exists() {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(marker)
        .map_err(|error| path_error("无法检查旧数据目录标记", error))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(io::Error::other("拒绝删除不是普通文件的旧数据目录标记"));
    }
    fs::remove_file(marker).map_err(|error| path_error("无法清理旧数据目录标记", error))
}

fn read_layout_manifest(data_root: &Path) -> io::Result<Option<DataLayoutManifest>> {
    let manifest_path = data_root.join("storage-layout.json");
    let metadata = match fs::symlink_metadata(&manifest_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(path_error("无法检查应用数据布局清单", error)),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > MAX_LAYOUT_MANIFEST_BYTES {
        return Err(io::Error::other("应用数据布局清单必须是大小受限的普通文件"));
    }
    let bytes = fs::read(&manifest_path).map_err(|error| path_error("无法读取应用数据布局清单", error))?;
    let manifest: DataLayoutManifest = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::other(format!("应用数据布局清单无效：{error}")))?;
    if manifest.version != DATA_LAYOUT_VERSION {
        return Err(io::Error::other(format!("不支持的应用数据布局版本：{}", manifest.version)));
    }
    Ok(Some(manifest))
}

fn write_layout_manifest(data_root: &Path, install_directory: &Path) -> io::Result<()> {
    let manifest_path = data_root.join("storage-layout.json");
    let existing = read_layout_manifest(data_root)?;
    if existing.as_ref().is_some_and(|layout| paths_display_equal(&layout.install_directory, install_directory)) {
        return Ok(());
    }
    let manifest = DataLayoutManifest {
        version: DATA_LAYOUT_VERSION,
        created_at_unix_ms: existing.map_or_else(unix_millis, |layout| layout.created_at_unix_ms),
        install_directory: display_path(install_directory),
    };
    let mut bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| io::Error::other(format!("无法序列化应用数据布局清单：{error}")))?;
    bytes.push(b'\n');
    storage::write_atomic(&manifest_path, &bytes).map_err(|error| {
        io::Error::other(format!(
            "无法原子写入应用数据布局清单（{}）：{}",
            error.code, error.message
        ))
    })
}

fn paths_display_equal(stored: &str, current: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        stored.eq_ignore_ascii_case(&current.to_string_lossy())
    }
    #[cfg(not(target_os = "windows"))]
    {
        stored == current.to_string_lossy()
    }
}

fn paths_refer_to_same_location(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => {
            #[cfg(target_os = "windows")]
            {
                left.to_string_lossy()
                    .eq_ignore_ascii_case(&right.to_string_lossy())
            }
            #[cfg(not(target_os = "windows"))]
            {
                left == right
            }
        }
        _ => left == right,
    }
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

fn path_error(context: &str, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{context}：{error}"))
}
