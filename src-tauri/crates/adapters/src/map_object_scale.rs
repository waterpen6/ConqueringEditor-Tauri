use std::{fs, io::ErrorKind, path::Path};

use domain::{
    CanonicalMapObjectScaleFile, CanonicalMapObjectScaleProject, CommandError,
    MAP_OBJECT_SCALE_STEP_PERCENT, MAX_MAP_OBJECT_SCALE_PERCENT, MIN_MAP_OBJECT_SCALE_PERCENT,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const MAP_OBJECT_SCALE_FILE: &str = "mapobjectscale.xml";
const MAX_MAP_OBJECT_SCALE_BYTES: u64 = 64 * 1024 * 1024;

#[path = "map_object_placements.rs"]
pub(crate) mod placements;
pub use placements::patch_map_object_placements;

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedMapObjectScale {
    pub bytes: Vec<u8>,
    pub project: CanonicalMapObjectScaleProject,
}

#[derive(Debug, Deserialize)]
#[serde(rename = "mapObjectScale")]
struct MapObjectScaleDocument {
    #[serde(rename = "@flagsOnlyWithArmies", default)]
    flags_only_with_armies: bool,
    #[serde(rename = "@army", default = "default_scale")]
    army: f64,
    #[serde(rename = "@building", default = "default_scale")]
    building: f64,
    #[serde(rename = "@construction", default)]
    construction: Option<f64>,
    #[serde(rename = "@flag", default = "default_scale")]
    flag: f64,
}

fn default_scale() -> f64 { 1.0 }

pub fn preserve_map_object_scale_extensions(
    original: &[u8], generated: GeneratedMapObjectScale,
) -> Result<GeneratedMapObjectScale, CommandError> {
    use quick_xml::{events::{BytesStart, Event}, Reader, Writer};
    parse_project(original)?;
    let mut reader = Reader::from_reader(original);
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| invalid(format!("缩放配置无法读取：{error}")))?;
        match event {
            Event::Start(element) | Event::Empty(element) if element.name().as_ref() == b"mapObjectScale" => {
                let end = reader.buffer_position() as usize;
                let empty = original[start..end].ends_with(b"/>");
                let mut root = BytesStart::new("mapObjectScale");
                for attribute in element.attributes().with_checks(true) {
                    let attribute = attribute.map_err(|error| invalid(format!("缩放配置属性无效：{error}")))?;
                    if !matches!(attribute.key.as_ref(), b"army" | b"building" | b"construction" | b"flag" | b"flagsOnlyWithArmies") {
                        root.push_attribute(attribute);
                    }
                }
                let values = [
                    ("army", format_scale(generated.project.army_scale_percent)),
                    ("building", format_scale(generated.project.building_scale_percent)),
                    ("construction", format_scale(generated.project.construction_scale_percent.unwrap_or(generated.project.building_scale_percent))),
                    ("flag", format_scale(generated.project.flag_scale_percent)),
                ];
                for (key, value) in &values { root.push_attribute((*key, value.as_str())); }
                if generated.project.flags_only_with_armies { root.push_attribute(("flagsOnlyWithArmies", "true")); }
                let mut writer = Writer::new(Vec::new());
                writer.write_event(if empty { Event::Empty(root) } else { Event::Start(root) })
                    .map_err(|error| invalid(format!("缩放配置无法写入：{error}")))?;
                let mut bytes = original[..start].to_vec();
                bytes.extend(writer.into_inner());
                bytes.extend_from_slice(&original[end..]);
                let project = parse_project(&bytes)?;
                return Ok(GeneratedMapObjectScale { bytes, project });
            }
            Event::Eof => return Err(invalid("缩放配置缺少 mapObjectScale 根节点")),
            _ => {}
        }
    }
}

pub fn inspect_map_object_scale(
    root: &Path,
) -> Result<CanonicalMapObjectScaleProject, CommandError> {
    let root = canonical_assets_root(root)?;
    let path = root.join(MAP_OBJECT_SCALE_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(CanonicalMapObjectScaleProject::defaults());
        }
        Err(error) => return Err(invalid(format!("无法读取 mapobjectscale.xml：{error}"))),
    };
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid("mapobjectscale.xml 必须是非链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_MAP_OBJECT_SCALE_BYTES {
        return Err(invalid("mapobjectscale.xml 大小必须为 1 字节到 64 MiB"));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法规范化 mapobjectscale.xml：{error}")))?;
    if canonical.parent() != Some(root.as_path()) {
        return Err(invalid("mapobjectscale.xml 越出受控 assets 根目录"));
    }
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid(format!("无法读取 mapobjectscale.xml：{error}")))?;
    let final_metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法复检 mapobjectscale.xml：{error}")))?;
    let final_canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法复检 mapobjectscale.xml 路径：{error}")))?;
    if is_link_like(&final_metadata)
        || !final_metadata.is_file()
        || final_metadata.len() != bytes.len() as u64
        || final_canonical != canonical
    {
        return Err(invalid("mapobjectscale.xml 在读取过程中发生变化"));
    }
    parse_project(&bytes)
}

