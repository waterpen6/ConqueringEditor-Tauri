use serde::{Deserialize, Serialize};

use crate::CanonicalScenarioMode;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioRuntimeIdentityStatus {
    Verified,
    Blocked,
    Missing,
    Orphan,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioRuntimeIdentityEvidenceKind {
    CompiledCallSite,
    ListEntry,
    ScenarioXml,
    RuntimeFile,
    AssetInventory,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioRuntimeIdentityEvidence {
    pub kind: ScenarioRuntimeIdentityEvidenceKind,
    pub source_path: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioRuntimeIdentityEntry {
    pub mode: CanonicalScenarioMode,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    pub scenario_file_name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runtime_file_names: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    pub status: ScenarioRuntimeIdentityStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blockers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<ScenarioRuntimeIdentityEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioRuntimeIdentityReport {
    pub protocol: String,
    pub lifecycle_ready: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creation_ready: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creation_blockers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conquest_resource_offset: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compiled_source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blockers: Vec<String>,
    #[serde(default)]
    pub entries: Vec<ScenarioRuntimeIdentityEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioRuntimeIdentityUpdate {
    pub report: ScenarioRuntimeIdentityReport,
}

impl ScenarioRuntimeIdentityReport {
    pub fn can_create_scenario(&self) -> bool {
        self.creation_ready.unwrap_or(self.lifecycle_ready)
    }
}
