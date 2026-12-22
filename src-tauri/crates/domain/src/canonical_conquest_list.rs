use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::CanonicalScenarioGlobalRules;

pub type ConquestListSourceAttributes = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CanonicalConquestCountrySelectStyle {
    #[default]
    Original,
    New,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalConquestListFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalConquestListEntry {
    pub source_ordinal: u32,
    pub display_index: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center_x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center_y: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "is_original_country_select_style")]
    pub country_select_style: CanonicalConquestCountrySelectStyle,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: ConquestListSourceAttributes,
    pub source_extensions_present: bool,
}

fn is_original_country_select_style(value: &CanonicalConquestCountrySelectStyle) -> bool {
    matches!(value, CanonicalConquestCountrySelectStyle::Original)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalConquestListProject {
    pub initialized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<CanonicalConquestListFile>,
    #[serde(default)]
    pub entries: Vec<CanonicalConquestListEntry>,
    #[serde(default)]
    pub global_rules: CanonicalScenarioGlobalRules,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: ConquestListSourceAttributes,
    pub source_extensions_present: bool,
    pub opaque_entry_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConquestListProjectUpdate {
    pub import_id: String,
    pub project: CanonicalConquestListProject,
}
