use serde::{Deserialize, Serialize};

pub const DEFAULT_MAP_DISPLAY_SCALE_PERCENT: u16 = 100;
pub const MIN_MAP_DISPLAY_SCALE_PERCENT: u16 = 75;
pub const MAX_MAP_DISPLAY_SCALE_PERCENT: u16 = 300;
pub const DEFAULT_FOG_OF_WAR_COLOR: &str = "#b8b09c";
pub const DEFAULT_FOG_OF_WAR_OPACITY_PERCENT: u8 = 32;
pub const MIN_FOG_OF_WAR_OPACITY_PERCENT: u8 = 0;
pub const MAX_FOG_OF_WAR_OPACITY_PERCENT: u8 = 78;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMapDisplayFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMapDisplayOverride {
    pub scenario_id: String,
    pub scale_percent: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalFogOfWarOverride {
    pub scenario_id: String,
    pub enabled: bool,
    pub color: String,
    pub opacity_percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMapDisplayProject {
    pub initialized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<CanonicalMapDisplayFile>,
    pub global_scale_percent: u16,
    #[serde(default)]
    pub scenario_overrides: Vec<CanonicalMapDisplayOverride>,
    #[serde(default)]
    pub fog_overrides: Vec<CanonicalFogOfWarOverride>,
}

impl CanonicalMapDisplayProject {
    pub fn defaults() -> Self {
        Self {
            initialized: false,
            file: None,
            global_scale_percent: DEFAULT_MAP_DISPLAY_SCALE_PERCENT,
            scenario_overrides: Vec::new(),
            fog_overrides: Vec::new(),
        }
    }

    pub fn scale_percent_for(&self, scenario_id: &str) -> u16 {
        self.scenario_overrides
            .iter()
            .find(|entry| entry.scenario_id == scenario_id)
            .map_or(self.global_scale_percent, |entry| entry.scale_percent)
    }

    pub fn fog_of_war_for(&self, scenario_id: &str) -> Option<&CanonicalFogOfWarOverride> {
        self.fog_overrides
            .iter()
            .find(|entry| entry.scenario_id == scenario_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapDisplayProjectUpdate {
    pub import_id: String,
    pub project: CanonicalMapDisplayProject,
}
