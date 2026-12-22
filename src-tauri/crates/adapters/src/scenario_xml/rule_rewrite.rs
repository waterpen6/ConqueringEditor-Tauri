use super::*;

pub(super) fn rewrite_scenario_tax(
    bytes: &[u8],
    tax_rules: &CanonicalScenarioTaxRules,
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(4096)));
    let mut depth = 0usize;
    let mut skipped_list_depth = None;
    let mut tax_list_seen = false;
    let mut root_seen = false;
    let mut root_closed = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写场景税收规则：{error}")))?;
        match event {
            Event::Start(event) => {
                if skipped_list_depth.is_some() {
                    depth += 1;
                    continue;
                }
                if depth == 0 {
                    if root_seen || event.name().as_ref() != b"battle" {
                        return Err(invalid("场景 XML 必须且只能包含一个 battle 根节点"));
                    }
                    writer
                        .write_event(Event::Start(rewrite_tax_root_start(
                            &event,
                            tax_rules.mode,
                        )?))
                        .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
                    root_seen = true;
                    depth = 1;
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "tax") {
                        if tax_list_seen {
                            return Err(invalid("场景 XML 包含重复的 tax 列表"));
                        }
                        tax_list_seen = true;
                        skipped_list_depth = Some(depth);
                        if tax_rules.mode == CanonicalScenarioTaxMode::Independent {
                            write_tax_list(&mut writer, tax_rules)?;
                        }
                        depth += 1;
                        continue;
                    }
                }
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
                depth += 1;
            }
            Event::Empty(event) => {
                if skipped_list_depth.is_some() {
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "tax") {
                        if tax_list_seen {
                            return Err(invalid("场景 XML 包含重复的 tax 列表"));
                        }
                        tax_list_seen = true;
                        if tax_rules.mode == CanonicalScenarioTaxMode::Independent {
                            write_tax_list(&mut writer, tax_rules)?;
                        }
                        continue;
                    }
                }
                writer
                    .write_event(Event::Empty(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if let Some(list_depth) = skipped_list_depth {
                    if depth > list_depth {
                        continue;
                    }
                    if depth == list_depth {
                        if event.name().as_ref() != b"list" {
                            return Err(invalid("tax 列表的结束标签无效"));
                        }
                        skipped_list_depth = None;
                        continue;
                    }
                }
                if depth == 0 {
                    if event.name().as_ref() != b"battle" || root_closed {
                        return Err(invalid("场景 XML 的 battle 根节点无效"));
                    }
                    if !tax_list_seen && tax_rules.mode == CanonicalScenarioTaxMode::Independent {
                        write_new_tax_list(&mut writer, tax_rules)?;
                    }
                    root_closed = true;
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
            }
            Event::Eof => break,
            event => {
                if skipped_list_depth.is_none() {
                    writer
                        .write_event(event.into_owned())
                        .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
                }
            }
        }
    }
    if skipped_list_depth.is_some() || depth != 0 || !root_seen || !root_closed {
        return Err(invalid("无法定位完整的 battle 根节点或 tax 列表"));
    }
    Ok(writer.into_inner())
}

