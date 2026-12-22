use super::*;

pub(super) fn clear_scenario_area(area: &mut CanonicalScenarioArea) {
    area.country_id.clear();
    area.construction = CanonicalConstruction {
        kind: CanonicalConstructionKind::None,
        level: 0,
    };
    area.installation = CanonicalInstallation::None;
    area.armies.clear();
}

pub(super) fn rewrite_scenario_area(
    bytes: &[u8],
    replacement: &CanonicalScenarioArea,
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(1024)));
    let mut depth = 0usize;
    let mut area_list_depth = None;
    let mut target_area_depth = None;
    let mut skipped_army_depth = None;
    let mut target_found = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写场景 XML：{error}")))?;
        match event {
            Event::Start(event) => {
                if skipped_army_depth.is_some() {
                    depth += 1;
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "area") {
                        area_list_depth = Some(depth);
                    }
                }
                if area_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"area"
                    && event_u32_attribute(&reader, &event, "id")? == Some(replacement.id)
                {
                    if target_found {
                        return Err(invalid(format!("场景地块 ID 重复：{}", replacement.id)));
                    }
                    target_found = true;
                    target_area_depth = Some(depth);
                    writer
                        .write_event(Event::Start(rewrite_area_start(
                            &reader,
                            &event,
                            replacement,
                        )?))
                        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                    depth += 1;
                    continue;
                }
                if target_area_depth.is_some_and(|area_depth| depth == area_depth + 1)
                    && event.name().as_ref() == b"army"
                {
                    skipped_army_depth = Some(depth);
                    depth += 1;
                    continue;
                }
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                depth += 1;
            }
            Event::Empty(event) => {
                if skipped_army_depth.is_some() {
                    continue;
                }
                if area_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"area"
                    && event_u32_attribute(&reader, &event, "id")? == Some(replacement.id)
                {
                    if target_found {
                        return Err(invalid(format!("场景地块 ID 重复：{}", replacement.id)));
                    }
                    target_found = true;
                    let start = rewrite_area_start(&reader, &event, replacement)?;
                    if replacement.armies.is_empty() {
                        writer
                            .write_event(Event::Empty(start))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                    } else {
                        writer
                            .write_event(Event::Start(start))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        write_armies(&mut writer, replacement)?;
                        writer
                            .write_event(Event::Text(quick_xml::events::BytesText::new(
                                "\n        ",
                            )))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        writer
                            .write_event(Event::End(BytesEnd::new("area")))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                    }
                    continue;
                }
                if target_area_depth.is_some_and(|area_depth| depth == area_depth + 1)
                    && event.name().as_ref() == b"army"
                {
                    continue;
                }
                writer
                    .write_event(Event::Empty(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if let Some(skip_depth) = skipped_army_depth {
                    if depth == skip_depth {
                        skipped_army_depth = None;
                    }
                    continue;
                }
                if target_area_depth == Some(depth) && event.name().as_ref() == b"area" {
                    write_armies(&mut writer, replacement)?;
                    if !replacement.armies.is_empty() {
                        writer
                            .write_event(Event::Text(quick_xml::events::BytesText::new(
                                "\n        ",
                            )))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                    }
                    target_area_depth = None;
                }
                if area_list_depth == Some(depth) && event.name().as_ref() == b"list" {
                    area_list_depth = None;
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
            }
            Event::Text(event)
                if target_area_depth.is_some_and(|area_depth| depth == area_depth + 1)
                    && event
                        .decode()
                        .map_err(|error| invalid(format!("无法解析场景 XML 文本：{error}")))?
                        .trim()
                        .is_empty() => {}
            Event::Eof => break,
            event => {
                if skipped_army_depth.is_none() {
                    writer
                        .write_event(event.into_owned())
                        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                }
            }
        }
    }
    if !target_found {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_AREA",
            format!("场景 XML 不包含地块 {}", replacement.id),
            false,
        ));
    }
    Ok(writer.into_inner())
}

