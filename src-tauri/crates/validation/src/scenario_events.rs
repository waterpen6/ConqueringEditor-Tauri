use std::collections::{BTreeMap, BTreeSet};

use domain::{
    CanonicalEventAction, CanonicalEventDefinition, CanonicalEventPopupLayout,
    CanonicalEventScenario, CanonicalScenarioEvents, EventAssetSummary, EventAttributes,
    EventPopupChoiceFillMode, EventPopupConfirmMode, ValidationIssue,
};

const CONDITION_TYPES: &[&str] = &[
    "areaOwner",
    "areaOwnerChanged",
    "areaEncircled",
    "areaEncirclementChanged",
    "countryTurn",
    "countryDefeated",
    "countryLandBelow",
    "countryLandPercentAtLeast",
    "countryLandAtMost",
    "countryLandAtLeast",
    "moneyAtLeast",
    "moneyAtMost",
    "moneyRange",
    "industryAtLeast",
    "industryAtMost",
    "industryRange",
    "roundAtLeast",
    "roundAtMost",
    "roundEquals",
    "roundRange",
    "roundPeriodic",
    "conditionGroup",
    "variableCompare",
    "eventChoice",
    "armyProperty",
    "countryProperty",
    "areaProperty",
    "diplomacyState",
];

const ACTION_TYPES: &[&str] = &[
    "countryIncident",
    "money",
    "moneyDelta",
    "moneySet",
    "industry",
    "industryDelta",
    "industrySet",
    "countryState",
    "transferArea",
    "spawnArmy",
    "randomSpawnArmy",
    "removeArmy",
    "moveArmy",
    "armyState",
    "construction",
    "disableEvent",
    "incomeModifier",
    "countryMovementLock",
    "areaMovementLock",
    "constructionRestriction",
    "diplomacyRelation",
    "variableSet",
    "variableAdd",
    "variableToggle",
    "enableEvent",
    "resetEvent",
    "queueEvent",
    "cancelPendingEvent",
    "armyProperty",
    "countryProperty",
    "areaProperty",
];

pub fn validate_scenario_events(document: &CanonicalScenarioEvents) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if document.file_name != "scenario_events.xml" {
        push_error(
            &mut issues,
            "EVENT_AUTHORITY_FILE_INVALID",
            "事件主文件必须精确命名为 scenario_events.xml",
            "scenarioEvents.fileName",
        );
    }
    if document.scenarios.len() > 512 {
        push_error(
            &mut issues,
            "EVENT_SCENARIO_COUNT_EXCEEDED",
            "事件场景绑定数量超过 WC2 运行时的 512 项上限",
            "scenarioEvents.scenarios",
        );
    }

    let mut bindings = BTreeMap::<String, usize>::new();
    for (scenario_index, scenario) in document.scenarios.iter().enumerate() {
        let scenario_path = format!("scenarioEvents.scenarios.{scenario_index}");
        if scenario.events.len() > 1_024 {
            push_error(
                &mut issues,
                "EVENT_COUNT_EXCEEDED",
                "单个场景绑定的事件数量超过 WC2 运行时的 1024 项上限",
                format!("{scenario_path}.events"),
            );
        }
        validate_scenario_binding(scenario, &scenario_path, &mut issues);
        let binding = binding_signature(&scenario.attributes);
        if !binding.is_empty() {
            if let Some(previous) = bindings.insert(binding, scenario_index) {
                push_error(
                    &mut issues,
                    "DUPLICATE_EVENT_SCENARIO_BINDING",
                    format!(
                        "第 {} 与第 {} 个事件场景绑定会命中同一目标，后者可能被运行时部分忽略",
                        previous + 1,
                        scenario_index + 1
                    ),
                    &scenario_path,
                );
            }
        }
        validate_event_scenario(scenario, &scenario_path, &mut issues);
    }
    issues
}

pub fn validate_scenario_event_asset_references(
    document: &CanonicalScenarioEvents,
    assets: &[EventAssetSummary],
) -> Vec<ValidationIssue> {
    let inventory = assets
        .iter()
        .map(|asset| asset.relative_path.as_str())
        .collect::<BTreeSet<_>>();
    let mut issues = Vec::new();
    for (scenario_index, scenario) in document.scenarios.iter().enumerate() {
        for (event_index, event) in scenario.events.iter().enumerate() {
            let event_path =
                format!("scenarioEvents.scenarios.{scenario_index}.events.{event_index}");
            for (image_index, image) in event.notice.images.iter().enumerate() {
                let reference = value(&image.attributes, "src").trim();
                if is_safe_media_path(reference, "event_images/", &["png", "jpg", "jpeg", "webp"])
                    && !inventory.contains(reference)
                {
                    push_error(
                        &mut issues,
                        "EVENT_ASSET_REFERENCE_MISSING",
                        format!("事件图片资源不存在：{reference}"),
                        format!("{event_path}.notice.images.{image_index}.attributes.src"),
                    );
                }
            }
            for name in ["background", "popupBackground"] {
                let reference = value(&event.notice.attributes, name).trim();
                if !reference.is_empty()
                    && is_safe_media_path(
                        reference,
                        "event_media/",
                        &["png", "jpg", "jpeg", "webp"],
                    )
                    && !inventory.contains(reference)
                {
                    push_error(
                        &mut issues,
                        "EVENT_ASSET_REFERENCE_MISSING",
                        format!("事件媒体资源不存在：{reference}"),
                        format!("{event_path}.notice.attributes.{name}"),
                    );
                }
            }
            let audio = value(&event.notice.attributes, "audio").trim();
            if !audio.is_empty()
                && is_safe_media_path(audio, "event_media/", &["mp3", "ogg", "wav"])
                && !inventory.contains(audio)
            {
                push_error(
                    &mut issues,
                    "EVENT_ASSET_REFERENCE_MISSING",
                    format!("事件音频资源不存在：{audio}"),
                    format!("{event_path}.notice.attributes.audio"),
                );
            }
        }
    }
    issues
}

pub fn validate_event_popup_asset_references(
    layout: Option<&CanonicalEventPopupLayout>,
    assets: &[EventAssetSummary],
) -> Vec<ValidationIssue> {
    let Some(layout) = layout else {
        return Vec::new();
    };
    let inventory = assets
        .iter()
        .map(|asset| asset.relative_path.as_str())
        .collect::<BTreeSet<_>>();
    let mut issues = Vec::new();
    let mut references = Vec::new();
    collect_popup_style_asset_references(
        "eventPopupLayout.system",
        &layout.background,
        &layout.element_assets,
        &layout.choice_style,
        &layout.confirm_style,
        &mut references,
    );
    for (index, style) in layout.styles.iter().enumerate() {
        collect_popup_style_asset_references(
            &format!("eventPopupLayout.styles[{index}]"),
            &style.background,
            &style.element_assets,
            &style.choice_style,
            &style.confirm_style,
            &mut references,
        );
    }
    for (field, reference) in references {
        if !reference.is_empty() && !inventory.contains(reference) {
            push_error(
                &mut issues,
                "EVENT_POPUP_ASSET_REFERENCE_MISSING",
                format!("事件弹窗资源不存在：{reference}"),
                field,
            );
        }
    }
    issues
}

pub fn validate_event_popup_style_references(
    document: &CanonicalScenarioEvents,
    layout: Option<&CanonicalEventPopupLayout>,
) -> Vec<ValidationIssue> {
    let mut ids = BTreeSet::from(["system"]);
    if let Some(layout) = layout {
        ids.extend(layout.styles.iter().map(|style| style.id.as_str()));
    }
    let mut issues = Vec::new();
    for (scenario_index, scenario) in document.scenarios.iter().enumerate() {
        for (event_index, event) in scenario.events.iter().enumerate() {
            let style = value(&event.notice.attributes, "popupStyle").trim();
            if style.is_empty() || ids.contains(style) {
                continue;
            }
            push_error(
                &mut issues,
                "EVENT_POPUP_STYLE_REFERENCE_MISSING",
                format!("事件引用的弹窗样式不存在：{style}"),
                format!(
                    "scenarios[{scenario_index}].events[{event_index}].notice.attributes.popupStyle"
                ),
            );
        }
    }
    issues
}

fn collect_popup_style_asset_references<'a>(
    field: &str,
    background: &'a str,
    elements: &'a domain::EventPopupElementAssets,
    choice: &'a domain::EventPopupChoiceStyle,
    confirm: &'a domain::EventPopupConfirmStyle,
    target: &mut Vec<(String, &'a str)>,
) {
    target.push((format!("{field}.background"), background));
    for (name, reference) in [
        ("image", elements.image.as_str()),
        ("title", elements.title.as_str()),
        ("body", elements.body.as_str()),
        ("effect", elements.effect.as_str()),
        ("choices", elements.choices.as_str()),
        ("confirm", elements.confirm.as_str()),
    ] {
        target.push((format!("{field}.elementAssets.{name}"), reference));
    }
    if choice.fill_mode == EventPopupChoiceFillMode::Image {
        target.push((format!("{field}.choiceStyle.asset"), choice.asset.as_str()));
    }
    if confirm.mode == EventPopupConfirmMode::Image {
        target.push((format!("{field}.confirmStyle.asset"), confirm.asset.as_str()));
    }
}

pub fn has_scenario_event_errors(document: &CanonicalScenarioEvents) -> bool {
    validate_scenario_events(document)
        .iter()
        .any(|issue| issue.level == domain::IssueLevel::Error)
}

fn validate_scenario_binding(
    scenario: &CanonicalEventScenario,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let attributes = &scenario.attributes;
    let key = first_nonempty(attributes, &["key", "id"]);
    let file = first_nonempty(attributes, &["file", "name"]);
    let series = value(attributes, "series").trim();
    let level = value(attributes, "level").trim();
    if key.is_empty() && file.is_empty() && (series.is_empty() || level.is_empty()) {
        push_error(
            issues,
            "EVENT_SCENARIO_SELECTOR_MISSING",
            "场景绑定必须提供 key/id、file/name 或完整的 series + level",
            format!("{path}.attributes"),
        );
    }
    let file_value = value(attributes, "file").trim();
    let name_value = value(attributes, "name").trim();
    if !file_value.is_empty() && !name_value.is_empty() && file_value != name_value {
        push_error(
            issues,
            "EVENT_SCENARIO_FILE_MISMATCH",
            "scenario 的 file 与 name 同时存在时必须完全一致",
            format!("{path}.attributes.name"),
        );
    }
    if !file.is_empty() && !(is_conquest_file(file) || is_battle_file(file)) {
        push_error(
            issues,
            "EVENT_SCENARIO_FILE_INVALID",
            "事件场景文件必须匹配 conquest_数字.xml 或 battle_系列数字.xml",
            format!("{path}.attributes.file"),
        );
    }
    if series.is_empty() != level.is_empty() {
        push_error(
            issues,
            "EVENT_SCENARIO_SERIES_INCOMPLETE",
            "战役场景匹配的 series 与 level 必须成对填写",
            format!("{path}.attributes.series"),
        );
    }
    if !level.is_empty() && parse_integer(level).is_none_or(|value| value < 0) {
        push_error(
            issues,
            "EVENT_SCENARIO_LEVEL_INVALID",
            "战役关卡 level 必须是非负整数",
            format!("{path}.attributes.level"),
        );
    }
    let mode = value(attributes, "mode").trim();
    if !mode.is_empty() && !matches!(mode, "conquest" | "battle" | "campaign") {
        push_error(
            issues,
            "EVENT_SCENARIO_MODE_INVALID",
            "场景绑定 mode 只能是 conquest、battle 或 campaign",
            format!("{path}.attributes.mode"),
        );
    }
    if scenario.extensions_present {
        push_info(
            issues,
            "EVENT_SCENARIO_EXTENSIONS_PRESERVED",
            "场景绑定含未知 XML 子节点；编辑器会在结构化事件写回时原样保留",
            path,
        );
    }
}

