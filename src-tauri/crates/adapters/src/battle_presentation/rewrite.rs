use super::*;

pub(super) fn rewrite_battle_fragment(
    fragment: &[u8],
    current: &CanonicalBattlePresentation,
    replacement: &CanonicalBattlePresentation,
) -> Result<Vec<u8>, CommandError> {
    let flags_changed = current.flags != replacement.flags;
    let arrows_changed = current.arrows != replacement.arrows;
    let mut reader = Reader::from_reader(fragment);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(fragment.len().saturating_add(1_024)));
    let mut depth = 0usize;
    let mut root_seen = false;
    let mut list_occurrences = BTreeMap::<MarkerKind, usize>::new();
    let mut active_list: Option<ActiveMarkerList> = None;
    let mut skip_marker_depth: Option<usize> = None;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析目标战役片段：{error}")))?;
        if let Some(skip_depth) = skip_marker_depth {
            match event {
                Event::Start(_) => depth = depth.saturating_add(1),
                Event::End(_) => {
                    depth = depth.saturating_sub(1);
                    if depth == skip_depth {
                        skip_marker_depth = None;
                    }
                }
                Event::Eof => return Err(invalid("删除 marker 时遇到未闭合来源元素")),
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(start) if depth == 0 && start.name().as_ref() == b"battle" => {
                root_seen = true;
                writer
                    .write_event(Event::Start(battle_start(replacement)?))
                    .map_err(xml_write_error)?;
                depth = 1;
            }
            Event::Empty(start) if depth == 0 && start.name().as_ref() == b"battle" => {
                root_seen = true;
                let missing = missing_marker_lists(current, replacement);
                if missing.is_empty() {
                    writer
                        .write_event(Event::Empty(battle_start(replacement)?))
                        .map_err(xml_write_error)?;
                } else {
                    writer
                        .write_event(Event::Start(battle_start(replacement)?))
                        .map_err(xml_write_error)?;
                    write_missing_marker_lists(&mut writer, &missing, true)?;
                    writer
                        .write_event(Event::End(BytesEnd::new("battle")))
                        .map_err(xml_write_error)?;
                }
            }
            Event::Start(start) if depth == 1 && start.name().as_ref() == b"list" => {
                let kind = marker_kind(&reader, &start)?;
                let occurrence = kind.map(|kind| {
                    let occurrence = list_occurrences.entry(kind).or_insert(0);
                    *occurrence += 1;
                    *occurrence
                });
                let should_edit = occurrence == Some(1)
                    && match kind {
                        Some(MarkerKind::Flag) => flags_changed,
                        Some(MarkerKind::Arrow) => arrows_changed,
                        None => false,
                    };
                writer
                    .write_event(Event::Start(start))
                    .map_err(xml_write_error)?;
                depth += 1;
                active_list =
                    should_edit.then(|| ActiveMarkerList::new(kind.expect("已匹配 kind")));
            }
            Event::Empty(start) if depth == 1 && start.name().as_ref() == b"list" => {
                let kind = marker_kind(&reader, &start)?;
                let occurrence = kind.map(|kind| {
                    let occurrence = list_occurrences.entry(kind).or_insert(0);
                    *occurrence += 1;
                    *occurrence
                });
                let should_edit = occurrence == Some(1)
                    && match kind {
                        Some(MarkerKind::Flag) => flags_changed,
                        Some(MarkerKind::Arrow) => arrows_changed,
                        None => false,
                    };
                if should_edit {
                    let kind = kind.expect("已匹配 kind");
                    let target = marker_list(replacement, kind);
                    if target.markers.is_empty() {
                        writer
                            .write_event(Event::Empty(start))
                            .map_err(xml_write_error)?;
                    } else {
                        writer
                            .write_event(Event::Start(start))
                            .map_err(xml_write_error)?;
                        write_new_markers(&mut writer, kind, &target.markers, false)?;
                        writer
                            .write_event(Event::End(BytesEnd::new("list")))
                            .map_err(xml_write_error)?;
                    }
                } else {
                    writer
                        .write_event(Event::Empty(start))
                        .map_err(xml_write_error)?;
                }
            }
            Event::Start(start) if is_active_marker(&active_list, depth, start.name().as_ref()) => {
                let active = active_list.as_mut().expect("guard 已验证 active list");
                let ordinal = active.next_ordinal();
                if let Some(target) = desired_existing_marker(replacement, active.kind, ordinal) {
                    let source = current_marker(current, active.kind, ordinal)?;
                    if source == target {
                        writer
                            .write_event(Event::Start(start))
                            .map_err(xml_write_error)?;
                    } else {
                        writer
                            .write_event(Event::Start(marker_start(active.kind, target)?))
                            .map_err(xml_write_error)?;
                    }
                    depth += 1;
                } else {
                    skip_marker_depth = Some(depth);
                    depth += 1;
                }
            }
            Event::Empty(start) if is_active_marker(&active_list, depth, start.name().as_ref()) => {
                let active = active_list.as_mut().expect("guard 已验证 active list");
                let ordinal = active.next_ordinal();
                if let Some(target) = desired_existing_marker(replacement, active.kind, ordinal) {
                    let source = current_marker(current, active.kind, ordinal)?;
                    if source == target {
                        writer
                            .write_event(Event::Empty(start))
                            .map_err(xml_write_error)?;
                    } else {
                        writer
                            .write_event(Event::Empty(marker_start(active.kind, target)?))
                            .map_err(xml_write_error)?;
                    }
                }
            }
            Event::Start(start) => {
                writer
                    .write_event(Event::Start(start))
                    .map_err(xml_write_error)?;
                depth = depth.saturating_add(1);
            }
            Event::Empty(start) => writer
                .write_event(Event::Empty(start))
                .map_err(xml_write_error)?,
            Event::End(end) => {
                if depth == 0 {
                    return Err(invalid("目标战役片段的结束标签不平衡"));
                }
                depth -= 1;
                if depth == 1 && end.name().as_ref() == b"list" {
                    if let Some(active) = active_list.take() {
                        let target = marker_list(replacement, active.kind);
                        let new_markers = target
                            .markers
                            .iter()
                            .filter(|marker| marker.source_ordinal.is_none())
                            .collect::<Vec<_>>();
                        write_new_markers(&mut writer, active.kind, &new_markers, true)?;
                    }
                } else if depth == 0 && end.name().as_ref() == b"battle" {
                    let missing = missing_marker_lists(current, replacement);
                    write_missing_marker_lists(&mut writer, &missing, false)?;
                }
                writer
                    .write_event(Event::End(end))
                    .map_err(xml_write_error)?;
            }
            Event::Eof => break,
            event => writer.write_event(event).map_err(xml_write_error)?,
        }
    }
    if !root_seen || depth != 0 || skip_marker_depth.is_some() || active_list.is_some() {
        return Err(invalid("目标战役片段结构不完整"));
    }
    Ok(writer.into_inner())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum MarkerKind {
    Flag,
    Arrow,
}

