use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use domain::{
    CanonicalEventAction, CanonicalEventChoice, CanonicalEventCondition, CanonicalEventDefinition,
    CanonicalEventImage, CanonicalEventNotice, CanonicalEventPopupLayout, CanonicalEventScenario,
    CanonicalEventTriggerRules, CanonicalScenarioEvents, CommandError, EventAssetKind,
    EventAssetSummary, EventAttributes, EventScenarioState,
};
use quick_xml::{
    events::{BytesCData, BytesDecl, BytesEnd, BytesPI, BytesStart, BytesText, Event},
    Reader, Writer,
};
use sha2::{Digest, Sha256};

use crate::{inspect_scenario_event_assets, load_event_popup_layout};

pub const SCENARIO_EVENTS_FILE_NAME: &str = "scenario_events.xml";

const MAX_EVENT_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_EVENT_XML_ELEMENTS: usize = 100_000;
const MAX_EVENT_XML_DEPTH: usize = 64;
const MAX_EVENTS_PER_SCENARIO: usize = 1_024;
const MAX_EVENT_LIST_ITEMS: usize = 512;
const MAX_ATTRIBUTES: usize = 128;
const MAX_ATTRIBUTE_VALUE_BYTES: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioEventsXmlContract {
    pub file_name: String,
    pub sha256: String,
    pub assets: Vec<EventAssetSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioEventsXmlInspection {
    pub contract: ScenarioEventsXmlContract,
    pub document: CanonicalScenarioEvents,
    pub popup_layout: Option<CanonicalEventPopupLayout>,
    pub root_extensions_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioEventsXmlStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

pub fn scenario_events_source_fingerprint(contract: &ScenarioEventsXmlContract) -> String {
    let mut hasher = Sha256::new();
    update_event_source_fingerprint(&mut hasher, b"scenario-events-source/v1");
    update_event_source_fingerprint(&mut hasher, contract.file_name.as_bytes());
    update_event_source_fingerprint(&mut hasher, contract.sha256.as_bytes());
    let mut assets = contract.assets.iter().collect::<Vec<_>>();
    assets.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    for asset in assets {
        update_event_source_fingerprint(&mut hasher, asset.relative_path.as_bytes());
        let kind = match asset.kind {
            EventAssetKind::EventImage => b"event-image".as_slice(),
            EventAssetKind::MediaImage => b"media-image".as_slice(),
            EventAssetKind::MediaAudio => b"media-audio".as_slice(),
            EventAssetKind::PopupLayout => b"popup-layout".as_slice(),
            EventAssetKind::PopupImage => b"popup-image".as_slice(),
        };
        update_event_source_fingerprint(&mut hasher, kind);
        update_event_source_fingerprint(&mut hasher, &asset.size_bytes.to_le_bytes());
        update_event_source_fingerprint(&mut hasher, asset.sha256.as_bytes());
        update_event_source_fingerprint(
            &mut hasher,
            &asset.width.unwrap_or_default().to_le_bytes(),
        );
        update_event_source_fingerprint(
            &mut hasher,
            &asset.height.unwrap_or_default().to_le_bytes(),
        );
    }
    format!("{:x}", hasher.finalize())
}

fn update_event_source_fingerprint(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

pub fn is_scenario_events_xml_file_name(value: &str) -> bool {
    value == SCENARIO_EVENTS_FILE_NAME
}

pub fn inspect_scenario_events_xml(
    path: &Path,
) -> Result<ScenarioEventsXmlInspection, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取事件 XML：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("事件 XML 必须是普通文件"));
    }
    if metadata.len() > MAX_EVENT_XML_BYTES {
        return Err(invalid("事件 XML 超过 16 MiB 安全上限"));
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| is_scenario_events_xml_file_name(name))
        .ok_or_else(|| invalid("事件主文件必须精确命名为 scenario_events.xml"))?
        .to_owned();
    let bytes = fs::read(path).map_err(|error| invalid(format!("无法读取事件 XML：{error}")))?;
    let (document, root_extensions_present) =
        parse_scenario_events_xml_with_root_extensions(&bytes)?;
    let asset_root = path
        .parent()
        .ok_or_else(|| invalid("事件 XML 缺少资产根目录"))?;
    let assets = inspect_scenario_event_assets(asset_root)?;
    let popup_layout = load_event_popup_layout(asset_root)?;
    Ok(ScenarioEventsXmlInspection {
        contract: ScenarioEventsXmlContract {
            file_name,
            sha256: sha256_hex(&bytes),
            assets,
        },
        document,
        popup_layout,
        root_extensions_present,
    })
}

pub fn load_scenario_events_xml_working_copy(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
) -> Result<CanonicalScenarioEvents, CommandError> {
    inspect_scenario_events_xml(&root.join(&contract.file_name))
        .map(|inspection| inspection.document)
}

pub fn load_verified_scenario_events_xml_working_copy(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
) -> Result<CanonicalScenarioEvents, CommandError> {
    load_verified_scenario_events_xml_inspection(root, contract)
        .map(|inspection| inspection.document)
}

pub fn load_verified_scenario_events_xml_inspection(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
) -> Result<ScenarioEventsXmlInspection, CommandError> {
    let inspection = inspect_scenario_events_xml(&root.join(&contract.file_name))?;
    if &inspection.contract != contract {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "事件 XML 工作副本的文件身份或 SHA-256 已改变",
            false,
        ));
    }
    Ok(inspection)
}



pub fn parse_event_trigger_rules(
    event_attributes: &EventAttributes,
    trigger_attributes: &EventAttributes,
) -> Result<CanonicalEventTriggerRules, CommandError> {
    let round = parse_optional_i32(effective_attribute(
        event_attributes,
        trigger_attributes,
        "round",
    ), "round")?;
    if round.is_some_and(|value| value < -1) {
        return Err(invalid_trigger("round 必须是 -1 或非负整数"));
    }
    let rounds = parse_optional_rounds(effective_attribute(
        event_attributes,
        trigger_attributes,
        "rounds",
    ), "rounds")?;
    let chance = parse_optional_u8(
        effective_attribute(event_attributes, trigger_attributes, "chance"),
        "chance",
        1,
        100,
    )?;
    let period = parse_optional_u32(
        effective_attribute(event_attributes, trigger_attributes, "period"),
        "period",
    )?;
    if period.is_some_and(|value| value > i32::MAX as u32) {
        return Err(invalid_trigger("period 超出 WC2 有符号整数范围"));
    }
    let random_start = parse_optional_i32(effective_attribute(
        event_attributes,
        trigger_attributes,
        "randomStart",
    ), "randomStart")?;
    let random_end = parse_optional_i32(effective_attribute(
        event_attributes,
        trigger_attributes,
        "randomEnd",
    ), "randomEnd")?;
    for (name, value) in [("randomStart", random_start), ("randomEnd", random_end)] {
        if value.is_some_and(|value| value < -1) {
            return Err(invalid_trigger(format!(
                "{name} 必须是 -1 或非负整数"
            )));
        }
    }
    match (random_start, random_end) {
        (Some(start), Some(end)) => {
            if start >= 0 && end >= 0 && end < start {
                return Err(invalid_trigger("randomEnd 不能小于 randomStart"));
            }
            if (start == -1) != (end == -1) {
                return Err(invalid_trigger(
                    "randomStart 与 randomEnd 必须同时启用或同时设为 -1",
                ));
            }
        }
        (Some(_), None) | (None, Some(_)) => {
            return Err(invalid_trigger("randomStart 与 randomEnd 必须同时声明"));
        }
        (None, None) => {}
    }
    let sustain_turns = parse_optional_u16(
        trigger_attributes.get("sustainTurns"),
        "sustainTurns",
        1,
        999,
    )?;
    let country = trigger_attributes
        .get("country")
        .cloned()
        .filter(|value| !value.is_empty());
    if country
        .as_deref()
        .is_some_and(|value| {
            value.trim() != value || value.len() > 15 || value.chars().any(char::is_control)
        })
    {
        return Err(invalid_trigger("country 超出长度或包含控制字符"));
    }
    let phase = trigger_attributes.get("phase").cloned().filter(|value| !value.is_empty());
    let mode = trigger_attributes
        .get("mode")
        .cloned()
        .filter(|value| !value.is_empty())
        .or_else(|| Some(infer_trigger_mode(round, rounds.as_deref(), period, random_start, random_end, phase.as_deref()).into()));
    let area = parse_optional_i32(
        trigger_attributes.get("area").map(String::as_str),
        "area",
    )?;
    let source_country = optional_trigger_text(trigger_attributes, "sourceCountry", 15)?;
    let target_country = optional_trigger_text(trigger_attributes, "targetCountry", 15)?;
    let event_id = optional_trigger_text(trigger_attributes, "eventId", 63)?;
    let choice_id = optional_trigger_text(trigger_attributes, "choiceId", 63)?;
    let army = optional_trigger_text(trigger_attributes, "army", 63)?;
    Ok(CanonicalEventTriggerRules {
        mode,
        round,
        rounds,
        chance,
        period,
        random_start,
        random_end,
        sustain_turns,
        country,
        phase,
        area,
        source_country,
        target_country,
        event_id,
        choice_id,
        army,
    })
}

