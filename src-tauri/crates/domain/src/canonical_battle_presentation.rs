use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub type BattlePresentationSourceAttributes = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CanonicalBattleVictoryConditionType {
    EliminateEnemies,
    OccupyArea,
    DefeatArmy,
    TurnLimit,
}

const fn default_victory_condition() -> CanonicalBattleVictoryConditionType {
    CanonicalBattleVictoryConditionType::EliminateEnemies
}

const fn default_great_victory_condition() -> CanonicalBattleVictoryConditionType {
    CanonicalBattleVictoryConditionType::TurnLimit
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BattlePresentationIdentity {
    pub series: String,
    pub level: u32,
}

impl BattlePresentationIdentity {
    pub fn new(series: impl Into<String>, level: u32) -> Self {
        Self {
            series: series.into(),
            level,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattlePresentationFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattlePresentationCoverAsset {
    pub path: String,
    pub managed: bool,
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byte_length: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editing_blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattlePresentationMarker {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_ordinal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: BattlePresentationSourceAttributes,
    pub source_extensions_present: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattlePresentationMarkerList {
    pub source_present: bool,
    #[serde(default)]
    pub markers: Vec<CanonicalBattlePresentationMarker>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: BattlePresentationSourceAttributes,
    pub source_extensions_present: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editing_blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattlePresentation {
    pub name: String,
    pub series: String,
    pub level: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center_x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center_y: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_y: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub victory: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub great_victory: Option<String>,
    #[serde(default = "default_victory_condition")]
    pub victory_condition: CanonicalBattleVictoryConditionType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub victory_target: Option<String>,
    #[serde(default = "default_great_victory_condition")]
    pub great_victory_condition: CanonicalBattleVictoryConditionType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub great_victory_target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default = "default_title_visible")]
    pub title_visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_asset: Option<CanonicalBattlePresentationCoverAsset>,
    pub flags: CanonicalBattlePresentationMarkerList,
    pub arrows: CanonicalBattlePresentationMarkerList,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: BattlePresentationSourceAttributes,
    pub source_extensions_present: bool,
}

const fn default_title_visible() -> bool {
    true
}

pub type CanonicalBattleGlobalRules = crate::CanonicalScenarioGlobalRules;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattlePresentationProject {
    pub initialized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<CanonicalBattlePresentationFile>,
    #[serde(default)]
    pub battles: Vec<CanonicalBattlePresentation>,
    #[serde(default)]
    pub global_rules: CanonicalBattleGlobalRules,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: BattlePresentationSourceAttributes,
    pub source_extensions_present: bool,
    pub opaque_battle_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BattlePresentationProjectUpdate {
    pub import_id: String,
    pub project: CanonicalBattlePresentationProject,
}
