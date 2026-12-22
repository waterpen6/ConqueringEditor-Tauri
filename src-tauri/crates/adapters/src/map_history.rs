use std::{collections::BTreeSet, fs, path::Path};
use domain::CommandError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename = "mapVersions", deny_unknown_fields)]
pub struct MapHistoryManifest {
    #[serde(rename = "@version")]
    pub version: u8,
    #[serde(rename = "@map")]
    pub map_id: u32,
    #[serde(rename = "@current")]
    pub current: String,
    #[serde(rename = "revision", default)]
    pub revisions: Vec<MapHistoryRevision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapHistoryRevision {
    #[serde(rename = "@id")]
    pub id: String,
    #[serde(rename = "file", default)]
    pub files: Vec<MapHistoryFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapHistoryFile {
    #[serde(rename = "@name")]
    pub name: String,
    #[serde(rename = "@path")]
    pub path: String,
    #[serde(rename = "@sha256")]
    pub sha256: String,
}

pub fn read_map_history(root: &Path, map_id: u32) -> Result<Option<MapHistoryManifest>, CommandError> {
    let path = root.join(format!("mapversions{map_id}.xml"));
    let metadata = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(error.to_string())),
        Ok(value) => value,
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 32 * 1024 * 1024 {
        return Err(invalid("地图版本清单类型或大小无效"));
    }
    let text = fs::read_to_string(path).map_err(|error| invalid(error.to_string()))?;
    if text.to_ascii_lowercase().contains("<!doctype") || text.to_ascii_lowercase().contains("<!entity") {
        return Err(invalid("地图版本清单含实体声明"));
    }
    let manifest: MapHistoryManifest = quick_xml::de::from_str(&text).map_err(|error| invalid(error.to_string()))?;
    validate(&manifest, map_id)?;
    Ok(Some(manifest))
}

pub fn encode_map_history(value: &MapHistoryManifest) -> Result<Vec<u8>, CommandError> {
    validate(value, value.map_id)?;
    let bytes = quick_xml::se::to_string(value).map(String::into_bytes).map_err(|error| invalid(error.to_string()))?;
    if bytes.len() > 32 * 1024 * 1024 { return Err(invalid("地图历史清单超过当前格式上限，原历史与地图未修改")); }
    Ok(bytes)
}

fn validate(value: &MapHistoryManifest, map_id: u32) -> Result<(), CommandError> {
    let hash = |value: &str| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if value.version != 1 || value.map_id != map_id || !hash(&value.current) { return Err(invalid("地图版本身份无效")); }
    let mut ids = BTreeSet::new();
    for revision in &value.revisions {
        if (revision.id != "legacy" && !hash(&revision.id)) || !ids.insert(&revision.id) { return Err(invalid("地图历史版本重复或无效")); }
        let mut files = BTreeSet::new();
        for file in &revision.files {
            crate::native_package::validate_archive_path(&file.name)?;
            crate::native_package::validate_archive_path(&file.path)?;
            if !hash(&file.sha256) || !file.path.starts_with(&format!("maphistory/{map_id}/objects/"))
                || !files.insert(&file.name) { return Err(invalid("历史地图文件清单不完整或含不安全路径")); }
        }
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_HISTORY_INVALID", message, false)
}
