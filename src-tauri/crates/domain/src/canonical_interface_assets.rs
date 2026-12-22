use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MainMenuBackgroundSlot {
    Standard,
    Wide,
    UltraWide,
    Tablet,
}

impl MainMenuBackgroundSlot {
    pub const ALL: [Self; 4] = [Self::Standard, Self::Wide, Self::UltraWide, Self::Tablet];

    pub fn asset_id(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Wide => "wide",
            Self::UltraWide => "ultraWide",
            Self::Tablet => "tablet",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainMenuBackground {
    pub slot: MainMenuBackgroundSlot,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMainMenuBackgroundProject {
    pub initialized: bool,
    pub complete: bool,
    #[serde(default)]
    pub backgrounds: Vec<CanonicalMainMenuBackground>,
    #[serde(default)]
    pub missing_slots: Vec<MainMenuBackgroundSlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MainMenuBackgroundProjectUpdate {
    pub import_id: String,
    pub project: CanonicalMainMenuBackgroundProject,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum BattleMusicSlot {
    Battle1,
    Battle2,
    Battle3,
    Battle4,
}

impl BattleMusicSlot {
    pub const ALL: [Self; 4] = [Self::Battle1, Self::Battle2, Self::Battle3, Self::Battle4];

    pub fn asset_id(self) -> &'static str {
        match self {
            Self::Battle1 => "battle1",
            Self::Battle2 => "battle2",
            Self::Battle3 => "battle3",
            Self::Battle4 => "battle4",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleMusicTrack {
    pub slot: BattleMusicSlot,
    pub path: String,
    pub mime_type: String,
    pub byte_length: u64,
    pub sha256: String,
    pub frame_count: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum BattleMusicScopeKind {
    Campaign,
    Conquest,
    Scenario,
}

impl BattleMusicScopeKind {
    pub fn asset_id(self) -> &'static str {
        match self {
            Self::Campaign => "campaign",
            Self::Conquest => "conquest",
            Self::Scenario => "scenario",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleMusicAssignment {
    pub scope_kind: BattleMusicScopeKind,
    pub scope_id: String,
    pub path: String,
    pub mime_type: String,
    pub byte_length: u64,
    pub sha256: String,
    pub frame_count: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleMusicProject {
    pub initialized: bool,
    pub complete: bool,
    #[serde(default)]
    pub tracks: Vec<CanonicalBattleMusicTrack>,
    #[serde(default)]
    pub missing_slots: Vec<BattleMusicSlot>,
    #[serde(default)]
    pub assignments: Vec<CanonicalBattleMusicAssignment>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BattleMusicProjectUpdate {
    pub import_id: String,
    pub project: CanonicalBattleMusicProject,
}