fn infer_trigger_mode(
    round: Option<i32>,
    rounds: Option<&[u32]>,
    period: Option<u32>,
    random_start: Option<i32>,
    random_end: Option<i32>,
    phase: Option<&str>,
) -> &'static str {
    if phase.is_some() {
        return "lifecycle";
    }
    if random_start.is_some_and(|value| value >= 0)
        || random_end.is_some_and(|value| value >= 0)
    {
        return "random";
    }
    if period.is_some_and(|value| value > 0) {
        return "periodic";
    }
    if rounds.is_some_and(|values| !values.is_empty()) {
        return if rounds.is_some_and(|values| values == [0]) {
            "opening"
        } else {
            "rounds"
        };
    }
    match round {
        Some(0) => "opening",
        Some(value) if value > 0 => "exact",
        _ => "conditions",
    }
}

fn optional_trigger_text(
    attributes: &EventAttributes,
    name: &str,
    maximum_bytes: usize,
) -> Result<Option<String>, CommandError> {
    let value = attributes.get(name).cloned().filter(|value| !value.is_empty());
    if value
        .as_deref()
        .is_some_and(|value| {
            value.trim() != value
                || value.len() > maximum_bytes
                || value.chars().any(char::is_control)
        })
    {
        return Err(invalid_trigger(format!("{name} 超出长度或包含控制字符")));
    }
    Ok(value)
}





pub fn encode_event_trigger_state(
    event_attributes: &EventAttributes,
    trigger_attributes: &EventAttributes,
    rules: &CanonicalEventTriggerRules,
) -> Result<EventAttributes, CommandError> {
    let _before = parse_event_trigger_rules(event_attributes, trigger_attributes)?;
    validate_event_trigger_rules(rules)?;
    let mut next = trigger_attributes.clone();
    for name in TRIGGER_ATTRIBUTE_NAMES {
        next.remove(*name);
    }
    insert_optional(&mut next, "mode", rules.mode.as_deref());
    insert_optional_number(&mut next, "round", rules.round);
    if let Some(rounds) = &rules.rounds {
        next.insert(
            "rounds".into(),
            rounds.iter().map(u32::to_string).collect::<Vec<_>>().join(","),
        );
    }
    insert_optional_number(&mut next, "chance", rules.chance.map(i32::from));
    insert_optional_number(
        &mut next,
        "period",
        rules.period.and_then(|value| i32::try_from(value).ok()),
    );
    insert_optional_number(&mut next, "randomStart", rules.random_start);
    insert_optional_number(&mut next, "randomEnd", rules.random_end);
    insert_optional_number(
        &mut next,
        "sustainTurns",
        rules.sustain_turns.map(i32::from),
    );
    insert_optional(&mut next, "country", rules.country.as_deref());
    insert_optional(&mut next, "phase", rules.phase.as_deref());
    insert_optional_number(&mut next, "area", rules.area);
    insert_optional(&mut next, "sourceCountry", rules.source_country.as_deref());
    insert_optional(&mut next, "targetCountry", rules.target_country.as_deref());
    insert_optional(&mut next, "eventId", rules.event_id.as_deref());
    insert_optional(&mut next, "choiceId", rules.choice_id.as_deref());
    insert_optional(&mut next, "army", rules.army.as_deref());
    validate_attributes(&next, "trigger")?;
    Ok(next)
}

const TRIGGER_ATTRIBUTE_NAMES: &[&str] = &[
    "mode", "round", "rounds", "chance", "period", "randomStart", "randomEnd",
    "sustainTurns", "country", "phase", "area", "sourceCountry", "targetCountry",
    "eventId", "choiceId", "army",
];

fn insert_optional(attributes: &mut EventAttributes, name: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        attributes.insert(name.into(), value.into());
    }
}

fn insert_optional_number(attributes: &mut EventAttributes, name: &str, value: Option<i32>) {
    if let Some(value) = value {
        attributes.insert(name.into(), value.to_string());
    }
}

pub fn validate_event_trigger_rules(
    rules: &CanonicalEventTriggerRules,
) -> Result<(), CommandError> {
    const MODES: &[&str] = &[
        "opening", "exact", "rounds", "periodic", "random", "conditions", "lifecycle",
    ];
    const PHASES: &[&str] = &[
        "roundStart", "countryTurnStart", "countryTurnEnd", "territoryChanged",
        "countryDefeated", "unitSpawned", "unitRemoved", "combatResolved",
        "constructionChanged", "eventResolved",
    ];
    if rules.mode.as_deref().is_none_or(|mode| !MODES.contains(&mode)) {
        return Err(invalid_trigger("mode 不是受支持的互斥触发模式"));
    }
    if rules.mode.as_deref() == Some("lifecycle")
        && rules.phase.as_deref().is_none_or(|phase| !PHASES.contains(&phase))
    {
        return Err(invalid_trigger("生命周期触发必须选择受支持的 phase"));
    }
    if rules.mode.as_deref() != Some("lifecycle") && rules.phase.is_some() {
        return Err(invalid_trigger("只有 lifecycle 模式可以设置 phase"));
    }
    if rules.round.is_some_and(|value| value < -1) {
        return Err(invalid_trigger("round 必须是 -1 或非负整数"));
    }
    if rules
        .rounds
        .as_ref()
        .is_some_and(|values| values.iter().any(|value| *value > i32::MAX as u32))
    {
        return Err(invalid_trigger("rounds 包含超出运行时整数范围的回合"));
    }
    if rules.rounds.as_ref().is_some_and(|values| values.len() > 1024) {
        return Err(invalid_trigger("rounds 最多包含 1024 个回合"));
    }
    if rules
        .rounds
        .as_ref()
        .is_some_and(|values| values.windows(2).any(|window| window[0] >= window[1]))
    {
        return Err(invalid_trigger("rounds 必须严格递增且不能重复"));
    }
    if rules.chance.is_some_and(|value| !(1..=100).contains(&value)) {
        return Err(invalid_trigger("chance 必须是 1 到 100 的整数"));
    }
    if rules.period.is_some_and(|value| value > i32::MAX as u32) {
        return Err(invalid_trigger("period 超出 WC2 有符号整数范围"));
    }
    if rules
        .sustain_turns
        .is_some_and(|value| !(1..=999).contains(&value))
    {
        return Err(invalid_trigger(
            "sustainTurns 必须是 1 到 999 的整数",
        ));
    }
    for (name, value) in [
        ("randomStart", rules.random_start),
        ("randomEnd", rules.random_end),
    ] {
        if value.is_some_and(|value| value < -1) {
            return Err(invalid_trigger(format!(
                "{name} 必须是 -1 或非负整数"
            )));
        }
    }
    match (rules.random_start, rules.random_end) {
        (Some(start), Some(end)) => {
            if start >= 0 && end >= 0 && end < start {
                return Err(invalid_trigger("randomEnd 不能小于 randomStart"));
            }
            if (start == -1) != (end == -1) {
                return Err(invalid_trigger(
                    "randomStart 与 randomEnd 必须同时启用或同时设为 -1",
                ));
            }
        }
        (Some(_), None) | (None, Some(_)) => {
            return Err(invalid_trigger("randomStart 与 randomEnd 必须同时声明"));
        }
        (None, None) => {}
    }
    if rules
        .country
        .as_deref()
        .is_some_and(|value| {
            value.is_empty()
                || value.trim() != value
                || value.len() > 15
                || value.chars().any(char::is_control)
        })
    {
        return Err(invalid_trigger("country 必须是非空且不含控制字符的 ID"));
    }
    if rules.area.is_some_and(|value| value < 0) {
        return Err(invalid_trigger("area 必须是非负地块编号"));
    }
    for (name, value, maximum_bytes) in [
        ("sourceCountry", rules.source_country.as_deref(), 15),
        ("targetCountry", rules.target_country.as_deref(), 15),
        ("eventId", rules.event_id.as_deref(), 63),
        ("choiceId", rules.choice_id.as_deref(), 63),
        ("army", rules.army.as_deref(), 63),
    ] {
        if value.is_some_and(|value| {
            value.is_empty()
                || value.trim() != value
                || value.len() > maximum_bytes
                || value.chars().any(char::is_control)
        }) {
            return Err(invalid_trigger(format!("{name} 无效")));
        }
    }
    let sustain = rules.sustain_turns.unwrap_or(1);
    if sustain > 1 && matches!(rules.mode.as_deref(), Some("opening" | "exact" | "rounds" | "random" | "lifecycle")) {
        return Err(invalid_trigger("单次或边沿触发模式不能设置大于 1 的持续满足回合"));
    }
    let active_round = rules.round.is_some_and(|value| value >= 0);
    let active_rounds = rules.rounds.as_ref().is_some_and(|values| !values.is_empty());
    let active_period = rules.period.is_some_and(|value| value > 0);
    let active_random = rules.random_start.is_some_and(|value| value >= 0)
        || rules.random_end.is_some_and(|value| value >= 0);
    let schedule_valid = match rules.mode.as_deref() {
        Some("opening") => rules.round == Some(0)
            && !active_rounds
            && !active_period
            && !active_random,
        Some("exact") => rules.round.is_some_and(|value| value > 0)
            && !active_rounds
            && !active_period
            && !active_random,
        Some("rounds") => !active_round
            && rules.rounds.as_ref().is_some_and(|values| {
                !values.is_empty() && values.iter().all(|value| *value > 0)
            })
            && !active_period
            && !active_random,
        Some("periodic") => rules.round.is_some_and(|value| value > 0)
            && rules.period.is_some_and(|value| value > 0)
            && !active_rounds
            && !active_random,
        Some("random") => !active_round
            && !active_rounds
            && !active_period
            && rules.random_start.is_some_and(|value| value > 0)
            && rules.random_end.is_some_and(|end| {
                rules.random_start.is_some_and(|start| end >= start)
            }),
        Some("conditions" | "lifecycle") => {
            !active_round && !active_rounds && !active_period && !active_random
        }
        _ => false,
    };
    if !schedule_valid {
        return Err(invalid_trigger(
            "mode 与 round、rounds、period 或随机区间字段冲突",
        ));
    }
    let has_lifecycle_filter = rules.area.is_some()
        || rules.source_country.is_some()
        || rules.target_country.is_some()
        || rules.event_id.is_some()
        || rules.choice_id.is_some()
        || rules.army.is_some();
    if rules.mode.as_deref() != Some("lifecycle") && has_lifecycle_filter {
        return Err(invalid_trigger("生命周期过滤字段只能用于 lifecycle 模式"));
    }
    if rules.mode.as_deref() == Some("lifecycle") {
        let phase = rules.phase.as_deref().unwrap_or_default();
        for (name, present) in [
            ("area", rules.area.is_some()),
            ("sourceCountry", rules.source_country.is_some()),
            ("targetCountry", rules.target_country.is_some()),
            ("eventId", rules.event_id.is_some()),
            ("choiceId", rules.choice_id.is_some()),
            ("army", rules.army.is_some()),
        ] {
            if present && !lifecycle_filter_allowed(phase, name) {
                return Err(invalid_trigger(format!(
                    "{name} 不能用于生命周期阶段 {phase}"
                )));
            }
        }
    }
    if rules.choice_id.is_some() && rules.event_id.is_none() {
        return Err(invalid_trigger("choiceId 过滤必须同时指定 eventId"));
    }
    Ok(())
}