impl MarkerKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Flag => "flag",
            Self::Arrow => "arrow",
        }
    }
}

pub(super) struct ActiveMarkerList {
    pub(super) kind: MarkerKind,
    pub(super) source_ordinal: u32,
}

impl ActiveMarkerList {
    fn new(kind: MarkerKind) -> Self {
        Self {
            kind,
            source_ordinal: 0,
        }
    }

    fn next_ordinal(&mut self) -> u32 {
        let ordinal = self.source_ordinal;
        self.source_ordinal = self.source_ordinal.saturating_add(1);
        ordinal
    }
}

pub(super) fn marker_kind(
    reader: &Reader<&[u8]>,
    start: &BytesStart<'_>,
) -> Result<Option<MarkerKind>, CommandError> {
    Ok(match attribute_value(reader, start, "type")?.as_deref() {
        Some("flag") => Some(MarkerKind::Flag),
        Some("arrow") => Some(MarkerKind::Arrow),
        _ => None,
    })
}

pub(super) fn is_active_marker(active: &Option<ActiveMarkerList>, depth: usize, name: &[u8]) -> bool {
    depth == 2
        && active
            .as_ref()
            .is_some_and(|active| name == active.kind.as_str().as_bytes())
}

pub(super) fn marker_list(
    battle: &CanonicalBattlePresentation,
    kind: MarkerKind,
) -> &CanonicalBattlePresentationMarkerList {
    match kind {
        MarkerKind::Flag => &battle.flags,
        MarkerKind::Arrow => &battle.arrows,
    }
}

