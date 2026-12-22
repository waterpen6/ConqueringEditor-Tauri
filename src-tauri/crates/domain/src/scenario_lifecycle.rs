use serde::{Deserialize, Serialize};

use crate::{
    CanonicalScenario, CanonicalScenarioMode, CapabilityEntry, ScenarioAreaEnableState,
    ScenarioResourceDescriptor, ScenarioWorldWrapEligibility,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioLifecycleAction {
    Created,
    Deleted,
    Restored,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioLifecycleUpdate {
    pub action: ScenarioLifecycleAction,
    pub import_id: String,
    pub scenario_id: String,
    pub file_name: String,
    pub mode: CanonicalScenarioMode,
    pub map_id: u32,
    pub present: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_copy_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<ScenarioResourceDescriptor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<CapabilityEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<CanonicalScenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_wrap_eligibility: Option<ScenarioWorldWrapEligibility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area_enable_state: Option<ScenarioAreaEnableState>,
}