fn lifecycle_filter_allowed(phase: &str, name: &str) -> bool {
    match phase {
        "territoryChanged" => matches!(name, "area" | "sourceCountry" | "targetCountry"),
        "countryDefeated" => name == "targetCountry",
        "unitSpawned" | "unitRemoved" => matches!(name, "area" | "targetCountry" | "army"),
        "combatResolved" => matches!(name, "area" | "sourceCountry" | "targetCountry"),
        "constructionChanged" => name == "area",
        "eventResolved" => matches!(name, "eventId" | "choiceId"),
        _ => false,
    }
}

fn effective_attribute<'a>(
    event_attributes: &'a EventAttributes,
    trigger_attributes: &'a EventAttributes,
    name: &str,
) -> Option<&'a str> {
    trigger_attributes
        .get(name)
        .or_else(|| event_attributes.get(name))
        .map(String::as_str)
}

fn parse_optional_i32(value: Option<&str>, name: &str) -> Result<Option<i32>, CommandError> {
    value
        .map(|value| {
            value.trim().parse::<i32>().map_err(|_| {
                invalid_trigger(format!("{name} 必须是有符号整数"))
            })
        })
        .transpose()
}

fn parse_optional_u32(value: Option<&str>, name: &str) -> Result<Option<u32>, CommandError> {
    value
        .map(|value| {
            value.trim().parse::<u32>().map_err(|_| {
                invalid_trigger(format!("{name} 必须是非负整数"))
            })
        })
        .transpose()
}

fn parse_optional_u8(
    value: Option<&str>,
    name: &str,
    minimum: u8,
    maximum: u8,
) -> Result<Option<u8>, CommandError> {
    let value = value
        .map(|value| {
            value.trim().parse::<u8>().map_err(|_| {
                invalid_trigger(format!("{name} 必须是整数"))
            })
        })
        .transpose()?;
    if value.is_some_and(|value| !(minimum..=maximum).contains(&value)) {
        return Err(invalid_trigger(format!(
            "{name} 必须是 {minimum} 到 {maximum} 的整数"
        )));
    }
    Ok(value)
}

fn parse_optional_u16(
    value: Option<&String>,
    name: &str,
    minimum: u16,
    maximum: u16,
) -> Result<Option<u16>, CommandError> {
    let value = value
        .map(|value| {
            value.trim().parse::<u16>().map_err(|_| {
                invalid_trigger(format!("{name} 必须是整数"))
            })
        })
        .transpose()?;
    if value.is_some_and(|value| !(minimum..=maximum).contains(&value)) {
        return Err(invalid_trigger(format!(
            "{name} 必须是 {minimum} 到 {maximum} 的整数"
        )));
    }
    Ok(value)
}

fn parse_optional_rounds(value: Option<&str>, name: &str) -> Result<Option<Vec<u32>>, CommandError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let mut values = Vec::new();
    for token in value
        .split(|character: char| character == ',' || character == ';' || character.is_whitespace())
        .filter(|token| !token.is_empty())
    {
        let number = token
            .parse::<u32>()
            .map_err(|_| invalid_trigger(format!("{name} 必须是整数列表")))?;
        values.push(number);
        if values.len() > 1024 {
            return Err(invalid_trigger(format!("{name} 最多包含 1024 个回合")));
        }
    }
    if values.windows(2).any(|window| window[0] >= window[1]) {
        return Err(invalid_trigger(format!(
            "{name} 必须严格递增且不能重复"
        )));
    }
    Ok(Some(values))
}

pub fn refresh_scenario_events_xml_contract(
    root: &Path,
    previous: &ScenarioEventsXmlContract,
) -> Result<ScenarioEventsXmlContract, CommandError> {
    inspect_scenario_events_xml(&root.join(&previous.file_name))
        .map(|inspection| inspection.contract)
}

pub fn encode_event_scenario_state(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
    scenario_index: Option<u32>,
    replacement: Option<&CanonicalEventScenario>,
) -> Result<ScenarioEventsXmlStateFile, CommandError> {
    let before_document = load_verified_scenario_events_xml_working_copy(root, contract)?;
    let path = root.join(&contract.file_name);
    let bytes = fs::read(&path).map_err(|error| invalid(format!("无法读取事件 XML：{error}")))?;
    let bytes = rewrite_event_scenario(&bytes, scenario_index, replacement)?;
    let parsed = parse_scenario_events_xml(&bytes)?;
    match (scenario_index, replacement) {
        (Some(index), Some(expected)) => {
            let actual = parsed
                .scenarios
                .get(index as usize)
                .ok_or_else(|| verification("事件 XML 写回后缺少目标场景绑定"))?;
            if !event_scenario_matches_state(actual, expected) {
                return Err(verification("事件 XML 写回结果与目标事件状态不一致"));
            }
        }
        (Some(index), None) => {
            if index as usize >= before_document.scenarios.len()
                || parsed.scenarios.len() + 1 != before_document.scenarios.len()
            {
                return Err(verification("事件场景绑定删除结果不一致"));
            }
        }
        (None, Some(expected)) => {
            let actual = parsed
                .scenarios
                .last()
                .ok_or_else(|| verification("事件 XML 写回后缺少新增场景绑定"))?;
            if !event_scenario_matches_state(actual, expected) {
                return Err(verification("新增事件场景绑定写回结果不一致"));
            }
        }
        (None, None) => return Err(invalid("新增事件场景绑定时必须提供目标状态")),
    }
    Ok(ScenarioEventsXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_migrated_event_scenarios(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
    replacements: &std::collections::BTreeMap<u32, CanonicalEventScenario>,
) -> Result<ScenarioEventsXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_events_xml_working_copy(root, contract)?;
    let mut bytes = fs::read(root.join(&contract.file_name)).map_err(|error| invalid(error.to_string()))?;
    for (&index, replacement) in replacements {
        let current = expected.scenarios.get_mut(index as usize)
            .ok_or_else(|| invalid("迁移事件的剧本绑定索引已失效"))?;
        if replacement.source_index != index { return Err(invalid("迁移事件的剧本绑定身份不一致")); }
        bytes = rewrite_event_scenario(&bytes, Some(index), Some(replacement))?;
        *current = replacement.clone();
    }
    let actual = parse_scenario_events_xml(&bytes)?;
    if actual.scenarios.len() != expected.scenarios.len()
        || !actual.scenarios.iter().zip(&expected.scenarios).all(|(a, b)| event_scenario_matches_state(a, b)) {
        return Err(verification("迁移事件回读结果不一致，原事件未修改"));
    }
    Ok(ScenarioEventsXmlStateFile { relative_path: contract.file_name.clone(), bytes })
}

pub fn encode_event_scenario_removal_batch(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
    indexes: &std::collections::BTreeSet<u32>,
) -> Result<ScenarioEventsXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_events_xml_working_copy(root, contract)?;
    if indexes.iter().any(|index| *index as usize >= expected.scenarios.len()) {
        return Err(invalid("待删除事件场景索引已失效"));
    }
    let source = fs::read(root.join(&contract.file_name))
        .map_err(|error| invalid(format!("无法读取事件 XML：{error}")))?;
    let mut document = parse_xml_document(&source)?;
    let mut index = 0u32;
    document.root_mut()?.children.retain(|node| {
        if let XmlNode::Element(element) = node {
            if element.name == "scenario" {
                let keep = !indexes.contains(&index);
                index += 1;
                return keep;
            }
        }
        true
    });
    for index in indexes.iter().rev() { expected.scenarios.remove(*index as usize); }
    for (index, scenario) in expected.scenarios.iter_mut().enumerate() { scenario.source_index = index as u32; }
    let bytes = serialize_xml_document(&document)?;
    let actual = parse_scenario_events_xml(&bytes)?;
    if actual != expected { return Err(verification("批量删除事件绑定后保留内容不一致")); }
    Ok(ScenarioEventsXmlStateFile { relative_path: contract.file_name.clone(), bytes })
}