pub(super) fn desired_existing_marker(
    battle: &CanonicalBattlePresentation,
    kind: MarkerKind,
    ordinal: u32,
) -> Option<&CanonicalBattlePresentationMarker> {
    marker_list(battle, kind)
        .markers
        .iter()
        .find(|marker| marker.source_ordinal == Some(ordinal))
}

pub(super) fn current_marker(
    battle: &CanonicalBattlePresentation,
    kind: MarkerKind,
    ordinal: u32,
) -> Result<&CanonicalBattlePresentationMarker, CommandError> {
    desired_existing_marker(battle, kind, ordinal)
        .ok_or_else(|| working_copy_error("marker 来源序号与当前战役投影不一致"))
}

pub(super) fn missing_marker_lists<'a>(
    current: &CanonicalBattlePresentation,
    replacement: &'a CanonicalBattlePresentation,
) -> Vec<(MarkerKind, &'a CanonicalBattlePresentationMarkerList)> {
    [MarkerKind::Flag, MarkerKind::Arrow]
        .into_iter()
        .filter_map(|kind| {
            let before = marker_list(current, kind);
            let after = marker_list(replacement, kind);
            (!before.source_present && after.source_present).then_some((kind, after))
        })
        .collect()
}

pub(super) fn write_new_markers<T>(
    writer: &mut Writer<Vec<u8>>,
    kind: MarkerKind,
    markers: &[T],
    source_has_trailing_indent: bool,
) -> Result<(), CommandError>
where
    T: std::borrow::Borrow<CanonicalBattlePresentationMarker>,
{
    if markers.is_empty() {
        return Ok(());
    }
    if source_has_trailing_indent {
        writer.get_mut().extend_from_slice(b"    ");
    }
    for (index, marker) in markers.iter().enumerate() {
        if index > 0 || !source_has_trailing_indent {
            writer.get_mut().extend_from_slice(b"\n            ");
        }
        writer
            .write_event(Event::Empty(marker_start(kind, marker.borrow())?))
            .map_err(xml_write_error)?;
    }
    writer.get_mut().extend_from_slice(b"\n        ");
    Ok(())
}

pub(super) fn write_missing_marker_lists(
    writer: &mut Writer<Vec<u8>>,
    lists: &[(MarkerKind, &CanonicalBattlePresentationMarkerList)],
    root_was_empty: bool,
) -> Result<(), CommandError> {
    if lists.is_empty() {
        return Ok(());
    }
    if !root_was_empty {
        writer.get_mut().extend_from_slice(b"    ");
    }
    for (index, (kind, list)) in lists.iter().enumerate() {
        if index > 0 || root_was_empty {
            writer.get_mut().extend_from_slice(b"\n        ");
        }
        let mut start = BytesStart::new("list");
        start.push_attribute(("type", kind.as_str()));
        for (name, value) in &list.source_attributes {
            start.push_attribute((name.as_str(), value.as_str()));
        }
        if list.markers.is_empty() {
            writer
                .write_event(Event::Empty(start))
                .map_err(xml_write_error)?;
        } else {
            writer
                .write_event(Event::Start(start))
                .map_err(xml_write_error)?;
            write_new_markers(writer, *kind, &list.markers, false)?;
            writer
                .write_event(Event::End(BytesEnd::new("list")))
                .map_err(xml_write_error)?;
        }
    }
    writer.get_mut().extend_from_slice(b"\n    ");
    Ok(())
}