fn validate_event_scenario(
    scenario: &CanonicalEventScenario,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut event_ids = BTreeMap::<String, usize>::new();
    for (event_index, event) in scenario.events.iter().enumerate() {
        let event_path = format!("{path}.events.{event_index}");
        let id = event.id().trim();
        validate_identifier(id, "事件", &format!("{event_path}.attributes.id"), issues);
        if !id.is_empty() {
            if let Some(previous) = event_ids.insert(id.to_owned(), event_index) {
                push_error(
                    issues,
                    "DUPLICATE_EVENT_ID",
                    format!(
                        "事件 ID {id} 与第 {} 个事件重复，WC2 会忽略后加载项",
                        previous + 1
                    ),
                    format!("{event_path}.attributes.id"),
                );
            }
        }
    }

    let known_ids = event_ids.keys().cloned().collect::<BTreeSet<_>>();
    let choice_ids = scenario
        .events
        .iter()
        .filter_map(|event| {
            let id = event.id().trim();
            (!id.is_empty()).then(|| {
                (
                    id.to_owned(),
                    event
                        .choices
                        .iter()
                        .filter_map(|choice| {
                            let choice_id = value(&choice.attributes, "id").trim();
                            (!choice_id.is_empty()).then(|| choice_id.to_owned())
                        })
                        .collect::<BTreeSet<_>>(),
                )
            })
        })
        .collect::<BTreeMap<_, _>>();
    let mut graph = BTreeMap::<String, Vec<String>>::new();
    for (event_index, event) in scenario.events.iter().enumerate() {
        let event_path = format!("{path}.events.{event_index}");
        validate_event(event, &known_ids, &choice_ids, &event_path, issues);
        let id = event.id().trim();
        if id.is_empty() {
            continue;
        }
        let prerequisite = prerequisite_id(&event.attributes);
        if !prerequisite.is_empty() {
            graph
                .entry(prerequisite.to_owned())
                .or_default()
                .push(id.to_owned());
        }
    }
    validate_branch_groups(scenario, &event_ids, path, issues);
    let immediate_graph = immediate_event_control_graph(scenario);
    append_control_cycle_issues(&immediate_graph, &event_ids, path, issues);
    append_cycle_issues(&graph, &event_ids, path, issues);
}

fn validate_branch_groups(
    scenario: &CanonicalEventScenario,
    event_ids: &BTreeMap<String, usize>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut modes_by_parent = BTreeMap::<String, BTreeSet<String>>::new();
    for event in &scenario.events {
        let parent = prerequisite_id(&event.attributes).trim();
        if parent.is_empty() {
            continue;
        }
        let mode = match value(&event.attributes, "branchMode").trim() {
            "" => "exclusive",
            value => value,
        };
        modes_by_parent
            .entry(parent.to_owned())
            .or_default()
            .insert(mode.to_owned());
    }
    for (parent, modes) in modes_by_parent {
        if !(modes.contains("weighted") && modes.contains("exclusive")) {
            continue;
        }
        for event in &scenario.events {
            if prerequisite_id(&event.attributes).trim() != parent {
                continue;
            }
            if let Some(index) = event_ids.get(event.id().trim()) {
                push_error(
                    issues,
                    "EVENT_BRANCH_MODE_MIXED",
                    format!("父事件 {parent} 的同级分支不能混用 weighted 与 exclusive"),
                    format!("{path}.events.{index}.attributes.branchMode"),
                );
            }
        }
    }
}

fn immediate_event_control_graph(
    scenario: &CanonicalEventScenario,
) -> BTreeMap<String, Vec<String>> {
    let mut graph = BTreeMap::<String, Vec<String>>::new();
    for event in &scenario.events {
        let source = event.id().trim();
        if source.is_empty() {
            continue;
        }
        let mut targets = Vec::new();
        if value(&event.attributes, "failurePolicy") == "fallback" {
            let target = value(&event.attributes, "fallbackEventId").trim();
            if !target.is_empty() {
                targets.push(target.to_owned());
            }
        }
        for action in event
            .actions
            .iter()
            .chain(event.choices.iter().flat_map(|choice| choice.actions.iter()))
        {
            let action_type = value(&action.attributes, "type");
            let immediate = action_type == "resetEvent"
                || action_type == "queueEvent"
                    && optional_integer(&action.attributes, "delay")
                        .flatten()
                        .unwrap_or(0)
                        == 0;
            if !immediate {
                continue;
            }
            let target = first_nonempty(&action.attributes, &["eventId", "event"])
                .trim();
            if !target.is_empty() {
                targets.push(target.to_owned());
            }
        }
        graph.insert(source.to_owned(), targets);
    }
    graph
}

fn append_control_cycle_issues(
    graph: &BTreeMap<String, Vec<String>>,
    event_ids: &BTreeMap<String, usize>,
    scenario_path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    fn visit(
        id: &str,
        graph: &BTreeMap<String, Vec<String>>,
        state: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
        cycles: &mut BTreeSet<String>,
    ) {
        match state.get(id).copied().unwrap_or(0) {
            2 => return,
            1 => {
                if let Some(start) = stack.iter().position(|value| value == id) {
                    cycles.extend(stack[start..].iter().cloned());
                }
                return;
            }
            _ => {}
        }
        state.insert(id.to_owned(), 1);
        stack.push(id.to_owned());
        for next in graph.get(id).into_iter().flatten() {
            if graph.contains_key(next) {
                visit(next, graph, state, stack, cycles);
            }
        }
        stack.pop();
        state.insert(id.to_owned(), 2);
    }

    let mut state = BTreeMap::new();
    let mut stack = Vec::new();
    let mut cycles = BTreeSet::new();
    for id in graph.keys() {
        visit(id, graph, &mut state, &mut stack, &mut cycles);
    }
    for id in cycles {
        if let Some(index) = event_ids.get(&id) {
            push_error(
                issues,
                "EVENT_CONTROL_CYCLE",
                format!("事件 {id} 的零延迟控制动作形成循环"),
                format!("{scenario_path}.events.{index}.actions"),
            );
        }
    }
}

fn validate_event(
    event: &CanonicalEventDefinition,
    known_ids: &BTreeSet<String>,
    choice_ids: &BTreeMap<String, BTreeSet<String>>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let event_type = normalized_event_type(value(&event.attributes, "type"));
    if event_type.is_empty() {
        push_error(
            issues,
            "EVENT_TYPE_INVALID",
            "事件类型只能是 opening、condition、chain、decision 或 choice",
            format!("{path}.attributes.type"),
        );
    }
    validate_binary_attribute(&event.attributes, "once", path, issues);
    validate_binary_attribute(&event.attributes, "hidden", path, issues);
    validate_binary_attribute(&event.attributes, "enabled", path, issues);
    validate_binary_attribute(
        &event.choices_attributes,
        "enabled",
        &format!("{path}.choices"),
        issues,
    );
    validate_optional_integer(&event.attributes, "priority", None, None, path, issues);
    let cooldown = validate_integer_with_default(
        &event.attributes,
        "cooldown",
        0,
        Some(0),
        None,
        path,
        issues,
    );
    let delay =
        validate_integer_with_default(&event.attributes, "delay", 0, Some(0), None, path, issues);
    let prerequisite = prerequisite_id(&event.attributes);
    validate_reference(
        prerequisite,
        event.id(),
        known_ids,
        "前置事件",
        &format!("{path}.attributes.prerequisite"),
        issues,
    );
    if !value(&event.attributes, "next").trim().is_empty()
        || !value(&event.attributes, "nextEventId").trim().is_empty()
    {
        push_error(
            issues,
            "EVENT_NEXT_UNSUPPORTED",
            "当前 WC2 loader 不读取 next/nextEventId；必须改用 prerequisite 或显式动作",
            format!("{path}.attributes.next"),
        );
    }
    if !prerequisite.is_empty() && (cooldown != Some(0) || value(&event.attributes, "once") != "1")
    {
        push_error(
            issues,
            "EVENT_CHAIN_STATE_IMPLICIT",
            "带前置事件的子事件必须显式设置 once=1 且 cooldown=0，避免运行时隐式改写",
            format!("{path}.attributes.once"),
        );
    }
    if prerequisite.is_empty() && delay.is_some_and(|value| value != 0) {
        push_error(
            issues,
            "EVENT_DELAY_WITHOUT_PARENT",
            "没有前置事件时 delay 不生效，必须设为 0",
            format!("{path}.attributes.delay"),
        );
    }
    if event_type == "chain" && prerequisite.is_empty() {
        push_error(
            issues,
            "EVENT_CHAIN_PARENT_MISSING",
            "chain 事件必须选择直接父事件",
            format!("{path}.attributes.prerequisite"),
        );
    }
    if event_type == "decision" && (cooldown != Some(0) || value(&event.attributes, "once") != "1")
    {
        push_error(
            issues,
            "EVENT_DECISION_STATE_IMPLICIT",
            "决议事件必须显式设置 once=1 且 cooldown=0",
            format!("{path}.attributes.once"),
        );
    }

    validate_event_execution_policy(event, prerequisite, known_ids, path, issues);

    validate_trigger(event, known_ids, choice_ids, path, issues);
    validate_notice(event, event_type, path, issues);
    validate_conditions(event, known_ids, choice_ids, path, issues);

    if matches!(event_type, "condition" | "decision") && !event.has_trigger_rule() {
        push_error(
            issues,
            "EVENT_TRIGGER_RULE_MISSING",
            "事件必须启用开局、回合、国家、条件或前置事件中的至少一种触发方式",
            format!("{path}.triggerAttributes"),
        );
    }
    if event_type != "decision" {
        let notice_enabled = parse_binary(value(&event.notice.attributes, "enabled"))
            .unwrap_or_else(|| {
                !value(&event.notice.attributes, "title").trim().is_empty()
                    && !value(&event.notice.attributes, "body").trim().is_empty()
            });
        let narrative_only = notice_enabled
            && !value(&event.notice.attributes, "title").trim().is_empty()
            && !value(&event.notice.attributes, "body").trim().is_empty();
        if event.actions.is_empty() && !narrative_only {
            push_error(
                issues,
                "EVENT_ACTION_MISSING",
                "事件必须至少设置一个动作，或配置完整且启用的叙事弹窗",
                format!("{path}.actions"),
            );
        }
        validate_actions(
            &event.actions,
            known_ids,
            event.id(),
            &format!("{path}.actions"),
            issues,
        );
    } else {
        validate_choices(event, known_ids, event.id(), path, issues);
    }
    if event.extension_locked {
        push_info(
            issues,
            "EVENT_EXTENSION_LOCKED",
            "该事件含未知 XML 子节点；编辑器将保留原节点并阻止覆盖扩展的修改",
            path,
        );
    }
}