pub fn encode_event_removal_batch(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
    indexes: &std::collections::BTreeMap<u32, std::collections::BTreeSet<u32>>,
) -> Result<ScenarioEventsXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_events_xml_working_copy(root, contract)?;
    for (scenario_index, event_indexes) in indexes {
        let scenario = expected.scenarios.get_mut(*scenario_index as usize)
            .ok_or_else(|| invalid("待删除事件的场景索引已失效"))?;
        if event_indexes.iter().any(|index| *index as usize >= scenario.events.len()) {
            return Err(invalid("待删除事件的索引已失效"));
        }
        for index in event_indexes.iter().rev() { scenario.events.remove(*index as usize); }
        for (index, event) in scenario.events.iter_mut().enumerate() { event.source_index = Some(index as u32); }
    }
    let source = fs::read(root.join(&contract.file_name)).map_err(|error| invalid(error.to_string()))?;
    let mut document = parse_xml_document(&source)?;
    let mut scenario_index = 0u32;
    for node in &mut document.root_mut()?.children {
        let XmlNode::Element(scenario) = node else { continue; };
        if scenario.name != "scenario" { continue; }
        if let Some(indexes) = indexes.get(&scenario_index) {
            let mut index = 0u32;
            scenario.children.retain(|node| {
                if node.as_element().is_some_and(|element| element.name == "event") {
                    let keep = !indexes.contains(&index);
                    index += 1;
                    keep
                } else { true }
            });
        }
        scenario_index += 1;
    }
    let bytes = serialize_xml_document(&document)?;
    if parse_scenario_events_xml(&bytes)? != expected {
        return Err(verification("删除关联事件后保留内容不一致"));
    }
    Ok(ScenarioEventsXmlStateFile { relative_path: contract.file_name.clone(), bytes })
}

