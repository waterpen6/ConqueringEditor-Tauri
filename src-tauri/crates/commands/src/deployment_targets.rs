use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read,
    path::Path,
};

use domain::{
    CommandError, DeployTargetScope, EventDeployTargetBinding, ScenarioDeployTargetBinding,
};
use sha2::{Digest, Sha256};

use super::managed_resources::deployment_relative_path;

const MAX_TARGET_BINDINGS: usize = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DeploymentTargetBaseline {
    relative_path: String,
    byte_length: Option<u64>,
    sha256: Option<String>,
}

pub(super) fn index_scenario_target_bindings(
    bindings: Vec<ScenarioDeployTargetBinding>,
) -> Result<BTreeMap<String, ScenarioDeployTargetBinding>, CommandError> {
    if bindings.len() > MAX_TARGET_BINDINGS {
        return Err(invalid_binding(format!(
            "场景部署目标绑定数量超过 {MAX_TARGET_BINDINGS} 项"
        )));
    }
    let mut indexed = BTreeMap::new();
    for mut binding in bindings {
        binding.import_id = normalize_import_id(&binding.import_id)?;
        binding.scenario_path = canonical_assets_path(&binding.scenario_path)?;
        binding.areas_enable_path = canonical_assets_path(&binding.areas_enable_path)?;
        if binding.scenario_path.eq_ignore_ascii_case(&binding.areas_enable_path) {
            return Err(invalid_binding("场景 XML 与地块启用 BIN 不能使用同一路径"));
        }
        let import_id = binding.import_id.clone();
        if indexed.insert(import_id.clone(), binding).is_some() {
            return Err(invalid_binding(format!(
                "场景工作副本 {import_id} 存在重复部署目标绑定"
            )));
        }
    }
    Ok(indexed)
}

pub(super) fn index_event_target_bindings(
    bindings: Vec<EventDeployTargetBinding>,
) -> Result<BTreeMap<String, EventDeployTargetBinding>, CommandError> {
    if bindings.len() > MAX_TARGET_BINDINGS {
        return Err(invalid_binding(format!(
            "事件部署目标绑定数量超过 {MAX_TARGET_BINDINGS} 项"
        )));
    }
    let mut indexed = BTreeMap::new();
    for mut binding in bindings {
        binding.import_id = normalize_import_id(&binding.import_id)?;
        binding.document_path = canonical_assets_path(&binding.document_path)?;
        let import_id = binding.import_id.clone();
        if indexed.insert(import_id.clone(), binding).is_some() {
            return Err(invalid_binding(format!(
                "事件工作副本 {import_id} 存在重复部署目标绑定"
            )));
        }
    }
    Ok(indexed)
}

pub(super) fn capture_target_baselines(
    assets_root: &Path,
    relative_paths: impl IntoIterator<Item = String>,
) -> Result<Vec<DeploymentTargetBaseline>, CommandError> {
    let canonical_assets = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("无法规范化 WC2 assets 目录：{error}"),
            false,
        )
    })?;
    let paths = relative_paths
        .into_iter()
        .map(|path| canonical_assets_path(&path))
        .collect::<Result<BTreeSet<_>, _>>()?;
    if paths.len() > MAX_TARGET_BINDINGS {
        return Err(invalid_binding(format!(
            "部署目标基线数量超过 {MAX_TARGET_BINDINGS} 项"
        )));
    }
    paths
        .into_iter()
        .map(|relative_path| capture_one(&canonical_assets, relative_path))
        .collect()
}

pub(super) fn verify_target_baselines(
    assets_root: &Path,
    expected: &[DeploymentTargetBaseline],
) -> Result<(), CommandError> {
    let actual = capture_target_baselines(
        assets_root,
        expected
            .iter()
            .map(|baseline| baseline.relative_path.clone()),
    )?;
    if actual != expected {
        return Err(CommandError::new(
            "STALE_DEPLOY_PLAN",
            "显式选择的 WC2 部署目标在计划生成后发生变化，请重新生成计划并确认差异",
            true,
        ));
    }
    Ok(())
}

fn capture_one(
    canonical_assets: &Path,
    relative_path: String,
) -> Result<DeploymentTargetBaseline, CommandError> {
    let target = canonical_assets.join(&relative_path);
    let metadata = match fs::symlink_metadata(&target) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(DeploymentTargetBaseline {
                relative_path,
                byte_length: None,
                sha256: None,
            });
        }
        Err(error) => {
            return Err(invalid_binding(format!(
                "无法读取部署目标 {relative_path} 的文件身份：{error}"
            )));
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid_binding(format!(
            "部署目标 {relative_path} 必须是非符号链接普通文件，或尚不存在"
        )));
    }
    let canonical_target = fs::canonicalize(&target).map_err(|error| {
        invalid_binding(format!("无法规范化部署目标 {relative_path}：{error}"))
    })?;
    if !canonical_target.starts_with(canonical_assets) {
        return Err(invalid_binding(format!(
            "部署目标 {relative_path} 越出 WC2 assets 目录"
        )));
    }
    let mut file = File::open(&canonical_target).map_err(|error| {
        invalid_binding(format!("无法读取部署目标 {relative_path}：{error}"))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut byte_length = 0u64;
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            invalid_binding(format!("无法计算部署目标 {relative_path} 的摘要：{error}"))
        })?;
        if read == 0 {
            break;
        }
        byte_length = byte_length.checked_add(read as u64).ok_or_else(|| {
            invalid_binding(format!("部署目标 {relative_path} 的大小溢出"))
        })?;
        hasher.update(&buffer[..read]);
    }
    Ok(DeploymentTargetBaseline {
        relative_path,
        byte_length: Some(byte_length),
        sha256: Some(format!("{:x}", hasher.finalize())),
    })
}

fn canonical_assets_path(value: &str) -> Result<String, CommandError> {
    deployment_relative_path(DeployTargetScope::Assets, DeployTargetScope::Assets, value)
        .map_err(|_| invalid_binding(format!("部署目标不是安全的 assets 相对路径：{value}")))
}

fn normalize_import_id(value: &str) -> Result<String, CommandError> {
    let normalized = value.trim();
    if normalized.is_empty() || normalized.len() > 256 || normalized.contains('\0') {
        return Err(invalid_binding("部署目标绑定的 importId 无效"));
    }
    Ok(normalized.to_owned())
}

fn invalid_binding(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_DEPLOY_TARGET_BINDING", message, false)
}