pub fn generate_map_object_scale(
    army_scale_percent: u16,
    building_scale_percent: u16,
    construction_scale_percent: u16,
    flag_scale_percent: u16,
) -> Result<GeneratedMapObjectScale, CommandError> {
    generate_map_object_scale_with_visibility(army_scale_percent, building_scale_percent, construction_scale_percent, flag_scale_percent, false)
}

pub fn generate_map_object_scale_with_visibility(
    army_scale_percent: u16, building_scale_percent: u16, construction_scale_percent: u16,
    flag_scale_percent: u16, flags_only_with_armies: bool,
) -> Result<GeneratedMapObjectScale, CommandError> {
    validate_percent(army_scale_percent, "armyScalePercent")?;
    validate_percent(building_scale_percent, "buildingScalePercent")?;
    validate_percent(construction_scale_percent, "constructionScalePercent")?;
    validate_percent(flag_scale_percent, "flagScalePercent")?;
    let source = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mapObjectScale army=\"{}\" building=\"{}\" construction=\"{}\" flag=\"{}\"{} />\n",
        format_scale(army_scale_percent),
        format_scale(building_scale_percent),
        format_scale(construction_scale_percent),
        format_scale(flag_scale_percent),
        if flags_only_with_armies { " flagsOnlyWithArmies=\"true\"" } else { "" },
    );
    let bytes = source.into_bytes();
    let project = parse_project(&bytes)?;
    if project.army_scale_percent != army_scale_percent
        || project.building_scale_percent != building_scale_percent
        || project.construction_scale_percent != Some(construction_scale_percent)
        || project.flag_scale_percent != flag_scale_percent
        || project.flags_only_with_armies != flags_only_with_armies
    {
        return Err(invalid("mapobjectscale.xml 编码后领域值发生变化"));
    }
    Ok(GeneratedMapObjectScale { bytes, project })
}

pub fn read_verified_map_object_scale_file(
    root: &Path,
    expected: &CanonicalMapObjectScaleProject,
) -> Result<Option<Vec<u8>>, CommandError> {
    let actual = inspect_map_object_scale(root)?;
    if &actual != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "mapobjectscale.xml 的磁盘内容与受控资源身份不一致",
            false,
        ));
    }
    if !actual.initialized {
        return Ok(None);
    }
    let bytes = fs::read(root.join(MAP_OBJECT_SCALE_FILE))
        .map_err(|error| invalid(format!("无法读取已复检 mapobjectscale.xml：{error}")))?;
    let file = actual
        .file
        .as_ref()
        .ok_or_else(|| invalid("已初始化对象缩放配置缺少文件合同"))?;
    if bytes.len() as u64 != file.byte_length || sha256(&bytes) != file.sha256 {
        return Err(invalid(
            "mapobjectscale.xml 在领域复检与字节读取之间发生变化",
        ));
    }
    Ok(Some(bytes))
}

fn parse_project(bytes: &[u8]) -> Result<CanonicalMapObjectScaleProject, CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("mapobjectscale.xml 必须使用 UTF-8 编码"))?;
    let upper = source.to_ascii_uppercase();
    if upper.contains("<!DOCTYPE") || upper.contains("<!ENTITY") {
        return Err(invalid("mapobjectscale.xml 禁止 DTD 与实体声明"));
    }
    let mut reader = quick_xml::Reader::from_reader(bytes);
    let mut roots = 0;
    let mut depth = 0;
    loop {
        use quick_xml::events::Event;
        match reader.read_event().map_err(|error| invalid(format!("mapobjectscale.xml 无法解析：{error}")))? {
            Event::Start(element) | Event::Empty(element) => {
                let empty = bytes[..reader.buffer_position() as usize].ends_with(b"/>");
                if depth == 0 {
                    roots += 1;
                    if roots != 1 || element.name().as_ref() != b"mapObjectScale" {
                        return Err(invalid("mapobjectscale.xml 必须包含唯一 mapObjectScale 根节点"));
                    }
                }
                for attribute in element.attributes().with_checks(true) {
                    attribute.map_err(|error| invalid(format!("mapobjectscale.xml 属性无效：{error}")))?;
                }
                if !empty { depth += 1; }
            }
            Event::End(_) => depth -= 1,
            Event::Text(text) if depth == 0 && !text.as_ref().iter().all(u8::is_ascii_whitespace) =>
                return Err(invalid("mapobjectscale.xml 根节点外存在文本")),
            Event::Eof => break,
            _ => {}
        }
    }
    if roots != 1 || depth != 0 { return Err(invalid("mapobjectscale.xml 根节点不完整")); }
    let document: MapObjectScaleDocument = quick_xml::de::from_str(source)
        .map_err(|error| invalid(format!("mapobjectscale.xml 无法解析：{error}")))?;
    let army_scale_percent = parse_scale(document.army, "army")?;
    let building_scale_percent = parse_scale(document.building, "building")?;
    let construction_scale_percent = document
        .construction
        .map(|value| parse_scale(value, "construction"))
        .transpose()?;
    let flag_scale_percent = parse_scale(document.flag, "flag")?;
    Ok(CanonicalMapObjectScaleProject {
        initialized: true,
        file: Some(CanonicalMapObjectScaleFile {
            path: MAP_OBJECT_SCALE_FILE.into(),
            byte_length: bytes.len() as u64,
            sha256: sha256(bytes),
        }),
        army_scale_percent,
        building_scale_percent,
        construction_scale_percent,
        flag_scale_percent,
        flags_only_with_armies: document.flags_only_with_armies,
        placements: placements::read_placements(bytes)?,
    })
}

