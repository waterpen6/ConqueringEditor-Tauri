use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use crate::CommandError;

pub const GAMEPLAY_RULES_FILE: &str = "gameplayrules.xml";
pub const MAX_RESOURCE_VALUE: u32 = 999_999;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameplayIconUpload { pub kind: String, pub id: String, pub source_path: String, #[serde(default)] pub level: Option<u8> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename = "gameplayRules", rename_all = "camelCase", deny_unknown_fields)]
pub struct GameplayRules {
    pub version: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<ResourceDefinition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<ResourceBuildingDefinition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub maps: Vec<ResourceMapRules>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<ScenarioGameplayRules>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_costs: Vec<ResourceCardCost>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub construction_rules: Vec<ConstructionRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_displays: Vec<ResourceDisplayLayout>,
    #[serde(default)]
    pub layout: ResourceLayout,
}

impl Default for GameplayRules {
    fn default() -> Self { Self { version: 1, resources: vec![], buildings: vec![], maps: vec![], scenarios: vec![], card_costs: vec![], construction_rules: vec![], resource_displays: vec![], layout: ResourceLayout::default() } }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceDefinition { pub id: String, pub name: String, #[serde(default)] pub icon: String }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceAmount { pub resource: String, pub amount: u32 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceBuildingDefinition {
    pub id: String, pub name: String, pub resource: String, pub card_id: u8,
    #[serde(default)] pub terrain: ObjectiveTerrain,
    #[serde(default)] pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub intro: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub round: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub tech: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub max_times: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub card_image: Option<String>,
    pub levels: Vec<ResourceBuildingLevel>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceBuildingLevel {
    pub income: u32, pub money: u32, pub industry: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub costs: Vec<ResourceAmount>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConstructionRule { pub id: String, pub levels: Vec<ConstructionLevel> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConstructionLevel {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub income: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub money: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub industry: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub costs: Vec<ResourceAmount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceMapRules { pub map_id: u32, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub areas: Vec<ResourceAreaYield> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceAreaYield { pub area_id: u32, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub values: Vec<ResourceAmount> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceCountryStock { pub country: String, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub values: Vec<ResourceAmount> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceBuildingState { pub area_id: u32, pub building: String, pub level: u8 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceCardCost { pub country: String, pub card_id: u8, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub costs: Vec<ResourceAmount> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioGameplayRules {
    pub file: String, pub map_id: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub spectator: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub enabled_resources: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub stocks: Vec<ResourceCountryStock>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub yields: Vec<ResourceAreaYield>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub buildings: Vec<ResourceBuildingState>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub victory: Option<VictoryConditionGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub great_victory: Option<VictoryConditionGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub llm: Option<ScenarioLlmRules>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioLlmRules {
    #[serde(default)] pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub allies_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub narrative_chars: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub background: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub persona: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub countries: Vec<CountryLlmRole>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountryLlmRole {
    pub country: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub background: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub persona: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub portrait: String,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub commander_name: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ObjectiveMatch { #[default] All, Any }
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ObjectiveTerrain { #[default] Land, Sea, Any }
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ObjectiveAreaScope { #[default] Specified, AllEnabled, Initial }
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ObjectiveKind { OccupyAreas, EliminateEnemies, HoldAreas, Resources, DefeatArmy }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VictoryConditionGroup {
    pub mode: ObjectiveMatch,
    #[serde(default)] pub turn_limit: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub turn_mode: Option<ObjectiveTurnMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub display_text: Option<String>,
    pub conditions: Vec<VictoryCondition>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ObjectiveTurnMode { Deadline, Minimum }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VictoryCondition {
    pub id: String, pub kind: ObjectiveKind,
    #[serde(default)] pub turn_limit: u32,
    #[serde(default)] pub scope: ObjectiveAreaScope,
    #[serde(default)] pub terrain: ObjectiveTerrain,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub area_ids: Vec<u32>,
    #[serde(default)] pub resource_match: ObjectiveMatch,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub resources: Vec<ResourceAmount>,
    #[serde(default)] pub army: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub army_ids: Vec<String>,
}

impl VictoryCondition {
    pub fn target_army_ids(&self) -> impl Iterator<Item = &str> {
        let ids = if self.army_ids.is_empty() { std::slice::from_ref(&self.army) } else { &self.army_ids };
        ids.iter().map(String::as_str)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceLayout { pub x: i32, pub y: i32, pub width: u32, pub row_height: u32, pub icon_size: u32, pub columns: u32 }
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceDisplayLayout {
    pub id: String, pub x: u32, pub y: u32, pub width: u32, pub height: u32,
    pub font_size: u32, pub icon_size: u32, pub gap: u32, pub columns: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_align: Option<String>,
}
impl Default for ResourceLayout { fn default() -> Self { Self { x: 16, y: 68, width: 540, row_height: 28, icon_size: 22, columns: 3 } } }

impl GameplayRules {
    pub fn validate(&self) -> Result<(), CommandError> {
        let bad = |s: &str| CommandError::new("INVALID_GAMEPLAY_RULES", s, false);
        let valid_id = |s: &str| !s.is_empty() && s.len() <= 48 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        let valid_name = |s: &str| !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control);
        let icon = |s: &str| s.is_empty() || (s.starts_with("resource-icon-") && s.ends_with(".png") && s.len() <= 100 && !s.contains(['/', '\\', ':']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.'));
        if self.version != 1 || self.resources.len() > 32 || self.buildings.len() > 64 || self.scenarios.len() > 1024 || self.maps.len() > 256 || self.card_costs.len() > 16384 { return Err(bad("规则版本或条目数量无效")); }
        let ids: BTreeSet<_> = self.resources.iter().map(|r| r.id.as_str()).collect();
        if ids.len() != self.resources.len() || self.resources.iter().any(|r| !valid_id(&r.id) || ["money", "industry", "tech"].contains(&r.id.as_str()) || !valid_name(&r.name) || !icon(&r.icon)) { return Err(bad("资源编号重复、名称或图标路径无效")); }
        let amounts = |v: &[ResourceAmount], builtin: bool| -> bool {
            v.len() <= 35 && v.iter().map(|a| &a.resource).collect::<BTreeSet<_>>().len() == v.len()
                && v.iter().all(|a| a.amount <= MAX_RESOURCE_VALUE && (ids.contains(a.resource.as_str()) || (builtin && ["money", "industry", "tech"].contains(&a.resource.as_str()))))
        };
        if self.construction_rules.len() > 2 || self.construction_rules.iter().map(|rule| &rule.id).collect::<BTreeSet<_>>().len() != self.construction_rules.len() { return Err(bad("城市／工业等级规则重复或数量无效")); }
        for rule in &self.construction_rules {
            let count = match rule.id.as_str() { "city" => 4, "industry" => 3, _ => return Err(bad("建筑等级规则仅支持城市和工业")) };
            if !(count..=10).contains(&rule.levels.len()) { return Err(bad("城市应有 4–10 级、工业应有 3–10 级配置")); }
            let mut previous = 0;
            for (index, level) in rule.levels.iter().enumerate() {
                let income = level.income.unwrap_or((index as u32 + 1) * 5);
                if income < previous || income > MAX_RESOURCE_VALUE || level.money.is_some_and(|v| v > MAX_RESOURCE_VALUE) || level.industry.is_some_and(|v| v > MAX_RESOURCE_VALUE) || !amounts(&level.costs, false) { return Err(bad("城市／工业升级收益必须不递减，收益与费用不能超过 999999")); }
                previous = income;
            }
        }
        let building_ids: BTreeSet<_> = self.buildings.iter().map(|b| b.id.as_str()).collect();
        if building_ids.len() != self.buildings.len() || self.buildings.iter().map(|b| b.card_id).collect::<BTreeSet<_>>().len() != self.buildings.len() { return Err(bad("建筑编号或建筑卡编号重复")); }
        for b in &self.buildings {
            if b.intro.as_ref().is_some_and(|s| s.len() > 4096 || s.chars().any(|c| c.is_control() && c != '\n' && c != '\t'))
                || b.round.is_some_and(|v| v > 9999) || b.tech.is_some_and(|v| !(1..=5).contains(&v)) || b.max_times.is_some_and(|v| v > 9999)
                || b.card_image.as_ref().is_some_and(|s| !icon(s)) { return Err(bad("建筑卡说明、冷却、科技、次数或卡面图片无效")); }
            if !valid_id(&b.id) || !valid_name(&b.name) || !icon(&b.icon) || !ids.contains(b.resource.as_str()) || !(32..=127).contains(&b.card_id) || b.levels.is_empty() || b.levels.len() > 20 { return Err(bad("建筑定义无效（卡编号 32–127，等级 1–20）")); }
            let mut previous = 0;
            for level in &b.levels {
                if level.income < previous || level.income > MAX_RESOURCE_VALUE || level.money > MAX_RESOURCE_VALUE || level.industry > MAX_RESOURCE_VALUE || !amounts(&level.costs, false) || level.icon.as_ref().is_some_and(|value| !icon(value)) { return Err(bad("升级收益必须不递减，费用及收益必须在有效范围内，等级图标路径必须有效")); }
                previous = level.income;
            }
        }
        let yields = |areas: &[ResourceAreaYield]| -> bool { areas.len() <= 32767 && areas.iter().map(|a| a.area_id).collect::<BTreeSet<_>>().len() == areas.len() && areas.iter().all(|a| a.area_id < 32767 && amounts(&a.values, false)) };
        if self.maps.iter().map(|m| m.map_id).collect::<BTreeSet<_>>().len() != self.maps.len() || self.maps.iter().any(|m| m.map_id == 0 || !yields(&m.areas)) { return Err(bad("地图收益编号或资源引用无效")); }
        if self.scenarios.iter().map(|s| s.file.as_str()).collect::<BTreeSet<_>>().len() != self.scenarios.len() { return Err(bad("剧本规则重复")); }
        for s in &self.scenarios {
            if let Some(llm) = &s.llm {
                if llm.narrative_chars.is_some_and(|value| !(50..=2000).contains(&value)) {
                    return Err(bad("每国每回合目标字数须为 50–2000 的整数"));
                }
                let prompt = |text: &str, limit: usize| text.chars().count() <= limit
                    && !text.chars().any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t');
                if !prompt(&llm.background, 2048) || !prompt(&llm.persona, 256)
                    || llm.countries.len() > 1024
                    || llm.countries.iter().map(|c| &c.country).collect::<BTreeSet<_>>().len() != llm.countries.len()
                    || llm.countries.iter().any(|c| c.country.is_empty() || c.country.len() > 64
                        || c.country.chars().any(char::is_control) || !prompt(&c.background, 1024) || !prompt(&c.persona, 256)
                        || c.portrait.len() > 128 || c.portrait.contains(['/', '\\', ':']) || c.portrait.chars().any(char::is_control)
                        || c.commander_name.chars().count() > 32 || c.commander_name.chars().any(char::is_control)) {
                    return Err(bad("大模型剧本背景、人物或国家配置无效"));
                }
            }
            if s.file.is_empty() || s.file.len() > 128 || !s.file.ends_with(".xml") || s.file.contains(['/', '\\', ':']) || s.file.chars().any(char::is_control) || s.map_id == 0 || !yields(&s.yields) { return Err(bad("剧本文件或资源收益无效")); }
            let enabled: BTreeSet<_> = s.enabled_resources.iter().map(String::as_str).collect();
            if enabled.len() != s.enabled_resources.len() || enabled.iter().any(|id| !ids.contains(id)) { return Err(bad("剧本启用资源重复或不存在")); }
            if s.stocks.iter().map(|c| &c.country).collect::<BTreeSet<_>>().len() != s.stocks.len() || s.stocks.iter().any(|c| c.country.is_empty() || c.country.len() > 64 || !amounts(&c.values, false)) { return Err(bad("国家初始资源无效")); }
            if s.buildings.len() > 32767 * 64 || s.buildings.iter().map(|b| (b.area_id, &b.building)).collect::<BTreeSet<_>>().len() != s.buildings.len() { return Err(bad("初始建筑重复或超过上限")); }
            for state in &s.buildings {
                if state.area_id >= 32767 || !self.buildings.iter().any(|b| b.id == state.building && state.level > 0 && state.level as usize <= b.levels.len()) { return Err(bad("初始建筑等级或资源定义无效")); }
            }
            if s.great_victory.is_some() && s.victory.is_none() { return Err(bad("重大胜利组合需要同时设置普通胜利组合")); }
            for group in [&s.victory, &s.great_victory].into_iter().flatten() {
                if group.conditions.is_empty() || group.conditions.len() > 32 || group.turn_limit > 100000 || group.conditions.iter().map(|c| &c.id).collect::<BTreeSet<_>>().len() != group.conditions.len() { return Err(bad("胜利组合必须有 1–32 个不同条件，回合上限为 100000，0 表示不限")); }
                if group.display_text.as_ref().is_some_and(|s| s.chars().count() > 256 || s.chars().any(|c| c.is_control() && c != '\n')) { return Err(bad("胜利显示文案最多 256 字，不能包含控制字符")); }
                let mut completable = group.turn_mode == Some(ObjectiveTurnMode::Minimum) && group.turn_limit > 0;
                for c in &group.conditions {
                    if !valid_id(&c.id) || c.turn_limit > 100000 { return Err(bad("胜利条件编号或回合无效")); }
                    completable |= c.kind != ObjectiveKind::HoldAreas || c.turn_limit > 0;
                    if matches!(c.kind, ObjectiveKind::OccupyAreas | ObjectiveKind::HoldAreas) && (c.scope == ObjectiveAreaScope::Specified && c.area_ids.is_empty() || c.area_ids.len() > 32767 || c.area_ids.iter().any(|id| *id >= 32767) || c.area_ids.iter().collect::<BTreeSet<_>>().len() != c.area_ids.len()) { return Err(bad("指定地块不能为空、重复或越界")); }
                    if c.kind == ObjectiveKind::Resources && (c.resources.is_empty() || !amounts(&c.resources, true) || c.resources.iter().any(|a| !["money", "industry", "tech"].contains(&a.resource.as_str()) && !enabled.contains(a.resource.as_str()))) { return Err(bad("资源胜利条件必须引用已启用资源或金钱／工业／科技")); }
                    if c.army_ids.len() > 32767 || c.army_ids.iter().collect::<BTreeSet<_>>().len() != c.army_ids.len() || c.army_ids.iter().any(|id| !crate::valid_army_instance_identity(id)) { return Err(bad("指定部队列表包含无效、重复身份或超过数量上限")); }
                    if c.kind == ObjectiveKind::DefeatArmy && (c.target_army_ids().next().is_none() || c.target_army_ids().any(|id| !crate::valid_army_instance_identity(id)) || (!c.army_ids.is_empty() && !c.army.is_empty() && !c.army_ids.contains(&c.army))) { return Err(bad("指定部队不能为空、身份无效或与兼容目标不一致")); }
                }
                if !completable { return Err(bad("不限回合的守点是持续约束，需搭配至少一个可完成的目标")); }
            }
        }
        if self.card_costs.iter().map(|c| (&c.country, c.card_id)).collect::<BTreeSet<_>>().len() != self.card_costs.len() || self.card_costs.iter().any(|c| c.country.is_empty() || c.country.len() > 64 || c.card_id > 127 || !amounts(&c.costs, false) || self.buildings.iter().any(|b| b.card_id == c.card_id)) { return Err(bad("卡牌资源费用重复、无效或与建筑逐级费用冲突")); }
        let l = &self.layout;
        let display_ids = ["stock", "income", "roundIncome", "cardStock", "cardCosts", "cardTitle", "cardBody"];
        if self.resource_displays.len() > display_ids.len()
            || self.resource_displays.iter().map(|d| &d.id).collect::<BTreeSet<_>>().len() != self.resource_displays.len()
            || self.resource_displays.iter().any(|d| !display_ids.contains(&d.id.as_str())
                || d.x > 1100 || d.y > 700 || !(16..=1100).contains(&d.width) || !(8..=700).contains(&d.height)
                || !(6..=48).contains(&d.font_size) || !(6..=48).contains(&d.icon_size) || d.gap > 32 || d.columns > 16
                || d.row_height.is_some_and(|height| height != 0 && !(8..=700).contains(&height))
                || d.number_align.as_deref().is_some_and(|align| !matches!(align, "left" | "right"))) {
            return Err(bad("资源显示布局重复或尺寸、字号超出范围"));
        }
        if l.x < 0 || l.y < 0 || l.x > 1100 || l.y > 600 || !(160..=1100).contains(&l.width) || !(24..=80).contains(&l.row_height) || !(16..=48).contains(&l.icon_size) || l.icon_size > l.row_height || !(1..=4).contains(&l.columns) { return Err(bad("资源面板布局超出有效范围")); }
        Ok(())
    }
}
