use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::CanonicalMapPresentation;

pub const MAX_NATIVE_AREA_COUNT: u32 = i16::MAX as u32;
pub const MAX_NATIVE_AREA_ID: u32 = MAX_NATIVE_AREA_COUNT - 1;
pub const MAX_NATIVE_MAP_ID: u32 = 39_999;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalMap {
    pub map_id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub grid_size: u8,
    
    pub wrap_x: Option<bool>,
    pub area_ids: Vec<i16>,
    pub areas: BTreeMap<u32, CanonicalArea>,
    pub adjacency: BTreeMap<u32, Vec<u32>>,
    pub blocked_edges: Vec<CanonicalBlockedEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub one_way_edges: Vec<CanonicalDirectedEdge>,
    pub labels: Vec<CanonicalLabel>,
    pub annotations: Vec<CanonicalAnnotation>,
    pub annotation_assets: Vec<CanonicalAnnotationAsset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<CanonicalMapPresentation>,
}

impl CanonicalMap {
    pub fn area_count(&self) -> u32 {
        self.areas.len() as u32
    }

    pub fn passage_state(&self, edge: CanonicalBlockedEdge) -> CanonicalPassageState {
        CanonicalPassageState {
            blocked: self.blocked_edges.contains(&edge),
            direction: self.one_way_edges.iter().copied().find(|candidate| candidate.edge() == edge),
        }
    }