fn parse_scale(value: f64, field: &str) -> Result<u16, CommandError> {
    if !value.is_finite() {
        return Err(invalid(format!("{field} 必须是有限数值")).field(field));
    }
    let raw_percent = value * 100.0;
    let rounded_percent = raw_percent.round();
    if (raw_percent - rounded_percent).abs() > 1e-6
        || rounded_percent < f64::from(MIN_MAP_OBJECT_SCALE_PERCENT)
        || rounded_percent > f64::from(MAX_MAP_OBJECT_SCALE_PERCENT)
        || !(rounded_percent as u16).is_multiple_of(MAP_OBJECT_SCALE_STEP_PERCENT)
    {
        return Err(invalid(format!(
            "{field} 必须位于 {} 到 {}，并以 {} 为步进",
            f64::from(MIN_MAP_OBJECT_SCALE_PERCENT) / 100.0,
            f64::from(MAX_MAP_OBJECT_SCALE_PERCENT) / 100.0,
            f64::from(MAP_OBJECT_SCALE_STEP_PERCENT) / 100.0,
        ))
        .field(field));
    }
    Ok(rounded_percent as u16)
}

fn validate_percent(value: u16, field: &str) -> Result<(), CommandError> {
    if !(MIN_MAP_OBJECT_SCALE_PERCENT..=MAX_MAP_OBJECT_SCALE_PERCENT).contains(&value)
        || !value.is_multiple_of(MAP_OBJECT_SCALE_STEP_PERCENT)
    {
        return Err(invalid(format!(
            "{field} 必须位于 {MIN_MAP_OBJECT_SCALE_PERCENT} 到 {MAX_MAP_OBJECT_SCALE_PERCENT}，并以 {MAP_OBJECT_SCALE_STEP_PERCENT}% 为步进"
        ))
        .field(field));
    }
    Ok(())
}

fn format_scale(percent: u16) -> String {
    if percent.is_multiple_of(100) {
        return (percent / 100).to_string();
    }
    let mut value = format!("{:.2}", f64::from(percent) / 100.0);
    while value.ends_with('0') {
        value.pop();
    }
    value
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
    CommandError::new("INVALID_MAP_OBJECT_SCALE", message, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_scale_defaults_and_extensions_survive_edit() {
        let original = b"<?xml version=\"1.0\"?><mapObjectScale building=\"1.25\" custom=\"a&amp;b\"><extension keep=\"yes\"/></mapObjectScale>";
        let parsed = parse_project(original).unwrap();
        assert_eq!(parsed.army_scale_percent, 100);
        assert_eq!(parsed.flag_scale_percent, 100);
        assert_eq!(parsed.building_scale_percent, 125);
        assert_eq!(parsed.construction_scale_percent, None);
        let saved = preserve_map_object_scale_extensions(original, generate_map_object_scale(150, 125, 125, 100).unwrap()).unwrap();
        assert_eq!(saved.project.army_scale_percent, 150);
        let xml = std::str::from_utf8(&saved.bytes).unwrap();
        assert!(xml.contains("custom=\"a&amp;b\""));
        assert!(xml.ends_with("<extension keep=\"yes\"/></mapObjectScale>"));
        assert_eq!(parse_project(&saved.bytes).unwrap(), saved.project);
        assert!(parse_project(b"<mapObjectScale army=\"oops\"/>").is_err());
        assert!(parse_project(b"<wrong/>").is_err());
        assert!(parse_project(b"<mapObjectScale/><mapObjectScale/>").is_err());
    }
}