pub(super) fn rewrite_tax_root_start(
    event: &BytesStart<'_>,
    mode: CanonicalScenarioTaxMode,
) -> Result<BytesStart<'static>, CommandError> {
    let mut rewritten = BytesStart::new("battle");
    let mut seen = BTreeSet::new();
    for attribute in event.attributes().with_checks(true) {
        let attribute = attribute
            .map_err(|error| invalid(format!("无法读取 battle 根属性：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("battle 根属性名必须使用 UTF-8"))?;
        if !seen.insert(name.to_owned()) {
            return Err(invalid(format!("battle 根节点包含重复的 {name} 属性")));
        }
        if name != "taxMode" {
            rewritten.push_attribute(attribute.to_owned());
        }
    }
    if mode == CanonicalScenarioTaxMode::Independent {
        rewritten.push_attribute(("taxMode", "independent"));
    }
    Ok(rewritten)
}

pub(super) fn write_new_tax_list(
    writer: &mut Writer<Vec<u8>>,
    tax_rules: &CanonicalScenarioTaxRules,
) -> Result<(), CommandError> {
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
        .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
    write_tax_list(writer, tax_rules)?;
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n")))
        .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
    Ok(())
}

pub(super) fn write_tax_list(
    writer: &mut Writer<Vec<u8>>,
    tax_rules: &CanonicalScenarioTaxRules,
) -> Result<(), CommandError> {
    let mut list = BytesStart::new("list");
    list.push_attribute(("name", "tax"));
    if tax_rules.overrides.is_empty() {
        writer
            .write_event(Event::Empty(list))
            .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
        return Ok(());
    }
    writer
        .write_event(Event::Start(list))
        .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
    for (&area_id, value) in &tax_rules.overrides {
        writer
            .write_event(Event::Text(quick_xml::events::BytesText::new("\n        ")))
            .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
        let area_id = area_id.to_string();
        let tax = value.tax.map(|value| value.to_string());
        let industry = value.industry.map(|value| value.to_string());
        let mut area = BytesStart::new("area");
        area.push_attribute(("id", area_id.as_str()));
        if let Some(area_type) = value.area_type {
            area.push_attribute(("type", area_type.as_native_str()));
        }
        if let Some(tax) = tax.as_deref() {
            area.push_attribute(("tax", tax));
        }
        if let Some(industry) = industry.as_deref() {
            area.push_attribute(("industry", industry));
        }
        for (name, attribute_value) in &value.source_attributes {
            area.push_attribute((name.as_str(), attribute_value.as_str()));
        }
        writer
            .write_event(Event::Empty(area))
            .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
    }
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
        .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
    writer
        .write_event(Event::End(BytesEnd::new("list")))
        .map_err(|error| invalid(format!("无法写入场景税收规则：{error}")))?;
    Ok(())
}

pub(super) fn rewrite_scenario_diplomacy(
    bytes: &[u8],
    diplomacy: Option<&CanonicalDiplomacyRules>,
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(2048)));
    let mut depth = 0usize;
    let mut skipped_list_depth = None;
    let mut diplomacy_list_seen = false;
    let mut root_closed = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写外交规则：{error}")))?;
        match event {
            Event::Start(event) => {
                if skipped_list_depth.is_some() {
                    depth += 1;
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "diplomacy") {
                        if diplomacy_list_seen {
                            return Err(invalid("场景 XML 包含重复的 diplomacy 列表"));
                        }
                        diplomacy_list_seen = true;
                        skipped_list_depth = Some(depth);
                        if let Some(diplomacy) = diplomacy {
                            write_diplomacy_list(&mut writer, diplomacy)?;
                        }
                        depth += 1;
                        continue;
                    }
                }
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
                depth += 1;
            }
            Event::Empty(event) => {
                if skipped_list_depth.is_some() {
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "diplomacy") {
                        if diplomacy_list_seen {
                            return Err(invalid("场景 XML 包含重复的 diplomacy 列表"));
                        }
                        diplomacy_list_seen = true;
                        if let Some(diplomacy) = diplomacy {
                            write_diplomacy_list(&mut writer, diplomacy)?;
                        }
                        continue;
                    }
                }
                writer
                    .write_event(Event::Empty(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if let Some(list_depth) = skipped_list_depth {
                    if depth > list_depth {
                        continue;
                    }
                    if depth == list_depth {
                        if event.name().as_ref() != b"list" {
                            return Err(invalid("diplomacy 列表的结束标签无效"));
                        }
                        skipped_list_depth = None;
                        continue;
                    }
                }
                if depth == 0 && event.name().as_ref() == b"battle" {
                    if !diplomacy_list_seen {
                        if let Some(diplomacy) = diplomacy {
                            write_new_diplomacy_list(&mut writer, diplomacy)?;
                        }
                    }
                    root_closed = true;
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
            }
            Event::Eof => break,
            event => {
                if skipped_list_depth.is_none() {
                    writer
                        .write_event(event.into_owned())
                        .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
                }
            }
        }
    }
    if skipped_list_depth.is_some() || depth != 0 || !root_closed {
        return Err(invalid("无法定位完整的 battle 根节点或 diplomacy 列表"));
    }
    Ok(writer.into_inner())
}

