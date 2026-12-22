use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountryVisualSprite {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub reference_x: i32,
    pub reference_y: i32,
    pub pixel_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountryVisualAtlas {
    pub descriptor_file: String,
    pub texture_file: String,
    pub texture_width: u32,
    pub texture_height: u32,
    #[serde(default)]
    pub sprites: Vec<CanonicalCountryVisualSprite>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountryVisualProject {
    #[serde(default)]
    pub atlases: Vec<CanonicalCountryVisualAtlas>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountryVisualProjectUpdate {
    pub import_id: String,
    pub project: CanonicalCountryVisualProject,
}
