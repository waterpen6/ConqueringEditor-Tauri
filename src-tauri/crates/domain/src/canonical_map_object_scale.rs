use serde::{Deserialize, Serialize};

pub const DEFAULT_MAP_OBJECT_SCALE_PERCENT: u16 = 100;
pub const MIN_MAP_OBJECT_SCALE_PERCENT: u16 = 25;
pub const MAX_MAP_OBJECT_SCALE_PERCENT: u16 = 200;
pub const MAP_OBJECT_SCALE_STEP_PERCENT: u16 = 5;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMapObjectScaleFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMapObjectScaleProject {
    pub initialized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<CanonicalMapObjectScaleFile>,
    pub army_scale_percent: u16,
    pub building_scale_percent: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction_scale_percent: Option<u16>,
    pub flag_scale_percent: u16,
    #[serde(default)]
    pub flags_only_with_armies: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub placements: std::collections::BTreeMap<String, MapObjectTransform>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapObjectTransform {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_y: Option<f64>,
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
}

impl CanonicalMapObjectScaleProject {
    pub fn defaults() -> Self {
        Self {
            initialized: false,
            file: None,
            army_scale_percent: DEFAULT_MAP_OBJECT_SCALE_PERCENT,
            building_scale_percent: DEFAULT_MAP_OBJECT_SCALE_PERCENT,
            construction_scale_percent: None,
            flag_scale_percent: DEFAULT_MAP_OBJECT_SCALE_PERCENT,
            flags_only_with_armies: false,
            placements: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapObjectScaleProjectUpdate {
    pub import_id: String,
    pub project: CanonicalMapObjectScaleProject,
}
