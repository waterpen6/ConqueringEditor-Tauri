use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CardUiMaterialMode {
    Overlay,
    Replace,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum CardUiTitleLayer {
    Background,
    Text,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CardUiTitleTextSource {
    DefinitionTitle,
    ChineseDesktopStringTable,
    DefinitionName,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum CardUiAssetSlot {
    #[serde(rename = "element/background")]
    ElementBackground,
    #[serde(rename = "element/tabs")]
    ElementTabs,
    #[serde(rename = "element/cardList")]
    ElementCardList,
    #[serde(rename = "element/cardSlot")]
    ElementCardSlot,
    #[serde(rename = "element/description")]
    ElementDescription,
    #[serde(rename = "element/resources")]
    ElementResources,
    #[serde(rename = "element/back")]
    ElementBack,
    #[serde(rename = "element/confirm")]
    ElementConfirm,
    #[serde(rename = "material/army")]
    MaterialArmy,
    #[serde(rename = "material/navy")]
    MaterialNavy,
    #[serde(rename = "material/airforce")]
    MaterialAirforce,
    #[serde(rename = "material/development")]
    MaterialDevelopment,
    #[serde(rename = "material/strategy")]
    MaterialStrategy,
}

impl CardUiAssetSlot {
    pub const ALL: [Self; 13] = [
        Self::ElementBackground,
        Self::ElementTabs,
        Self::ElementCardList,
        Self::ElementCardSlot,
        Self::ElementDescription,
        Self::ElementResources,
        Self::ElementBack,
        Self::ElementConfirm,
        Self::MaterialArmy,
        Self::MaterialNavy,
        Self::MaterialAirforce,
        Self::MaterialDevelopment,
        Self::MaterialStrategy,
    ];

    pub fn protocol_name(self) -> &'static str {
        match self {
            Self::ElementBackground => "element/background",
            Self::ElementTabs => "element/tabs",
            Self::ElementCardList => "element/cardList",
            Self::ElementCardSlot => "element/cardSlot",
            Self::ElementDescription => "element/description",
            Self::ElementResources => "element/resources",
            Self::ElementBack => "element/back",
            Self::ElementConfirm => "element/confirm",
            Self::MaterialArmy => "material/army",
            Self::MaterialNavy => "material/navy",
            Self::MaterialAirforce => "material/airforce",
            Self::MaterialDevelopment => "material/development",
            Self::MaterialStrategy => "material/strategy",
        }
    }

    pub fn file_stem(self) -> &'static str {
        match self {
            Self::ElementBackground => "element_background",
            Self::ElementTabs => "element_tabs",
            Self::ElementCardList => "element_card_list",
            Self::ElementCardSlot => "element_card_slot",
            Self::ElementDescription => "element_description",
            Self::ElementResources => "element_resources",
            Self::ElementBack => "element_back",
            Self::ElementConfirm => "element_confirm",
            Self::MaterialArmy => "material_army",
            Self::MaterialNavy => "material_navy",
            Self::MaterialAirforce => "material_airforce",
            Self::MaterialDevelopment => "material_development",
            Self::MaterialStrategy => "material_strategy",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiElement {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub rotation: i16,
    pub lock_aspect: bool,
    #[serde(default = "default_card_ui_element_visible")]
    pub visible: bool,
    pub asset: String,
}

const fn default_card_ui_element_visible() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiElements {
    pub background: CanonicalCardUiElement,
    pub tabs: CanonicalCardUiElement,
    pub card_list: CanonicalCardUiElement,
    pub card_slot: CanonicalCardUiElement,
    pub description: CanonicalCardUiElement,
    pub resources: CanonicalCardUiElement,
    pub back: CanonicalCardUiElement,
    pub confirm: CanonicalCardUiElement,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiMaterials {
    pub army: String,
    pub navy: String,
    pub airforce: String,
    pub development: String,
    pub strategy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiTitle {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub font_family: String,
    pub font_size: u8,
    pub color: String,
    pub stroke_color: String,
    pub stroke_width: u8,
    pub shadow_color: String,
    pub shadow_x: i8,
    pub shadow_y: i8,
    pub shadow_blur: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiStat {
    pub x: i16,
    pub y: i16,
    pub font_size: u8,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiStats {
    pub attack: CanonicalCardUiStat,
    pub hp: CanonicalCardUiStat,
    pub movement: CanonicalCardUiStat,
    pub price: CanonicalCardUiStat,
    pub industry: CanonicalCardUiStat,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiLayout {
    pub version: u8,
    pub width: u16,
    pub height: u16,
    pub material_mode: CardUiMaterialMode,
    pub elements: CanonicalCardUiElements,
    pub materials: CanonicalCardUiMaterials,
    pub title: CanonicalCardUiTitle,
    pub stats: CanonicalCardUiStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiAsset {
    pub path: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_length: u64,
    pub sha256: String,
    #[serde(default)]
    pub referenced_by: Vec<CardUiAssetSlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardUiProject {
    pub initialized: bool,
    pub layout: CanonicalCardUiLayout,
    #[serde(default)]
    pub assets: Vec<CanonicalCardUiAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CardUiProjectUpdate {
    pub import_id: String,
    pub project: CanonicalCardUiProject,
}