pub(super) fn rewrite_scenario_areas(
    bytes: &[u8],
    replacements: &BTreeMap<u32, Option<CanonicalScenarioArea>>,
) -> Result<Vec<u8>, CommandError> {
    if replacements.is_empty() {
        return Ok(bytes.to_vec());
    }
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(
        bytes.len().saturating_add(replacements.len().saturating_mul(192)),
    ));
    let mut depth = 0usize;
    let mut area_list_depth = None;
    let mut area_list_seen = false;
    let mut target_area: Option<(usize, u32)> = None;
    let mut skipped_area_depth = None;
    let mut skipped_army_depth = None;
    let mut matched = BTreeSet::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法批量重写场景地块：{error}")))?;
        match event {
            Event::Start(event) => {
                if skipped_area_depth.is_some() || skipped_army_depth.is_some() {
                    depth += 1;
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "area") {
                        if area_list_seen {
                            return Err(invalid("场景 XML 包含重复的 area 列表"));
                        }
                        area_list_seen = true;
                        area_list_depth = Some(depth);
                    }
                }
                if area_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"area"
                {
                    let area_id = event_u32_attribute(&reader, &event, "id")?
                        .ok_or_else(|| invalid("场景 area 节点缺少 id"))?;
                    if let Some(replacement) = replacements.get(&area_id) {
                        if !matched.insert(area_id) {
                            return Err(invalid(format!("场景地块 ID 重复：{area_id}")));
                        }
                        match replacement {
                            Some(replacement) => {
                                target_area = Some((depth, area_id));
                                writer
                                    .write_event(Event::Start(rewrite_area_start(
                                        &reader,
                                        &event,
                                        replacement,
                                    )?))
                                    .map_err(|error| {
                                        invalid(format!("无法写入场景 XML：{error}"))
                                    })?;
                            }
                            None => skipped_area_depth = Some(depth),
                        }
                        depth += 1;
                        continue;
                    }
                }
                if target_area.is_some_and(|(area_depth, _)| depth == area_depth + 1)
                    && event.name().as_ref() == b"army"
                {
                    skipped_army_depth = Some(depth);
                    depth += 1;
                    continue;
                }
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                depth += 1;
            }
            Event::Empty(event) => {
                if skipped_area_depth.is_some() || skipped_army_depth.is_some() {
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").is_some_and(|name| name == "area") {
                        if area_list_seen {
                            return Err(invalid("场景 XML 包含重复的 area 列表"));
                        }
                        area_list_seen = true;
                        let additions = replacements
                            .iter()
                            .filter(|(area_id, replacement)| {
                                replacement.is_some() && !matched.contains(area_id)
                            })
                            .collect::<Vec<_>>();
                        if additions.is_empty() {
                            writer
                                .write_event(Event::Empty(event.into_owned()))
                                .map_err(|error| {
                                    invalid(format!("无法写入场景 XML：{error}"))
                                })?;
                        } else {
                            writer
                                .write_event(Event::Start(event.into_owned()))
                                .map_err(|error| {
                                    invalid(format!("无法写入场景 XML：{error}"))
                                })?;
                            for (&area_id, replacement) in additions {
                                let replacement = replacement
                                    .as_ref()
                                    .expect("新增地块过滤后必须存在目标状态");
                                write_new_area_entry(&mut writer, replacement)?;
                                matched.insert(area_id);
                            }
                            writer
                                .write_event(Event::Text(quick_xml::events::BytesText::new(
                                    "\n    ",
                                )))
                                .map_err(|error| {
                                    invalid(format!("无法写入场景 XML：{error}"))
                                })?;
                            writer
                                .write_event(Event::End(BytesEnd::new("list")))
                                .map_err(|error| {
                                    invalid(format!("无法写入场景 XML：{error}"))
                                })?;
                        }
                        continue;
                    }
                }
                if area_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"area"
                {
                    let area_id = event_u32_attribute(&reader, &event, "id")?
                        .ok_or_else(|| invalid("场景 area 节点缺少 id"))?;
                    if let Some(replacement) = replacements.get(&area_id) {
                        if !matched.insert(area_id) {
                            return Err(invalid(format!("场景地块 ID 重复：{area_id}")));
                        }
                        if let Some(replacement) = replacement {
                            let start = rewrite_area_start(&reader, &event, replacement)?;
                            if replacement.armies.is_empty() {
                                writer.write_event(Event::Empty(start)).map_err(|error| {
                                    invalid(format!("无法写入场景 XML：{error}"))
                                })?;
                            } else {
                                writer.write_event(Event::Start(start)).map_err(|error| {
                                    invalid(format!("无法写入场景 XML：{error}"))
                                })?;
                                write_armies(&mut writer, replacement)?;
                                writer
                                    .write_event(Event::Text(quick_xml::events::BytesText::new(
                                        "\n        ",
                                    )))
                                    .map_err(|error| {
                                        invalid(format!("无法写入场景 XML：{error}"))
                                    })?;
                                writer
                                    .write_event(Event::End(BytesEnd::new("area")))
                                    .map_err(|error| {
                                        invalid(format!("无法写入场景 XML：{error}"))
                                    })?;
                            }
                        }
                        continue;
                    }
                }
                if target_area.is_some_and(|(area_depth, _)| depth == area_depth + 1)
                    && event.name().as_ref() == b"army"
                {
                    continue;
                }
                writer
                    .write_event(Event::Empty(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
            }
            Event::End(event) => {
                if depth == 0 {
                    return Err(invalid("场景 XML 的结束标签不平衡"));
                }
                depth -= 1;
                if let Some(skip_depth) = skipped_area_depth {
                    if depth == skip_depth {
                        skipped_area_depth = None;
                    }
                    continue;
                }
                if let Some(skip_depth) = skipped_army_depth {
                    if depth == skip_depth {
                        skipped_army_depth = None;
                    }
                    continue;
                }
                if target_area.is_some_and(|(area_depth, _)| area_depth == depth)
                    && event.name().as_ref() == b"area"
                {
                    let (_, area_id) = target_area
                        .take()
                        .ok_or_else(|| CommandError::internal("批量地块写入缺少活动目标"))?;
                    let replacement = replacements[&area_id]
                        .as_ref()
                        .expect("活动地块目标必须存在");
                    write_armies(&mut writer, replacement)?;
                    if !replacement.armies.is_empty() {
                        writer
                            .write_event(Event::Text(quick_xml::events::BytesText::new(
                                "\n        ",
                            )))
                            .map_err(|error| {
                                invalid(format!("无法写入场景 XML：{error}"))
                            })?;
                    }
                }
                if area_list_depth == Some(depth) && event.name().as_ref() == b"list" {
                    for (&area_id, replacement) in replacements {
                        if matched.contains(&area_id) {
                            continue;
                        }
                        if let Some(replacement) = replacement {
                            write_new_area_entry(&mut writer, replacement)?;
                            matched.insert(area_id);
                        }
                    }
                    area_list_depth = None;
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
            }
            Event::Text(event)
                if target_area.is_some_and(|(area_depth, _)| depth == area_depth + 1)
                    && event
                        .decode()
                        .map_err(|error| invalid(format!("无法解析场景 XML 文本：{error}")))?
                        .trim()
                        .is_empty() => {}
            Event::Eof => break,
            event => {
                if skipped_area_depth.is_none() && skipped_army_depth.is_none() {
                    writer
                        .write_event(event.into_owned())
                        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                }
            }
        }
    }
    if !area_list_seen || area_list_depth.is_some() || target_area.is_some() {
        return Err(invalid("无法定位完整的场景 area 列表"));
    }
    Ok(writer.into_inner())
}