pub fn encode_disabled_map_events(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
    indexes: &std::collections::BTreeMap<u32, std::collections::BTreeSet<u32>>,
) -> Result<ScenarioEventsXmlStateFile, CommandError> {
    let mut expected = load_verified_scenario_events_xml_working_copy(root, contract)?;
    for (scenario_index, event_indexes) in indexes {
        let scenario = expected.scenarios.get_mut(*scenario_index as usize)
            .ok_or_else(|| invalid("待停用事件的场景索引已失效"))?;
        for index in event_indexes {
            let event = scenario.events.get_mut(*index as usize)
                .ok_or_else(|| invalid("待停用事件的索引已失效"))?;
            event.attributes.insert("enabled".into(), "0".into());
        }
    }
    let source = fs::read(root.join(&contract.file_name))
        .map_err(|error| invalid(format!("无法读取待停用的事件：{error}")))?;
    let mut reader = Reader::from_reader(source.as_slice());
    reader.config_mut().trim_text(false);
    let mut edits = Vec::new();
    let mut depth = 0usize;
    let mut scenario_index = 0u32;
    let mut current_scenario = None;
    let mut event_index = 0u32;
    
    loop {
        let begin = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        let end = reader.buffer_position() as usize;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let start = match event { Event::Start(start) | Event::Empty(start) => start, _ => unreachable!() };
                if depth == 1 && start.name().as_ref() == b"scenario" {
                    current_scenario = Some(scenario_index);
                    scenario_index += 1;
                    event_index = 0;
                    if empty { current_scenario = None; }
                } else if depth == 2 && current_scenario.is_some() && start.name().as_ref() == b"event" {
                    if current_scenario.and_then(|index| indexes.get(&index)).is_some_and(|indexes| indexes.contains(&event_index)) {
                        let mut next = BytesStart::new("event");
                        for attribute in start.attributes().with_checks(true) {
                            let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                            if attribute.key.as_ref() != b"enabled" { next.push_attribute(attribute); }
                        }
                        next.push_attribute(("enabled", "0"));
                        let mut writer = Writer::new(Vec::new());
                        writer.write_event(if empty { Event::Empty(next) } else { Event::Start(next) })
                            .map_err(|error| invalid(error.to_string()))?;
                        edits.push((begin..end, writer.into_inner()));
                    }
                    event_index += 1;
                }
                if !empty { depth += 1; }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or_else(|| invalid("事件 XML 标签不平衡"))?;
                if depth == 1 { current_scenario = None; }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut bytes = source;
    for (range, replacement) in edits.into_iter().rev() { bytes.splice(range, replacement); }
    if parse_scenario_events_xml(&bytes)? != expected {
        return Err(verification("事件停用改变了事件内容，已拒绝写入"));
    }
    Ok(ScenarioEventsXmlStateFile { relative_path: contract.file_name.clone(), bytes })
}

pub fn encode_event_scenario_append_batch(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
    replacements: &[CanonicalEventScenario],
) -> Result<ScenarioEventsXmlStateFile, CommandError> {
    if replacements.is_empty() || replacements.len() > 128 {
        return Err(invalid("批量新增事件场景绑定数量必须在 1 到 128 之间"));
    }
    let before_document = load_verified_scenario_events_xml_working_copy(root, contract)?;
    let path = root.join(&contract.file_name);
    let bytes = fs::read(&path).map_err(|error| invalid(format!("无法读取事件 XML：{error}")))?;
    let mut document = parse_xml_document(&bytes)?;
    let root = document.root_mut()?;
    if root.name != "scenarioEvents" {
        return Err(invalid("事件 XML 必须使用 scenarioEvents 根节点"));
    }
    for replacement in replacements {
        let next = rebuild_scenario(&XmlElement::empty("scenario"), replacement)?;
        let insert_at = root
            .children
            .iter()
            .rposition(|node| !node.is_whitespace_text())
            .map_or(0, |index| index + 1);
        root.children
            .insert(insert_at, XmlNode::Text("\n    ".into()));
        root.children
            .insert(insert_at + 1, XmlNode::Element(next));
    }
    let bytes = serialize_xml_document(&document)?;
    let parsed = parse_scenario_events_xml(&bytes)?;
    if parsed.scenarios.len() != before_document.scenarios.len() + replacements.len() {
        return Err(verification("批量新增事件场景绑定数量不一致"));
    }
    for (offset, expected) in replacements.iter().enumerate() {
        let index = before_document.scenarios.len() + offset;
        if !parsed
            .scenarios
            .get(index)
            .is_some_and(|actual| event_scenario_matches_state(actual, expected))
        {
            return Err(verification("批量新增事件场景绑定写回结果不一致"));
        }
    }
    Ok(ScenarioEventsXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

pub fn encode_event_country_reference_rename(
    root: &Path,
    contract: &ScenarioEventsXmlContract,
    scenario_indexes: &[u32],
    source_country_id: &str,
    target_country_id: &str,
) -> Result<ScenarioEventsXmlStateFile, CommandError> {
    validate_country_reference_id(source_country_id, "sourceCountryId")?;
    validate_country_reference_id(target_country_id, "targetCountryId")?;
    if source_country_id == target_country_id {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "事件国家引用改名必须提供不同的源 ID 与目标 ID",
            false,
        )
        .field("targetCountryId"));
    }

    let inspection = load_verified_scenario_events_xml_inspection(root, contract)?;
    let mut document = inspection.document;
    let mut changed_indexes = BTreeSet::new();
    let mut changed_references = 0usize;
    for scenario_index in scenario_indexes {
        let scenario = document
            .scenarios
            .get_mut(*scenario_index as usize)
            .ok_or_else(|| {
                CommandError::new(
                    "STALE_COUNTRY_REFERENCE_PLAN",
                    format!("事件场景绑定 {scenario_index} 已不存在，请重新生成计划"),
                    false,
                )
                .field("scenarioIndexes")
            })?;
        let mut scenario_changed = false;
        for event in &mut scenario.events {
            let reference_count = event_country_reference_count(event, source_country_id);
            if reference_count == 0 {
                continue;
            }
            if event.extension_locked {
                return Err(CommandError::new(
                    "EVENT_EXTENSION_LOCKED",
                    format!(
                        "事件 {} 含未知 XML 子结构，不能安全改写国家引用",
                        event.id()
                    ),
                    false,
                ));
            }
            rename_country_attribute(
                &mut event.trigger_attributes,
                source_country_id,
                target_country_id,
            );
            for condition in &mut event.conditions {
                rename_country_attribute(
                    &mut condition.attributes,
                    source_country_id,
                    target_country_id,
                );
            }
            for action in &mut event.actions {
                rename_country_attribute(
                    &mut action.attributes,
                    source_country_id,
                    target_country_id,
                );
            }
            for choice in &mut event.choices {
                for action in &mut choice.actions {
                    rename_country_attribute(
                        &mut action.attributes,
                        source_country_id,
                        target_country_id,
                    );
                }
            }
            scenario_changed = true;
            changed_references = changed_references.saturating_add(reference_count);
        }
        if scenario_changed {
            changed_indexes.insert(*scenario_index);
        }
    }
    if changed_references == 0 {
        return Err(CommandError::new(
            "STALE_COUNTRY_REFERENCE_PLAN",
            "事件工作副本中已找不到计划内的国家引用，请重新生成计划",
            false,
        ));
    }

    let path = root.join(&contract.file_name);
    let mut bytes =
        fs::read(&path).map_err(|error| invalid(format!("无法读取事件 XML：{error}")))?;
    for scenario_index in changed_indexes {
        let replacement = document
            .scenarios
            .get(scenario_index as usize)
            .ok_or_else(|| verification("事件国家引用改写后的场景索引意外失效"))?;
        bytes = rewrite_event_scenario(&bytes, Some(scenario_index), Some(replacement))?;
    }
    let parsed = parse_scenario_events_xml(&bytes)?;
    if parsed != document {
        return Err(verification("事件国家引用写回结果与目标模型不一致"));
    }
    Ok(ScenarioEventsXmlStateFile {
        relative_path: contract.file_name.clone(),
        bytes,
    })
}

fn event_country_reference_count(event: &CanonicalEventDefinition, country_id: &str) -> usize {
    let mut count = usize::from(country_attribute_matches(
        &event.trigger_attributes,
        country_id,
    ));
    count += event
        .conditions
        .iter()
        .filter(|condition| country_attribute_matches(&condition.attributes, country_id))
        .count();
    count += event
        .actions
        .iter()
        .filter(|action| country_attribute_matches(&action.attributes, country_id))
        .count();
    count += event
        .choices
        .iter()
        .flat_map(|choice| &choice.actions)
        .filter(|action| country_attribute_matches(&action.attributes, country_id))
        .count();
    count
}

fn country_attribute_matches(attributes: &EventAttributes, country_id: &str) -> bool {
    attributes.get("country").map(String::as_str) == Some(country_id)
}

fn rename_country_attribute(
    attributes: &mut EventAttributes,
    source_country_id: &str,
    target_country_id: &str,
) {
    if country_attribute_matches(attributes, source_country_id) {
        attributes.insert("country".into(), target_country_id.into());
    }
}

fn validate_country_reference_id(value: &str, field: &str) -> Result<(), CommandError> {
    if !value.is_empty()
        && value.len() <= 15
        && value.trim() == value
        && !value.chars().any(char::is_control)
    {
        return Ok(());
    }
    Err(CommandError::new(
        "INVALID_COMMAND",
        "国家 ID 必须为 1 到 15 字节、首尾无空白且不含控制字符",
        false,
    )
    .field(field))
}

pub fn parse_scenario_events_xml(bytes: &[u8]) -> Result<CanonicalScenarioEvents, CommandError> {
    parse_scenario_events_xml_with_root_extensions(bytes).map(|(document, _)| document)
}

fn parse_scenario_events_xml_with_root_extensions(
    bytes: &[u8],
) -> Result<(CanonicalScenarioEvents, bool), CommandError> {
    let document = parse_xml_document(bytes)?;
    let outer_extensions_present = document.nodes.iter().any(|node| {
        matches!(node, XmlNode::Comment(_) | XmlNode::ProcessingInstruction(_))
    });
    let root = document.root()?;
    if root.name != "scenarioEvents" {
        return Err(invalid("事件 XML 必须使用 scenarioEvents 根节点"));
    }
    let root_extensions_present = outer_extensions_present
        || !root.attributes.is_empty()
        || has_extension_children(root, &["scenario"]);

    let scenarios = root
        .children
        .iter()
        .filter_map(XmlNode::as_element)
        .filter(|element| element.name == "scenario")
        .enumerate()
        .map(|(index, element)| parse_event_scenario(element, index))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((
        CanonicalScenarioEvents {
            file_name: SCENARIO_EVENTS_FILE_NAME.into(),
            scenarios,
        },
        root_extensions_present,
    ))
}

pub fn event_scenario_matches_state(
    actual: &CanonicalEventScenario,
    expected: &CanonicalEventScenario,
) -> bool {
    actual.attributes == expected.attributes
        && actual.events.len() == expected.events.len()
        && actual
            .events
            .iter()
            .zip(&expected.events)
            .all(|(left, right)| event_known_state_matches(left, right))
}

pub fn validate_event_scenario_shape(state: &EventScenarioState) -> Result<(), CommandError> {
    validate_attributes(&state.attributes, "scenario")?;
    if state.events.len() > MAX_EVENTS_PER_SCENARIO {
        return Err(invalid("单个场景绑定不能超过 1024 个事件"));
    }
    for event in &state.events {
        validate_event_shape(event)?;
    }
    Ok(())
}

fn parse_event_scenario(
    element: &XmlElement,
    source_index: usize,
) -> Result<CanonicalEventScenario, CommandError> {
    let events = element
        .children
        .iter()
        .filter_map(XmlNode::as_element)
        .filter(|child| child.name == "event")
        .enumerate()
        .map(|(index, event)| parse_event(event, index))
        .collect::<Result<Vec<_>, _>>()?;
    if events.len() > MAX_EVENTS_PER_SCENARIO {
        return Err(invalid("单个场景绑定不能超过 1024 个事件"));
    }
    Ok(CanonicalEventScenario {
        source_index: u32::try_from(source_index)
            .map_err(|_| invalid("事件场景绑定索引超出 u32"))?,
        attributes: element.attributes.clone(),
        events,
        extensions_present: has_extension_children(element, &["event"]),
    })
}

fn parse_event(
    element: &XmlElement,
    source_index: usize,
) -> Result<CanonicalEventDefinition, CommandError> {
    let trigger = single_child(element, "trigger")?;
    let notice = single_child(element, "notice")?;
    let conditions = single_child(element, "conditions")?;
    let actions = single_child(element, "actions")?;
    let choices = single_child(element, "choices")?;
    let mut extension_locked = has_extension_children(
        element,
        &["trigger", "notice", "conditions", "actions", "choices"],
    );

    if trigger.is_some_and(|value| has_extension_children(value, &[])) {
        extension_locked = true;
    }
    let notice = parse_notice(notice, &mut extension_locked)?;
    let (conditions_attributes, condition_nodes) =
        parse_condition_container(conditions, &mut extension_locked)?;
    let (actions_attributes, action_nodes) =
        parse_action_container(actions, &mut extension_locked)?;
    let (choices_attributes, choice_nodes) =
        parse_choice_container(choices, &mut extension_locked)?;

    let trigger_attributes = canonical_trigger_attributes(
        &element.attributes,
        trigger.map(|value| &value.attributes).unwrap_or(&EventAttributes::new()),
    );
    Ok(CanonicalEventDefinition {
        source_index: Some(u32::try_from(source_index).map_err(|_| invalid("事件索引超出 u32"))?),
        attributes: canonical_event_attributes(&element.attributes),
        trigger_attributes,
        notice,
        conditions_attributes,
        conditions: condition_nodes,
        actions_attributes,
        actions: action_nodes,
        choices_attributes,
        choices: choice_nodes,
        extension_locked,
    })
}

fn parse_notice(
    notice: Option<&XmlElement>,
    extension_locked: &mut bool,
) -> Result<CanonicalEventNotice, CommandError> {
    let Some(notice) = notice else {
        return Ok(CanonicalEventNotice::default());
    };
    if has_extension_children(notice, &["images"]) {
        *extension_locked = true;
    }
    let images = single_child(notice, "images")?;
    let mut parsed_images = Vec::new();
    let mut images_attributes = EventAttributes::new();
    if let Some(images) = images {
        images_attributes = images.attributes.clone();
        if has_extension_children(images, &["image"]) {
            *extension_locked = true;
        }
        for image in direct_children(images, "image") {
            if has_extension_children(image, &[]) {
                *extension_locked = true;
            }
            parsed_images.push(CanonicalEventImage {
                attributes: normalized_event_image_attributes(&image.attributes),
            });
        }
    }
    Ok(CanonicalEventNotice {
        attributes: canonical_notice_attributes(&notice.attributes),
        images_attributes,
        images: parsed_images,
    })
}

fn normalized_event_image_attributes(attributes: &EventAttributes) -> EventAttributes {
    let mut normalized = attributes.clone();
    if !matches!(normalized.get("fit").map(String::as_str), Some("cover" | "contain")) {
        normalized.insert("fit".into(), "contain".into());
    }
    normalized
}

fn canonical_event_attributes(attributes: &EventAttributes) -> EventAttributes {
    let mut normalized = canonicalize_alias(attributes, "prerequisite", "prerequisiteId");
    for name in TRIGGER_ATTRIBUTE_NAMES {
        normalized.remove(*name);
    }
    normalized
}

fn canonical_trigger_attributes(
    event_attributes: &EventAttributes,
    trigger_attributes: &EventAttributes,
) -> EventAttributes {
    let mut normalized = trigger_attributes.clone();
    for name in TRIGGER_ATTRIBUTE_NAMES {
        if !normalized.contains_key(*name) {
            if let Some(value) = event_attributes.get(*name) {
                normalized.insert((*name).into(), value.clone());
            }
        }
    }
    normalized
}

fn canonical_notice_attributes(attributes: &EventAttributes) -> EventAttributes {
    canonicalize_alias(attributes, "body", "text")
}

fn canonical_action_attributes(attributes: &EventAttributes) -> EventAttributes {
    match attributes.get("type").map(String::as_str) {
        Some(
            "disableEvent"
            | "enableEvent"
            | "resetEvent"
            | "queueEvent"
            | "cancelPendingEvent",
        ) => canonicalize_alias(attributes, "eventId", "event"),
        _ => attributes.clone(),
    }
}

fn canonical_choice_attributes(attributes: &EventAttributes) -> EventAttributes {
    canonicalize_alias(attributes, "text", "name")
}

fn canonicalize_alias(
    attributes: &EventAttributes,
    primary: &str,
    alias: &str,
) -> EventAttributes {
    let mut normalized = attributes.clone();
    if !normalized.contains_key(primary) {
        if let Some(value) = normalized.get(alias).cloned() {
            normalized.insert(primary.into(), value);
        }
    }
    normalized.remove(alias);
    normalized
}

fn parse_condition_container(
    container: Option<&XmlElement>,
    extension_locked: &mut bool,
) -> Result<(EventAttributes, Vec<CanonicalEventCondition>), CommandError> {
    let Some(container) = container else {
        return Ok((EventAttributes::new(), Vec::new()));
    };
    if has_extension_children(container, &["condition"]) {
        *extension_locked = true;
    }
    let values = direct_children(container, "condition")
        .into_iter()
        .map(|condition| {
            if has_extension_children(condition, &[]) {
                *extension_locked = true;
            }
            CanonicalEventCondition {
                attributes: condition.attributes.clone(),
            }
        })
        .collect::<Vec<_>>();
    if values.len() > MAX_EVENT_LIST_ITEMS {
        return Err(invalid("单个事件的条件数量超过 512 个安全上限"));
    }
    Ok((container.attributes.clone(), values))
}

fn parse_action_container(
    container: Option<&XmlElement>,
    extension_locked: &mut bool,
) -> Result<(EventAttributes, Vec<CanonicalEventAction>), CommandError> {
    let Some(container) = container else {
        return Ok((EventAttributes::new(), Vec::new()));
    };
    if has_extension_children(container, &["action"]) {
        *extension_locked = true;
    }
    let values = direct_children(container, "action")
        .into_iter()
        .map(|action| {
            if has_extension_children(action, &[]) {
                *extension_locked = true;
            }
            CanonicalEventAction {
                attributes: canonical_action_attributes(&action.attributes),
            }
        })
        .collect::<Vec<_>>();
    if values.len() > MAX_EVENT_LIST_ITEMS {
        return Err(invalid("单个事件的动作数量超过 512 个安全上限"));
    }
    Ok((container.attributes.clone(), values))
}

fn parse_choice_container(
    container: Option<&XmlElement>,
    extension_locked: &mut bool,
) -> Result<(EventAttributes, Vec<CanonicalEventChoice>), CommandError> {
    let Some(container) = container else {
        return Ok((EventAttributes::new(), Vec::new()));
    };
    if has_extension_children(container, &["choice"]) {
        *extension_locked = true;
    }
    let mut values = Vec::new();
    for choice in direct_children(container, "choice") {
        if has_extension_children(choice, &["actions"]) {
            *extension_locked = true;
        }
        let actions = single_child(choice, "actions")?;
        let (actions_attributes, actions) = parse_action_container(actions, extension_locked)?;
        values.push(CanonicalEventChoice {
            attributes: canonical_choice_attributes(&choice.attributes),
            actions_attributes,
            actions,
        });
    }
    if values.len() > MAX_EVENT_LIST_ITEMS {
        return Err(invalid("单个事件的选项数量超过 512 个安全上限"));
    }
    Ok((container.attributes.clone(), values))
}

fn rewrite_event_scenario(
    bytes: &[u8],
    scenario_index: Option<u32>,
    replacement: Option<&CanonicalEventScenario>,
) -> Result<Vec<u8>, CommandError> {
    let mut document = parse_xml_document(bytes)?;
    let root = document.root_mut()?;
    if root.name != "scenarioEvents" {
        return Err(invalid("事件 XML 必须使用 scenarioEvents 根节点"));
    }

    let target_child_index = scenario_index
        .map(|target| {
            root.children
                .iter()
                .enumerate()
                .filter(|(_, node)| {
                    node.as_element()
                        .is_some_and(|element| element.name == "scenario")
                })
                .nth(target as usize)
                .map(|(index, _)| index)
                .ok_or_else(|| invalid(format!("事件场景绑定 {target} 不存在")))
        })
        .transpose()?;

    match (target_child_index, replacement) {
        (Some(child_index), Some(replacement)) => {
            let previous = root.children[child_index]
                .as_element()
                .ok_or_else(|| invalid("事件场景绑定节点类型无效"))?;
            let next = rebuild_scenario(previous, replacement)?;
            root.children[child_index] = XmlNode::Element(next);
        }
        (Some(child_index), None) => {
            root.children.remove(child_index);
        }
        (None, Some(replacement)) => {
            let next = rebuild_scenario(&XmlElement::empty("scenario"), replacement)?;
            let insert_at = root
                .children
                .iter()
                .rposition(|node| !node.is_whitespace_text())
                .map_or(0, |index| index + 1);
            root.children
                .insert(insert_at, XmlNode::Text("\n    ".into()));
            root.children.insert(insert_at + 1, XmlNode::Element(next));
        }
        (None, None) => return Err(invalid("新增事件场景绑定时必须提供目标状态")),
    }
    serialize_xml_document(&document)
}

fn rebuild_scenario(
    previous: &XmlElement,
    replacement: &CanonicalEventScenario,
) -> Result<XmlElement, CommandError> {
    validate_attributes(&replacement.attributes, "scenario")?;
    let previous_events = direct_children(previous, "event");
    let mut event_nodes = Vec::with_capacity(replacement.events.len());
    for event in &replacement.events {
        validate_event_shape(event)?;
        if event.extension_locked {
            let source_index = event.source_index.ok_or_else(|| {
                invalid("带未知 XML 扩展的新事件不能被创建；请先移除扩展锁定状态")
            })?;
            let original = previous_events
                .get(source_index as usize)
                .ok_or_else(|| invalid("带扩展事件的来源索引已失效"))?;
            let parsed = parse_event(original, source_index as usize)?;
            if parsed != *event {
                return Err(CommandError::new(
                    "EVENT_EXTENSION_LOCKED",
                    format!(
                        "事件 {} 含未知 XML 子节点，已阻止会覆盖扩展的修改",
                        event.id()
                    ),
                    false,
                ));
            }
            event_nodes.push(XmlNode::Element((*original).clone()));
        } else {
            event_nodes.push(XmlNode::Element(build_event(event)?));
        }
    }

    let first_event_index = previous.children.iter().position(|node| {
        node.as_element()
            .is_some_and(|element| element.name == "event")
    });
    let mut children = previous
        .children
        .iter()
        .filter(|node| {
            !node
                .as_element()
                .is_some_and(|element| element.name == "event")
        })
        .cloned()
        .collect::<Vec<_>>();
    let insertion = first_event_index.map_or(children.len(), |original_index| {
        previous.children[..original_index]
            .iter()
            .filter(|node| {
                !node
                    .as_element()
                    .is_some_and(|element| element.name == "event")
            })
            .count()
    });
    children.splice(insertion..insertion, event_nodes);
    Ok(XmlElement {
        name: "scenario".into(),
        attributes: replacement.attributes.clone(),
        children,
    })
}

fn build_event(event: &CanonicalEventDefinition) -> Result<XmlElement, CommandError> {
    let trigger = XmlElement::with_attributes(
        "trigger",
        canonical_trigger_attributes(&event.attributes, &event.trigger_attributes),
    );
    let image_nodes = event
        .notice
        .images
        .iter()
        .map(|image| {
            let attributes = normalized_event_image_attributes(&image.attributes);
            Ok(XmlNode::Element(XmlElement::with_attributes(
                "image",
                checked_attributes(&attributes, "image")?,
            )))
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    let images = XmlElement {
        name: "images".into(),
        attributes: event.notice.images_attributes.clone(),
        children: image_nodes,
    };
    let notice_children =
        if event.notice.images.is_empty() && event.notice.images_attributes.is_empty() {
            Vec::new()
        } else {
            vec![XmlNode::Element(images)]
        };
    let notice = XmlElement {
        name: "notice".into(),
        attributes: canonical_notice_attributes(&event.notice.attributes),
        children: notice_children,
    };
    let conditions = XmlElement {
        name: "conditions".into(),
        attributes: event.conditions_attributes.clone(),
        children: event
            .conditions
            .iter()
            .map(|condition| {
                Ok(XmlNode::Element(XmlElement::with_attributes(
                    "condition",
                    checked_attributes(&condition.attributes, "condition")?,
                )))
            })
            .collect::<Result<Vec<_>, CommandError>>()?,
    };
    let actions = build_actions(&event.actions_attributes, &event.actions)?;
    let choices = XmlElement {
        name: "choices".into(),
        attributes: event.choices_attributes.clone(),
        children: event
            .choices
            .iter()
            .map(|choice| {
                Ok(XmlNode::Element(XmlElement {
                    name: "choice".into(),
                    attributes: checked_attributes(
                        &canonical_choice_attributes(&choice.attributes),
                        "choice",
                    )?,
                    children: vec![XmlNode::Element(build_actions(
                        &choice.actions_attributes,
                        &choice.actions,
                    )?)],
                }))
            })
            .collect::<Result<Vec<_>, CommandError>>()?,
    };
    Ok(XmlElement {
        name: "event".into(),
        attributes: canonical_event_attributes(&event.attributes),
        children: vec![
            XmlNode::Element(trigger),
            XmlNode::Element(notice),
            XmlNode::Element(conditions),
            XmlNode::Element(actions),
            XmlNode::Element(choices),
        ],
    })
}

fn build_actions(
    attributes: &EventAttributes,
    actions: &[CanonicalEventAction],
) -> Result<XmlElement, CommandError> {
    Ok(XmlElement {
        name: "actions".into(),
        attributes: checked_attributes(attributes, "actions")?,
        children: actions
            .iter()
            .map(|action| {
                Ok(XmlNode::Element(XmlElement::with_attributes(
                    "action",
                    checked_attributes(
                        &canonical_action_attributes(&action.attributes),
                        "action",
                    )?,
                )))
            })
            .collect::<Result<Vec<_>, CommandError>>()?,
    })
}

fn validate_event_shape(event: &CanonicalEventDefinition) -> Result<(), CommandError> {
    validate_attributes(&event.attributes, "event")?;
    validate_attributes(&event.trigger_attributes, "trigger")?;
    validate_attributes(&event.notice.attributes, "notice")?;
    validate_attributes(&event.notice.images_attributes, "images")?;
    validate_attributes(&event.conditions_attributes, "conditions")?;
    validate_attributes(&event.actions_attributes, "actions")?;
    validate_attributes(&event.choices_attributes, "choices")?;
    if event.notice.images.len() > MAX_EVENT_LIST_ITEMS
        || event.conditions.len() > MAX_EVENT_LIST_ITEMS
        || event.actions.len() > MAX_EVENT_LIST_ITEMS
        || event.choices.len() > MAX_EVENT_LIST_ITEMS
    {
        return Err(invalid("事件子项数量超过 512 个安全上限"));
    }
    for image in &event.notice.images {
        validate_attributes(&image.attributes, "image")?;
    }
    for condition in &event.conditions {
        validate_attributes(&condition.attributes, "condition")?;
    }
    for action in &event.actions {
        validate_attributes(&action.attributes, "action")?;
    }
    for choice in &event.choices {
        validate_attributes(&choice.attributes, "choice")?;
        validate_attributes(&choice.actions_attributes, "choice.actions")?;
        if choice.actions.len() > MAX_EVENT_LIST_ITEMS {
            return Err(invalid("单个事件选项的动作数量超过 512 个安全上限"));
        }
        for action in &choice.actions {
            validate_attributes(&action.attributes, "choice.action")?;
        }
    }
    Ok(())
}

fn event_known_state_matches(
    left: &CanonicalEventDefinition,
    right: &CanonicalEventDefinition,
) -> bool {
    left.attributes == right.attributes
        && left.trigger_attributes == right.trigger_attributes
        && left.notice == right.notice
        && left.conditions_attributes == right.conditions_attributes
        && left.conditions == right.conditions
        && left.actions_attributes == right.actions_attributes
        && left.actions == right.actions
        && left.choices_attributes == right.choices_attributes
        && left.choices == right.choices
}

fn checked_attributes(
    attributes: &EventAttributes,
    context: &str,
) -> Result<EventAttributes, CommandError> {
    validate_attributes(attributes, context)?;
    Ok(attributes.clone())
}

fn validate_attributes(attributes: &EventAttributes, context: &str) -> Result<(), CommandError> {
    if attributes.len() > MAX_ATTRIBUTES {
        return Err(invalid(format!("{context} 的 XML 属性数量超过 128 个上限")));
    }
    for (name, value) in attributes {
        if name.len() > 128 || !is_xml_attribute_name(name) {
            return Err(invalid(format!("{context} 包含无效 XML 属性名 {name}")));
        }
        if value.len() > MAX_ATTRIBUTE_VALUE_BYTES
            || value.chars().any(|character| {
                (character < '\u{20}' && !matches!(character, '\t' | '\n' | '\r'))
                    || character == '\u{fffe}' || character == '\u{ffff}'
            })
        {
            return Err(invalid(format!("{context}.{name} 超出长度或包含非法字符")));
        }
    }
    Ok(())
}

fn is_xml_attribute_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || matches!(first, b'_' | b':')) {
        return false;
    }
    bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'-' | b'.'))
}

