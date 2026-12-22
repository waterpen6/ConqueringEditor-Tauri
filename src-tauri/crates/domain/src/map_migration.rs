use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
use crate::CanonicalAreaType;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapRoundtripArea {
    pub tax: i32,
    pub industry: i32,
    pub area_type: CanonicalAreaType,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapRoundtrip {
    pub version: u8,
    pub map_id: u32,
    pub geometry_sha256: String,
    pub areas: BTreeMap<u32, MapRoundtripArea>,
    pub origins: BTreeMap<u32, Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edits: Option<BTreeMap<u32, Vec<MapEconomyField>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_economy: Option<MapResourceEconomy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_tuning: Option<MapObjectTuningSnapshot>,
    #[serde(default)]
    pub transform: MapRoundtripTransform,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapObjectTuningSnapshot {
    pub version: u8,
    pub placements: BTreeMap<String, crate::MapObjectTransform>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum MapEconomyField { Tax, Industry, Type }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapResourceEconomy {
    pub definitions: crate::GameplayRules,
    pub baseline: Vec<crate::ResourceAreaYield>,
    pub areas: Vec<crate::ResourceAreaYield>,
    #[serde(default)] pub edits: BTreeMap<u32, Vec<String>>,
    #[serde(default)] pub icons: BTreeMap<String, Vec<u8>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapRoundtripTransform {
    pub scale_x: f64,
    pub scale_y: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl Default for MapRoundtripTransform {
    fn default() -> Self {
        Self { scale_x: 1.0, scale_y: 1.0, offset_x: 0.0, offset_y: 0.0 }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapMigrationReport {
    pub map_id: u32,
    pub old_area_count: u32,
    pub new_area_count: u32,
    pub retained: usize,
    pub renumbered: usize,
    pub split: usize,
    pub merged: usize,
    pub added: usize,
    pub removed: usize,
    pub migrated_scenarios: usize,
    pub migrated_armies: usize,
    pub migrated_buildings: usize,
    pub updated_references: usize,
    pub changes: Vec<MapMigrationChange>,
    pub conflicts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preserved_objects: Vec<MapMigrationPreservedObject>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapMigrationPreservedObject {
    pub scope: String,
    pub source_area_id: u32,
    pub kind: String,
    pub country_id: String,
    pub state: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapMigrationChange {
    pub scope: String,
    pub source_area_ids: Vec<u32>,
    pub target_area_ids: Vec<u32>,
    pub detail: String,
}

impl MapMigrationReport {
    pub fn preserve<T: Serialize>(&mut self, scope: &str, source: u32, kind: &str,
        country: &str, state: &T, reason: &str) -> Result<(), crate::CommandError> {
        self.preserved_objects.push(MapMigrationPreservedObject {
            scope: scope.into(), source_area_id: source, kind: kind.into(), country_id: country.into(),
            state: serde_json::to_value(state).map_err(|error| crate::CommandError::internal(error.to_string()))?,
        });
        self.record(scope, vec![source], Vec::new(), format!("{reason}；完整{kind}配置已保存在迁移回执中，可在调整地图后重新安置"));
        Ok(())
    }
    pub fn record(&mut self, scope: impl Into<String>, source: Vec<u32>, target: Vec<u32>, detail: impl Into<String>) {
        self.changes.push(MapMigrationChange { scope: scope.into(), source_area_ids: source,
            target_area_ids: target, detail: detail.into() });
    }
}
