use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::io_util::{
    canonical_directory, canonical_file, is_link_like, unix_time_ms, write_json,
};
use crate::protocol::{
    SimulationAssetOverlay, SimulationBackend, SimulationStartRequest, SIMULATION_PROTOCOL,
};
use crate::SimulationError;

const MAX_RUN_COUNT: u32 = 10_000;
pub(crate) const MAX_CONCURRENCY: u16 = 32;
const MAX_SNAPSHOT_FILES: usize = 20_000;
const MAX_SNAPSHOT_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_OVERLAY_BYTES: u64 = 1024 * 1024 * 1024;

pub(crate) struct PreparedJob {
    pub(crate) request: SimulationStartRequest,
    pub(crate) job_directory: PathBuf,
    pub(crate) executable: Option<PathBuf>,
    pub(crate) root_seed: u64,
    pub(crate) asset_fingerprint: String,
    pub(crate) scenario_asset_relative: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssetSnapshotFile {
    relative_path: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssetSnapshotManifest {
    protocol: String,
    generated_at_ms: u64,
    content_fingerprint: String,
    files: Vec<AssetSnapshotFile>,
    overlay_files: Vec<String>,
    removed_files: Vec<String>,
    scenario_relative_path: String,
}

pub(crate) fn load_prepared_job(
    jobs_root: &Path,
    job_id: &str,
) -> Result<PreparedJob, SimulationError> {
    let job_directory = jobs_root.join(job_id);
    let metadata = fs::symlink_metadata(&job_directory)
        .map_err(|error| SimulationError::io("无法读取待恢复推演作业目录", error))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_PATH_INVALID",
            "待恢复推演作业目录必须是普通目录",
            false,
        ));
    }
    let job_directory = job_directory
        .canonicalize()
        .map_err(|error| SimulationError::io("无法解析待恢复推演作业目录", error))?;

    let request_path = job_directory.join("job.json");
    validate_recovery_file(&request_path, "待恢复推演作业清单")?;
    let request_file = File::open(request_path)
        .map_err(|error| SimulationError::io("无法读取待恢复推演作业清单", error))?;
    let mut request: SimulationStartRequest = serde_json::from_reader(request_file).map_err(|error| {
        SimulationError::new(
            "SIMULATION_RECOVERY_MANIFEST_INVALID",
            format!("待恢复推演作业清单无效：{error}"),
            false,
        )
    })?;
    validate_start_request(&request)?;
    canonicalize_simulation_directories(&mut request)?;
    let root_seed = request.root_seed.parse::<u64>().map_err(|_| {
        SimulationError::new(
            "SIMULATION_RECOVERY_MANIFEST_INVALID",
            "待恢复推演作业的 rootSeed 无效",
            false,
        )
    })?;
    let asset_manifest_path = job_directory.join("asset-manifest.json");
    validate_recovery_file(&asset_manifest_path, "待恢复资源快照清单")?;
    let asset_manifest_file = File::open(asset_manifest_path)
        .map_err(|error| SimulationError::io("无法读取待恢复资源快照清单", error))?;
    let asset_manifest: AssetSnapshotManifest = serde_json::from_reader(asset_manifest_file)
        .map_err(|error| {
            SimulationError::new(
                "SIMULATION_RECOVERY_MANIFEST_INVALID",
                format!("待恢复资源快照清单无效：{error}"),
                false,
            )
        })?;
    if asset_manifest.protocol != SIMULATION_PROTOCOL {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_PROTOCOL_MISMATCH",
            "待恢复资源快照协议与当前编辑器不兼容",
            false,
        ));
    }
    let scenario_asset_relative = request
        .scenario
        .relative_path
        .strip_prefix("app/src/main/assets/")
        .ok_or_else(|| {
            SimulationError::new(
                "SIMULATION_RECOVERY_MANIFEST_INVALID",
                "待恢复剧本路径不在 app/src/main/assets 中",
                false,
            )
        })?
        .to_owned();
    if asset_manifest.scenario_relative_path != scenario_asset_relative {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_MANIFEST_INVALID",
            "待恢复剧本路径与资源快照清单不一致",
            false,
        ));
    }
    let expected_asset_root = canonical_directory(
        &job_directory.join("input/assets").to_string_lossy(),
        "待恢复冻结 assets 目录",
    )?;
    let request_asset_root = canonical_directory(&request.asset_root, "待恢复 assetRoot")?;
    let expected_scenario = canonical_file(
        &job_directory.join("input/scenario.xml").to_string_lossy(),
        "待恢复冻结剧本",
    )?;
    let request_scenario = canonical_file(&request.scenario.source_path, "待恢复剧本路径")?;
    if request_asset_root != expected_asset_root || request_scenario != expected_scenario {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_SNAPSHOT_PATH_INVALID",
            "待恢复推演的冻结资源或剧本路径已离开作业快照目录",
            false,
        ));
    }
    let executable = request
        .executable_path
        .as_deref()
        .map(|path| canonical_file(path, "待恢复 Windows 引擎文件"))
        .transpose()?;
    if executable.as_ref().is_some_and(|path| {
        !path.starts_with(job_directory.join("input/bin"))
    }) {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_SNAPSHOT_PATH_INVALID",
            "待恢复 Windows 引擎文件已离开作业快照目录",
            false,
        ));
    }

    Ok(PreparedJob {
        request,
        job_directory,
        executable,
        root_seed,
        asset_fingerprint: asset_manifest.content_fingerprint,
        scenario_asset_relative,
    })
}

