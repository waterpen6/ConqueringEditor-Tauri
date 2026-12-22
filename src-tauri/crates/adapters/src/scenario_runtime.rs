use std::{collections::BTreeMap, fs, io::ErrorKind, path::Path};

use domain::{
    CanonicalScenario, CommandError, ScenarioAreaEnableState, ScenarioWorldWrapEligibility,
    ScenarioWorldWrapEligibilityReason, MAX_NATIVE_AREA_COUNT, MAX_NATIVE_MAP_ID,
};
use sha2::{Digest, Sha256};

const MAX_RUNTIME_AREAS: u32 = MAX_NATIVE_AREA_COUNT;
const MAX_AREAS_ENABLE_BYTES: u64 = 4 + MAX_RUNTIME_AREAS as u64;
const MAX_MAP_AREA_BYTES: u64 = 4 + MAX_RUNTIME_AREAS as u64 * 44;
const MAX_RUNTIME_FILE_NAME_BYTES: usize = 31;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioRuntimeFileContract {
    pub file_name: String,
    pub sha256: String,
    pub byte_length: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScenarioRuntimeEvidenceContract {
    pub areas_enable: Option<ScenarioRuntimeFileContract>,
    pub map_areas: Option<ScenarioRuntimeFileContract>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioRuntimeInspection {
    pub contract: ScenarioRuntimeEvidenceContract,
    pub eligibility: ScenarioWorldWrapEligibility,
    pub area_enable_state: Option<ScenarioAreaEnableState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioRuntimeStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioMapAreaEvidence {
    pub contract: ScenarioRuntimeFileContract,
    pub area_count: u32,
    pub state_file: ScenarioRuntimeStateFile,
}

pub fn read_scenario_map_area_evidence(
    root: &Path,
    map_id: u32,
) -> Result<ScenarioMapAreaEvidence, CommandError> {
    if map_id == 0 || map_id > MAX_NATIVE_MAP_ID {
        return Err(invalid(format!(
            "场景地图 ID 必须位于 1..{MAX_NATIVE_MAP_ID}"
        )));
    }
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法读取场景运行证据根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("场景运行证据根目录必须是非链接目录"));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法规范化场景运行证据根目录：{error}")))?;
    let file_name = format!("area{map_id}.bin");
    let (contract, bytes) = inspect_optional_file(
        &canonical_root.join(&file_name),
        &file_name,
        MAX_MAP_AREA_BYTES,
        "地图地块表",
    )?
    .ok_or_else(|| invalid(format!("地图 {map_id} 缺少权威地块表 {file_name}")))?;
    let area_count = parse_map_area_count(&bytes)?;
    Ok(ScenarioMapAreaEvidence {
        contract,
        area_count,
        state_file: ScenarioRuntimeStateFile {
            relative_path: file_name,
            bytes,
        },
    })
}

pub fn inspect_scenario_area_enable_state_file(
    path: &Path,
) -> Result<Option<ScenarioAreaEnableState>, CommandError> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| invalid("地块启用表文件名必须使用 UTF-8"))?;
    if !is_safe_runtime_file_name(file_name) || file_name.len() > MAX_RUNTIME_FILE_NAME_BYTES {
        return Err(invalid("地块启用表必须是同目录下的安全短文件名"));
    }
    let Some((_, bytes)) = inspect_optional_file(
        path,
        file_name,
        MAX_AREAS_ENABLE_BYTES,
        "地块启用表",
    )?
    else {
        return Ok(None);
    };
    parse_areas_enable(&bytes, file_name).map(Some)
}

pub fn scenario_runtime_dependency_names(scenario: &CanonicalScenario) -> Vec<String> {
    let mut names = vec![format!("area{}.bin", scenario.map_id)];
    if let Some(name) = scenario.areas_enable.as_ref().filter(|name|
        is_safe_runtime_file_name(name) && name.len() <= MAX_RUNTIME_FILE_NAME_BYTES)
    {
        names.push(name.clone());
    }
    names
}

