use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MainMenuTitleAtlasLocale {
    ZhCn,
    Default,
}

impl MainMenuTitleAtlasLocale {
    pub const ALL: [Self; 2] = [Self::ZhCn, Self::Default];
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MainMenuElementId {
    Title,
    Campaign,
    Conquest,
    Tutorial,
    Commander,
    Options,
    QuitGame,
    MoreGame,
    Mail,
}

impl MainMenuElementId {
    pub const ALL: [Self; 9] = [
        Self::Title,
        Self::Campaign,
        Self::Conquest,
        Self::Tutorial,
        Self::Commander,
        Self::Options,
        Self::QuitGame,
        Self::MoreGame,
        Self::Mail,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainMenuElementPosition {
    pub id: MainMenuElementId,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
}

impl CanonicalMainMenuElementPosition {
    pub fn default_for(id: MainMenuElementId) -> Self {
        let (x, y, width, height) = match id {
            MainMenuElementId::Title => (170, 36, 989, 204),
            MainMenuElementId::Campaign => (922, 196, 217, 81),
            MainMenuElementId::Conquest => (922, 270, 217, 81),
            MainMenuElementId::Tutorial => (922, 344, 217, 81),
            MainMenuElementId::Commander => (922, 418, 217, 81),
            MainMenuElementId::Options => (922, 492, 217, 81),
            MainMenuElementId::QuitGame => (922, 566, 217, 81),
            MainMenuElementId::MoreGame => (0, 574, 121, 81),
            MainMenuElementId::Mail => (116, 574, 121, 81),
        };
        Self {
            id,
            x,
            y,
            width,
            height,
            visible: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainMenuLayout {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub elements: Vec<CanonicalMainMenuElementPosition>,
}

impl Default for CanonicalMainMenuLayout {
    fn default() -> Self {
        Self {
            version: 1,
            width: 1136,
            height: 640,
            elements: MainMenuElementId::ALL
                .into_iter()
                .map(CanonicalMainMenuElementPosition::default_for)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainMenuTitleAtlas {
    pub locale: MainMenuTitleAtlasLocale,
    pub xml_path: String,
    pub texture_path: String,
    pub sprite_name: String,
    pub width: u32,
    pub height: u32,
    pub ref_x: i32,
    pub ref_y: i32,
    pub xml_byte_length: u64,
    pub xml_sha256: String,
    pub texture_byte_length: u64,
    pub texture_sha256: String,
    #[serde(default)]
    pub source_extensions_present: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainMenuTitleAtlasProject {
    pub initialized: bool,
    pub complete: bool,
    pub synchronized: bool,
    #[serde(default)]
    pub layout_initialized: bool,
    #[serde(default)]
    pub layout: CanonicalMainMenuLayout,
    #[serde(default)]
    pub atlases: Vec<CanonicalMainMenuTitleAtlas>,
    #[serde(default)]
    pub missing_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MainMenuTitleAtlasProjectUpdate {
    pub import_id: String,
    pub project: CanonicalMainMenuTitleAtlasProject,
}