fn validate_recovery_file(path: &Path, label: &str) -> Result<(), SimulationError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| SimulationError::io(&format!("无法读取{label}"), error))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(SimulationError::new(
            "SIMULATION_RECOVERY_PATH_INVALID",
            format!("{label}必须是普通文件"),
            false,
        ));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineBinaryManifest {
    protocol: &'static str,
    source_path: String,
    frozen_path: String,
    bytes: u64,
    sha256: String,
}

pub(crate) fn validate_start_request(
    request: &SimulationStartRequest,
) -> Result<(), SimulationError> {
    if request.run_count == 0 || request.run_count > MAX_RUN_COUNT {
        return Err(SimulationError::new(
            "SIMULATION_RUN_COUNT_INVALID",
            format!("runCount 必须在 1 到 {MAX_RUN_COUNT} 之间"),
            false,
        ));
    }
    if request.concurrency == 0
        || request.concurrency > MAX_CONCURRENCY
        || u32::from(request.concurrency) > request.run_count
    {
        return Err(SimulationError::new(
            "SIMULATION_CONCURRENCY_INVALID",
            format!("concurrency 必须在 1 到 min(runCount, {MAX_CONCURRENCY}) 之间"),
            false,
        ));
    }
    if request.max_rounds == 0 || request.max_rounds > 100_000 {
        return Err(SimulationError::new(
            "SIMULATION_ROUND_LIMIT_INVALID",
            "maxRounds 必须在 1 到 100000 之间",
            false,
        ));
    }
    if !(5..=86_400).contains(&request.run_timeout_seconds) {
        return Err(SimulationError::new(
            "SIMULATION_TIMEOUT_INVALID",
            "runTimeoutSeconds 必须在 5 到 86400 之间",
            false,
        ));
    }
    if !(2..=request.run_timeout_seconds).contains(&request.heartbeat_timeout_seconds) {
        return Err(SimulationError::new(
            "SIMULATION_HEARTBEAT_INVALID",
            "heartbeatTimeoutSeconds 必须在 2 到单轮超时之间",
            false,
        ));
    }
    if request.scenario.resource_id.trim().is_empty()
        || request.scenario.resource_id.len() > 512
        || request.scenario.relative_path.trim().is_empty()
        || request.scenario.relative_path.len() > 512
        || !matches!(request.scenario.mode.as_str(), "conquest" | "battle")
    {
        return Err(SimulationError::new(
            "SIMULATION_SCENARIO_INVALID",
            "场景资源身份、相对路径或模式不符合 v1 合同",
            false,
        ));
    }
    if request.root_seed.is_empty()
        || request.root_seed.len() > 20
        || !request.root_seed.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(SimulationError::new(
            "SIMULATION_SEED_INVALID",
            "rootSeed 必须是最多 20 位的无符号十进制整数",
            false,
        ));
    }
    match request.backend {
        SimulationBackend::Mumu => {
            if request
                .mumu_install_directory
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .is_none()
            {
                return Err(SimulationError::new(
                    "SIMULATION_MUMU_INSTALL_DIRECTORY_REQUIRED",
                    "MuMu 推演必须使用用户明确配置的安装目录",
                    false,
                ));
            }
            if request.mumu_target_ids.is_empty() {
                return Err(SimulationError::new(
                    "SIMULATION_MUMU_TARGET_REQUIRED",
                    "MuMu 推演至少需要一个可用实例",
                    false,
                ));
            }
            let mut targets = std::collections::BTreeSet::new();
            if request.mumu_target_ids.iter().any(|target| {
                target.trim().is_empty()
                    || target.len() > 160
                    || !targets.insert(target.as_str())
            }) {
                return Err(SimulationError::new(
                    "SIMULATION_MUMU_TARGET_INVALID",
                    "MuMu 实例身份为空、重复或超过长度限制",
                    false,
                ));
            }
            if usize::from(request.concurrency) > request.mumu_target_ids.len() {
                return Err(SimulationError::new(
                    "SIMULATION_MUMU_PARALLELISM_EXCEEDED",
                    "MuMu 并发数不能超过选中的实例数量",
                    false,
                ));
            }
        }
        SimulationBackend::WindowsSidecar => {
            if request
                .executable_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .is_none()
            {
                return Err(SimulationError::new(
                    "SIMULATION_ENGINE_PATH_REQUIRED",
                    "Windows 推演必须提供 WC2 无头引擎路径",
                    false,
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn prepare_job(
    jobs_root: &Path,
    job_id: &str,
    mut request: SimulationStartRequest,
) -> Result<PreparedJob, SimulationError> {
    canonicalize_simulation_directories(&mut request)?;
    let project_root = canonical_directory(&request.project_root, "WC2 工程根目录")?;
    let project_assets_root = project_root.join("app/src/main/assets");
    if !project_assets_root.is_dir() {
        return Err(SimulationError::new(
            "SIMULATION_ASSETS_MISSING",
            format!("WC2 工程缺少 {}", project_assets_root.to_string_lossy()),
            false,
        ));
    }
    let assets_root = canonical_directory(&request.asset_root, "WC2 assets 目录")?;
    let project_assets_root = project_assets_root
        .canonicalize()
        .map_err(|error| SimulationError::io("无法解析 WC2 assets 目录", error))?;
    if assets_root != project_assets_root {
        return Err(SimulationError::new(
            "SIMULATION_ASSET_ROOT_MISMATCH",
            "推演 assetRoot 不属于当前 WC2 工程",
            false,
        ));
    }
    let executable = match request.backend {
        SimulationBackend::Mumu => None,
        SimulationBackend::WindowsSidecar => Some(canonical_file(
            request.executable_path.as_deref().unwrap_or_default(),
            "无头引擎可执行文件",
        )?),
    };
    validate_relative_project_path(&request.scenario.relative_path)?;
    let scenario_asset_relative = request
        .scenario
        .relative_path
        .strip_prefix("app/src/main/assets/")
        .ok_or_else(|| {
            SimulationError::new(
                "SIMULATION_SCENARIO_PATH_INVALID",
                "场景 relativePath 必须位于 app/src/main/assets",
                false,
            )
        })?
        .to_owned();
    validate_asset_relative_path(&scenario_asset_relative)?;
    if request.backend == SimulationBackend::Mumu
        && (scenario_asset_relative.len() > 31 || scenario_asset_relative.contains('/'))
    {
        return Err(SimulationError::new(
            "SIMULATION_SCENARIO_ABI_LIMIT",
            "MuMu 推演剧本必须位于 assets 根目录，且 UTF-8 文件名不能超过 31 字节",
            false,
        ));
    }
    let scenario_source = canonical_file(&request.scenario.source_path, "场景工作副本")?;
    if scenario_source.extension().and_then(|value| value.to_str()) != Some("xml") {
        return Err(SimulationError::new(
            "SIMULATION_SCENARIO_INVALID",
            "场景工作副本必须是 .xml 文件",
            false,
        ));
    }
    let root_seed = request.root_seed.parse::<u64>().map_err(|_| {
        SimulationError::new(
            "SIMULATION_SEED_INVALID",
            "rootSeed 必须是 0 到 18446744073709551615 的十进制整数",
            false,
        )
    })?;
    request.root_seed = root_seed.to_string();

    fs::create_dir_all(jobs_root)
        .map_err(|error| SimulationError::io("无法创建推演作业根目录", error))?;
    let job_directory = jobs_root.join(job_id);
    fs::create_dir(&job_directory).map_err(|error| {
        SimulationError::io(
            &format!("无法创建推演作业目录 {}", job_directory.to_string_lossy()),
            error,
        )
    })?;
    let input_directory = job_directory.join("input");
    fs::create_dir(&input_directory)
        .map_err(|error| SimulationError::io("无法创建推演输入快照目录", error))?;
    let frozen_scenario = input_directory.join("scenario.xml");
    let scenario_hash = sha256_file(&scenario_source)?;
    fs::copy(&scenario_source, &frozen_scenario)
        .map_err(|error| SimulationError::io("无法冻结场景工作副本", error))?;
    if sha256_file(&frozen_scenario)? != scenario_hash
        || sha256_file(&scenario_source)? != scenario_hash
    {
        return Err(SimulationError::new(
            "SIMULATION_SCENARIO_CHANGED",
            "场景工作副本在快照期间发生变化",
            true,
        ));
    }

    let frozen_executable = if let Some(executable) = executable.as_ref() {
        let binary_directory = input_directory.join("bin");
        fs::create_dir(&binary_directory)
            .map_err(|error| SimulationError::io("无法创建引擎二进制快照目录", error))?;
        let executable_name = executable.file_name().ok_or_else(|| {
            SimulationError::new(
                "SIMULATION_ENGINE_PATH_INVALID",
                "无头引擎路径缺少文件名",
                false,
            )
        })?;
        let frozen = binary_directory.join(executable_name);
        let executable_hash = sha256_file(executable)?;
        let executable_bytes = fs::copy(executable, &frozen)
            .map_err(|error| SimulationError::io("无法冻结无头引擎二进制", error))?;
        if sha256_file(&frozen)? != executable_hash || sha256_file(executable)? != executable_hash {
            return Err(SimulationError::new(
                "SIMULATION_ENGINE_CHANGED",
                "无头引擎二进制在快照期间发生变化",
                true,
            ));
        }
        let permissions = fs::metadata(executable)
            .map_err(|error| SimulationError::io("无法读取无头引擎权限", error))?
            .permissions();
        fs::set_permissions(&frozen, permissions)
            .map_err(|error| SimulationError::io("无法保留无头引擎执行权限", error))?;
        write_json(
            &job_directory.join("engine-manifest.json"),
            &EngineBinaryManifest {
                protocol: SIMULATION_PROTOCOL,
                source_path: executable.to_string_lossy().into_owned(),
                frozen_path: frozen.to_string_lossy().into_owned(),
                bytes: executable_bytes,
                sha256: executable_hash,
            },
            "无法写入引擎二进制快照清单",
        )?;
        Some(frozen)
    } else {
        None
    };

    let frozen_assets_root = input_directory.join("assets");
    let asset_overlays = std::mem::take(&mut request.asset_overlays);
    let asset_fingerprint = freeze_runtime_assets(
        &assets_root,
        &frozen_assets_root,
        asset_overlays,
        &frozen_scenario,
        &scenario_asset_relative,
        &job_directory.join("asset-manifest.json"),
    )?;

    request.project_root = project_root.to_string_lossy().into_owned();
    request.asset_root = frozen_assets_root.to_string_lossy().into_owned();
    request.executable_path = frozen_executable
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    request.scenario.source_path = frozen_scenario.to_string_lossy().into_owned();
    write_json(
        &job_directory.join("job.json"),
        &request,
        "无法写入推演作业清单",
    )?;

    Ok(PreparedJob {
        request,
        job_directory,
        executable: frozen_executable,
        root_seed,
        asset_fingerprint,
        scenario_asset_relative,
    })
}

fn canonicalize_simulation_directories(
    request: &mut SimulationStartRequest,
) -> Result<(), SimulationError> {
    if request.backend == SimulationBackend::WindowsSidecar {
        request.mumu_install_directory = None;
        request.environment_root = None;
        return Ok(());
    }
    if let Some(configured) = request.environment_root.as_deref() {
        let canonical = canonical_directory(configured.trim(), "编辑器构建环境目录")?;
        request.environment_root = Some(canonical.to_string_lossy().into_owned());
    }
    let configured = request
        .mumu_install_directory
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            SimulationError::new(
                "SIMULATION_MUMU_INSTALL_DIRECTORY_REQUIRED",
                "MuMu 推演必须使用用户明确配置的安装目录",
                false,
            )
        })?;
    let canonical = canonical_directory(configured, "MuMu 安装目录")?;
    request.mumu_install_directory = Some(canonical.to_string_lossy().into_owned());
    Ok(())
}

fn freeze_runtime_assets(
    source_root: &Path,
    destination_root: &Path,
    overlays: Vec<SimulationAssetOverlay>,
    frozen_scenario: &Path,
    scenario_relative_path: &str,
    manifest_path: &Path,
) -> Result<String, SimulationError> {
    fs::create_dir(destination_root)
        .map_err(|error| SimulationError::io("无法创建运行资源快照目录", error))?;
    let source_before = collect_asset_inventory(source_root)?;
    for source_file in &source_before {
        let source = source_root.join(&source_file.relative_path);
        let destination = destination_root.join(&source_file.relative_path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| SimulationError::io("无法创建运行资源快照子目录", error))?;
        }
        let copied = fs::copy(&source, &destination)
            .map_err(|error| SimulationError::io("无法复制运行资源快照", error))?;
        if copied != source_file.bytes || sha256_file(&destination)? != source_file.sha256 {
            return Err(SimulationError::new(
                "SIMULATION_SNAPSHOT_COPY_MISMATCH",
                format!("运行资源 {} 复制后哈希不一致", source_file.relative_path),
                true,
            ));
        }
    }
    let source_after = collect_asset_inventory(source_root)?;
    if source_before != source_after {
        return Err(SimulationError::new(
            "SIMULATION_SOURCE_CHANGED",
            "WC2 运行资源在快照期间发生变化，请保存并重试",
            true,
        ));
    }

    let mut overlay_bytes = 0_u64;
    let mut overlay_files = Vec::with_capacity(overlays.len());
    let mut removed_files = Vec::new();
    let mut overlay_identity = HashMap::<String, String>::new();
    for overlay in overlays {
        let relative_path = overlay.relative_path.replace('\\', "/");
        validate_asset_relative_path(&relative_path)?;
        if overlay.remove && !overlay.bytes.is_empty() {
            return Err(SimulationError::new(
                "SIMULATION_OVERLAY_INVALID",
                format!("推演删除操作 {relative_path} 不能同时携带文件内容"),
                false,
            ));
        }
        let byte_length = overlay.bytes.len() as u64;
        overlay_bytes = overlay_bytes.checked_add(byte_length).ok_or_else(|| {
            SimulationError::new(
                "SIMULATION_OVERLAY_TOO_LARGE",
                "推演覆盖文件总大小溢出",
                false,
            )
        })?;
        if overlay_bytes > MAX_OVERLAY_BYTES {
            return Err(SimulationError::new(
                "SIMULATION_OVERLAY_TOO_LARGE",
                format!("推演覆盖文件总大小超过 {} 字节", MAX_OVERLAY_BYTES),
                false,
            ));
        }
        let digest = if overlay.remove {
            "remove".to_owned()
        } else {
            sha256_bytes(&overlay.bytes)
        };
        let identity = relative_path.to_ascii_lowercase();
        if let Some(existing) = overlay_identity.insert(identity, digest.clone()) {
            if existing != digest {
                return Err(SimulationError::new(
                    "SIMULATION_OVERLAY_CONFLICT",
                    format!("推演覆盖文件 {relative_path} 存在内容冲突"),
                    false,
                ));
            }
            continue;
        }
        let destination = destination_root.join(&relative_path);
        if overlay.remove {
            remove_snapshot_file(&destination, &relative_path)?;
            removed_files.push(relative_path);
        } else {
            write_snapshot_bytes(&destination, &overlay.bytes)?;
            overlay_files.push(relative_path);
        }
    }

    let scenario_destination = destination_root.join(scenario_relative_path);
    if let Some(parent) = scenario_destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| SimulationError::io("无法创建剧本快照子目录", error))?;
    }
    fs::copy(frozen_scenario, &scenario_destination)
        .map_err(|error| SimulationError::io("无法覆盖运行资源快照中的剧本", error))?;
    overlay_files.push(scenario_relative_path.into());
    overlay_files.sort();
    overlay_files.dedup();
    removed_files.sort();
    removed_files.dedup();

    let files = collect_asset_inventory(destination_root)?;
    let content_fingerprint = asset_content_fingerprint(&files);
    write_json(
        manifest_path,
        &AssetSnapshotManifest {
            protocol: SIMULATION_PROTOCOL.into(),
            generated_at_ms: unix_time_ms(),
            content_fingerprint: content_fingerprint.clone(),
            files,
            overlay_files,
            removed_files,
            scenario_relative_path: scenario_relative_path.into(),
        },
        "无法写入运行资源快照清单",
    )?;
    Ok(content_fingerprint)
}

