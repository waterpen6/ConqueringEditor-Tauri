use std::{collections::BTreeSet, fs, io::ErrorKind, path::Path};

use domain::{
    CanonicalFogOfWarOverride, CanonicalMapDisplayFile, CanonicalMapDisplayOverride,
    CanonicalMapDisplayProject, CommandError, MAX_FOG_OF_WAR_OPACITY_PERCENT,
    MAX_MAP_DISPLAY_SCALE_PERCENT, MIN_FOG_OF_WAR_OPACITY_PERCENT,
    MIN_MAP_DISPLAY_SCALE_PERCENT,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const MAP_DISPLAY_FILE: &str = "mapdisplay.xml";

const MAX_MAP_DISPLAY_BYTES: u64 = 1_048_576;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedMapDisplay {
    pub bytes: Vec<u8>,
    pub project: CanonicalMapDisplayProject,
}
#[derive(Debug, Deserialize)]
#[serde(rename = "mapDisplay", deny_unknown_fields)]
struct MapDisplayDocument {
    #[serde(rename = "@version")]
    version: u8,
    #[serde(rename = "@globalScalePercent")]
    global_scale_percent: u16,
    #[serde(rename = "scenario", default)]
    scenarios: Vec<MapDisplayScenario>,
    #[serde(rename = "fog", default)]
    fog_overrides: Vec<MapDisplayFog>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MapDisplayScenario {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@scalePercent")]
    scale_percent: u16,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MapDisplayFog {
    #[serde(rename = "@scenarioId")]
    scenario_id: String,
    #[serde(rename = "@enabled")]
    enabled: bool,
    #[serde(rename = "@color")]
    color: String,
    #[serde(rename = "@opacityPercent")]
    opacity_percent: u8,
}

pub fn inspect_map_display(root: &Path) -> Result<CanonicalMapDisplayProject, CommandError> {
    let root = canonical_assets_root(root)?;
    let path = root.join(MAP_DISPLAY_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(CanonicalMapDisplayProject::defaults());
        }
        Err(error) => return Err(invalid(format!("无法读取 mapdisplay.xml：{error}"))),
    };
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid("mapdisplay.xml 必须是非链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_MAP_DISPLAY_BYTES {
        return Err(invalid("mapdisplay.xml 大小必须为 1 到 1 MiB"));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法规范化 mapdisplay.xml：{error}")))?;
    if canonical.parent() != Some(root.as_path()) {
        return Err(invalid("mapdisplay.xml 越出受控 assets 根目录"));
    }
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid(format!("无法读取 mapdisplay.xml：{error}")))?;
    let final_metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法复检 mapdisplay.xml：{error}")))?;
    let final_canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法复检 mapdisplay.xml 路径：{error}")))?;
    if is_link_like(&final_metadata)
        || !final_metadata.is_file()
        || final_metadata.len() != bytes.len() as u64
        || final_canonical != canonical
    {
        return Err(invalid("mapdisplay.xml 在读取过程中发生变化"));
    }
    parse_project(&bytes)
}

pub fn generate_map_display(
    global_scale_percent: u16,
    scenario_overrides: &[CanonicalMapDisplayOverride],
    fog_overrides: &[CanonicalFogOfWarOverride],
) -> Result<GeneratedMapDisplay, CommandError> {
    validate_scale(global_scale_percent, "globalScalePercent")?;
    let mut ordered = scenario_overrides.to_vec();
    ordered.sort_by(|left, right| left.scenario_id.cmp(&right.scenario_id));
    let mut seen = BTreeSet::new();
    let mut source = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mapDisplay version=\"1\" globalScalePercent=\"{global_scale_percent}\">\n"
    );
    for entry in &ordered {
        validate_scenario_id(&entry.scenario_id)?;
        validate_scale(entry.scale_percent, "scalePercent")?;
        if !seen.insert(entry.scenario_id.as_str()) {
            return Err(invalid(format!(
                "单剧本地图尺寸重复声明 {}",
                entry.scenario_id
            )));
        }
        source.push_str(&format!(
            "  <scenario id=\"{}\" scalePercent=\"{}\"/>\n",
            entry.scenario_id, entry.scale_percent
        ));
    }
    let mut ordered_fog = fog_overrides.to_vec();
    for entry in &mut ordered_fog {
        entry.color.make_ascii_lowercase();
    }
    ordered_fog.sort_by(|left, right| left.scenario_id.cmp(&right.scenario_id));
    seen.clear();
    for entry in &ordered_fog {
        validate_scenario_id(&entry.scenario_id)?;
        validate_fog(entry)?;
        if !seen.insert(entry.scenario_id.as_str()) {
            return Err(invalid(format!(
                "单剧本战争迷雾重复声明 {}",
                entry.scenario_id
            )));
        }
        source.push_str(&format!(
            "  <fog scenarioId=\"{}\" enabled=\"{}\" color=\"{}\" opacityPercent=\"{}\"/>\n",
            entry.scenario_id, entry.enabled, entry.color, entry.opacity_percent
        ));
    }
    source.push_str("</mapDisplay>\n");
    if source.len() as u64 > MAX_MAP_DISPLAY_BYTES {
        return Err(invalid("mapdisplay.xml 超过 1 MiB 安全上限"));
    }
    let bytes = source.into_bytes();
    let project = parse_project(&bytes)?;
    if project.global_scale_percent != global_scale_percent
        || project.scenario_overrides != ordered
        || project.fog_overrides != ordered_fog
    {
        return Err(invalid("mapdisplay.xml 编码后领域值发生变化"));
    }
    Ok(GeneratedMapDisplay { bytes, project })
}

pub fn read_verified_map_display_file(
    root: &Path,
    expected: &CanonicalMapDisplayProject,
) -> Result<Option<Vec<u8>>, CommandError> {
    let actual = inspect_map_display(root)?;
    if &actual != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "mapdisplay.xml 的磁盘内容与受控资源身份不一致",
            false,
        ));
    }
    if !actual.initialized {
        return Ok(None);
    }
    let bytes = fs::read(root.join(MAP_DISPLAY_FILE))
        .map_err(|error| invalid(format!("无法读取已复检 mapdisplay.xml：{error}")))?;
    let file = actual
        .file
        .as_ref()
        .ok_or_else(|| invalid("已初始化地图尺寸配置缺少文件合同"))?;
    if bytes.len() as u64 != file.byte_length || sha256(&bytes) != file.sha256 {
        return Err(invalid("mapdisplay.xml 在领域复检与字节读取之间发生变化"));
    }
    Ok(Some(bytes))
}