pub fn inspect_scenario_runtime(
    scenario_path: &Path,
    scenario: &CanonicalScenario,
) -> Result<ScenarioRuntimeInspection, CommandError> {
    let mut eligibility = ScenarioWorldWrapEligibility {
        eligible: false,
        reason: ScenarioWorldWrapEligibilityReason::MapAreaFileMissing,
        map_id: scenario.map_id,
        areas_enable: scenario.areas_enable.clone(),
        area_count: None,
        enabled_area_count: None,
    };
    let mut contract = ScenarioRuntimeEvidenceContract::default();
    let mut area_enable_state = None;

    let root = scenario_path
        .parent()
        .ok_or_else(|| invalid("场景 XML 缺少可解析的父目录"))?;
    let map_area_name = format!("area{}.bin", scenario.map_id);
    if let Some((map_area_contract, map_area_bytes)) = inspect_optional_file(
        &root.join(&map_area_name),
        &map_area_name,
        MAX_MAP_AREA_BYTES,
        "地图地块表",
    )? {
        eligibility.area_count = Some(parse_map_area_count(&map_area_bytes)?);
        contract.map_areas = Some(map_area_contract);
    }

    let Some(areas_enable) = scenario
        .areas_enable
        .as_deref()
        .filter(|value| !value.is_empty())
    else {
        if eligibility.area_count.is_some() {
            eligibility.eligible = true;
            eligibility.reason = ScenarioWorldWrapEligibilityReason::Eligible;
        }
        return Ok(ScenarioRuntimeInspection {
            contract,
            eligibility,
            area_enable_state,
        });
    };
    if !is_safe_runtime_file_name(areas_enable) {
        eligibility.reason = ScenarioWorldWrapEligibilityReason::UnsafeAreasEnableReference;
        return Ok(ScenarioRuntimeInspection {
            contract,
            eligibility,
            area_enable_state,
        });
    }
    if areas_enable.len() > MAX_RUNTIME_FILE_NAME_BYTES {
        eligibility.reason = ScenarioWorldWrapEligibilityReason::AreasEnableNameTooLong;
        return Ok(ScenarioRuntimeInspection {
            contract,
            eligibility,
            area_enable_state,
        });
    }

    let Some((areas_enable_contract, areas_enable_bytes)) = inspect_optional_file(
        &root.join(areas_enable),
        areas_enable,
        MAX_AREAS_ENABLE_BYTES,
        "地块启用表",
    )?
    else {
        eligibility.reason = ScenarioWorldWrapEligibilityReason::AreasEnableFileMissing;
        return Ok(ScenarioRuntimeInspection {
            contract,
            eligibility,
            area_enable_state,
        });
    };
    let mut parsed_enable_state = parse_areas_enable(&areas_enable_bytes, areas_enable)?;
    let enabled_count = parsed_enable_state.enabled_area_count;
    contract.areas_enable = Some(areas_enable_contract);
    eligibility.enabled_area_count = Some(enabled_count);

    if let Some(area_count) = eligibility.area_count {
        
        
        
        parsed_enable_state.enabled_areas.resize(area_count as usize, true);
        parsed_enable_state.area_count = area_count;
        parsed_enable_state.enabled_area_count = parsed_enable_state.enabled_areas.iter().filter(|enabled| **enabled).count() as u32;
        area_enable_state = Some(parsed_enable_state);
        eligibility.eligible = true;
        eligibility.reason = ScenarioWorldWrapEligibilityReason::Eligible;
    }
    Ok(ScenarioRuntimeInspection {
        contract,
        eligibility,
        area_enable_state,
    })
}

pub fn encode_scenario_area_enable_state(
    root: &Path,
    contract: &ScenarioRuntimeEvidenceContract,
    area_id: u32,
    enabled: bool,
) -> Result<ScenarioRuntimeStateFile, CommandError> {
    encode_scenario_area_enable_states(root, contract, &BTreeMap::from([(area_id, enabled)]))
}

pub fn encode_scenario_area_enable_states(
    root: &Path,
    contract: &ScenarioRuntimeEvidenceContract,
    updates: &BTreeMap<u32, bool>,
) -> Result<ScenarioRuntimeStateFile, CommandError> {
    let expected = contract.areas_enable.as_ref().ok_or_else(|| {
        CommandError::new(
            "SCENARIO_AREA_ENABLE_UNAVAILABLE",
            "场景工作副本缺少受控地块启用表",
            false,
        )
    })?;
    let mut bytes = read_contract_file(root, expected)?;
    let state = parse_areas_enable(&bytes, &expected.file_name)?;
    let map_count = contract.map_areas.as_ref()
        .map(|map| read_contract_file(root, map).and_then(|bytes| parse_map_area_count(&bytes)))
        .transpose()?.unwrap_or(state.area_count);
    if updates.keys().any(|id| *id >= map_count) {
        return Err(CommandError::new("UNKNOWN_SCENARIO_AREA", "地块超出权威地图范围", false).field("areaIds"));
    }
    if updates.keys().any(|id| *id >= state.area_count) {
        bytes[..4].copy_from_slice(&(map_count as i32).to_le_bytes());
        bytes.resize(4 + map_count as usize, 1);
    }
    for (&area_id, &enabled) in updates {
        bytes[4 + area_id as usize] = u8::from(enabled);
    }
    Ok(ScenarioRuntimeStateFile {
        relative_path: expected.file_name.clone(),
        bytes,
    })
}

