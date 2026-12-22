use serde::{Deserialize, Serialize};

use crate::BattlePresentationIdentity;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum BattleEntryAtlasKind {
    Button,
    Title,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum BattleEntryTitleLocale {
    Default,
    ZhCn,
    ZhTw,
    Ja,
    Ko,
    Ru,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BattleEntryTitleTextSource {
    PresentationTitle,
    PresentationName,
}

impl BattleEntryTitleLocale {
    pub const ALL: [Self; 6] = [
        Self::ZhCn,
        Self::Default,
        Self::ZhTw,
        Self::Ja,
        Self::Ko,
        Self::Ru,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleEntryAtlasFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleEntryAtlas {
    pub kind: BattleEntryAtlasKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<BattleEntryTitleLocale>,
    pub xml_path: String,
    pub texture_path: String,
    pub texture_format: String,
    pub texture_width: u32,
    pub texture_height: u32,
    pub xml_byte_length: u64,
    pub xml_sha256: String,
    pub texture_byte_length: u64,
    pub texture_sha256: String,
    #[serde(default)]
    pub source_extensions_present: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleEntrySprite {
    pub identity: BattlePresentationIdentity,
    pub kind: BattleEntryAtlasKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<BattleEntryTitleLocale>,
    pub sprite_name: String,
    pub xml_path: String,
    pub texture_path: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub ref_x: i32,
    pub ref_y: i32,
    pub pixel_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleEntryAtlasProject {
    pub initialized: bool,
    pub complete: bool,
    #[serde(default)]
    pub source_extensions_present: bool,
    #[serde(default)]
    pub files: Vec<CanonicalBattleEntryAtlasFile>,
    #[serde(default)]
    pub atlases: Vec<CanonicalBattleEntryAtlas>,
    #[serde(default)]
    pub sprites: Vec<CanonicalBattleEntrySprite>,
    #[serde(default)]
    pub missing_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BattleEntryAtlasProjectUpdate {
    pub import_id: String,
    pub project: CanonicalBattleEntryAtlasProject,
}