pub(super) fn remove_country_diplomacy_relations(bytes: &[u8], country: &str) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut in_diplomacy = false;
    let mut removing = None;
    let mut ranges = Vec::new();
    loop {
        let begin = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        let end = reader.buffer_position() as usize;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let start = match event { Event::Start(start) | Event::Empty(start) => start, _ => unreachable!() };
                if depth == 1 && start.name().as_ref() == b"list" {
                    in_diplomacy = !empty && attributes(&reader, &start)?.get("name").is_some_and(|name| name == "diplomacy");
                }
                if depth == 2 && in_diplomacy && start.name().as_ref() == b"relation" {
                    let values = attributes(&reader, &start)?;
                    if ["from", "to"].iter().any(|key| values.get(*key).is_some_and(|id| id == country)) {
                        if empty { ranges.push(begin..end); } else { removing = Some(begin); }
                    }
                }
                if !empty { depth += 1; }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or_else(|| invalid("外交关系标签不平衡"))?;
                if depth == 2 {
                    if let Some(begin) = removing.take() { ranges.push(begin..end); }
                }
                if depth == 1 { in_diplomacy = false; }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut result = bytes.to_vec();
    for range in ranges.into_iter().rev() { result.drain(range); }
    Ok(result)
}

pub(super) fn write_new_diplomacy_list(
    writer: &mut Writer<Vec<u8>>,
    diplomacy: &CanonicalDiplomacyRules,
) -> Result<(), CommandError> {
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
        .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
    write_diplomacy_list(writer, diplomacy)?;
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n")))
        .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
    Ok(())
}

pub(super) fn write_diplomacy_list(
    writer: &mut Writer<Vec<u8>>,
    diplomacy: &CanonicalDiplomacyRules,
) -> Result<(), CommandError> {
    let mut list = BytesStart::new("list");
    list.push_attribute(("name", "diplomacy"));
    list.push_attribute(("enabled", if diplomacy.enabled { "1" } else { "0" }));
    list.push_attribute((
        "allowAlliedAttack",
        if diplomacy.allow_allied_attack {
            "1"
        } else {
            "0"
        },
    ));
    list.push_attribute(("betrayalPolicy", diplomacy.betrayal_policy.as_xml_str()));
    list.push_attribute((
        "allowAlliedOccupation",
        if diplomacy.allow_allied_occupation {
            "1"
        } else {
            "0"
        },
    ));
    list.push_attribute((
        "alliedOccupationPolicy",
        diplomacy.allied_occupation_policy.as_xml_str(),
    ));
    writer
        .write_event(Event::Start(list))
        .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
    for relation in &diplomacy.relations {
        writer
            .write_event(Event::Text(quick_xml::events::BytesText::new("\n        ")))
            .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
        let mut element = BytesStart::new("relation");
        element.push_attribute(("from", relation.from.as_str()));
        element.push_attribute(("to", relation.to.as_str()));
        element.push_attribute(("state", relation.state.as_xml_str()));
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
    }
    if !diplomacy.relations.is_empty() {
        writer
            .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
            .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("list")))
        .map_err(|error| invalid(format!("无法写入外交规则：{error}")))?;
    Ok(())
}