fn validate_event_execution_policy(
    event: &CanonicalEventDefinition,
    prerequisite: &str,
    known_ids: &BTreeSet<String>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let branch_mode = match value(&event.attributes, "branchMode").trim() {
        "" => "exclusive",
        mode => mode,
    };
    if !matches!(branch_mode, "exclusive" | "independent" | "weighted") {
        push_error(
            issues,
            "EVENT_BRANCH_MODE_INVALID",
            "branchMode 只能是 exclusive、independent 或 weighted",
            format!("{path}.attributes.branchMode"),
        );
    }
    if prerequisite.is_empty() && branch_mode != "exclusive" {
        push_error(
            issues,
            "EVENT_BRANCH_PARENT_MISSING",
            "非互斥分支模式必须先选择前置事件",
            format!("{path}.attributes.branchMode"),
        );
    }
    let weight = validate_integer_with_default(
        &event.attributes,
        "weight",
        1,
        Some(1),
        Some(1_000_000),
        path,
        issues,
    );
    if branch_mode != "weighted" && !value(&event.attributes, "weight").trim().is_empty() {
        push_warning(
            issues,
            "EVENT_BRANCH_WEIGHT_IGNORED",
            "只有 weighted 分支会读取 weight，当前值会被忽略",
            format!("{path}.attributes.weight"),
        );
    }
    let _ = weight;

    let failure_policy = match value(&event.attributes, "failurePolicy").trim() {
        "" => "wait",
        policy => policy,
    };
    if !matches!(failure_policy, "wait" | "skip" | "cancel" | "fallback") {
        push_error(
            issues,
            "EVENT_FAILURE_POLICY_INVALID",
            "failurePolicy 只能是 wait、skip、cancel 或 fallback",
            format!("{path}.attributes.failurePolicy"),
        );
    }
    let timeout = validate_integer_with_default(
        &event.attributes,
        "failureTimeout",
        0,
        Some(0),
        Some(999),
        path,
        issues,
    );
    if failure_policy != "wait" && timeout.is_some_and(|value| value != 0) {
        push_warning(
            issues,
            "EVENT_FAILURE_TIMEOUT_IGNORED",
            "只有 wait 策略会读取 failureTimeout，当前值会被忽略",
            format!("{path}.attributes.failureTimeout"),
        );
    }
    let fallback = value(&event.attributes, "fallbackEventId").trim();
    if failure_policy == "fallback" {
        validate_reference(
            fallback,
            event.id(),
            known_ids,
            "备用事件",
            &format!("{path}.attributes.fallbackEventId"),
            issues,
        );
        if fallback.is_empty() {
            push_error(
                issues,
                "EVENT_FALLBACK_MISSING",
                "fallback 策略必须指定备用事件",
                format!("{path}.attributes.fallbackEventId"),
            );
        }
    } else if !fallback.is_empty() {
        push_warning(
            issues,
            "EVENT_FALLBACK_IGNORED",
            "只有 fallback 策略会读取 fallbackEventId，当前值会被忽略",
            format!("{path}.attributes.fallbackEventId"),
        );
    }
}