fn parse_project(bytes: &[u8]) -> Result<CanonicalMapDisplayProject, CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("mapdisplay.xml 必须使用 UTF-8 编码"))?;
    let upper = source.to_ascii_uppercase();
    if upper.contains("<!DOCTYPE") || upper.contains("<!ENTITY") {
        return Err(invalid("mapdisplay.xml 禁止 DTD 与实体声明"));
    }
    let document: MapDisplayDocument = quick_xml::de::from_str(source)
        .map_err(|error| invalid(format!("mapdisplay.xml 无法解析：{error}")))?;
    if document.version != 1 {
        return Err(invalid("mapdisplay.xml 仅支持 version=1"));
    }
    validate_scale(document.global_scale_percent, "globalScalePercent")?;
    let mut seen = BTreeSet::new();
    let mut scenario_overrides = Vec::with_capacity(document.scenarios.len());
    for scenario in document.scenarios {
        validate_scenario_id(&scenario.id)?;
        validate_scale(scenario.scale_percent, "scalePercent")?;
        if !seen.insert(scenario.id.clone()) {
            return Err(invalid(format!(
                "mapdisplay.xml 重复声明场景 {}",
                scenario.id
            )));
        }
        scenario_overrides.push(CanonicalMapDisplayOverride {
            scenario_id: scenario.id,
            scale_percent: scenario.scale_percent,
        });
    }
    scenario_overrides.sort_by(|left, right| left.scenario_id.cmp(&right.scenario_id));
    let mut fog_seen = BTreeSet::new();
    let mut fog_overrides = Vec::with_capacity(document.fog_overrides.len());
    for fog in document.fog_overrides {
        validate_scenario_id(&fog.scenario_id)?;
        let entry = CanonicalFogOfWarOverride {
            scenario_id: fog.scenario_id,
            enabled: fog.enabled,
            color: fog.color.to_ascii_lowercase(),
            opacity_percent: fog.opacity_percent,
        };
        validate_fog(&entry)?;
        if !fog_seen.insert(entry.scenario_id.clone()) {
            return Err(invalid(format!(
                "mapdisplay.xml 重复声明场景 {} 的战争迷雾",
                entry.scenario_id
            )));
        }
        fog_overrides.push(entry);
    }
    fog_overrides.sort_by(|left, right| left.scenario_id.cmp(&right.scenario_id));
    Ok(CanonicalMapDisplayProject {
        initialized: true,
        file: Some(CanonicalMapDisplayFile {
            path: MAP_DISPLAY_FILE.into(),
            byte_length: bytes.len() as u64,
            sha256: sha256(bytes),
        }),
        global_scale_percent: document.global_scale_percent,
        scenario_overrides,
        fog_overrides,
    })
}

fn validate_fog(entry: &CanonicalFogOfWarOverride) -> Result<(), CommandError> {
    let valid_color = entry.color.len() == 7
        && entry.color.starts_with('#')
        && entry.color[1..].bytes().all(|byte| byte.is_ascii_hexdigit());
    if !valid_color {
        return Err(invalid("战争迷雾颜色必须是 #RRGGBB 十六进制颜色").field("color"));
    }
    if !(MIN_FOG_OF_WAR_OPACITY_PERCENT..=MAX_FOG_OF_WAR_OPACITY_PERCENT)
        .contains(&entry.opacity_percent)
    {
        return Err(invalid(format!(
            "战争迷雾透明度必须位于 {MIN_FOG_OF_WAR_OPACITY_PERCENT} 到 {MAX_FOG_OF_WAR_OPACITY_PERCENT}"
        ))
        .field("opacityPercent"));
    }
    Ok(())
}

fn validate_scale(value: u16, field: &str) -> Result<(), CommandError> {
    if !(MIN_MAP_DISPLAY_SCALE_PERCENT..=MAX_MAP_DISPLAY_SCALE_PERCENT).contains(&value) {
        return Err(invalid(format!(
            "{field} 必须位于 {MIN_MAP_DISPLAY_SCALE_PERCENT} 到 {MAX_MAP_DISPLAY_SCALE_PERCENT}"
        ))
        .field(field));
    }
    Ok(())
}

fn validate_scenario_id(value: &str) -> Result<(), CommandError> {
    let valid_prefix = value.starts_with("battle_") || value.starts_with("conquest_");
    if value.len() < 5
        || value.len() > 63
        || !value.ends_with(".xml")
        || !valid_prefix
        || !value.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'_' | b'-' | b'.')
        })
    {
        return Err(invalid(
            "scenario id 必须是 battle_*.xml 或 conquest_*.xml 的安全 ASCII 文件名",
        )
        .field("scenarioId"));
    }
    Ok(())
}

fn canonical_assets_root(root: &Path) -> Result<std::path::PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法读取 WC2 assets 根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("WC2 assets 根必须是非链接目录"));
    }
    fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法规范化 WC2 assets 根目录：{error}")))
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

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MAP_DISPLAY", message, false)
}