fn single_child<'a>(
    element: &'a XmlElement,
    name: &str,
) -> Result<Option<&'a XmlElement>, CommandError> {
    let mut matching = direct_children(element, name).into_iter();
    let first = matching.next();
    if matching.next().is_some() {
        return Err(invalid(format!(
            "{} 节点包含重复的 {name} 子节点",
            element.name
        )));
    }
    Ok(first)
}

fn direct_children<'a>(element: &'a XmlElement, name: &str) -> Vec<&'a XmlElement> {
    element
        .children
        .iter()
        .filter_map(XmlNode::as_element)
        .filter(|child| child.name == name)
        .collect()
}

fn has_extension_children(element: &XmlElement, allowed_elements: &[&str]) -> bool {
    element.children.iter().any(|node| match node {
        XmlNode::Element(child) => !allowed_elements.contains(&child.name.as_str()),
        XmlNode::Text(value) => !value.trim().is_empty(),
        XmlNode::CData(_) | XmlNode::Comment(_) | XmlNode::ProcessingInstruction(_) => true,
    })
}

#[derive(Debug, Clone)]
struct XmlDocument {
    nodes: Vec<XmlNode>,
}

impl XmlDocument {
    fn root(&self) -> Result<&XmlElement, CommandError> {
        self.validate_outer_nodes()?;
        let mut roots = self.nodes.iter().filter_map(XmlNode::as_element);
        let root = roots.next().ok_or_else(|| invalid("事件 XML 缺少根节点"))?;
        if roots.next().is_some() {
            return Err(invalid("事件 XML 只能包含一个根节点"));
        }
        Ok(root)
    }