pub(super) fn rewrite_scenario_dialogues(
    bytes: &[u8],
    dialogues: &[CanonicalBattleDialogue],
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(1024)));
    let mut depth = 0usize;
    let mut dialogue_list_depth = None;
    let mut dialogue_list_written_empty = false;
    let mut dialogue_list_seen = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写场景对话：{error}")))?;
        match event {
            Event::Start(event) => {
                if dialogue_list_depth.is_some() {
                    depth += 1;
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "dialogue") {
                        if dialogue_list_seen {
                            return Err(invalid("场景 XML 包含重复的 dialogue 列表"));
                        }
                        dialogue_list_seen = true;
                        dialogue_list_depth = Some(depth);
                        if dialogues.is_empty() {
                            dialogue_list_written_empty = true;
                            writer
                                .write_event(Event::Empty(event.into_owned()))
                                .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                        } else {
                            writer
                                .write_event(Event::Start(event.into_owned()))
                                .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                        }
                        depth += 1;
                        continue;
                    }
                }
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                depth += 1;
            }
            Event::Empty(event) => {
                if dialogue_list_depth.is_some() {
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "dialogue") {
                        if dialogue_list_seen {
                            return Err(invalid("场景 XML 包含重复的 dialogue 列表"));
                        }
                        dialogue_list_seen = true;
                        if dialogues.is_empty() {
                            writer
                                .write_event(Event::Empty(event.into_owned()))
                                .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                        } else {
                            writer
                                .write_event(Event::Start(event.into_owned()))
                                .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                            write_dialogues(&mut writer, dialogues)?;
                            writer
                                .write_event(Event::End(BytesEnd::new("list")))
                                .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                        }
                        continue;
                    }
                }
                writer
                    .write_event(Event::Empty(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if let Some(list_depth) = dialogue_list_depth {
                    if depth > list_depth {
                        continue;
                    }
                    if depth == list_depth {
                        if event.name().as_ref() != b"list" {
                            return Err(invalid("dialogue 列表的结束标签无效"));
                        }
                        if !dialogue_list_written_empty {
                            write_dialogues(&mut writer, dialogues)?;
                            writer
                                .write_event(Event::End(event.into_owned()))
                                .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                        }
                        dialogue_list_depth = None;
                        dialogue_list_written_empty = false;
                        continue;
                    }
                }
                if depth == 0 && event.name().as_ref() == b"battle" && !dialogue_list_seen {
                    write_new_dialogue_list(&mut writer, dialogues)?;
                    dialogue_list_seen = true;
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
            }
            Event::Eof => break,
            event => {
                if dialogue_list_depth.is_none() {
                    writer
                        .write_event(event.into_owned())
                        .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
                }
            }
        }
    }
    if !dialogue_list_seen || dialogue_list_depth.is_some() || depth != 0 {
        return Err(invalid("无法定位完整的 battle 根节点或 dialogue 列表"));
    }
    Ok(writer.into_inner())
}

pub(super) fn write_new_dialogue_list(
    writer: &mut Writer<Vec<u8>>,
    dialogues: &[CanonicalBattleDialogue],
) -> Result<(), CommandError> {
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
        .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
    let mut list = BytesStart::new("list");
    list.push_attribute(("name", "dialogue"));
    if dialogues.is_empty() {
        writer
            .write_event(Event::Empty(list))
            .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
    } else {
        writer
            .write_event(Event::Start(list))
            .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
        write_dialogues(writer, dialogues)?;
        writer
            .write_event(Event::End(BytesEnd::new("list")))
            .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
    }
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n")))
        .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
    Ok(())
}

pub(super) fn write_dialogues(
    writer: &mut Writer<Vec<u8>>,
    dialogues: &[CanonicalBattleDialogue],
) -> Result<(), CommandError> {
    for dialogue in dialogues {
        writer
            .write_event(Event::Text(quick_xml::events::BytesText::new("\n        ")))
            .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
        let index = dialogue.index.to_string();
        let at_round = dialogue.at_round.to_string();
        let mut element = BytesStart::new("dialogue");
        element.push_attribute(("commander", dialogue.commander.as_str()));
        if let Some(text) = dialogue.text.as_deref() {
            element.push_attribute(("text", text));
        }
        element.push_attribute(("index", index.as_str()));
        element.push_attribute(("atround", at_round.as_str()));
        element.push_attribute(("left", if dialogue.left { "1" } else { "0" }));
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
    }
    if !dialogues.is_empty() {
        writer
            .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
            .map_err(|error| invalid(format!("无法写入场景对话：{error}")))?;
    }
    Ok(())
}