pub(super) fn write_new_area_entry(
    writer: &mut Writer<Vec<u8>>,
    area: &CanonicalScenarioArea,
) -> Result<(), CommandError> {
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n        ")))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    let mut start = BytesStart::new("area");
    let id = area.id.to_string();
    let level = area.construction.level.to_string();
    start.push_attribute(("id", id.as_str()));
    start.push_attribute(("country", area.country_id.as_str()));
    start.push_attribute(("construction", area.construction.kind.as_xml_str()));
    start.push_attribute(("level", level.as_str()));
    start.push_attribute(("installation", area.installation.as_xml_str()));
    if area.armies.is_empty() {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
        return Ok(());
    }
    writer
        .write_event(Event::Start(start))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    write_armies(writer, area)?;
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n        ")))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    writer
        .write_event(Event::End(BytesEnd::new("area")))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    Ok(())
}

pub(super) fn rewrite_area_start(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    replacement: &CanonicalScenarioArea,
) -> Result<BytesStart<'static>, CommandError> {
    let attributes = attributes(reader, event)?;
    let mut start = BytesStart::new("area");
    let mut id_seen = false;
    let mut country_seen = false;
    for (name, value) in &attributes {
        let next = match name.as_str() {
            "id" => {
                id_seen = true;
                replacement.id.to_string()
            }
            "country" => {
                country_seen = true;
                replacement.country_id.clone()
            }
            "construction" => replacement.construction.kind.as_xml_str().to_owned(),
            "level" => replacement.construction.level.to_string(),
            "installation" => replacement.installation.as_xml_str().to_owned(),
            _ => value.clone(),
        };
        start.push_attribute((name.as_str(), next.as_str()));
    }
    if !id_seen {
        let value = replacement.id.to_string();
        start.push_attribute(("id", value.as_str()));
    }
    if !country_seen {
        start.push_attribute(("country", replacement.country_id.as_str()));
    }
    for (name, value) in [
        (
            "construction",
            replacement.construction.kind.as_xml_str().to_owned(),
        ),
        ("level", replacement.construction.level.to_string()),
        (
            "installation",
            replacement.installation.as_xml_str().to_owned(),
        ),
    ] {
        if !attributes.contains_key(name) {
            start.push_attribute((name, value.as_str()));
        }
    }
    Ok(start.into_owned())
}