fn validate_trigger(
    event: &CanonicalEventDefinition,
    known_ids: &BTreeSet<String>,
    choice_ids: &BTreeMap<String, BTreeSet<String>>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let trigger = &event.trigger_attributes;
    let chance = trigger
        .get("chance")
        .or_else(|| event.attributes.get("chance"))
        .map(String::as_str)
        .unwrap_or("100");
    if parse_integer(chance).is_none_or(|value| !(1..=100).contains(&value)) {
        push_error(
            issues,
            "EVENT_CHANCE_INVALID",
            "事件触发概率必须是 1 到 100 的整数",
            format!("{path}.triggerAttributes.chance"),
        );
    }
    let period = trigger
        .get("period")
        .or_else(|| event.attributes.get("period"))
        .map(String::as_str)
        .unwrap_or("0");
    if parse_integer(period).is_none_or(|value| value < 0) {
        push_error(
            issues,
            "EVENT_TRIGGER_INTEGER_INVALID",
            "触发字段 period 必须是非负整数",
            format!("{path}.triggerAttributes.period"),
        );
    }
    let sustain = value(trigger, "sustainTurns").trim();
    if !sustain.is_empty() && parse_integer(sustain).is_none_or(|value| !(1..=999).contains(&value))
    {
        push_error(
            issues,
            "EVENT_SUSTAIN_INVALID",
            "持续触发回合 sustainTurns 必须是 1 到 999 的整数",
            format!("{path}.triggerAttributes.sustainTurns"),
        );
    }
    validate_round_field(
        trigger
            .get("round")
            .or_else(|| event.attributes.get("round"))
            .map(String::as_str),
        &format!("{path}.triggerAttributes.round"),
        issues,
    );
    validate_round_list(
        trigger
            .get("rounds")
            .or_else(|| event.attributes.get("rounds"))
            .map(String::as_str),
        &format!("{path}.triggerAttributes.rounds"),
        issues,
    );
    let random_start = fallback_integer(trigger, &event.attributes, "randomStart", -1);
    let random_end = fallback_integer(trigger, &event.attributes, "randomEnd", -1);
    if random_start.is_none_or(|value| value < -1) || random_end.is_none_or(|value| value < -1) {
        push_error(
            issues,
            "EVENT_RANDOM_RANGE_INVALID",
            "随机触发回合必须为 -1 或非负整数",
            format!("{path}.triggerAttributes.randomStart"),
        );
    } else if let (Some(start), Some(end)) = (random_start, random_end) {
        if start >= 0 && end >= 0 && end < start {
            push_error(
                issues,
                "EVENT_RANDOM_RANGE_REVERSED",
                "随机触发结束回合不能小于开始回合",
                format!("{path}.triggerAttributes.randomEnd"),
            );
        } else if (start == -1) != (end == -1) {
            push_error(
                issues,
                "EVENT_RANDOM_RANGE_INCOMPLETE",
                "randomStart 与 randomEnd 必须同时启用或同时设为 -1",
                format!("{path}.triggerAttributes.randomEnd"),
            );
        }
    }

    let mode = value(trigger, "mode").trim();
    let phase = value(trigger, "phase").trim();
    const MODES: &[&str] = &[
        "opening", "exact", "rounds", "periodic", "random", "conditions", "lifecycle",
    ];
    const PHASES: &[&str] = &[
        "roundStart", "countryTurnStart", "countryTurnEnd", "territoryChanged",
        "countryDefeated", "unitSpawned", "unitRemoved", "combatResolved",
        "constructionChanged", "eventResolved",
    ];
    if !mode.is_empty() && !MODES.contains(&mode) {
        push_error(
            issues,
            "EVENT_TRIGGER_MODE_INVALID",
            "mode 不是受支持的互斥触发模式",
            format!("{path}.triggerAttributes.mode"),
        );
    }
    if !phase.is_empty() && !PHASES.contains(&phase) {
        push_error(
            issues,
            "EVENT_LIFECYCLE_PHASE_INVALID",
            "phase 不是游戏运行时支持的生命周期阶段",
            format!("{path}.triggerAttributes.phase"),
        );
    }
    for (name, maximum_bytes) in [
        ("country", 15usize),
        ("sourceCountry", 15),
        ("targetCountry", 15),
        ("eventId", 63),
        ("choiceId", 63),
        ("army", 63),
    ] {
        let raw = value(trigger, name);
        if !raw.is_empty()
            && (raw.trim() != raw
                || raw.len() > maximum_bytes
                || raw.chars().any(char::is_control))
        {
            push_error(
                issues,
                "EVENT_TRIGGER_TEXT_INVALID",
                format!("触发字段 {name} 超出游戏运行时长度或包含无效字符"),
                format!("{path}.triggerAttributes.{name}"),
            );
        }
    }

    let effective_round = fallback_integer(trigger, &event.attributes, "round", -1);
    let effective_period = fallback_integer(trigger, &event.attributes, "period", 0);
    let effective_rounds = trigger
        .get("rounds")
        .or_else(|| event.attributes.get("rounds"))
        .and_then(|raw| split_integers(raw).ok())
        .unwrap_or_default();
    let active_round = effective_round.is_some_and(|value| value >= 0);
    let active_period = effective_period.is_some_and(|value| value > 0);
    let active_rounds = !effective_rounds.is_empty();
    let active_random = random_start.is_some_and(|value| value >= 0)
        || random_end.is_some_and(|value| value >= 0);
    let schedule_valid = match mode {
        "" => true,
        "opening" => effective_round == Some(0) && !active_rounds && !active_period && !active_random,
        "exact" => effective_round.is_some_and(|value| value > 0)
            && !active_rounds && !active_period && !active_random,
        "rounds" => !active_round && !active_period && !active_random
            && !effective_rounds.is_empty()
            && effective_rounds.iter().all(|round| *round > 0),
        "periodic" => effective_round.is_some_and(|value| value > 0)
            && effective_period.is_some_and(|value| value > 0)
            && !active_rounds && !active_random,
        "random" => !active_round && !active_rounds && !active_period
            && random_start.is_some_and(|value| value > 0)
            && random_end.is_some_and(|value| value >= random_start.unwrap_or(i32::MAX)),
        "conditions" | "lifecycle" => !active_round && !active_rounds && !active_period && !active_random,
        _ => false,
    };
    if !schedule_valid {
        push_error(
            issues,
            "EVENT_TRIGGER_MODE_CONFLICT",
            "触发模式与 round、rounds、period 或随机区间字段冲突",
            format!("{path}.triggerAttributes.mode"),
        );
    }
    if mode == "lifecycle" && !PHASES.contains(&phase) {
        push_error(
            issues,
            "EVENT_LIFECYCLE_PHASE_REQUIRED",
            "lifecycle 模式必须选择受支持的 phase",
            format!("{path}.triggerAttributes.phase"),
        );
    }
    let lifecycle_fields = ["area", "sourceCountry", "targetCountry", "eventId", "choiceId", "army"];
    if mode != "lifecycle"
        && lifecycle_fields.iter().any(|name| !value(trigger, name).trim().is_empty())
    {
        push_error(
            issues,
            "EVENT_LIFECYCLE_FILTER_WITHOUT_MODE",
            "生命周期过滤字段只能在 lifecycle 模式使用",
            format!("{path}.triggerAttributes"),
        );
    }
    if mode == "lifecycle" {
        validate_optional_integer(trigger, "area", Some(0), None, &format!("{path}.trigger"), issues);
        for name in ["area", "sourceCountry", "targetCountry", "eventId", "choiceId", "army"] {
            if !value(trigger, name).trim().is_empty() && !lifecycle_filter_allowed(phase, name) {
                push_error(
                    issues,
                    "EVENT_LIFECYCLE_FILTER_INVALID",
                    format!("{name} 不能用于生命周期阶段 {phase}"),
                    format!("{path}.triggerAttributes.{name}"),
                );
            }
        }
        let target_event = value(trigger, "eventId").trim();
        validate_reference(
            target_event,
            event.id(),
            known_ids,
            "生命周期事件过滤",
            &format!("{path}.triggerAttributes.eventId"),
            issues,
        );
        let choice_id = value(trigger, "choiceId").trim();
        if !choice_id.is_empty() {
            if target_event.is_empty() {
                push_error(
                    issues,
                    "EVENT_LIFECYCLE_CHOICE_EVENT_MISSING",
                    "按选项过滤时必须同时指定 eventId",
                    format!("{path}.triggerAttributes.choiceId"),
                );
            } else if !choice_ids.get(target_event).is_some_and(|ids| ids.contains(choice_id)) {
                push_error(
                    issues,
                    "EVENT_LIFECYCLE_CHOICE_UNKNOWN",
                    format!("目标事件不存在选项 {choice_id}"),
                    format!("{path}.triggerAttributes.choiceId"),
                );
            }
        }
    }
    if parse_integer(sustain).is_some_and(|turns| turns > 1)
        && matches!(mode, "opening" | "exact" | "rounds" | "random" | "lifecycle")
    {
        push_error(
            issues,
            "EVENT_SUSTAIN_MODE_CONFLICT",
            "单次或边沿触发模式不能持续满足多个回合",
            format!("{path}.triggerAttributes.sustainTurns"),
        );
    }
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

fn validate_notice(
    event: &CanonicalEventDefinition,
    event_type: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let attributes = &event.notice.attributes;
    let title = value(attributes, "title").trim();
    let body = value(attributes, "body").trim();
    let enabled = parse_binary(value(attributes, "enabled"));
    if !value(attributes, "enabled").is_empty() && enabled.is_none() {
        push_error(
            issues,
            "EVENT_NOTICE_ENABLED_INVALID",
            "事件弹窗 enabled 只能是 0、1、false 或 true",
            format!("{path}.notice.attributes.enabled"),
        );
    }
    if title.is_empty() != body.is_empty() {
        push_error(
            issues,
            "EVENT_NOTICE_INCOMPLETE",
            "事件弹窗标题和正文必须同时填写或同时留空",
            format!("{path}.notice.attributes.title"),
        );
    }
    let visible = enabled.unwrap_or(!title.is_empty() || !body.is_empty());
    if visible && (title.is_empty() || body.is_empty()) {
        push_error(
            issues,
            "EVENT_NOTICE_TEXT_REQUIRED",
            "已开启事件弹窗时必须填写标题和正文",
            format!("{path}.notice.attributes.body"),
        );
    }
    if event_type == "decision" && (!visible || title.is_empty() || body.is_empty()) {
        push_error(
            issues,
            "EVENT_DECISION_NOTICE_REQUIRED",
            "决议事件必须启用并完整配置可见弹窗",
            format!("{path}.notice"),
        );
    }
    if event.notice.images.len() > 3 {
        push_error(
            issues,
            "EVENT_NOTICE_IMAGE_LIMIT",
            "事件弹窗最多只能配置 3 张图片",
            format!("{path}.notice.images"),
        );
    }
    for (index, image) in event.notice.images.iter().enumerate() {
        let image_path = format!("{path}.notice.images.{index}");
        if !is_safe_media_path(
            value(&image.attributes, "src"),
            "event_images/",
            &["png", "jpg", "jpeg", "webp"],
        ) {
            push_error(
                issues,
                "EVENT_NOTICE_IMAGE_PATH_INVALID",
                "事件图片必须位于 event_images/，且使用 PNG、JPG 或 WebP",
                format!("{image_path}.attributes.src"),
            );
        }
        if !matches!(value(&image.attributes, "fit"), "cover" | "contain") {
            push_error(
                issues,
                "EVENT_NOTICE_IMAGE_FIT_INVALID",
                "事件图片 fit 只能是 cover 或 contain",
                format!("{image_path}.attributes.fit"),
            );
        }
    }
    for name in ["background", "popupBackground"] {
        let media = value(attributes, name).trim();
        if !media.is_empty()
            && !is_safe_media_path(media, "event_media/", &["png", "jpg", "jpeg", "webp"])
        {
            push_error(
                issues,
                "EVENT_MEDIA_IMAGE_PATH_INVALID",
                format!("事件媒体 {name} 必须位于 event_media/，且使用受支持图片格式"),
                format!("{path}.notice.attributes.{name}"),
            );
        }
    }
    let audio = value(attributes, "audio").trim();
    if !audio.is_empty() && !is_safe_media_path(audio, "event_media/", &["mp3", "ogg", "wav"]) {
        push_error(
            issues,
            "EVENT_MEDIA_AUDIO_PATH_INVALID",
            "事件音频必须位于 event_media/，且使用 MP3、OGG 或 WAV",
            format!("{path}.notice.attributes.audio"),
        );
    }
    let audio_mode = value(attributes, "audioMode").trim();
    if !audio_mode.is_empty() && !matches!(audio_mode, "bgm" | "effect") {
        push_error(
            issues,
            "EVENT_AUDIO_MODE_INVALID",
            "audioMode 只能是 bgm 或 effect",
            format!("{path}.notice.attributes.audioMode"),
        );
    }
    let stop_policy = value(attributes, "audioStopPolicy").trim();
    if !stop_policy.is_empty() && !is_supported_audio_stop_policy(stop_policy) {
        push_error(
            issues,
            "EVENT_AUDIO_STOP_POLICY_INVALID",
            "audioStopPolicy 不受 WC2 支持",
            format!("{path}.notice.attributes.audioStopPolicy"),
        );
    }
    let bgm_policy = value(attributes, "bgmPolicy").trim();
    if !bgm_policy.is_empty() && !matches!(bgm_policy, "restore" | "keep") {
        push_error(
            issues,
            "EVENT_BGM_POLICY_INVALID",
            "bgmPolicy 只能是 restore 或 keep",
            format!("{path}.notice.attributes.bgmPolicy"),
        );
    }
    if !stop_policy.is_empty() && !bgm_policy.is_empty() {
        let expected = if stop_policy == "popupClose" {
            "restore"
        } else {
            "keep"
        };
        if bgm_policy != expected {
            push_error(
                issues,
                "EVENT_AUDIO_POLICY_CONFLICT",
                "bgmPolicy 与 audioStopPolicy 冲突，WC2 会隐式覆盖前者",
                format!("{path}.notice.attributes.bgmPolicy"),
            );
        }
    }
    let duration = value(attributes, "audioDurationTurns").trim();
    if !duration.is_empty()
        && parse_integer(duration).is_none_or(|value| !(1..=999).contains(&value))
    {
        push_error(
            issues,
            "EVENT_AUDIO_DURATION_INVALID",
            "audioDurationTurns 必须是 1 到 999 的整数",
            format!("{path}.notice.attributes.audioDurationTurns"),
        );
    }
    validate_binary_attribute(attributes, "audioLoop", &format!("{path}.notice"), issues);
}

fn is_supported_audio_stop_policy(value: &str) -> bool {
    matches!(
        value,
        "popupClose" | "duration" | "nextEvent" | "nextAudio" | "gameEnd"
    )
}

fn validate_conditions(
    event: &CanonicalEventDefinition,
    known_ids: &BTreeSet<String>,
    choice_ids: &BTreeMap<String, BTreeSet<String>>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let join = value(&event.conditions_attributes, "join").trim();
    if !join.is_empty() && !matches!(join, "all" | "any") {
        push_error(
            issues,
            "EVENT_CONDITION_JOIN_INVALID",
            "条件组合 join 只能是 all 或 any",
            format!("{path}.conditionsAttributes.join"),
        );
    }
    let mut ids = BTreeSet::new();
    let mut groups = BTreeMap::<String, String>::new();
    let mut memberships = Vec::<(String, String, String)>::new();
    for (index, condition) in event.conditions.iter().enumerate() {
        let condition_path = format!("{path}.conditions.{index}");
        let attributes = &condition.attributes;
        let id = value(attributes, "id").trim();
        validate_identifier(
            id,
            "条件",
            &format!("{condition_path}.attributes.id"),
            issues,
        );
        if !id.is_empty() && !ids.insert(id.to_owned()) {
            push_error(
                issues,
                "DUPLICATE_EVENT_CONDITION_ID",
                format!("条件 ID {id} 在同一事件中重复"),
                format!("{condition_path}.attributes.id"),
            );
        }
        let condition_type = value(attributes, "type");
        if !CONDITION_TYPES.contains(&condition_type) {
            push_error(
                issues,
                "EVENT_CONDITION_TYPE_INVALID",
                format!("未知事件条件类型 {condition_type}"),
                format!("{condition_path}.attributes.type"),
            );
            continue;
        }
        validate_binary_attribute(attributes, "negate", &condition_path, issues);
        let membership = if condition_type == "conditionGroup" {
            first_nonempty(attributes, &["parent", "group"])
        } else {
            value(attributes, "group")
        }
        .trim();
        if !membership.is_empty() {
            memberships.push((id.to_owned(), membership.to_owned(), condition_path.clone()));
        }
        if condition_type == "conditionGroup" {
            let group_join = value(attributes, "join").trim();
            if !matches!(group_join, "all" | "any") {
                push_error(
                    issues,
                    "EVENT_CONDITION_GROUP_JOIN_INVALID",
                    "条件组 join 只能是 all 或 any",
                    format!("{condition_path}.attributes.join"),
                );
            }
            if !id.is_empty() {
                groups.insert(id.to_owned(), membership.to_owned());
            }
            continue;
        }
        if matches!(
            condition_type,
            "areaOwner" | "areaOwnerChanged" | "areaEncircled" | "areaEncirclementChanged"
        ) && parse_binary(value(attributes, "negate")) == Some(true)
        {
            push_error(
                issues,
                "EVENT_CONDITION_REDUNDANT_NEGATE",
                "该条件已有方向选项，不能再叠加 negate；请直接切换条件方向",
                format!("{condition_path}.attributes.negate"),
            );
        }
        if condition_uses_country(condition_type) {
            require_nonempty(
                attributes,
                "country",
                "条件必须引用国家",
                &condition_path,
                issues,
            );
        }
        if condition_uses_area(condition_type) {
            validate_required_integer(attributes, "area", Some(0), None, &condition_path, issues);
            validate_binary_attribute(attributes, "owned", &condition_path, issues);
        }
        if condition_uses_range(condition_type) {
            let minimum = validate_required_integer(
                attributes,
                "min",
                Some(0),
                None,
                &condition_path,
                issues,
            );
            let maximum = validate_required_integer(
                attributes,
                "max",
                Some(0),
                None,
                &condition_path,
                issues,
            );
            if let (Some(minimum), Some(maximum)) = (minimum, maximum) {
                if maximum < minimum {
                    push_error(
                        issues,
                        "EVENT_CONDITION_RANGE_REVERSED",
                        "条件范围最大值不能小于最小值",
                        format!("{condition_path}.attributes.max"),
                    );
                }
            }
        } else if condition_uses_amount(condition_type) {
            let maximum = if matches!(
                condition_type,
                "countryLandBelow" | "countryLandPercentAtLeast"
            ) {
                Some(100)
            } else {
                None
            };
            validate_required_integer(
                attributes,
                "amount",
                Some(0),
                maximum,
                &condition_path,
                issues,
            );
        }
        if condition_type == "roundPeriodic" {
            validate_required_integer(attributes, "period", Some(1), None, &condition_path, issues);
        }
        match condition_type {
            "variableCompare" => {
                validate_variable_key(attributes, "key", &condition_path, issues);
                let value_type = value(attributes, "valueType");
                if !matches!(value_type, "integer" | "boolean" | "string") {
                    push_error(
                        issues,
                        "EVENT_VARIABLE_TYPE_INVALID",
                        "变量类型只能是 integer、boolean 或 string",
                        format!("{condition_path}.attributes.valueType"),
                    );
                }
                validate_comparison(attributes, &condition_path, issues);
                let expected = value(attributes, "value");
                let valid_value = match value_type {
                    "integer" => parse_integer(expected).is_some(),
                    "boolean" => parse_binary(expected).is_some(),
                    "string" => expected.len() <= 256,
                    _ => false,
                };
                if !valid_value || value_type == "string" && !matches!(value(attributes, "operator"), "eq" | "ne") {
                    push_error(
                        issues,
                        "EVENT_VARIABLE_VALUE_INVALID",
                        "变量比较值或比较符与变量类型不兼容",
                        format!("{condition_path}.attributes.value"),
                    );
                }
            }
            "eventChoice" => {
                let target = first_nonempty(attributes, &["eventId", "event"]);
                validate_reference(
                    target,
                    event.id(),
                    known_ids,
                    "决议结果事件",
                    &format!("{condition_path}.attributes.eventId"),
                    issues,
                );
                let choice_id = value(attributes, "choiceId").trim();
                if choice_id.is_empty()
                    || !choice_ids.get(target).is_some_and(|ids| ids.contains(choice_id))
                {
                    push_error(
                        issues,
                        "EVENT_CHOICE_REFERENCE_INVALID",
                        format!("目标事件不存在选项 {choice_id}"),
                        format!("{condition_path}.attributes.choiceId"),
                    );
                }
            }
            "armyProperty" => validate_army_property_condition(attributes, &condition_path, issues),
            "countryProperty" => {
                const PROPERTIES: &[&str] = &[
                    "land", "capitalCount", "money", "industry", "tech", "ai", "defeated",
                    "alliance", "commanderLevel", "commanderAlive", "commanderTurn",
                    "medalLevel", "cardCooldown", "cardTimes",
                ];
                if !PROPERTIES.contains(&value(attributes, "property")) {
                    push_error(
                        issues,
                        "EVENT_COUNTRY_PROPERTY_INVALID",
                        "国家属性不受游戏运行时支持",
                        format!("{condition_path}.attributes.property"),
                    );
                }
                validate_property_index(attributes, &condition_path, issues);
                validate_comparison(attributes, &condition_path, issues);
                validate_required_integer(attributes, "value", None, None, &condition_path, issues);
            }
            "areaProperty" => {
                const PROPERTIES: &[&str] = &[
                    "ownerAlliance", "constructionType", "constructionLevel", "installation",
                    "areaType", "armyCount", "enabled", "sea", "tax",
                ];
                if !PROPERTIES.contains(&value(attributes, "property")) {
                    push_error(
                        issues,
                        "EVENT_AREA_PROPERTY_INVALID",
                        "地区属性不受游戏运行时支持",
                        format!("{condition_path}.attributes.property"),
                    );
                }
                validate_comparison(attributes, &condition_path, issues);
                validate_required_integer(attributes, "value", None, None, &condition_path, issues);
            }
            "diplomacyState" => {
                let left = value(attributes, "allianceA");
                let right = value(attributes, "allianceB");
                if !is_valid_diplomacy_alliance(left)
                    || !is_valid_diplomacy_alliance(right)
                    || left == right
                {
                    push_error(
                        issues,
                        "EVENT_DIPLOMACY_CONDITION_INVALID",
                        "外交条件必须选择两个不同的非中立阵营",
                        format!("{condition_path}.attributes.allianceA"),
                    );
                }
                if !matches!(value(attributes, "relation"), "war" | "peace" | "alliance") {
                    push_error(
                        issues,
                        "EVENT_DIPLOMACY_RELATION_INVALID",
                        "外交关系只能是 war、peace 或 alliance",
                        format!("{condition_path}.attributes.relation"),
                    );
                }
            }
            _ => {}
        }
    }

    let mut child_counts = groups
        .keys()
        .map(|id| (id.clone(), 0usize))
        .collect::<BTreeMap<_, _>>();
    for (_, group_id, condition_path) in &memberships {
        if let Some(count) = child_counts.get_mut(group_id) {
            *count += 1;
        } else {
            push_error(
                issues,
                "EVENT_CONDITION_GROUP_UNKNOWN",
                format!("条件引用了不存在的条件组 {group_id}"),
                format!("{condition_path}.attributes.group"),
            );
        }
    }
    for (group_id, count) in child_counts {
        if count == 0 {
            push_error(
                issues,
                "EVENT_CONDITION_GROUP_EMPTY",
                format!("条件组 {group_id} 不能为空"),
                format!("{path}.conditions"),
            );
        }
    }
    for group_id in groups.keys() {
        let mut visited = BTreeSet::new();
        let mut current = group_id.as_str();
        while !current.is_empty() {
            if !visited.insert(current.to_owned()) {
                push_error(
                    issues,
                    "EVENT_CONDITION_GROUP_CYCLE",
                    format!("条件组 {group_id} 的父级关系形成循环"),
                    format!("{path}.conditions"),
                );
                break;
            }
            current = groups.get(current).map(String::as_str).unwrap_or("");
        }
    }
}

fn validate_choices(
    event: &CanonicalEventDefinition,
    known_ids: &BTreeSet<String>,
    current_event_id: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    if event.choices.len() < 2 {
        push_error(
            issues,
            "EVENT_DECISION_CHOICE_COUNT",
            "决议事件至少需要两个选项",
            format!("{path}.choices"),
        );
    }
    let mut ids = BTreeSet::new();
    for (index, choice) in event.choices.iter().enumerate() {
        let choice_path = format!("{path}.choices.{index}");
        let id = value(&choice.attributes, "id").trim();
        validate_identifier(
            id,
            "决议选项",
            &format!("{choice_path}.attributes.id"),
            issues,
        );
        if !id.is_empty() && !ids.insert(id.to_owned()) {
            push_error(
                issues,
                "DUPLICATE_EVENT_CHOICE_ID",
                format!("决议选项 ID {id} 重复"),
                format!("{choice_path}.attributes.id"),
            );
        }
        if first_nonempty(&choice.attributes, &["text", "name"]).is_empty() {
            push_error(
                issues,
                "EVENT_CHOICE_TEXT_MISSING",
                "决议选项必须填写选项文字",
                format!("{choice_path}.attributes.text"),
            );
        }
        validate_actions(
            &choice.actions,
            known_ids,
            current_event_id,
            &format!("{choice_path}.actions"),
            issues,
        );
    }
}

fn validate_actions(
    actions: &[CanonicalEventAction],
    known_ids: &BTreeSet<String>,
    current_event_id: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut signatures = BTreeSet::new();
    for (index, action) in actions.iter().enumerate() {
        let action_path = format!("{path}.{index}");
        let action_type = value(&action.attributes, "type");
        if !ACTION_TYPES.contains(&action_type) {
            push_error(
                issues,
                "EVENT_ACTION_TYPE_INVALID",
                format!("未知事件动作类型 {action_type}"),
                format!("{action_path}.attributes.type"),
            );
            continue;
        }
        let signature = format!("{action_type}:{:?}", action.attributes);
        if !signatures.insert(signature) {
            push_warning(
                issues,
                "DUPLICATE_EVENT_ACTION",
                "存在完全相同的动作；WC2 会重复叠加执行",
                &action_path,
            );
        }
        validate_action(
            action,
            action_type,
            known_ids,
            current_event_id,
            &action_path,
            issues,
        );
    }
}

fn validate_action(
    action: &CanonicalEventAction,
    action_type: &str,
    known_ids: &BTreeSet<String>,
    current_event_id: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let attributes = &action.attributes;
    if action_uses_country(action_type) {
        require_nonempty(attributes, "country", "动作必须引用国家", path, issues);
    }
    if is_resource_action(action_type) {
        validate_resource_action(attributes, action_type, path, issues);
        return;
    }
    match action_type {
        "countryIncident" => {
            match value(attributes, "operation") {
                "grantResources" | "reduceIncome" => {
                    let operation = value(attributes, "operation");
                    if !matches!(value(attributes, "property"), "money" | "industry" | "both") {
                        push_error(issues, "EVENT_INCIDENT_RESOURCE_INVALID", "随机国家事件必须选择金钱、工业或两者", format!("{path}.attributes.property"));
                    }
                    let limit = if operation == "reduceIncome" { 100 } else { 1000 };
                    let min = validate_required_integer(attributes, "min", Some(1), Some(limit), path, issues);
                    let max = validate_required_integer(attributes, "max", Some(1), Some(limit), path, issues);
                    if min.zip(max).is_some_and(|(min, max)| max < min) {
                        push_error(issues, "EVENT_INCIDENT_RANGE_INVALID", "最大比例不能小于最小比例", format!("{path}.attributes.max"));
                    }
                    if operation == "reduceIncome" {
                        validate_required_integer(attributes, "duration", Some(1), Some(10000), path, issues);
                    }
                }
                "haltArmies" => {
                    validate_required_integer(attributes, "duration", Some(1), Some(10000), path, issues);
                }
                "reviveCountry" => {
                    validate_required_integer(attributes, "defeatWait", Some(1), Some(10000), path, issues);
                    validate_required_integer(attributes, "reviveGap", Some(1), Some(10000), path, issues);
                    require_nonempty(attributes, "army", "复国事件必须选择起义兵种", path, issues);
                    validate_required_integer(attributes, "count", Some(1), Some(4), path, issues);
                    validate_required_integer(attributes, "level", Some(0), Some(4), path, issues);
                    validate_required_integer(attributes, "cards", Some(0), Some(15), path, issues);
                }
                _ => push_error(issues, "EVENT_INCIDENT_OPERATION_INVALID", "随机国家事件效果无效", format!("{path}.attributes.operation")),
            }
        }
        "countryState" => {
            let alliance = value(attributes, "alliance").trim();
            let defeated = optional_integer(attributes, "defeated").unwrap_or(Some(-1));
            if !alliance.is_empty() && !is_valid_alliance(alliance) {
                push_error(
                    issues,
                    "EVENT_ALLIANCE_INVALID",
                    "国家状态的阵营代码无效",
                    format!("{path}.attributes.alliance"),
                );
            }
            if defeated.is_none_or(|value| !(-1..=1).contains(&value)) {
                push_error(
                    issues,
                    "EVENT_DEFEATED_STATE_INVALID",
                    "战败状态必须是 -1、0 或 1",
                    format!("{path}.attributes.defeated"),
                );
            }
            if (alliance.is_empty() || alliance == "-1") && defeated == Some(-1) {
                push_error(
                    issues,
                    "EVENT_COUNTRY_STATE_EMPTY",
                    "国家状态动作至少要修改阵营或战败状态之一",
                    path,
                );
            }
        }
        "diplomacyRelation" => {
            let left = value(attributes, "allianceA").trim();
            let right = value(attributes, "allianceB").trim();
            if !is_valid_diplomacy_alliance(left) || !is_valid_diplomacy_alliance(right) {
                push_error(
                    issues,
                    "EVENT_DIPLOMACY_ALLIANCE_INVALID",
                    "外交关系必须选择两个非中立有效阵营",
                    format!("{path}.attributes.allianceA"),
                );
            } else if left == right {
                push_error(
                    issues,
                    "EVENT_DIPLOMACY_SELF_RELATION",
                    "外交关系双方不能是同一阵营",
                    format!("{path}.attributes.allianceB"),
                );
            }
            if !matches!(value(attributes, "relation"), "war" | "peace" | "alliance") {
                push_error(
                    issues,
                    "EVENT_DIPLOMACY_RELATION_INVALID",
                    "外交关系只能是 war、peace 或 alliance",
                    format!("{path}.attributes.relation"),
                );
            }
        }
        "transferArea" => {
            validate_area_list(attributes, false, path, issues);
            validate_required_binary(attributes, "transferArmies", path, issues);
        }
        "spawnArmy" | "randomSpawnArmy" => {
            let random = action_type == "randomSpawnArmy";
            if random {
                validate_random_spawn(attributes, path, issues);
            } else {
                validate_area_list(attributes, true, path, issues);
            }
            require_nonempty(attributes, "army", "生成部队必须选择兵种", path, issues);
            validate_required_integer(attributes, "level", Some(0), Some(4), path, issues);
            validate_required_integer(attributes, "cards", Some(0), Some(15), path, issues);
            validate_required_integer(attributes, "count", Some(1), Some(if random { 99 } else { 4 }), path, issues);
            validate_required_integer(attributes, "movement", Some(0), Some(99), path, issues);
            validate_integer_with_default(attributes, "exp", 0, Some(0), None, path, issues);
            validate_integer_with_default(attributes, "morale", 0, Some(0), Some(2), path, issues);
            let instance_id = value(attributes, "instanceId");
            if !instance_id.is_empty()
                && (instance_id.len() > 64
                    || !instance_id.bytes().all(|byte| (0x21..=0x7e).contains(&byte)))
            {
                push_error(
                    issues,
                    "EVENT_ARMY_INSTANCE_ID_INVALID",
                    "部队实例 ID 最多 64 字节，且只能包含无空格 ASCII 可见字符",
                    format!("{path}.attributes.instanceId"),
                );
            }
            if !instance_id.is_empty() {
                let area_count = split_integers(value(attributes, "areas"))
                    .map(|values| values.len())
                    .unwrap_or_default();
                if required_integer(attributes, "count") != Some(1) || (!random && area_count != 1) {
                    push_error(
                        issues,
                        "EVENT_ARMY_INSTANCE_ID_AMBIGUOUS",
                        "设置实例 ID 时必须只生成一支部队并且只使用一个落点",
                        format!("{path}.attributes.instanceId"),
                    );
                }
            }
            let display_name = value(attributes, "displayName");
            if display_name.chars().count() > 32
                || display_name.len() > 128
                || display_name.chars().any(char::is_control)
            {
                push_error(
                    issues,
                    "EVENT_ARMY_DISPLAY_NAME_INVALID",
                    "部队显示名最多 32 个字符、128 字节且不能包含控制字符",
                    format!("{path}.attributes.displayName"),
                );
            }
        }
        "removeArmy" | "moveArmy" | "armyState" => {
            validate_required_integer(attributes, "area", Some(0), None, path, issues);
            let selector = value(attributes, "selector");
            if !matches!(selector, "first" | "all" | "armyType" | "country" | "instanceId") {
                push_error(
                    issues,
                    "EVENT_ARMY_SELECTOR_INVALID",
                    "部队选择器只能是 first、all、armyType、country 或 instanceId",
                    format!("{path}.attributes.selector"),
                );
            }
            if selector == "armyType" {
                require_nonempty(
                    attributes,
                    "army",
                    "按兵种选择时必须填写 army",
                    path,
                    issues,
                );
            }
            if selector == "country" {
                require_nonempty(
                    attributes,
                    "country",
                    "按国家选择时必须填写 country",
                    path,
                    issues,
                );
            }
            if selector == "instanceId" {
                require_nonempty(
                    attributes,
                    "instanceId",
                    "按实例选择时必须填写 instanceId",
                    path,
                    issues,
                );
                let instance_id = value(attributes, "instanceId");
                if instance_id.len() > 64
                    || !instance_id.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
                {
                    push_error(
                        issues,
                        "EVENT_ARMY_INSTANCE_ID_INVALID",
                        "部队实例 ID 最多 64 字节，且只能包含无空格 ASCII 可见字符",
                        format!("{path}.attributes.instanceId"),
                    );
                }
            }
            if action_type == "moveArmy" {
                let source = required_integer(attributes, "area");
                let target = validate_required_integer(
                    attributes,
                    "targetArea",
                    Some(0),
                    None,
                    path,
                    issues,
                );
                if source.is_some() && source == target {
                    push_error(
                        issues,
                        "EVENT_MOVE_ARMY_SAME_AREA",
                        "移动部队的起点和终点不能相同",
                        format!("{path}.attributes.targetArea"),
                    );
                }
            }
            if action_type == "armyState" {
                validate_army_deltas(attributes, path, issues);
            }
        }
        "construction" => {
            validate_area_list(attributes, false, path, issues);
            let operation = value(attributes, "operation");
            if !matches!(operation, "set" | "upgrade" | "downgrade" | "destroy") {
                push_error(
                    issues,
                    "EVENT_CONSTRUCTION_OPERATION_INVALID",
                    "建筑操作只能是 set、upgrade、downgrade 或 destroy",
                    format!("{path}.attributes.operation"),
                );
            }
            let construction = value(attributes, "construction");
            let maximum_level = construction_maximum_level(construction);
            if maximum_level.is_none() {
                push_error(
                    issues,
                    "EVENT_CONSTRUCTION_TYPE_INVALID",
                    "建筑类型只能是 city、industry 或 airport",
                    format!("{path}.attributes.construction"),
                );
            }
            if operation != "destroy" {
                validate_required_integer(
                    attributes,
                    "level",
                    Some(1),
                    maximum_level,
                    path,
                    issues,
                );
            }
        }
        "disableEvent" | "enableEvent" | "resetEvent" | "queueEvent" | "cancelPendingEvent" => {
            let target = first_nonempty(attributes, &["eventId", "event"]);
            validate_reference(
                target,
                current_event_id,
                known_ids,
                "事件控制目标",
                &format!("{path}.attributes.eventId"),
                issues,
            );
            if target.is_empty() {
                push_error(
                    issues,
                    "EVENT_REFERENCE_MISSING",
                    "事件控制目标不能为空",
                    format!("{path}.attributes.eventId"),
                );
            }
            if action_type == "queueEvent" {
                validate_integer_with_default(
                    attributes,
                    "delay",
                    0,
                    Some(0),
                    Some(999),
                    path,
                    issues,
                );
            }
        }
        "incomeModifier" => {
            let property = value(attributes, "property");
            if !matches!(property, "" | "money" | "industry" | "both") {
                push_error(
                    issues,
                    "EVENT_INCOME_PROPERTY_INVALID",
                    "收入修正类型只能是 money、industry 或 both",
                    format!("{path}.attributes.property"),
                );
            }
            let percent = validate_required_integer(
                attributes,
                "percent",
                Some(-100),
                None,
                path,
                issues,
            );
            if percent == Some(0) {
                push_error(
                    issues,
                    "EVENT_NOOP_ACTION",
                    "收入修正不能为 0",
                    format!("{path}.attributes.percent"),
                );
            }
            validate_duration(attributes, path, issues);
        }
        "countryMovementLock" => validate_duration(attributes, path, issues),
        "areaMovementLock" => {
            validate_area_list(attributes, false, path, issues);
            validate_duration(attributes, path, issues);
        }
        "constructionRestriction" => {
            let mut selected = false;
            for name in ["blockArmy", "blockCity", "blockIndustry"] {
                validate_required_binary(attributes, name, path, issues);
                selected |= value(attributes, name) == "1";
            }
            if !selected {
                push_error(
                    issues,
                    "EVENT_CONSTRUCTION_RESTRICTION_EMPTY",
                    "建造限制动作至少选择一项限制",
                    path,
                );
            }
            validate_duration(attributes, path, issues);
        }
        "variableSet" => validate_variable_set(attributes, path, issues),
        "variableAdd" => {
            validate_variable_key(attributes, "key", path, issues);
            let delta = validate_required_integer(attributes, "value", None, None, path, issues);
            if delta == Some(0) {
                push_error(
                    issues,
                    "EVENT_NOOP_ACTION",
                    "变量增减不能为 0",
                    format!("{path}.attributes.value"),
                );
            }
        }
        "variableToggle" => validate_variable_key(attributes, "key", path, issues),
        "armyProperty" => validate_army_property_action(attributes, path, issues),
        "countryProperty" => validate_country_property_action(attributes, path, issues),
        "areaProperty" => validate_area_property_action(attributes, path, issues),
        _ => {}
    }
}

fn validate_random_spawn(attributes: &EventAttributes, path: &str, issues: &mut Vec<ValidationIssue>) {
    for (name, default, allowed) in [
        ("candidateOwner", "army", &["army", "any", "explicit"][..]),
        ("spawnOwner", "keep", &["keep", "army", "explicit"][..]),
    ] {
        let selected = attributes.get(name).map(String::as_str).unwrap_or(default);
        if !allowed.contains(&selected) {
            push_error(issues, "EVENT_RANDOM_SPAWN_OPTION_INVALID",
                format!("随机生成部队的 {name} 必须选择有效选项"), format!("{path}.attributes.{name}"));
        }
    }
    if value(attributes, "candidateOwner") == "explicit" {
        require_nonempty(attributes, "candidateCountry", "必须选择候选地块国家", path, issues);
    }
    if value(attributes, "spawnOwner") == "explicit" {
        require_nonempty(attributes, "spawnCountry", "必须选择生成后的地块国家", path, issues);
    }
    for (name, allowed) in [
        ("areaMode", &["owned", "explicit", "adjacent"][..]),
        ("terrain", &["any", "land", "sea"][..]),
        ("construction", &["any", "none", "city", "industry", "airport"][..]),
        ("distribution", &["random", "distinct"][..]),
        ("shortage", &["partial", "requireAll"][..]),
    ] {
        if !allowed.contains(&value(attributes, name)) {
            push_error(issues, "EVENT_RANDOM_SPAWN_OPTION_INVALID",
                format!("随机生成部队的 {name} 必须选择有效选项"), format!("{path}.attributes.{name}"));
        }
    }
    match value(attributes, "areaMode") {
        "explicit" => validate_area_list(attributes, false, path, issues),
        "adjacent" => { validate_required_integer(attributes, "originArea", Some(0), None, path, issues); }
        _ => {}
    }
    validate_required_binary(attributes, "emptyOnly", path, issues);
    if let Some(maximum) = construction_maximum_level(value(attributes, "construction")) {
        validate_required_integer(attributes, "minConstructionLevel", Some(1), Some(maximum), path, issues);
    }
}

fn validate_variable_key(
    attributes: &EventAttributes,
    name: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let key = value(attributes, name).trim();
    let valid = !key.is_empty()
        && key.len() <= 96
        && key.as_bytes()[0].is_ascii_alphabetic()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'));
    if !valid {
        push_error(
            issues,
            "EVENT_VARIABLE_KEY_INVALID",
            "变量名必须以英文字母开头，仅包含字母、数字、下划线、点或连字符，且不超过 96 字节",
            format!("{path}.attributes.{name}"),
        );
    }
}

fn validate_comparison(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    if !matches!(value(attributes, "operator"), "eq" | "ne" | "lt" | "lte" | "gt" | "gte") {
        push_error(
            issues,
            "EVENT_COMPARISON_INVALID",
            "比较符只能是 eq、ne、lt、lte、gt 或 gte",
            format!("{path}.attributes.operator"),
        );
    }
}

fn validate_property_index(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let property = value(attributes, "property");
    let range = match property {
        "medalLevel" => Some((0, 5)),
        "cardCooldown" | "cardTimes" => Some((0, 127)),
        _ => None,
    };
    if let Some((minimum, maximum)) = range {
        validate_required_integer(attributes, "index", Some(minimum), Some(maximum), path, issues);
    }
}

fn validate_army_target_and_selector(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    match value(attributes, "targetMode") {
        "area" => {
            validate_required_integer(attributes, "area", Some(0), None, path, issues);
        }
        "country" => require_nonempty(
            attributes,
            "country",
            "按国家选择部队时必须填写 country",
            path,
            issues,
        ),
        "all" => {}
        _ => push_error(
            issues,
            "EVENT_ARMY_TARGET_MODE_INVALID",
            "部队目标范围只能是 area、country 或 all",
            format!("{path}.attributes.targetMode"),
        ),
    }
    match value(attributes, "selector") {
        "all" | "first" => {}
        "armyType" => require_nonempty(
            attributes,
            "army",
            "按兵种筛选时必须填写 army",
            path,
            issues,
        ),
        "country" => require_nonempty(
            attributes,
            "country",
            "按国家筛选时必须填写 country",
            path,
            issues,
        ),
        "instanceId" => require_nonempty(
            attributes,
            "instanceId",
            "按实例筛选时必须填写 instanceId",
            path,
            issues,
        ),
        _ => push_error(
            issues,
            "EVENT_ARMY_SELECTOR_INVALID",
            "部队筛选只能是 all、first、armyType、country 或 instanceId",
            format!("{path}.attributes.selector"),
        ),
    }
    let instance_id = value(attributes, "instanceId");
    if value(attributes, "selector") == "instanceId"
        && (instance_id.len() > 64
            || !instance_id.bytes().all(|byte| (0x21..=0x7e).contains(&byte)))
    {
        push_error(
            issues,
            "EVENT_ARMY_INSTANCE_ID_INVALID",
            "部队实例 ID 最多 64 字节，且只能包含无空格 ASCII 可见字符",
            format!("{path}.attributes.instanceId"),
        );
    }
}

fn validate_army_property_condition(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    validate_army_target_and_selector(attributes, path, issues);
    const PROPERTIES: &[&str] = &[
        "count", "hpPercent", "level", "exp", "morale", "cards", "movement", "active",
        "attackBonus", "defenseBonus",
    ];
    if !PROPERTIES.contains(&value(attributes, "property")) {
        push_error(
            issues,
            "EVENT_ARMY_PROPERTY_INVALID",
            "部队属性不受游戏运行时支持",
            format!("{path}.attributes.property"),
        );
    }
    validate_comparison(attributes, path, issues);
    validate_required_integer(attributes, "value", None, None, path, issues);
    if !matches!(value(attributes, "match"), "any" | "all") {
        push_error(
            issues,
            "EVENT_ARMY_MATCH_MODE_INVALID",
            "多目标规则只能是 any 或 all",
            format!("{path}.attributes.match"),
        );
    }
}

fn validate_variable_set(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    validate_variable_key(attributes, "key", path, issues);
    let value_type = value(attributes, "valueType");
    let variable_value = value(attributes, "value");
    let valid = match value_type {
        "integer" => parse_integer(variable_value).is_some(),
        "boolean" => parse_binary(variable_value).is_some(),
        "string" => variable_value.len() <= 256,
        _ => false,
    };
    if !valid {
        push_error(
            issues,
            "EVENT_VARIABLE_VALUE_INVALID",
            "变量类型或值无效",
            format!("{path}.attributes.value"),
        );
    }
}

fn validate_army_property_action(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    validate_army_target_and_selector(attributes, path, issues);
    const PROPERTIES: &[&str] = &[
        "hpPercent", "level", "exp", "morale", "cards", "movement", "active",
        "attackBonus", "defenseBonus",
    ];
    if !PROPERTIES.contains(&value(attributes, "property")) {
        push_error(
            issues,
            "EVENT_ARMY_PROPERTY_INVALID",
            "部队属性不受游戏运行时支持",
            format!("{path}.attributes.property"),
        );
    }
    let operation = value(attributes, "operation");
    if !matches!(operation, "set" | "add") {
        push_error(
            issues,
            "EVENT_PROPERTY_OPERATION_INVALID",
            "属性运算只能是 set 或 add",
            format!("{path}.attributes.operation"),
        );
    }
    let property_value = validate_required_integer(attributes, "value", None, None, path, issues);
    if value(attributes, "property") == "cards"
        && property_value.is_some_and(|value| !(0..=15).contains(&value))
    {
        push_error(
            issues,
            "EVENT_ARMY_CARDS_INVALID",
            "卡片位掩码必须位于 0 到 15",
            format!("{path}.attributes.value"),
        );
    }
    if value(attributes, "property") == "active"
        && (operation != "set" || !matches!(property_value, Some(0 | 1)))
    {
        push_error(
            issues,
            "EVENT_BOOLEAN_PROPERTY_INVALID",
            "active 仅支持 set 0 或 set 1",
            format!("{path}.attributes.value"),
        );
    }
    if operation == "add" && property_value == Some(0) {
        push_error(
            issues,
            "EVENT_NOOP_ACTION",
            "属性增减不能为 0",
            format!("{path}.attributes.value"),
        );
    }
}

fn validate_country_property_action(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    match value(attributes, "countryMode") {
        "explicit" => require_nonempty(attributes, "country", "必须选择目标国家", path, issues),
        "current" | "player" => {}
        "areaOwner" => {
            validate_required_integer(attributes, "countryArea", Some(0), None, path, issues);
        }
        "alliance" => {
            let alliance = value(attributes, "countryAlliance");
            if !is_valid_diplomacy_alliance(alliance) {
                push_error(
                    issues,
                    "EVENT_COUNTRY_TARGET_ALLIANCE_INVALID",
                    "阵营目标必须是有效的非中立阵营",
                    format!("{path}.attributes.countryAlliance"),
                );
            }
        }
        _ => push_error(
            issues,
            "EVENT_COUNTRY_TARGET_MODE_INVALID",
            "国家目标只能是 explicit、current、player、areaOwner 或 alliance",
            format!("{path}.attributes.countryMode"),
        ),
    }
    const PROPERTIES: &[&str] = &[
        "money", "industry", "tech", "ai", "commanderTurn", "commanderAlive",
        "medalLevel", "cardCooldown", "cardTimes",
    ];
    if !PROPERTIES.contains(&value(attributes, "property")) {
        push_error(
            issues,
            "EVENT_COUNTRY_PROPERTY_INVALID",
            "国家属性不受游戏运行时支持",
            format!("{path}.attributes.property"),
        );
    }
    validate_property_index(attributes, path, issues);
    validate_property_operation_and_value(attributes, path, issues);
    if matches!(value(attributes, "property"), "ai" | "commanderAlive")
        && (value(attributes, "operation") != "set"
            || !matches!(required_integer(attributes, "value"), Some(0 | 1)))
    {
        push_error(
            issues,
            "EVENT_BOOLEAN_PROPERTY_INVALID",
            "布尔国家属性仅支持 set 0 或 set 1",
            format!("{path}.attributes.value"),
        );
    }
}

fn validate_area_property_action(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    match value(attributes, "areaMode") {
        "explicit" => validate_area_list(attributes, false, path, issues),
        "owned" | "capital" => {
            require_nonempty(attributes, "country", "地区选择器必须指定国家", path, issues);
        }
        "randomOwned" => {
            require_nonempty(attributes, "country", "随机领土选择器必须指定国家", path, issues);
            validate_required_integer(attributes, "selectionCount", Some(1), Some(999), path, issues);
        }
        "adjacent" => {
            validate_required_integer(attributes, "originArea", Some(0), None, path, issues);
        }
        "construction" => {
            if construction_maximum_level(value(attributes, "construction")).is_none() {
                push_error(
                    issues,
                    "EVENT_CONSTRUCTION_TYPE_INVALID",
                    "建筑筛选只能是 city、industry 或 airport",
                    format!("{path}.attributes.construction"),
                );
            }
        }
        _ => push_error(
            issues,
            "EVENT_AREA_TARGET_MODE_INVALID",
            "地区目标模式不受游戏运行时支持",
            format!("{path}.attributes.areaMode"),
        ),
    }
    if value(attributes, "property") != "installation"
        || value(attributes, "operation") != "set"
    {
        push_error(
            issues,
            "EVENT_AREA_PROPERTY_INVALID",
            "当前地区属性动作仅支持 set installation",
            format!("{path}.attributes.property"),
        );
    }
    validate_required_integer(attributes, "value", Some(0), Some(4), path, issues);
}

fn validate_property_operation_and_value(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let operation = value(attributes, "operation");
    if !matches!(operation, "set" | "add") {
        push_error(
            issues,
            "EVENT_PROPERTY_OPERATION_INVALID",
            "属性运算只能是 set 或 add",
            format!("{path}.attributes.operation"),
        );
    }
    let property_value = validate_required_integer(attributes, "value", None, None, path, issues);
    if operation == "add" && property_value == Some(0) {
        push_error(
            issues,
            "EVENT_NOOP_ACTION",
            "属性增减不能为 0",
            format!("{path}.attributes.value"),
        );
    }
}

fn validate_resource_action(
    attributes: &EventAttributes,
    action_type: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let mode = value(attributes, "valueMode");
    let amount = optional_integer(attributes, "amount");
    let minimum = optional_integer(attributes, "min");
    let maximum = optional_integer(attributes, "max");
    let semantic_minimum = match mode {
        "fixed" if amount.is_some() && minimum.is_none() && maximum.is_none() => amount.flatten(),
        "random" if amount.is_none() && minimum.is_some() && maximum.is_some() => {
            match (minimum.flatten(), maximum.flatten()) {
                (Some(minimum), Some(maximum)) if maximum >= minimum => Some(minimum),
                _ => None,
            }
        }
        _ => None,
    };
    if semantic_minimum.is_none() {
        push_error(
            issues,
            "EVENT_RESOURCE_VALUE_INVALID",
            "资源动作必须二选一：fixed + amount，或 random + min/max，且上下限有效",
            format!("{path}.attributes.valueMode"),
        );
        return;
    }
    let minimum = semantic_minimum.expect("前面已经确认资源动作数值有效");
    let semantic_maximum = match mode {
        "fixed" => amount.flatten(),
        "random" => maximum.flatten(),
        _ => None,
    };
    if matches!(action_type, "moneyDelta" | "industryDelta")
        && minimum == 0
        && semantic_maximum == Some(0)
    {
        push_error(
            issues,
            "EVENT_NOOP_ACTION",
            "资源调整不能固定为 0",
            format!("{path}.attributes.amount"),
        );
    }
    if matches!(action_type, "money" | "industry") && minimum <= 0 {
        push_error(
            issues,
            "EVENT_RESOURCE_INCREASE_INVALID",
            "资源增加动作的最小值必须大于 0",
            format!("{path}.attributes.amount"),
        );
    }
    if matches!(action_type, "moneySet" | "industrySet") && minimum < 0 {
        push_error(
            issues,
            "EVENT_RESOURCE_SET_INVALID",
            "资源设定动作的最小值不能小于 0",
            format!("{path}.attributes.amount"),
        );
    }
}

fn validate_army_deltas(
    attributes: &EventAttributes,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let ranges = [
        ("hpDelta", Some(-100), Some(100)),
        ("levelDelta", Some(-4), Some(4)),
        ("attackDelta", None, None),
        ("defenseDelta", None, None),
        ("movementDelta", Some(-99), Some(99)),
    ];
    let mut present = false;
    for (name, minimum, maximum) in ranges {
        let raw = value(attributes, name).trim();
        if raw.is_empty() {
            continue;
        }
        let parsed = parse_integer(raw);
        present |= parsed.is_some_and(|value| value != 0);
        if parsed.is_none_or(|value| {
            minimum.is_some_and(|minimum| value < minimum)
                || maximum.is_some_and(|maximum| value > maximum)
        }) {
            push_error(
                issues,
                "EVENT_ARMY_DELTA_INVALID",
                format!("部队状态增量 {name} 超出允许范围"),
                format!("{path}.attributes.{name}"),
            );
        }
    }
    if !present {
        push_error(
            issues,
            "EVENT_ARMY_DELTA_MISSING",
            "armyState 动作必须至少填写一项非零状态增量",
            path,
        );
    }
}

fn validate_area_list(
    attributes: &EventAttributes,
    allow_auto: bool,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let raw = value(attributes, "areas").trim();
    let values = split_integers(raw);
    let Ok(values) = values else {
        push_error(
            issues,
            "EVENT_AREA_LIST_INVALID",
            "地块列表必须是用逗号、分号或空白分隔的整数",
            format!("{path}.attributes.areas"),
        );
        return;
    };
    if values.is_empty() {
        push_error(
            issues,
            "EVENT_AREA_LIST_EMPTY",
            "动作必须至少填写一个地块号",
            format!("{path}.attributes.areas"),
        );
        return;
    }
    if allow_auto && values == [-1] {
        return;
    }
    if values.iter().any(|value| *value < 0) {
        push_error(
            issues,
            "EVENT_AREA_LIST_NEGATIVE",
            "仅 spawnArmy 可以单独使用 -1 自动寻址，其他地块号必须非负",
            format!("{path}.attributes.areas"),
        );
    }
    let unique = values.iter().copied().collect::<BTreeSet<_>>();
    if unique.len() != values.len() {
        push_error(
            issues,
            "EVENT_AREA_LIST_DUPLICATE",
            "地块列表不能包含重复编号",
            format!("{path}.attributes.areas"),
        );
    }
}

fn validate_duration(attributes: &EventAttributes, path: &str, issues: &mut Vec<ValidationIssue>) {
    validate_required_integer(attributes, "duration", Some(1), None, path, issues);
}

fn validate_reference(
    target: &str,
    source: &str,
    known_ids: &BTreeSet<String>,
    label: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let target = target.trim();
    if target.is_empty() {
        if label == "禁用事件目标" {
            push_error(
                issues,
                "EVENT_REFERENCE_MISSING",
                format!("{label}不能为空"),
                path,
            );
        }
        return;
    }
    if target == source {
        push_error(
            issues,
            "EVENT_SELF_REFERENCE",
            format!("{label}不能引用事件自身"),
            path,
        );
    }
    if !known_ids.contains(target) {
        push_error(
            issues,
            "EVENT_REFERENCE_UNKNOWN",
            format!("{label}不存在：{target}"),
            path,
        );
    }
}

fn append_cycle_issues(
    graph: &BTreeMap<String, Vec<String>>,
    event_ids: &BTreeMap<String, usize>,
    scenario_path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    fn visit(
        id: &str,
        graph: &BTreeMap<String, Vec<String>>,
        state: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
        cycles: &mut BTreeSet<String>,
    ) {
        match state.get(id).copied().unwrap_or(0) {
            2 => return,
            1 => {
                if let Some(start) = stack.iter().position(|value| value == id) {
                    cycles.extend(stack[start..].iter().cloned());
                }
                return;
            }
            _ => {}
        }
        state.insert(id.to_owned(), 1);
        stack.push(id.to_owned());
        for next in graph.get(id).into_iter().flatten() {
            visit(next, graph, state, stack, cycles);
        }
        stack.pop();
        state.insert(id.to_owned(), 2);
    }

    let mut state = BTreeMap::new();
    let mut stack = Vec::new();
    let mut cycles = BTreeSet::new();
    for id in event_ids.keys() {
        visit(id, graph, &mut state, &mut stack, &mut cycles);
    }
    for id in cycles {
        if let Some(index) = event_ids.get(&id) {
            push_error(
                issues,
                "EVENT_GRAPH_CYCLE",
                format!("事件 {id} 的父子关系形成循环"),
                format!("{scenario_path}.events.{index}.attributes.prerequisite"),
            );
        }
    }
}

fn validate_identifier(value: &str, label: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if value.is_empty() || value.len() >= 64 || value.chars().any(char::is_control) {
        push_error(
            issues,
            "EVENT_IDENTIFIER_INVALID",
            format!("{label} ID 必须非空、少于 64 字节且不能包含控制字符"),
            path,
        );
    }
}

fn validate_binary_attribute(
    attributes: &EventAttributes,
    name: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let raw = value(attributes, name);
    if !raw.is_empty() && parse_binary(raw).is_none() {
        push_error(
            issues,
            "EVENT_BOOLEAN_INVALID",
            format!("字段 {name} 只能是 0、1、false 或 true"),
            format!("{path}.attributes.{name}"),
        );
    }
}

fn validate_required_binary(
    attributes: &EventAttributes,
    name: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    if !matches!(value(attributes, name), "0" | "1") {
        push_error(
            issues,
            "EVENT_BINARY_FLAG_INVALID",
            format!("字段 {name} 必须显式设为 0 或 1"),
            format!("{path}.attributes.{name}"),
        );
    }
}

fn validate_optional_integer(
    attributes: &EventAttributes,
    name: &str,
    minimum: Option<i32>,
    maximum: Option<i32>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<i32> {
    let raw = value(attributes, name).trim();
    if raw.is_empty() {
        return None;
    }
    let parsed = parse_integer(raw);
    if parsed.is_none_or(|value| {
        minimum.is_some_and(|minimum| value < minimum)
            || maximum.is_some_and(|maximum| value > maximum)
    }) {
        push_error(
            issues,
            "EVENT_INTEGER_INVALID",
            format!("字段 {name} 不是允许范围内的整数"),
            format!("{path}.attributes.{name}"),
        );
    }
    parsed
}

fn validate_integer_with_default(
    attributes: &EventAttributes,
    name: &str,
    fallback: i32,
    minimum: Option<i32>,
    maximum: Option<i32>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<i32> {
    if value(attributes, name).trim().is_empty() {
        return Some(fallback);
    }
    validate_optional_integer(attributes, name, minimum, maximum, path, issues)
}

fn validate_required_integer(
    attributes: &EventAttributes,
    name: &str,
    minimum: Option<i32>,
    maximum: Option<i32>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<i32> {
    let parsed = required_integer(attributes, name);
    if parsed.is_none_or(|value| {
        minimum.is_some_and(|minimum| value < minimum)
            || maximum.is_some_and(|maximum| value > maximum)
    }) {
        push_error(
            issues,
            "EVENT_REQUIRED_INTEGER_INVALID",
            format!("字段 {name} 必须是允许范围内的整数"),
            format!("{path}.attributes.{name}"),
        );
    }
    parsed
}

fn require_nonempty(
    attributes: &EventAttributes,
    name: &str,
    message: &str,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    if value(attributes, name).trim().is_empty() {
        push_error(
            issues,
            "EVENT_REQUIRED_FIELD_MISSING",
            message,
            format!("{path}.attributes.{name}"),
        );
    }
}

fn validate_round_field(raw: Option<&str>, path: &str, issues: &mut Vec<ValidationIssue>) {
    if raw.is_some_and(|value| parse_integer(value).is_none_or(|value| value < -1)) {
        push_error(
            issues,
            "EVENT_ROUND_INVALID",
            "触发回合 round 必须是 -1 或非负整数",
            path,
        );
    }
}

fn validate_round_list(raw: Option<&str>, path: &str, issues: &mut Vec<ValidationIssue>) {
    let Some(raw) = raw.filter(|value| !value.trim().is_empty()) else {
        return;
    };
    let Ok(values) = split_integers(raw) else {
        push_error(
            issues,
            "EVENT_ROUNDS_INVALID",
            "rounds 必须是整数列表",
            path,
        );
        return;
    };
    if values.len() > 1024
        || values.iter().any(|value| *value < 0)
        || values.windows(2).any(|window| window[0] >= window[1])
    {
        push_error(
            issues,
            "EVENT_ROUNDS_INVALID",
            "rounds 最多包含 1024 个严格递增且不重复的非负回合",
            path,
        );
    }
}

fn is_safe_media_path(path: &str, prefix: &str, extensions: &[&str]) -> bool {
    let path = path.trim();
    if path.is_empty()
        || !path.starts_with(prefix)
        || path.contains('\\')
        || path.contains(':')
        || path.starts_with('/')
        || path.contains("//")
    {
        return false;
    }
    let relative = &path[prefix.len()..];
    if relative.is_empty()
        || relative
            .split('/')
            .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
    {
        return false;
    }
    relative.rsplit_once('.').is_some_and(|(_, extension)| {
        extensions
            .iter()
            .any(|item| extension.eq_ignore_ascii_case(item))
    })
}

fn condition_uses_country(value: &str) -> bool {
    matches!(
        value,
        "areaOwner" | "areaOwnerChanged" | "countryTurn" | "countryDefeated"
    ) || value.starts_with("countryLand")
        || value.starts_with("money")
        || value.starts_with("industry")
        || value == "countryProperty"
}

fn condition_uses_area(value: &str) -> bool {
    matches!(
        value,
        "areaOwner" | "areaOwnerChanged" | "areaEncircled" | "areaEncirclementChanged" | "areaProperty"
    )
}

fn condition_uses_range(value: &str) -> bool {
    matches!(value, "roundRange" | "moneyRange" | "industryRange")
}

fn condition_uses_amount(value: &str) -> bool {
    matches!(
        value,
        "countryLandBelow"
            | "countryLandPercentAtLeast"
            | "countryLandAtMost"
            | "countryLandAtLeast"
            | "moneyAtLeast"
            | "moneyAtMost"
            | "industryAtLeast"
            | "industryAtMost"
            | "roundAtLeast"
            | "roundAtMost"
            | "roundEquals"
            | "roundPeriodic"
    )
}

fn action_uses_country(value: &str) -> bool {
    is_resource_action(value)
        || matches!(
            value,
            "countryState"
                | "transferArea"
                | "spawnArmy"
                | "randomSpawnArmy"
                | "incomeModifier"
                | "countryMovementLock"
                | "constructionRestriction"
        )
}

fn construction_maximum_level(value: &str) -> Option<i32> {
    match value {
        "city" => Some(4),
        "industry" => Some(3),
        "airport" => Some(1),
        _ => None,
    }
}

fn is_resource_action(value: &str) -> bool {
    matches!(
        value,
        "money" | "moneyDelta" | "moneySet" | "industry" | "industryDelta" | "industrySet"
    )
}

fn is_valid_alliance(value: &str) -> bool {
    domain::is_custom_alliance_code(value) || value == "-1"
        || value == "n"
        || (value.len() == 1 && value.as_bytes()[0].is_ascii_lowercase() && value != "d")
}

fn is_valid_diplomacy_alliance(value: &str) -> bool {
    domain::is_custom_alliance_code(value)
        || value.len() == 1 && value.as_bytes()[0].is_ascii_lowercase() && !matches!(value, "d" | "n")
}

fn is_conquest_file(value: &str) -> bool {
    let Some(index) = value
        .strip_prefix("conquest_")
        .and_then(|value| value.strip_suffix(".xml"))
    else {
        return false;
    };
    !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_battle_file(value: &str) -> bool {
    let Some(value) = value
        .strip_prefix("battle_")
        .and_then(|value| value.strip_suffix(".xml"))
    else {
        return false;
    };
    let split = value
        .bytes()
        .position(|byte| byte.is_ascii_digit())
        .unwrap_or(value.len());
    split > 0
        && split < value.len()
        && value[..split]
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
        && value[split..].bytes().all(|byte| byte.is_ascii_digit())
}

fn binding_signature(attributes: &EventAttributes) -> String {
    if let Some(key) = ["key", "id"].iter().find_map(|name| {
        attributes
            .get(*name)
            .filter(|value| !value.trim().is_empty())
    }) {
        return format!("key:{}", key.trim());
    }
    if let Some(file) = ["file", "name"].iter().find_map(|name| {
        attributes
            .get(*name)
            .filter(|value| !value.trim().is_empty())
    }) {
        return format!(
            "file:{}:mode:{}",
            file.trim(),
            value(attributes, "mode").trim()
        );
    }
    let series = value(attributes, "series").trim();
    let level = value(attributes, "level").trim();
    if !series.is_empty() && !level.is_empty() {
        return format!("battle:{series}:{level}");
    }
    String::new()
}

fn normalized_event_type(value: &str) -> &str {
    match value {
        "choice" => "decision",
        "opening" | "condition" | "chain" | "decision" => value,
        _ => "",
    }
}

fn prerequisite_id(attributes: &EventAttributes) -> &str {
    first_nonempty(attributes, &["prerequisite", "prerequisiteId"])
}

fn first_nonempty<'a>(attributes: &'a EventAttributes, names: &[&str]) -> &'a str {
    names
        .iter()
        .find_map(|name| {
            attributes
                .get(*name)
                .filter(|value| !value.trim().is_empty())
        })
        .map(String::as_str)
        .unwrap_or("")
}

fn value<'a>(attributes: &'a EventAttributes, name: &str) -> &'a str {
    attributes.get(name).map(String::as_str).unwrap_or("")
}

fn parse_integer(value: &str) -> Option<i32> {
    let value = value.trim();
    if value.is_empty()
        || !value
            .bytes()
            .enumerate()
            .all(|(index, byte)| byte.is_ascii_digit() || (index == 0 && byte == b'-'))
    {
        return None;
    }
    value.parse().ok()
}

fn parse_binary(value: &str) -> Option<bool> {
    match value.trim() {
        "0" | "false" => Some(false),
        "1" | "true" => Some(true),
        _ => None,
    }
}

fn optional_integer(attributes: &EventAttributes, name: &str) -> Option<Option<i32>> {
    attributes.get(name).map(|value| parse_integer(value))
}

fn required_integer(attributes: &EventAttributes, name: &str) -> Option<i32> {
    attributes.get(name).and_then(|value| parse_integer(value))
}

fn fallback_integer(
    primary: &EventAttributes,
    fallback: &EventAttributes,
    name: &str,
    default: i32,
) -> Option<i32> {
    primary
        .get(name)
        .or_else(|| fallback.get(name))
        .map_or(Some(default), |value| parse_integer(value))
}

fn split_integers(value: &str) -> Result<Vec<i32>, ()> {
    if value.trim().is_empty() {
        return Ok(Vec::new());
    }
    value
        .split(|character: char| character == ',' || character == ';' || character.is_whitespace())
        .filter(|value| !value.is_empty())
        .map(|value| parse_integer(value).ok_or(()))
        .collect()
}

fn push_error(
    issues: &mut Vec<ValidationIssue>,
    code: &str,
    message: impl Into<String>,
    field: impl Into<String>,
) {
    let mut issue = ValidationIssue::error(code, message);
    issue.field = Some(field.into());
    issues.push(issue);
}

fn push_warning(
    issues: &mut Vec<ValidationIssue>,
    code: &str,
    message: impl Into<String>,
    field: impl Into<String>,
) {
    let mut issue = ValidationIssue::warning(code, message);
    issue.field = Some(field.into());
    issues.push(issue);
}

fn push_info(
    issues: &mut Vec<ValidationIssue>,
    code: &str,
    message: impl Into<String>,
    field: impl Into<String>,
) {
    let mut issue = ValidationIssue::info(code, message);
    issue.field = Some(field.into());
    issues.push(issue);
}
