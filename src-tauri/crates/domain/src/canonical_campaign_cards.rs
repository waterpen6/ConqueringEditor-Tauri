use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum CampaignCardSeries {
    Axis,
    Allies,
    Wto,
    Nato,
}

impl CampaignCardSeries {
    pub const ALL: [Self; 4] = [Self::Axis, Self::Allies, Self::Wto, Self::Nato];

    pub fn from_runtime_id(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|series| series.as_str() == value)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Axis => "axis",
            Self::Allies => "allies",
            Self::Wto => "wto",
            Self::Nato => "nato",
        }
    }

    pub const fn default_title(self) -> &'static str {
        match self {
            Self::Axis => "轴心国",
            Self::Allies => "同盟国",
            Self::Wto => "华约组织",
            Self::Nato => "北约组织",
        }
    }

    pub const fn default_time_text(self) -> &'static str {
        match self {
            Self::Axis => "1939.9",
            Self::Allies => "1941.1",
            Self::Wto => "1947.5",
            Self::Nato => "1951.8",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CampaignCardTextMode {
    ManagedOverlay,
    Embedded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCampaignCardAtlasFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCampaignCard {
    pub series: CampaignCardSeries,
    pub title: String,
    pub time_text: String,
    pub base_sprite_name: String,
    pub title_sprite_name: String,
    pub base_x: u32,
    pub base_y: u32,
    pub width: u32,
    pub height: u32,
    pub base_ref_x: i32,
    pub base_ref_y: i32,
    pub title_x: u32,
    pub title_y: u32,
    pub title_width: u32,
    pub title_height: u32,
    pub title_ref_x: i32,
    pub title_ref_y: i32,
    pub base_pixel_sha256: String,
    pub title_pixel_sha256: String,
    pub text_mode: CampaignCardTextMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCampaignCardAtlasProject {
    pub initialized: bool,
    pub complete: bool,
    pub complete_image_editable: bool,
    pub managed_text_editing_supported: bool,
    pub metadata_synchronized: bool,
    pub source_extensions_present: bool,
    #[serde(default)]
    pub metadata_documents: Vec<String>,
    #[serde(default)]
    pub files: Vec<CanonicalCampaignCardAtlasFile>,
    #[serde(default)]
    pub cards: Vec<CanonicalCampaignCard>,
    #[serde(default)]
    pub missing_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CampaignCardAtlasProjectUpdate {
    pub import_id: String,
    pub project: CanonicalCampaignCardAtlasProject,
}