fn asset_content_fingerprint(files: &[AssetSnapshotFile]) -> String {
    let mut hasher = Sha256::new();
    for file in files {
        hasher.update(file.relative_path.as_bytes());
        hasher.update([0]);
        hasher.update(file.bytes.to_le_bytes());
        hasher.update([0]);
        hasher.update(file.sha256.as_bytes());
        hasher.update(*b"\n");
    }
    hex_digest(&hasher.finalize())
}

fn collect_asset_inventory(root: &Path) -> Result<Vec<AssetSnapshotFile>, SimulationError> {
    let mut directories = vec![root.to_path_buf()];
    let mut files = Vec::new();
    let mut total_bytes = 0_u64;
    while let Some(directory) = directories.pop() {
        let mut entries = fs::read_dir(&directory)
            .map_err(|error| SimulationError::io("无法扫描运行资源目录", error))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| SimulationError::io("无法读取运行资源目录项", error))?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let entry_path = entry.path();
            let metadata = fs::symlink_metadata(&entry_path)
                .map_err(|error| SimulationError::io("无法确认运行资源类型", error))?;
            if is_link_like(&metadata) {
                return Err(SimulationError::new(
                    "SIMULATION_ASSET_SYMLINK_UNSUPPORTED",
                    format!("运行资源快照不接受链接：{}", entry_path.to_string_lossy()),
                    false,
                ));
            }
            if metadata.is_dir() {
                directories.push(entry_path);
                continue;
            }
            if !metadata.is_file() {
                continue;
            }
            let relative = entry_path
                .strip_prefix(root)
                .map_err(|_| {
                    SimulationError::new(
                        "SIMULATION_ASSET_PATH_INVALID",
                        "运行资源逃逸出 assets 根目录",
                        false,
                    )
                })?
                .to_path_buf();
            let relative_text = relative
                .to_str()
                .ok_or_else(|| {
                    SimulationError::new(
                        "SIMULATION_ASSET_PATH_INVALID",
                        "运行资源路径不是有效 UTF-8",
                        false,
                    )
                })?
                .replace('\\', "/");
            if files.len() >= MAX_SNAPSHOT_FILES {
                return Err(SimulationError::new(
                    "SIMULATION_SNAPSHOT_TOO_LARGE",
                    format!("运行资源文件数量超过 {MAX_SNAPSHOT_FILES}"),
                    false,
                ));
            }
            total_bytes = total_bytes.checked_add(metadata.len()).ok_or_else(|| {
                SimulationError::new(
                    "SIMULATION_SNAPSHOT_TOO_LARGE",
                    "运行资源总大小溢出",
                    false,
                )
            })?;
            if total_bytes > MAX_SNAPSHOT_BYTES {
                return Err(SimulationError::new(
                    "SIMULATION_SNAPSHOT_TOO_LARGE",
                    format!("运行资源总大小超过 {MAX_SNAPSHOT_BYTES} 字节"),
                    false,
                ));
            }
            files.push(AssetSnapshotFile {
                relative_path: relative_text,
                bytes: metadata.len(),
                sha256: sha256_file(&entry_path)?,
            });
        }
    }
    files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(files)
}