    fn root_mut(&mut self) -> Result<&mut XmlElement, CommandError> {
        self.validate_outer_nodes()?;
        let root_count = self
            .nodes
            .iter()
            .filter(|node| matches!(node, XmlNode::Element(_)))
            .count();
        if root_count != 1 {
            return Err(invalid("事件 XML 必须且只能包含一个根节点"));
        }
        self.nodes
            .iter_mut()
            .find_map(|node| match node {
                XmlNode::Element(element) => Some(element),
                _ => None,
            })
            .ok_or_else(|| invalid("事件 XML 缺少根节点"))
    }

    fn validate_outer_nodes(&self) -> Result<(), CommandError> {
        if self.nodes.iter().any(|node| match node {
            XmlNode::Text(value) => !value.trim().is_empty(),
            XmlNode::CData(_) => true,
            XmlNode::Element(_) | XmlNode::Comment(_) | XmlNode::ProcessingInstruction(_) => false,
        }) {
            return Err(invalid("事件 XML 根节点外只能包含空白、注释或处理指令"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
enum XmlNode {
    Element(XmlElement),
    Text(String),
    CData(String),
    Comment(String),
    ProcessingInstruction(String),
}

impl XmlNode {
    fn as_element(&self) -> Option<&XmlElement> {
        match self {
            Self::Element(element) => Some(element),
            _ => None,
        }
    }

    fn is_whitespace_text(&self) -> bool {
        matches!(self, Self::Text(value) if value.trim().is_empty())
    }
}

#[derive(Debug, Clone)]
struct XmlElement {
    name: String,
    attributes: EventAttributes,
    children: Vec<XmlNode>,
}

impl XmlElement {
    fn empty(name: &str) -> Self {
        Self {
            name: name.into(),
            attributes: EventAttributes::new(),
            children: Vec::new(),
        }
    }

    fn with_attributes(name: &str, attributes: EventAttributes) -> Self {
        Self {
            name: name.into(),
            attributes,
            children: Vec::new(),
        }
    }
}

fn parse_xml_document(bytes: &[u8]) -> Result<XmlDocument, CommandError> {
    if bytes.len() as u64 > MAX_EVENT_XML_BYTES {
        return Err(invalid("事件 XML 超过 16 MiB 安全上限"));
    }
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("事件 XML 必须使用 UTF-8 编码"))?
        .strip_prefix('\u{feff}')
        .unwrap_or_else(|| std::str::from_utf8(bytes).expect("前面已经验证 UTF-8"));
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut document = XmlDocument { nodes: Vec::new() };
    let mut stack = Vec::<XmlElement>::new();
    let mut element_count = 0usize;
    let mut declaration_seen = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析事件 XML：{error}")))?;
        match event {
            Event::Start(start) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_EVENT_XML_ELEMENTS || stack.len() >= MAX_EVENT_XML_DEPTH {
                    return Err(invalid("事件 XML 的元素数量或嵌套深度超过安全上限"));
                }
                stack.push(xml_element(&reader, &start)?);
            }
            Event::Empty(start) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_EVENT_XML_ELEMENTS {
                    return Err(invalid("事件 XML 的元素数量超过安全上限"));
                }
                append_xml_node(
                    &mut document,
                    &mut stack,
                    XmlNode::Element(xml_element(&reader, &start)?),
                );
            }
            Event::End(end) => {
                let element = stack
                    .pop()
                    .ok_or_else(|| invalid("事件 XML 的结束标签不平衡"))?;
                if element.name.as_bytes() != end.name().as_ref() {
                    return Err(invalid("事件 XML 的结束标签与起始标签不一致"));
                }
                append_xml_node(&mut document, &mut stack, XmlNode::Element(element));
            }
            Event::Text(text) => append_xml_node(
                &mut document,
                &mut stack,
                XmlNode::Text(raw_utf8(text.as_ref(), "XML 文本")?),
            ),
            Event::CData(text) => append_xml_node(
                &mut document,
                &mut stack,
                XmlNode::CData(raw_utf8(text.as_ref(), "CDATA")?),
            ),
            Event::Comment(text) => append_xml_node(
                &mut document,
                &mut stack,
                XmlNode::Comment(raw_utf8(text.as_ref(), "XML 注释")?),
            ),
            Event::PI(value) => append_xml_node(
                &mut document,
                &mut stack,
                XmlNode::ProcessingInstruction(raw_utf8(value.as_ref(), "XML 处理指令")?),
            ),
            Event::Decl(_) => {
                if declaration_seen || !stack.is_empty() || !document.nodes.is_empty() {
                    return Err(invalid("事件 XML 的声明位置或数量无效"));
                }
                declaration_seen = true;
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("事件 XML 包含不允许的 DTD 或实体引用"));
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(invalid("事件 XML 存在未闭合节点"));
    }
    document.root()?;
    Ok(document)
}

fn xml_element(reader: &Reader<&[u8]>, start: &BytesStart<'_>) -> Result<XmlElement, CommandError> {
    let name = raw_utf8(start.name().as_ref(), "XML 节点名")?;
    if name.len() > 128 || !is_xml_attribute_name(&name) {
        return Err(invalid(format!("事件 XML 包含无效节点名 {name}")));
    }
    let mut attributes = BTreeMap::new();
    for attribute in start.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| invalid(format!("XML 属性无效：{error}")))?;
        let name = raw_utf8(attribute.key.as_ref(), "XML 属性名")?;
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("无法解析 XML 属性 {name}：{error}")))?
            .into_owned();
        if attributes.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("XML 属性重复：{name}")));
        }
    }
    validate_attributes(&attributes, &name)?;
    Ok(XmlElement {
        name,
        attributes,
        children: Vec::new(),
    })
}

