use super::*;

#[derive(Debug, Clone, Copy)]
pub(super) enum ScenarioCountryMutation<'a> {
    Put {
        original_id: Option<&'a str>,
        replacement: &'a CanonicalScenarioCountry,
    },
    Remove {
        country_id: &'a str,
        clear_owned_areas: bool,
    },
    RemoveAndReassign {
        country_id: &'a str,
        replacement_country_id: &'a str,
    },
}

pub(super) fn rewrite_scenario_country(
    bytes: &[u8],
    mutation: ScenarioCountryMutation<'_>,
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(1024)));
    let mut depth = 0usize;
    let mut country_list_depth = None;
    let mut area_list_depth = None;
    let mut country_list_seen = false;
    let mut target_found = false;
    let mut country_added = false;
    let mut skipped_country_depth = None;
    let mut cleared_area_depth = None;
    let mut skipped_army_depth = None;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写场景国家：{error}")))?;
        match event {
            Event::Start(event) => {
                if skipped_country_depth.is_some() || skipped_army_depth.is_some() {
                    depth += 1;
                    continue;
                }
                if cleared_area_depth.is_some_and(|area_depth| depth == area_depth + 1)
                    && event.name().as_ref() == b"army"
                {
                    skipped_army_depth = Some(depth);
                    depth += 1;
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    match values.get("name").map(String::as_str) {
                        Some("country") => {
                            country_list_seen = true;
                            country_list_depth = Some(depth);
                        }
                        Some("area") => area_list_depth = Some(depth),
                        _ => {}
                    }
                }
                if country_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"country"
                {
                    let id = attributes(&reader, &event)?
                        .get("id")
                        .cloned()
                        .unwrap_or_default();
                    match mutation {
                        ScenarioCountryMutation::Put {
                            original_id: Some(original_id),
                            replacement,
                        } if id == original_id => {
                            if target_found {
                                return Err(invalid(format!("场景国家 ID 重复：{original_id}")));
                            }
                            target_found = true;
                            writer
                                .write_event(Event::Start(rewrite_country_start(
                                    &reader,
                                    &event,
                                    replacement,
                                )?))
                                .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                            depth += 1;
                            continue;
                        }
                        ScenarioCountryMutation::Remove { country_id, .. }
                        | ScenarioCountryMutation::RemoveAndReassign { country_id, .. }
                            if id == country_id =>
                        {
                            if target_found {
                                return Err(invalid(format!("场景国家 ID 重复：{country_id}")));
                            }
                            target_found = true;
                            skipped_country_depth = Some(depth);
                            depth += 1;
                            continue;
                        }
                        _ => {}
                    }
                }
                if area_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"area"
                {
                    if let Some((next_country, clear_objects)) =
                        country_area_rewrite(&reader, &event, mutation)?
                    {
                        writer
                            .write_event(Event::Start(rewrite_country_area_start(
                                &reader,
                                &event,
                                next_country,
                                clear_objects,
                            )?))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        if clear_objects {
                            cleared_area_depth = Some(depth);
                        }
                        depth += 1;
                        continue;
                    }
                }
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                depth += 1;
            }
            Event::Empty(event) => {
                if skipped_country_depth.is_some() || skipped_army_depth.is_some() {
                    continue;
                }
                if depth == 1 && event.name().as_ref() == b"list"
                    && attributes(&reader, &event)?.get("name").is_some_and(|name| name == "country")
                {
                    country_list_seen = true;
                    if let ScenarioCountryMutation::Put { original_id: None, replacement } = mutation {
                        let end = event.to_end();
                        writer.write_event(Event::Start(event.borrow()))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        write_country_entry(&mut writer, replacement)?;
                        writer.write_event(Event::End(end))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        country_added = true;
                        continue;
                    }
                }
                if cleared_area_depth.is_some_and(|area_depth| depth == area_depth + 1)
                    && event.name().as_ref() == b"army"
                {
                    continue;
                }
                if country_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"country"
                {
                    let id = attributes(&reader, &event)?
                        .get("id")
                        .cloned()
                        .unwrap_or_default();
                    match mutation {
                        ScenarioCountryMutation::Put {
                            original_id: Some(original_id),
                            replacement,
                        } if id == original_id => {
                            if target_found {
                                return Err(invalid(format!("场景国家 ID 重复：{original_id}")));
                            }
                            target_found = true;
                            writer
                                .write_event(Event::Empty(rewrite_country_start(
                                    &reader,
                                    &event,
                                    replacement,
                                )?))
                                .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                            continue;
                        }
                        ScenarioCountryMutation::Remove { country_id, .. }
                        | ScenarioCountryMutation::RemoveAndReassign { country_id, .. }
                            if id == country_id =>
                        {
                            if target_found {
                                return Err(invalid(format!("场景国家 ID 重复：{country_id}")));
                            }
                            target_found = true;
                            continue;
                        }
                        _ => {}
                    }
                }
                if area_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"area"
                {
                    if let Some((next_country, clear_objects)) =
                        country_area_rewrite(&reader, &event, mutation)?
                    {
                        writer
                            .write_event(Event::Empty(rewrite_country_area_start(
                                &reader,
                                &event,
                                next_country,
                                clear_objects,
                            )?))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        continue;
                    }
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
                if let Some(skip_depth) = skipped_country_depth {
                    if depth == skip_depth {
                        skipped_country_depth = None;
                    }
                    continue;
                }
                if let Some(skip_depth) = skipped_army_depth {
                    if depth == skip_depth {
                        skipped_army_depth = None;
                    }
                    continue;
                }
                if cleared_area_depth == Some(depth) && event.name().as_ref() == b"area" {
                    cleared_area_depth = None;
                }
                if country_list_depth == Some(depth) && event.name().as_ref() == b"list" {
                    if let ScenarioCountryMutation::Put {
                        original_id: None,
                        replacement,
                    } = mutation
                    {
                        write_country_entry(&mut writer, replacement)?;
                        country_added = true;
                    }
                    country_list_depth = None;
                }
                if area_list_depth == Some(depth) && event.name().as_ref() == b"list" {
                    area_list_depth = None;
                }
                if depth == 0 && event.name().as_ref() == b"battle" && !country_list_seen {
                    if let ScenarioCountryMutation::Put {
                        original_id: None,
                        replacement,
                    } = mutation
                    {
                        write_country_list(&mut writer, replacement)?;
                        country_added = true;
                    }
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
            }
            Event::Eof => break,
            event => {
                if skipped_country_depth.is_none() && skipped_army_depth.is_none() {
                    writer
                        .write_event(event.into_owned())
                        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                }
            }
        }
    }

    let completed = match mutation {
        ScenarioCountryMutation::Put {
            original_id: None, ..
        } => country_added,
        ScenarioCountryMutation::Put {
            original_id: Some(_),
            ..
        }
        | ScenarioCountryMutation::Remove { .. }
        | ScenarioCountryMutation::RemoveAndReassign { .. } => target_found,
    };
    if !completed {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_COUNTRY",
            "场景 XML 不包含要修改的国家或有效 country 列表",
            false,
        ));
    }
    Ok(writer.into_inner())
}

