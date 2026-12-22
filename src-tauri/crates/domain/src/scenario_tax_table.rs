use serde::{Deserialize, Serialize};

use crate::{CanonicalAreaType, CanonicalScenarioTaxOverride, CanonicalTerrain};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioTaxOverrideFilter {
    #[default]
    All,
    Overridden,
    Inherited,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioTaxTableQuery {
    pub scenario_import_id: String,
    pub scenario_id: String,
    pub map_import_id: String,
    pub map_id: u32,
    pub offset: u32,
    pub limit: u16,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub shared_area_type: Option<CanonicalAreaType>,
    pub override_filter: ScenarioTaxOverrideFilter,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioTaxTableRow {
    pub area_id: u32,
    pub name: String,
    pub shared_area_type: CanonicalAreaType,
    pub shared_tax: i32,
    pub shared_industry: i32,
    pub scenario_override: Option<CanonicalScenarioTaxOverride>,
    pub effective_area_type: CanonicalAreaType,
    pub effective_tax: i32,
    pub effective_industry: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioTaxTablePage {
    pub scenario_import_id: String,
    pub scenario_id: String,
    pub map_import_id: String,
    pub map_id: u32,
    pub map_area_sha256: String,
    pub area_count: u32,
    pub filtered_count: u32,
    pub offset: u32,
    pub limit: u16,
    pub next_offset: Option<u32>,
    pub rows: Vec<ScenarioTaxTableRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ScenarioTaxBatchSelector {
    All,
    AreaIds {
        #[serde(rename = "areaIds")]
        area_ids: Vec<u32>,
    },
    SharedAreaType {
        #[serde(rename = "areaType")]
        area_type: CanonicalAreaType,
    },
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum ScenarioTaxAreaTypeMutation {
    #[default]
    Keep,
    Inherit,
    Set {
        value: CanonicalAreaType,
    },
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum ScenarioTaxNumberMutation {
    #[default]
    Keep,
    Inherit,
    Set {
        value: i32,
    },
    Multiply {
        percent: u16,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ScenarioTaxBatchOperation {
    ReplaceFromShared,
    ClearOverrides,
    Patch {
        #[serde(rename = "areaType")]
        area_type: ScenarioTaxAreaTypeMutation,
        tax: ScenarioTaxNumberMutation,
        industry: ScenarioTaxNumberMutation,
    },
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum MapEconomyAreaTypeMutation {
    #[default]
    Keep,
    Set {
        value: CanonicalAreaType,
    },
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum MapEconomyNumberMutation {
    #[default]
    Keep,
    Set {
        value: i32,
    },
    Multiply {
        percent: u16,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AreaCombatStat { Attack, Defense }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum MapEconomyBatchOperation {
    SetCombatBonus { stat: AreaCombatStat, value: Option<i16> },
    CopyScenarioEffective,
    SetVisualTerrain { terrain: CanonicalTerrain },
    SetTerrain {
        terrain: CanonicalTerrain,
    },
    SetMovementCost {
        #[serde(rename = "movementCost")]
        movement_cost: u16,
    },
    SetUnitCapacity {
        #[serde(rename = "unitCapacity")]
        unit_capacity: u8,
    },
    Patch {
        #[serde(rename = "areaType")]
        area_type: MapEconomyAreaTypeMutation,
        tax: MapEconomyNumberMutation,
        industry: MapEconomyNumberMutation,
    },
}