pub(super) fn write_armies(
    writer: &mut Writer<Vec<u8>>,
    area: &CanonicalScenarioArea,
) -> Result<(), CommandError> {
    for army in &area.armies {
        writer
            .write_event(Event::Text(quick_xml::events::BytesText::new(
                "\n            ",
            )))
            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
        let mut event = BytesStart::new("army");
        for (name, value) in scenario_army_xml_attributes(army) {
            event.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(event))
            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    }
    Ok(())
}

pub(super) fn scenario_army_xml_attributes(army: &CanonicalScenarioArmy) -> Vec<(String, String)> {
    let mut attributes = vec![("type".into(), army.unit_type.clone())];
    if let Some(name) = &army.display_name {
        attributes.push(("displayName".into(), name.clone()));
    }
    attributes.push(("level".into(), army.level.to_string()));
    attributes.push(("cards".into(), army.cards.to_string()));
    for (name, value) in [
        ("strength", army.strength),
        ("hp", army.hp),
        ("maxhp", army.max_hp.or(army.strength)),
        ("movement", army.movement.map(u32::from)),
        ("minatk", army.min_attack),
        ("maxatk", army.max_attack),
        ("exp", army.exp),
    ] {
        if let Some(value) = value {
            attributes.push((name.into(), value.to_string()));
        }
    }
    if let Some(active) = army.active {
        attributes.push(("active".into(), if active { "1" } else { "0" }.into()));
    }
    if let Some(direction) = army.direction {
        attributes.push(("direction".into(), direction.to_string()));
    }
    for (name, value) in [("morale", army.morale), ("moraleupturn", army.morale_up_turn)] {
        if let Some(value) = value {
            attributes.push((name.into(), value.to_string()));
        }
    }
    attributes.extend(untyped_attributes(&army.source_attributes));
    attributes
}

pub(super) fn is_typed_army_attribute(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "type"
            | "level"
            | "displayname"
            | "cards"
            | "strength"
            | "hp"
            | "currenthp"
            | "maxhp"
            | "movement"
            | "minatk"
            | "minattack"
            | "maxatk"
            | "maxattack"
            | "exp"
            | "active"
            | "direction"
            | "morale"
            | "moraleupturn"
    )
}

pub(super) fn scenario_area_matches_target(
    parsed: &CanonicalScenarioArea,
    target: &CanonicalScenarioArea,
) -> bool {
    if parsed.id != target.id
        || parsed.country_id != target.country_id
        || parsed.construction != target.construction
        || parsed.installation != target.installation
        || parsed.armies.len() != target.armies.len()
    {
        return false;
    }
    parsed
        .armies
        .iter()
        .zip(&target.armies)
        .all(|(left, right)| {
            left.instance_id == right.instance_id
                && left.unit_type == right.unit_type
                && left.display_name == right.display_name
                && left.level == right.level
                && left.cards == right.cards
                && left.strength == right.strength
                && left.hp == right.hp
                && left.max_hp == right.max_hp
                && left.movement == right.movement
                && left.min_attack == right.min_attack
                && left.max_attack == right.max_attack
                && left.exp == right.exp
                && left.active == right.active
                && left.direction == right.direction
                && left.morale == right.morale
                && left.morale_up_turn == right.morale_up_turn
                && untyped_attributes(&left.source_attributes)
                    == untyped_attributes(&right.source_attributes)
        })
}

pub(super) fn untyped_attributes(values: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    values
        .iter()
        .filter(|(name, _)| !is_typed_army_attribute(name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}
