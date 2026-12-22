use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub type EventAttributes = BTreeMap<String, String>;





#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventTriggerRules {
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub round: Option<i32>,
    #[serde(default)]
    pub rounds: Option<Vec<u32>>,
    #[serde(default)]
    pub chance: Option<u8>,
    #[serde(default)]
    pub period: Option<u32>,
    #[serde(default)]
    pub random_start: Option<i32>,
    #[serde(default)]
    pub random_end: Option<i32>,
    #[serde(default)]
    pub sustain_turns: Option<u16>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub phase: Option<String>,
    #[serde(default)]
    pub area: Option<i32>,
    #[serde(default)]
    pub source_country: Option<String>,
    #[serde(default)]
    pub target_country: Option<String>,
    #[serde(default)]
    pub event_id: Option<String>,
    #[serde(default)]
    pub choice_id: Option<String>,
    #[serde(default)]
    pub army: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum EventAssetKind {
    EventImage,
    MediaImage,
    MediaAudio,
    PopupLayout,
    PopupImage,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventAssetSummary {
    pub relative_path: String,
    pub kind: EventAssetKind,
    pub size_bytes: u64,
    pub sha256: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventAssetInventoryUpdate {
    pub import_id: String,
    pub assets: Vec<EventAssetSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventPopupLayout {
    pub version: u8,
    pub migrated_from: Option<u8>,
    pub width: u16,
    pub height: u16,
    pub id: String,
    pub name: String,
    pub background: String,
    pub element_assets: EventPopupElementAssets,
    pub layouts: EventPopupLayouts,
    pub choice_style: EventPopupChoiceStyle,
    pub confirm_style: EventPopupConfirmStyle,
    pub styles: Vec<EventPopupStyle>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupElementAssets {
    pub image: String,
    pub title: String,
    pub body: String,
    pub effect: String,
    pub choices: String,
    pub confirm: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupStyle {
    pub id: String,
    pub name: String,
    pub background: String,
    pub element_assets: EventPopupElementAssets,
    pub layouts: EventPopupLayouts,
    pub choice_style: EventPopupChoiceStyle,
    pub confirm_style: EventPopupConfirmStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupLayouts {
    pub with_image: EventPopupModeLayout,
    pub without_image: EventPopupModeLayout,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupModeLayout {
    pub image: EventPopupRegion,
    pub title: EventPopupRegion,
    pub body: EventPopupRegion,
    pub effect: EventPopupRegion,
    pub choices: EventPopupRegion,
    pub confirm: EventPopupRegion,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupRegion {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub font_size: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupChoiceStyle {
    pub fill_mode: EventPopupChoiceFillMode,
    pub asset: String,
    pub background: String,
    pub selected_background: String,
    pub border: String,
    pub selected_border: String,
    pub text: String,
    pub selected_text: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EventPopupChoiceFillMode {
    Color,
    Image,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EventPopupConfirmMode {
    Original,
    Custom,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupConfirmStyle {
    pub mode: EventPopupConfirmMode,
    pub asset: String,
    pub background: String,
    pub pressed_background: String,
    pub border: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventPopupLayoutUpdate {
    pub import_id: String,
    pub layout: Option<CanonicalEventPopupLayout>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalScenarioEvents {
    pub file_name: String,
    pub scenarios: Vec<CanonicalEventScenario>,
}

impl CanonicalScenarioEvents {
    pub fn event_count(&self) -> usize {
        self.scenarios
            .iter()
            .map(|scenario| scenario.events.len())
            .sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventScenario {
    pub source_index: u32,
    pub attributes: EventAttributes,
    pub events: Vec<CanonicalEventDefinition>,
    pub extensions_present: bool,
}

impl CanonicalEventScenario {
    pub fn display_key(&self) -> String {
        for name in ["key", "id", "file", "name"] {
            if let Some(value) = self.attributes.get(name).filter(|value| !value.is_empty()) {
                return value.clone();
            }
        }
        match (self.attributes.get("series"), self.attributes.get("level")) {
            (Some(series), Some(level)) if !series.is_empty() && !level.is_empty() => {
                format!("{series}{level}")
            }
            _ => format!("场景绑定 {}", self.source_index + 1),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventDefinition {
    pub source_index: Option<u32>,
    pub attributes: EventAttributes,
    pub trigger_attributes: EventAttributes,
    pub notice: CanonicalEventNotice,
    pub conditions_attributes: EventAttributes,
    pub conditions: Vec<CanonicalEventCondition>,
    pub actions_attributes: EventAttributes,
    pub actions: Vec<CanonicalEventAction>,
    pub choices_attributes: EventAttributes,
    pub choices: Vec<CanonicalEventChoice>,
    pub extension_locked: bool,
}

impl CanonicalEventDefinition {
    pub fn id(&self) -> &str {
        self.attributes.get("id").map(String::as_str).unwrap_or("")
    }

    pub fn prerequisite_id(&self) -> &str {
        self.attributes
            .get("prerequisite")
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                self.attributes
                    .get("prerequisiteId")
                    .filter(|value| !value.trim().is_empty())
            })
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn decision_enabled(&self) -> bool {
        match self
            .choices_attributes
            .get("enabled")
            .and_then(|value| parse_event_feature_flag(value))
        {
            Some(enabled) => enabled,
            None => matches!(
                self.attributes.get("type").map(String::as_str),
                Some("decision" | "choice")
            ),
        }
    }

    pub fn uses_opening_trigger(&self) -> bool {
        if let Some(mode) = self
            .trigger_attributes
            .get("mode")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            return mode == "opening";
        }
        let round = self.effective_trigger_attribute("round").trim();
        let rounds = event_round_values(self.effective_trigger_attribute("rounds"));
        let has_opening_round = round == "0" || rounds.contains(&"0");
        let has_other_round = (!round.is_empty() && round != "-1" && round != "0")
            || rounds.iter().any(|value| *value != "0");
        let has_period = active_event_schedule_value(
            self.effective_trigger_attribute("period"),
            "0",
        );
        let has_random_range = active_event_schedule_value(
            self.effective_trigger_attribute("randomStart"),
            "-1",
        ) || active_event_schedule_value(
            self.effective_trigger_attribute("randomEnd"),
            "-1",
        );

        if has_opening_round {
            return !has_other_round && !has_period && !has_random_range;
        }
        let has_explicit_schedule =
            has_other_round || !rounds.is_empty() || has_period || has_random_range;
        !has_explicit_schedule
            && self.attributes.get("type").map(String::as_str) == Some("opening")
    }

    pub fn has_trigger_rule(&self) -> bool {
        !self.prerequisite_id().is_empty()
            || !self.conditions.is_empty()
            || active_event_schedule_value(
                self.effective_trigger_attribute("round"),
                "-1",
            )
            || !event_round_values(self.effective_trigger_attribute("rounds")).is_empty()
            || active_event_schedule_value(
                self.effective_trigger_attribute("period"),
                "0",
            )
            || active_event_schedule_value(
                self.effective_trigger_attribute("randomStart"),
                "-1",
            )
            || active_event_schedule_value(
                self.effective_trigger_attribute("randomEnd"),
                "-1",
            )
            || !self.effective_trigger_attribute("country").trim().is_empty()
            || !self.effective_trigger_attribute("phase").trim().is_empty()
    }

    pub fn routed_type(&self) -> &'static str {
        if self.decision_enabled() {
            "decision"
        } else if !self.prerequisite_id().is_empty() {
            "chain"
        } else if self.uses_opening_trigger() {
            "opening"
        } else {
            "condition"
        }
    }

    pub fn normalize_routing(&mut self) {
        let has_prerequisite = !self.prerequisite_id().is_empty();
        if has_prerequisite && self.uses_opening_trigger() {
            self.attributes.remove("round");
            self.attributes.remove("rounds");
            self.trigger_attributes.remove("round");
            self.trigger_attributes.remove("rounds");
            self.trigger_attributes
                .insert("mode".into(), "conditions".into());
        }
        if !has_prerequisite {
            self.attributes.insert("delay".into(), "0".into());
            if !self.has_trigger_rule() {
                self.trigger_attributes
                    .insert("mode".into(), "opening".into());
                self.trigger_attributes.insert("round".into(), "0".into());
            }
        }
        if !has_prerequisite {
            self.attributes.remove("branchMode");
            self.attributes.remove("weight");
        } else if self.attributes.get("branchMode").map(String::as_str) != Some("weighted") {
            self.attributes.remove("weight");
        }
        match self.attributes.get("failurePolicy").map(String::as_str).unwrap_or("wait") {
            "fallback" => {
                self.attributes.remove("failureTimeout");
            }
            "wait" => {
                self.attributes.remove("fallbackEventId");
            }
            _ => {
                self.attributes.remove("fallbackEventId");
                self.attributes.remove("failureTimeout");
            }
        }
        let routed_type = self.routed_type();
        self.attributes.insert("type".into(), routed_type.into());
        if routed_type != "condition" {
            self.attributes.insert("once".into(), "1".into());
            self.attributes.insert("cooldown".into(), "0".into());
        }
    }

    fn effective_trigger_attribute(&self, name: &str) -> &str {
        self.trigger_attributes
            .get(name)
            .or_else(|| self.attributes.get(name))
            .map(String::as_str)
            .unwrap_or("")
    }
}

fn parse_event_feature_flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

fn event_round_values(value: &str) -> Vec<&str> {
    value
        .split(|character: char| {
            character.is_whitespace() || matches!(character, ',' | ';' | '，' | '；')
        })
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

fn active_event_schedule_value(value: &str, disabled_value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value != disabled_value
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventNotice {
    pub attributes: EventAttributes,
    pub images_attributes: EventAttributes,
    pub images: Vec<CanonicalEventImage>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventImage {
    pub attributes: EventAttributes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventCondition {
    pub attributes: EventAttributes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventAction {
    pub attributes: EventAttributes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalEventChoice {
    pub attributes: EventAttributes,
    pub actions_attributes: EventAttributes,
    pub actions: Vec<CanonicalEventAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventScenarioState {
    pub attributes: EventAttributes,
    pub events: Vec<CanonicalEventDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventDocumentUpdate {
    pub import_id: String,
    pub document: CanonicalScenarioEvents,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventTriggerUpdate {
    pub import_id: String,
    pub scenario_index: u32,
    pub event_index: u32,
    pub rules: CanonicalEventTriggerRules,
}