pub(super) fn rewrite_scenario_country_alliances(
    bytes: &[u8],
    target_ids: &BTreeSet<String>,
    alliance: &str,
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("场景 XML 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(bytes.len().saturating_add(256)));
    let mut depth = 0usize;
    let mut country_list_depth = None;
    let mut matched = BTreeSet::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法重写场景阵营成员：{error}")))?;
        match event {
            Event::Start(event) => {
                if depth == 1 && event.name().as_ref() == b"list" {
                    let values = attributes(&reader, &event)?;
                    if values.get("name").map(String::as_str) == Some("country") {
                        country_list_depth = Some(depth);
                    }
                }
                if country_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"country"
                {
                    let id = attributes(&reader, &event)?
                        .get("id")
                        .cloned()
                        .unwrap_or_default();
                    if target_ids.contains(&id) {
                        if !matched.insert(id.clone()) {
                            return Err(invalid(format!("场景国家 ID 重复：{id}")));
                        }
                        writer
                            .write_event(Event::Start(rewrite_country_alliance_start(
                                &reader, &event, alliance,
                            )?))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        depth += 1;
                        continue;
                    }
                }
                writer
                    .write_event(Event::Start(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                depth += 1;
            }
            Event::Empty(event) => {
                if country_list_depth.is_some_and(|list_depth| depth == list_depth + 1)
                    && event.name().as_ref() == b"country"
                {
                    let id = attributes(&reader, &event)?
                        .get("id")
                        .cloned()
                        .unwrap_or_default();
                    if target_ids.contains(&id) {
                        if !matched.insert(id.clone()) {
                            return Err(invalid(format!("场景国家 ID 重复：{id}")));
                        }
                        writer
                            .write_event(Event::Empty(rewrite_country_alliance_start(
                                &reader, &event, alliance,
                            )?))
                            .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
                        continue;
                    }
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
                if country_list_depth == Some(depth) && event.name().as_ref() == b"list" {
                    country_list_depth = None;
                }
                writer
                    .write_event(Event::End(event.into_owned()))
                    .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
            }
            Event::Eof => break,
            event => writer
                .write_event(event.into_owned())
                .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?,
        }
    }

    if matched != *target_ids {
        return Err(CommandError::new(
            "UNKNOWN_SCENARIO_COUNTRY",
            "场景 XML 不包含全部要调整阵营的国家",
            false,
        )
        .field("countryIds"));
    }
    Ok(writer.into_inner())
}

pub(super) fn country_area_rewrite<'a>(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    mutation: ScenarioCountryMutation<'a>,
) -> Result<Option<(&'a str, bool)>, CommandError> {
    let values = attributes(reader, event)?;
    let current = values
        .get("country")
        .map(String::as_str)
        .unwrap_or_default();
    Ok(match mutation {
        ScenarioCountryMutation::Put {
            original_id: Some(original_id),
            replacement,
        } if original_id != replacement.id && current == original_id => {
            Some((replacement.id.as_str(), false))
        }
        ScenarioCountryMutation::Remove {
            country_id,
            clear_owned_areas: true,
        } if current == country_id => Some(("", true)),
        ScenarioCountryMutation::RemoveAndReassign {
            country_id,
            replacement_country_id,
        } if current == country_id => Some((replacement_country_id, false)),
        _ => None,
    })
}

pub(super) fn rewrite_country_start(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    country: &CanonicalScenarioCountry,
) -> Result<BytesStart<'static>, CommandError> {
    let attributes = attributes(reader, event)?;
    let mut start = BytesStart::new("country");
    for (name, value) in &attributes {
        if name == "controlMode" && country.control_mode.is_empty() { continue; }
        let next = country_attribute_value(country, name).unwrap_or(value);
        start.push_attribute((name.as_str(), next));
    }
    for name in COUNTRY_ATTRIBUTE_NAMES {
        if name == "controlMode" && country.control_mode.is_empty() { continue; }
        if !attributes.contains_key(name) {
            start.push_attribute((name, country_attribute_value(country, name).unwrap()));
        }
    }
    Ok(start.into_owned())
}

pub(super) fn rewrite_country_alliance_start(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    alliance: &str,
) -> Result<BytesStart<'static>, CommandError> {
    let attributes = attributes(reader, event)?;
    let mut start = BytesStart::new("country");
    for (name, value) in &attributes {
        start.push_attribute((
            name.as_str(),
            if name == "alliance" { alliance } else { value },
        ));
    }
    if !attributes.contains_key("alliance") {
        start.push_attribute(("alliance", alliance));
    }
    Ok(start.into_owned())
}