pub fn read_scenario_runtime_state_files(
    root: &Path,
    contract: &ScenarioRuntimeEvidenceContract,
) -> Result<Vec<ScenarioRuntimeStateFile>, CommandError> {
    let mut files = BTreeMap::<String, Vec<u8>>::new();
    for expected in [contract.areas_enable.as_ref(), contract.map_areas.as_ref()]
        .into_iter()
        .flatten()
    {
        let bytes = read_contract_file(root, expected)?;
        if let Some(existing) = files.insert(expected.file_name.clone(), bytes.clone()) {
            if existing != bytes {
                return Err(working_copy_error("场景运行证据包含同名但内容不同的文件"));
            }
        }
    }
    Ok(files
        .into_iter()
        .map(|(relative_path, bytes)| ScenarioRuntimeStateFile {
            relative_path,
            bytes,
        })
        .collect())
}

fn inspect_optional_file(
    path: &Path,
    file_name: &str,
    maximum_bytes: u64,
    label: &str,
) -> Result<Option<(ScenarioRuntimeFileContract, Vec<u8>)>, CommandError> {
    let before = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(format!("无法读取{label}：{error}"))),
    };
    validate_metadata(&before, maximum_bytes, label)?;
    let bytes = fs::read(path).map_err(|error| invalid(format!("无法读取{label}：{error}")))?;
    let after =
        fs::symlink_metadata(path).map_err(|error| invalid(format!("无法复检{label}：{error}")))?;
    validate_metadata(&after, maximum_bytes, label)?;
    if before.len() != after.len() || after.len() != bytes.len() as u64 {
        return Err(working_copy_error(format!("{label}在读取期间发生变化")));
    }
    Ok(Some((
        ScenarioRuntimeFileContract {
            file_name: file_name.to_owned(),
            sha256: sha256_hex(&bytes),
            byte_length: bytes.len() as u64,
        },
        bytes,
    )))
}

fn read_contract_file(
    root: &Path,
    expected: &ScenarioRuntimeFileContract,
) -> Result<Vec<u8>, CommandError> {
    let Some((actual, bytes)) = inspect_optional_file(
        &root.join(&expected.file_name),
        &expected.file_name,
        expected.byte_length,
        "场景运行证据",
    )?
    else {
        return Err(working_copy_error(format!(
            "场景运行证据 {} 已缺失",
            expected.file_name
        )));
    };
    if &actual != expected {
        return Err(working_copy_error(format!(
            "场景运行证据 {} 的文件身份或 SHA-256 已改变",
            expected.file_name
        )));
    }
    Ok(bytes)
}

fn parse_areas_enable(
    bytes: &[u8],
    file_name: &str,
) -> Result<ScenarioAreaEnableState, CommandError> {
    let count = positive_count(bytes, "地块启用表")?;
    let expected = 4usize
        .checked_add(count as usize)
        .ok_or_else(|| invalid("地块启用表长度溢出"))?;
    if bytes.len() != expected {
        return Err(invalid("地块启用表长度必须严格等于 4 + 地块数量"));
    }
    let mut enabled = 0u32;
    let mut enabled_areas = Vec::with_capacity(count as usize);
    for value in &bytes[4..] {
        
        enabled_areas.push(*value != 0);
        enabled += u32::from(*value != 0);
    }
    Ok(ScenarioAreaEnableState {
        file_name: file_name.to_owned(),
        area_count: count,
        enabled_area_count: enabled,
        enabled_areas,
    })
}

fn parse_map_area_count(bytes: &[u8]) -> Result<u32, CommandError> {
    let count = positive_count(bytes, "地图地块表")?;
    let expected = 4usize
        .checked_add(
            (count as usize)
                .checked_mul(44)
                .ok_or_else(|| invalid("地图地块表长度溢出"))?,
        )
        .ok_or_else(|| invalid("地图地块表长度溢出"))?;
    if bytes.len() != expected {
        return Err(invalid("地图地块表长度必须严格等于 4 + 地块数量 * 44"));
    }
    Ok(count)
}

fn positive_count(bytes: &[u8], label: &str) -> Result<u32, CommandError> {
    let raw = bytes
        .get(..4)
        .and_then(|value| value.try_into().ok())
        .map(i32::from_le_bytes)
        .ok_or_else(|| invalid(format!("{label}缺少 4 字节数量头")))?;
    if raw <= 0 || raw as u32 > MAX_RUNTIME_AREAS {
        return Err(invalid(format!(
            "{label}数量必须在 1 到 {MAX_RUNTIME_AREAS} 之间"
        )));
    }
    Ok(raw as u32)
}