pub(super) fn battle_start(battle: &CanonicalBattlePresentation) -> Result<BytesStart<'static>, CommandError> {
    validate_battle_presentation(battle)?;
    let mut start = BytesStart::new("battle");
    start.push_attribute(("name", battle.name.as_str()));
    push_optional_attribute(&mut start, "displayorder", &battle.display_order);
    push_optional_attribute(&mut start, "centerx", &battle.center_x);
    push_optional_attribute(&mut start, "centery", &battle.center_y);
    
    start.push_attribute(("age", battle.age.as_deref().unwrap_or("")));
    push_optional_attribute(&mut start, "agex", &battle.age_x);
    push_optional_attribute(&mut start, "agey", &battle.age_y);
    push_optional_attribute(&mut start, "victory", &battle.victory);
    push_optional_attribute(&mut start, "greatvictory", &battle.great_victory);
    if battle.victory_condition != CanonicalBattleVictoryConditionType::EliminateEnemies {
        start.push_attribute(("victorycondition", victory_condition_name(battle.victory_condition)));
    }
    push_optional_attribute(&mut start, "victorytarget", &battle.victory_target);
    if battle.great_victory_condition != CanonicalBattleVictoryConditionType::TurnLimit {
        start.push_attribute((
            "greatvictorycondition",
            victory_condition_name(battle.great_victory_condition),
        ));
    }
    push_optional_attribute(&mut start, "greatvictorytarget", &battle.great_victory_target);
    push_optional_attribute(&mut start, "title", &battle.title);
    if !battle.title_visible {
        start.push_attribute(("showtitle", "0"));
    }
    push_optional_attribute(&mut start, "panelmode", &battle.panel_mode);
    push_optional_attribute(&mut start, "buttonimage", &battle.button_image);
    push_optional_attribute(&mut start, "titleimage", &battle.title_image);
    push_optional_attribute(&mut start, "background", &battle.background);
    for (name, value) in &battle.source_attributes {
        start.push_attribute((name.as_str(), value.as_str()));
    }
    Ok(start.into_owned())
}

fn victory_condition_name(value: CanonicalBattleVictoryConditionType) -> &'static str {
    match value {
        CanonicalBattleVictoryConditionType::EliminateEnemies => "eliminateEnemies",
        CanonicalBattleVictoryConditionType::OccupyArea => "occupyArea",
        CanonicalBattleVictoryConditionType::DefeatArmy => "defeatArmy",
        CanonicalBattleVictoryConditionType::TurnLimit => "turnLimit",
    }
}

pub(super) fn marker_start(
    kind: MarkerKind,
    marker: &CanonicalBattlePresentationMarker,
) -> Result<BytesStart<'static>, CommandError> {
    validate_marker(marker, kind.as_str())?;
    let mut start = BytesStart::new(kind.as_str());
    push_optional_attribute(&mut start, "name", &marker.name);
    push_optional_attribute(&mut start, "x", &marker.x);
    push_optional_attribute(&mut start, "y", &marker.y);
    push_optional_attribute(&mut start, "rot", &marker.rotation);
    push_optional_attribute(&mut start, "scale", &marker.scale);
    for (name, value) in &marker.source_attributes {
        start.push_attribute((name.as_str(), value.as_str()));
    }
    Ok(start.into_owned())
}

pub(super) fn push_optional_attribute(start: &mut BytesStart<'_>, name: &'static str, value: &Option<String>) {
    if let Some(value) = value {
        start.push_attribute((name, value.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battle_age_is_present_even_when_unset_or_cleared() {
        for source in [
            br#"<battlelist><battle name="axis 1"/></battlelist>"#.as_slice(),
            br#"<battlelist><battle name="axis 1" age="1939"/></battlelist>"#.as_slice(),
        ] {
            let before = parse_battle_list(source).unwrap();
            let current = &before.project.battles[0];
            let mut replacement = current.clone();
            replacement.age = None;
            let range = before.battle_ranges.get(&battle_key(current)).unwrap();
            let fragment = rewrite_battle_fragment(&source[range.clone()], current, &replacement).unwrap();
            let document = parse_xml_document(&fragment).unwrap();
            assert_eq!(document.root.attributes.get("age").map(String::as_str), Some(""));
            let mut bytes = b"<battlelist>".to_vec();
            bytes.extend_from_slice(&fragment);
            bytes.extend_from_slice(b"</battlelist>");
            let after = parse_battle_list(&bytes).unwrap();
            verify_generated_project(&before.project, &replacement, &after.project).unwrap();
        }
    }

    #[test]
    fn battle_age_preserves_explicit_value() {
        let parsed = parse_battle_list(br#"<battlelist><battle name="axis 1" age="1939 &amp; 1940"/></battlelist>"#).unwrap();
        let mut writer = Writer::new(Vec::new());
        writer.write_event(Event::Empty(battle_start(&parsed.project.battles[0]).unwrap())).unwrap();
        let bytes = writer.into_inner();
        let document = parse_xml_document(&bytes).unwrap();
        assert_eq!(document.root.attributes["age"], "1939 & 1940");
    }
}