pub(super) fn validate_managed_alliance_code(alliance: &str) -> Result<(), CommandError> {
    let valid = domain::is_custom_alliance_code(alliance) || domain::is_numeric_alliance_code(alliance) || alliance == "n"
        || (alliance.len() == 1 && alliance.as_bytes()[0].is_ascii_lowercase() && alliance != "d");
    if valid {
        return Ok(());
    }
    Err(CommandError::new(
        "INVALID_SCENARIO_ALLIANCE_ASSIGNMENT",
        "目标阵营必须是有效字母、非负 32 位整数或 xrrggbb 颜色代码，或使用 n 表示中立",
        false,
    )
    .field("alliance"))
}

pub(super) fn rewrite_country_area_start(
    reader: &Reader<&[u8]>,
    event: &BytesStart<'_>,
    country_id: &str,
    clear_objects: bool,
) -> Result<BytesStart<'static>, CommandError> {
    let attributes = attributes(reader, event)?;
    let mut start = BytesStart::new("area");
    for (name, value) in &attributes {
        let next = match name.as_str() {
            "country" => country_id,
            "construction" if clear_objects => "none",
            "level" if clear_objects => "0",
            "installation" if clear_objects => "none",
            _ => value,
        };
        start.push_attribute((name.as_str(), next));
    }
    if !attributes.contains_key("country") {
        start.push_attribute(("country", country_id));
    }
    if clear_objects {
        for (name, value) in [
            ("construction", "none"),
            ("level", "0"),
            ("installation", "none"),
        ] {
            if !attributes.contains_key(name) {
                start.push_attribute((name, value));
            }
        }
    }
    Ok(start.into_owned())
}

