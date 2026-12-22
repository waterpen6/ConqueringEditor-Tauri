use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub type CommanderDefinitionSourceAttributes = BTreeMap<String, String>;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCommanderDefinitionFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCommanderDefinition {
    pub name: String,
    pub country: String,
    pub rank: u8,
    pub infantry: u8,
    pub air_force: u8,
    pub artillery: u8,
    pub armour: u8,
    pub navy: u8,
    pub honour: u8,
    #[serde(default, skip_serializing_if = "is_false")]
    pub extensions_present: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: CommanderDefinitionSourceAttributes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCommanderDefinitionProject {
    pub initialized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<CanonicalCommanderDefinitionFile>,
    #[serde(default)]
    pub commanders: Vec<CanonicalCommanderDefinition>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub extensions_present: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: CommanderDefinitionSourceAttributes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderDefinitionProjectUpdate {
    pub import_id: String,
    pub project: CanonicalCommanderDefinitionProject,
}