fn is_safe_runtime_file_name(value: &str) -> bool {
    value.len() > 4
        && value.to_ascii_lowercase().ends_with(".bin")
        && value.bytes().enumerate().all(|(index, byte)| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'_' | b'-')
                || (byte == b'.' && index > 0)
        })
}

fn validate_metadata(
    metadata: &fs::Metadata,
    maximum_bytes: u64,
    label: &str,
) -> Result<(), CommandError> {
    if is_link_like(metadata) || !metadata.is_file() {
        return Err(invalid(format!("{label}必须是非链接普通文件")));
    }
    if metadata.len() > maximum_bytes {
        return Err(invalid(format!("{label}超过安全大小上限")));
    }
    Ok(())
}

#[cfg(unix)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_SCENARIO_RUNTIME_EVIDENCE", message, false)
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

#[cfg(test)]
mod legacy_mod_tests {
    use super::*;

    fn fixture(map_count: u32, values: &[u8]) -> (tempfile::TempDir, CanonicalScenario) {
        let root = tempfile::tempdir().unwrap();
        let mut map = (map_count as i32).to_le_bytes().to_vec();
        map.resize(4 + map_count as usize * 44, 0);
        fs::write(root.path().join("area1.bin"), map).unwrap();
        let mut enabled = (values.len() as i32).to_le_bytes().to_vec();
        enabled.extend_from_slice(values);
        fs::write(root.path().join("battle_allies1.bin"), enabled).unwrap();
        let scenario = crate::parse_scenario_xml(b"<battle map=\"1\" areasenable=\"battle_allies1.bin\"><list name=\"country\"/><list name=\"area\"/></battle>", "battle_allies1.xml").unwrap();
        (root, scenario)
    }

    #[test]
    fn oversized_nonbinary_enable_table_preserves_legacy_bytes() {
        let (root, scenario) = fixture(3, &[0, 2, 255, 9, 8]);
        let original = fs::read(root.path().join("battle_allies1.bin")).unwrap();
        let result = inspect_scenario_runtime(&root.path().join("battle_allies1.xml"), &scenario).unwrap();
        let state = result.area_enable_state.unwrap();
        assert_eq!(state.area_count, 3);
        assert_eq!(state.enabled_areas, [false, true, true]);
        let updated = encode_scenario_area_enable_state(root.path(), &result.contract, 1, false).unwrap();
        assert_eq!(&updated.bytes[4..], &[0, 0, 255, 9, 8]);
        assert!(encode_scenario_area_enable_state(root.path(), &result.contract, 3, false).is_err());
        assert_eq!(fs::read(root.path().join("battle_allies1.bin")).unwrap(), original);
    }

    #[test]
    fn shorter_enable_table_uses_runtime_default_and_extends_only_when_edited() {
        let (root, scenario) = fixture(4, &[0, 255]);
        let result = inspect_scenario_runtime(&root.path().join("battle_allies1.xml"), &scenario).unwrap();
        assert_eq!(result.area_enable_state.unwrap().enabled_areas, [false, true, true, true]);
        let unchanged_length = encode_scenario_area_enable_state(root.path(), &result.contract, 0, true).unwrap();
        assert_eq!(unchanged_length.bytes.len(), 6);
        let expanded = encode_scenario_area_enable_state(root.path(), &result.contract, 3, false).unwrap();
        assert_eq!(expanded.bytes, vec![4,0,0,0,0,255,1,0]);
        fs::write(root.path().join(&expanded.relative_path), expanded.bytes).unwrap();
        let reopened = inspect_scenario_runtime(&root.path().join("battle_allies1.xml"), &scenario).unwrap();
        assert_eq!(reopened.area_enable_state.unwrap().enabled_areas, [false,true,true,false]);
    }

    #[test]
    fn legacy_compatibility_keeps_integrity_checks() {
        let (root, scenario) = fixture(3, &[0,1,1]);
        let path = root.path().join("battle_allies1.bin");
        fs::write(&path, [3,0,0,0,1]).unwrap();
        assert!(inspect_scenario_runtime(&root.path().join("battle_allies1.xml"), &scenario).is_err());
        fs::remove_file(path).unwrap();
        assert!(inspect_scenario_runtime(&root.path().join("battle_allies1.xml"), &scenario).unwrap().area_enable_state.is_none());
    }
}