pub(super) const COUNTRY_ATTRIBUTE_NAMES: [&str; 16] = [
    "id",
    "name",
    "label",
    "commander",
    "ai",
    "controlMode",
    "defeated",
    "taxfactor",
    "money",
    "industry",
    "techlevel",
    "alliance",
    "r",
    "g",
    "b",
    "a",
];

pub(super) fn country_attribute_value<'a>(
    country: &'a CanonicalScenarioCountry,
    name: &str,
) -> Option<&'a str> {
    match name {
        "id" => Some(&country.id),
        "name" => Some(&country.name),
        "label" => Some(&country.label),
        "commander" => Some(&country.commander),
        "ai" => Some(&country.ai),
        "controlMode" => Some(&country.control_mode),
        "defeated" => Some(&country.defeated),
        "taxfactor" => Some(&country.tax_factor),
        "money" => Some(&country.money),
        "industry" => Some(&country.industry),
        "techlevel" => Some(&country.tech_level),
        "alliance" => Some(&country.alliance),
        "r" => Some(&country.red),
        "g" => Some(&country.green),
        "b" => Some(&country.blue),
        "a" => Some(&country.alpha),
        _ => None,
    }
}

pub(super) fn country_start(country: &CanonicalScenarioCountry) -> BytesStart<'static> {
    let mut start = BytesStart::new("country");
    for name in COUNTRY_ATTRIBUTE_NAMES {
        if name == "controlMode" && country.control_mode.is_empty() { continue; }
        start.push_attribute((name, country_attribute_value(country, name).unwrap()));
    }
    start.into_owned()
}

pub(super) fn write_country_entry(
    writer: &mut Writer<Vec<u8>>,
    country: &CanonicalScenarioCountry,
) -> Result<(), CommandError> {
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n        ")))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    writer
        .write_event(Event::Empty(country_start(country)))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    Ok(())
}

pub(super) fn write_country_list(
    writer: &mut Writer<Vec<u8>>,
    country: &CanonicalScenarioCountry,
) -> Result<(), CommandError> {
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n    ")))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    let mut list = BytesStart::new("list");
    list.push_attribute(("name", "country"));
    writer
        .write_event(Event::Start(list))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    write_country_entry(writer, country)?;
    writer
        .write_event(Event::End(BytesEnd::new("list")))
        .map_err(|error| invalid(format!("无法写入场景 XML：{error}")))?;
    Ok(())
}