    pub fn set_passage_state(&mut self, edge: CanonicalBlockedEdge, state: CanonicalPassageState) {
        self.blocked_edges.retain(|candidate| *candidate != edge);
        if state.blocked { self.blocked_edges.push(edge); }
        self.blocked_edges.sort_unstable();
        self.one_way_edges.retain(|candidate| candidate.edge() != edge);
        if let Some(direction) = state.direction { self.one_way_edges.push(direction); }
        self.one_way_edges.sort_unstable();
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalDirectedEdge {
    pub from: u32,
    pub to: u32,
}

impl CanonicalDirectedEdge {
    pub fn edge(self) -> CanonicalBlockedEdge {
        CanonicalBlockedEdge { left: self.from.min(self.to), right: self.from.max(self.to) }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AreaPassageMode { Both, Outbound, Inbound, Blocked }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonicalPassageState {
    pub blocked: bool,
    pub direction: Option<CanonicalDirectedEdge>,
}

pub fn validate_one_way_edges(adjacency: &BTreeMap<u32, Vec<u32>>, edges: &[CanonicalDirectedEdge]) -> Result<(), crate::CommandError> {
    let mut pairs = std::collections::BTreeSet::new();
    for direction in edges {
        if direction.from == direction.to
            || !adjacency.get(&direction.from).is_some_and(|row| row.contains(&direction.to))
            || !adjacency.get(&direction.to).is_some_and(|row| row.contains(&direction.from))
            || !pairs.insert(direction.edge())
        {
            return Err(crate::CommandError::new("INVALID_PASSAGE", "单向通行必须属于物理相邻地块，同一连接只能设置一个方向", false));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapWrapXUpdate {
    pub import_id: String,
    pub map_id: u32,
    pub wrap_x: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MapAnnotationUpdate {
    pub import_id: String,
    pub map_id: u32,
    pub annotations: Vec<CanonicalAnnotation>,
    pub annotation_assets: Vec<CanonicalAnnotationAsset>,
}

pub fn is_canonical_hex_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 4 | 6 | 8)
        && hex.is_ascii()
        && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalArea {
    pub id: u32,
    pub name: String,
    pub color: String,
    pub uses_global_color: bool,
    pub terrain: CanonicalTerrain,
    
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_terrain: Option<CanonicalTerrain>,
    #[serde(default = "default_movement_cost")]
    pub movement_cost: u16,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entry_costs: BTreeMap<u32, u16>,
    #[serde(default = "default_unit_capacity")]
    pub unit_capacity: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_bonus: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defense_bonus: Option<i16>,
    pub area_type: CanonicalAreaType,
    pub tax: i32,
    pub industry: i32,
    pub bounds: CanonicalRect,
    pub anchors: CanonicalAreaAnchors,
    pub tags: Vec<String>,
    pub effects: CanonicalAreaEffects,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalTerrain {
    Land,
    Sea,
}

pub fn default_movement_cost() -> u16 { 1 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AreaMovementRules {
    pub movement_cost: u16,
    pub entry_costs: BTreeMap<u32, u16>,
}

impl CanonicalMap {
    pub fn movement_rules(&self) -> BTreeMap<u32, AreaMovementRules> {
        self.areas.iter().filter(|(_, area)| area.movement_cost != 1 || !area.entry_costs.is_empty())
            .map(|(&id, area)| (id, AreaMovementRules { movement_cost: area.movement_cost, entry_costs: area.entry_costs.clone() })).collect()
    }
}

pub fn parse_entry_costs(value: &str, area_count: u32, target_id: u32) -> Result<BTreeMap<u32, u16>, crate::CommandError> {
    let mut costs = BTreeMap::new();
    if value.is_empty() { return Ok(costs); }
    for part in value.split(',') {
        let parsed = part.trim().split_once(':').and_then(|(from, cost)| Some((from.trim().parse::<u32>().ok()?, cost.trim().parse::<u16>().ok()?)));
        let Some((from, cost)) = parsed else {
            return Err(crate::CommandError::new("INVALID_MOVEMENT_COST", "方向行动力消耗格式无效", false));
        };
        if from >= area_count || from == target_id || !(1..=99).contains(&cost) || costs.insert(from, cost).is_some() {
            return Err(crate::CommandError::new("INVALID_MOVEMENT_COST", "方向行动力消耗包含越界、自环、重复来源或无效费用", false));
        }
    }
    Ok(costs)
}

pub fn encode_entry_costs(costs: &BTreeMap<u32, u16>) -> String {
    costs.iter().map(|(from, cost)| format!("{from}:{cost}")).collect::<Vec<_>>().join(",")
}
pub fn default_unit_capacity() -> u8 { 4 }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CanonicalAreaType {
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "capital")]
    Capital,
    #[serde(rename = "port")]
    Port,
    #[serde(rename = "large city")]
    LargeCity,
    #[serde(rename = "normal city")]
    NormalCity,
}

impl CanonicalAreaType {
    pub fn as_native_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Capital => "capital",
            Self::Port => "port",
            Self::LargeCity => "large city",
            Self::NormalCity => "normal city",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAreaAnchors {
    pub army: CanonicalPoint,
    pub construction: CanonicalPoint,
    pub installation: CanonicalPoint,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAreaEffects {
    pub opacity: f64,
    pub contrast: f64,
    pub exposure: f64,
    pub gaussian_blur: f64,
    pub sharpen: f64,
    pub noise: f64,
    pub dust_and_scratches: f64,
    pub emboss: f64,
    pub pointillize: f64,
    pub high_pass: f64,
    pub stylize: f64,
    pub extrude: f64,
    pub wave: f64,
    pub ripple: f64,
    pub squeeze: f64,
    pub distort: f64,
    pub stretch: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalBlockedEdge {
    pub left: u32,
    pub right: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalBoundaryPlacement {
    Above,
    Below,
    Inherit,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalTextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalLabel {
    pub id: String,
    pub text: String,
    pub group_id: Option<String>,
    pub boundary_placement: CanonicalBoundaryPlacement,
    pub position: CanonicalPoint,
    pub font_family: String,
    pub font_size: f64,
    pub color: String,
    pub stroke_color: String,
    pub stroke_width: f64,
    pub align: CanonicalTextAlign,
    pub rotation: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub skew_x: f64,
    pub skew_y: f64,
    pub bend: f64,
    pub opacity: f64,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAnnotation {
    pub id: String,
    pub asset_id: String,
    pub name: String,
    pub group_id: Option<String>,
    pub boundary_placement: CanonicalBoundaryPlacement,
    pub position: CanonicalPoint,
    pub size: f64,
    pub rotation: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub skew_x: f64,
    pub skew_y: f64,
    pub bend: f64,
    pub opacity: f64,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAnnotationAsset {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub file: String,
}
