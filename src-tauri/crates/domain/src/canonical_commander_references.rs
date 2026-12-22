use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ValidationIssue;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum CommanderReferenceKind {
    CommanderDefinition,
    GeneralPortrait,
    ScenarioCountry,
    ScenarioDialogue,
    ScenarioArmyPortrait,
    TutorialCountry,
    TutorialDialogue,
    StringTableKey,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CommanderStructuralOperation {
    Rename,
    Remove,
    CountryMigration,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderOperationBlocker {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_key: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub message_params: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderOperationGate {
    pub operation: CommanderStructuralOperation,
    pub supported: bool,
    #[serde(default)]
    pub blockers: Vec<CommanderOperationBlocker>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCommanderReference {
    pub identity: String,
    pub kind: CommanderReferenceKind,
    pub resource_path: String,
    pub locator: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCommanderIdentityIndex {
    pub name: String,
    pub definition_present: bool,
    pub portrait_present: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition_country: Option<String>,
    pub country_reference_count: usize,
    pub dialogue_reference_count: usize,
    pub tutorial_reference_count: usize,
    pub string_key_reference_count: usize,
    pub usage_reference_count: usize,
    pub total_reference_count: usize,
    #[serde(default)]
    pub operation_gates: Vec<CommanderOperationGate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCommanderReferenceIndex {
    pub complete: bool,
    pub consistent: bool,
    pub scenario_document_count: usize,
    pub indexed_scenario_document_count: usize,
    pub tutorial_document_present: bool,
    pub string_table_document_count: usize,
    #[serde(default)]
    pub identities: Vec<CanonicalCommanderIdentityIndex>,
    #[serde(default)]
    pub references: Vec<CanonicalCommanderReference>,
    #[serde(default)]
    pub issues: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommanderReferenceIndexUpdate {
    pub resource_id: String,
    pub index: CanonicalCommanderReferenceIndex,
}
