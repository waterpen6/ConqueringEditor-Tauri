use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum GeneralPortraitAssetScale {
    OneX,
    TwoX,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalGeneralPortraitConfigFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalGeneralPortrait {
    pub name: String,
    pub logical_file_name: String,
    pub logical_width: String,
    pub logical_height: String,
    pub reference_x: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_scale: Option<GeneralPortraitAssetScale>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byte_length: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalGeneralPortraitProject {
    pub initialized: bool,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_file: Option<CanonicalGeneralPortraitConfigFile>,
    #[serde(default)]
    pub portraits: Vec<CanonicalGeneralPortrait>,
    #[serde(default)]
    pub missing_assets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneralPortraitProjectUpdate {
    pub import_id: String,
    pub project: CanonicalGeneralPortraitProject,
}
