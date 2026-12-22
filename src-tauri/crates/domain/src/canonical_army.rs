use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArmyDefinitionIdentity {
    pub country_id: String,
    pub army_type: String,
}

impl ArmyDefinitionIdentity {
    pub fn new(country_id: impl Into<String>, army_type: impl Into<String>) -> Self {
        Self {
            country_id: country_id.into(),
            army_type: army_type.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalArmyMatchup {
    pub target: String,
    pub attack_bonus: String,
    pub damage_reduction: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalArmyDefinition {
    pub army_type: String,
    pub strength: u32,
    pub movement: u32,
    pub min_attack: u32,
    pub max_attack: u32,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    #[serde(default)]
    pub matchups: Vec<CanonicalArmyMatchup>,
    #[serde(default)]
    pub extensions_present: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalArmyDefinitionPlacement {
    pub country_id: String,
    pub definition: CanonicalArmyDefinition,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalArmyDefinitionGroup {
    pub country_id: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    #[serde(default)]
    pub definitions: Vec<CanonicalArmyDefinition>,
    #[serde(default)]
    pub extensions_present: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalArmyDefinitionCatalog {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed_country_ids: Vec<String>,
    pub file_name: String,
    pub groups: Vec<CanonicalArmyDefinitionGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_profile: Option<String>,
    #[serde(default)]
    pub combat_rules: ArmyCombatRules,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArmyCombatRules {
    pub land_attack_navy_received_bonus_percent: u32,
    pub navy_against_land_bonus_percent: u32,
}

impl Default for ArmyCombatRules {
    fn default() -> Self {
        Self { land_attack_navy_received_bonus_percent: 100, navy_against_land_bonus_percent: 0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArmyDefinitionUpdate {
    pub import_id: String,
    pub catalog: CanonicalArmyDefinitionCatalog,
}