fn append_xml_node(document: &mut XmlDocument, stack: &mut [XmlElement], node: XmlNode) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else {
        document.nodes.push(node);
    }
}

fn serialize_xml_document(document: &XmlDocument) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(|error| invalid(format!("无法写入事件 XML 声明：{error}")))?;
    for node in &document.nodes {
        write_xml_node(&mut writer, node)?;
    }
    let mut bytes = writer.into_inner();
    if !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    if bytes.len() as u64 > MAX_EVENT_XML_BYTES {
        return Err(invalid("写回后的事件 XML 超过 16 MiB 安全上限"));
    }
    Ok(bytes)
}

fn write_xml_node(writer: &mut Writer<Vec<u8>>, node: &XmlNode) -> Result<(), CommandError> {
    match node {
        XmlNode::Element(element) => write_xml_element(writer, element),
        XmlNode::Text(value) => writer
            .write_event(Event::Text(BytesText::from_escaped(value.as_str())))
            .map_err(|error| invalid(format!("无法写入 XML 文本：{error}"))),
        XmlNode::CData(value) => writer
            .write_event(Event::CData(BytesCData::new(value.as_str())))
            .map_err(|error| invalid(format!("无法写入 XML CDATA：{error}"))),
        XmlNode::Comment(value) => writer
            .write_event(Event::Comment(BytesText::from_escaped(value.as_str())))
            .map_err(|error| invalid(format!("无法写入 XML 注释：{error}"))),
        XmlNode::ProcessingInstruction(value) => writer
            .write_event(Event::PI(BytesPI::new(value.as_str())))
            .map_err(|error| invalid(format!("无法写入 XML 处理指令：{error}"))),
    }
}

fn write_xml_element(
    writer: &mut Writer<Vec<u8>>,
    element: &XmlElement,
) -> Result<(), CommandError> {
    let mut start = BytesStart::new(element.name.as_str());
    for (name, value) in &element.attributes {
        
        let escaped = quick_xml::escape::escape(value)
            .replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;");
        start.push_attribute(quick_xml::events::attributes::Attribute {
            key: quick_xml::name::QName(name.as_bytes()),
            value: std::borrow::Cow::Owned(escaped.into_bytes()),
        });
    }
    if element.children.is_empty() {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| invalid(format!("无法写入 XML 节点 {}：{error}", element.name)))?;
        return Ok(());
    }
    writer
        .write_event(Event::Start(start))
        .map_err(|error| invalid(format!("无法写入 XML 节点 {}：{error}", element.name)))?;
    for child in &element.children {
        write_xml_node(writer, child)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new(element.name.as_str())))
        .map_err(|error| invalid(format!("无法结束 XML 节点 {}：{error}", element.name)))?;
    Ok(())
}

fn raw_utf8(bytes: &[u8], context: &str) -> Result<String, CommandError> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| invalid(format!("{context} 必须使用 UTF-8")))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02X}")).collect()
}

fn verification(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_SCENARIO_EVENTS_XML", message, false)
}

fn invalid_trigger(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_EVENT_TRIGGER", message, false)
}