fn write_snapshot_bytes(path: &Path, bytes: &[u8]) -> Result<(), SimulationError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| SimulationError::io("无法创建推演覆盖目录", error))?;
    }
    let mut file = File::create(path)
        .map_err(|error| SimulationError::io("无法创建推演覆盖文件", error))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| SimulationError::io("无法写入推演覆盖文件", error))
}

fn remove_snapshot_file(path: &Path, relative_path: &str) -> Result<(), SimulationError> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(SimulationError::io("无法检查待删除的推演快照文件", error)),
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(SimulationError::new(
                "SIMULATION_OVERLAY_INVALID",
                format!("推演删除目标不是普通文件：{relative_path}"),
                false,
            ))
        }
        Ok(_) => fs::remove_file(path)
            .map_err(|error| SimulationError::io("无法删除推演快照中的旧资源", error)),
    }
}

fn sha256_file(path: &Path) -> Result<String, SimulationError> {
    let mut file = File::open(path)
        .map_err(|error| SimulationError::io("无法读取运行资源哈希", error))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| SimulationError::io("无法计算运行资源哈希", error))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex_digest(&hasher.finalize()))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_digest(&hasher.finalize())
}

fn hex_digest(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

fn validate_asset_relative_path(value: &str) -> Result<(), SimulationError> {
    let normalized = value.replace('\\', "/");
    let path = Path::new(&normalized);
    if normalized.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(SimulationError::new(
            "SIMULATION_ASSET_PATH_INVALID",
            format!("运行资源相对路径不安全：{value}"),
            false,
        ));
    }
    Ok(())
}

fn validate_relative_project_path(value: &str) -> Result<(), SimulationError> {
    let path = Path::new(value.trim());
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(SimulationError::new(
            "SIMULATION_SCENARIO_PATH_INVALID",
            "场景 relativePath 必须是仅含普通路径段的工程相对路径",
            false,
        ));
    }
    Ok(())
}
