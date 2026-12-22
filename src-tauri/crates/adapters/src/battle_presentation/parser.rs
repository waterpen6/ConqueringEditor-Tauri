use super::*;

pub(super) fn parse_battle_list(bytes: &[u8]) -> Result<ParsedBattleList, CommandError> {
    let document = parse_xml_document(bytes)?;
    if document.root.name != "battlelist" || document.root.empty {
        return Err(invalid(
            "battlelist.xml 根节点必须是非空的唯一 battlelist 元素",
        ));
    }
    validate_source_attributes(&document.root.attributes, &[], "battlelist")?;
    let root_closing_start = document
        .root
        .closing_start
        .ok_or_else(|| invalid("battlelist.xml 根元素缺少结束标签"))?;
    let insertion_offset = closing_line_start(bytes, root_closing_start);
    let inline_closing = insertion_offset == root_closing_start;
    let closing_indent = line_indent(bytes, document.root.range.start);
    let child_indent = document
        .root
        .direct_elements()
        .next()
        .map(|element| line_indent(bytes, element.range.start))
        .filter(|indent| !indent.is_empty())
        .unwrap_or_else(|| {
            let mut indent = closing_indent.clone();
            indent.push(b'\t');
            indent
        });
    let newline = detect_newline(bytes).to_vec();
    let mut battles = Vec::new();
    let mut battle_ranges = BTreeMap::new();
    let mut opaque_battle_count = 0u32;
    let mut root_attributes = document.root.attributes.clone();
    let global_rules = parse_global_rules(&mut root_attributes);
    let mut source_extensions_present = document.outer_extensions_present
        || !root_attributes.is_empty()
        || document.root.has_non_element_extensions();

    for child in &document.root.children {
        let XmlNode::Element(element) = child else {
            continue;
        };
        if element.name != "battle" {
            source_extensions_present = true;
            continue;
        }
        let Some(name) = element.attributes.get("name") else {
            opaque_battle_count = opaque_battle_count.saturating_add(1);
            source_extensions_present = true;
            continue;
        };
        let Some(key) = parse_battle_name(name) else {
            opaque_battle_count = opaque_battle_count.saturating_add(1);
            source_extensions_present = true;
            continue;
        };
        let battle = canonical_battle(element, key.clone())?;
        if battle_ranges
            .insert(key.clone(), element.range.clone())
            .is_some()
        {
            return Err(invalid(format!(
                "battlelist.xml 包含重复战役 {} {}",
                key.0, key.1
            )));
        }
        battles.push(battle);
    }
    battles.sort_by(|left, right| battle_sort_key(left).cmp(&battle_sort_key(right)));
    Ok(ParsedBattleList {
        project: CanonicalBattlePresentationProject {
            initialized: true,
            file: Some(CanonicalBattlePresentationFile {
                path: BATTLE_PRESENTATION_FILE.into(),
                byte_length: bytes.len() as u64,
                sha256: sha256(bytes),
            }),
            battles,
            global_rules,
            source_attributes: root_attributes,
            source_extensions_present,
            opaque_battle_count,
        },
        battle_ranges,
        insertion_offset,
        child_indent,
        closing_indent,
        inline_closing,
        newline,
    })
}

pub(super) fn canonical_battle(
    element: &XmlElement,
    (series, level): (String, u32),
) -> Result<CanonicalBattlePresentation, CommandError> {
    let mut attributes = element.attributes.clone();
    let name = attributes
        .remove("name")
        .ok_or_else(|| invalid("战役条目缺少 name 属性"))?;
    let display_order = attributes.remove("displayorder");
    let center_x = attributes.remove("centerx");
    let center_y = attributes.remove("centery");
    let age = attributes.remove("age");
    let age_x = attributes.remove("agex");
    let age_y = attributes.remove("agey");
    let victory = attributes.remove("victory");
    let great_victory = attributes.remove("greatvictory");
    let victory_condition = parse_victory_condition(
        attributes.remove("victorycondition"),
        CanonicalBattleVictoryConditionType::EliminateEnemies,
        "battle.victoryCondition",
    )?;
    let victory_target = attributes.remove("victorytarget");
    let great_victory_condition = parse_victory_condition(
        attributes.remove("greatvictorycondition"),
        CanonicalBattleVictoryConditionType::TurnLimit,
        "battle.greatVictoryCondition",
    )?;
    let great_victory_target = attributes.remove("greatvictorytarget");
    let title = attributes.remove("title");
    let title_visible = attributes
        .remove("showtitle")
        .and_then(|value| value.parse::<i32>().ok())
        != Some(0);
    let panel_mode = attributes.remove("panelmode");
    let button_image = attributes.remove("buttonimage");
    let title_image = attributes.remove("titleimage");
    let background = attributes.remove("background");
    validate_source_attributes(&attributes, BATTLE_ATTRIBUTES, "battle")?;

    let flag_lists = marker_lists(element, "flag");
    let arrow_lists = marker_lists(element, "arrow");
    let flags = canonical_marker_list(&flag_lists, "flag")?;
    let arrows = canonical_marker_list(&arrow_lists, "arrow")?;
    let source_extensions_present = !attributes.is_empty()
        || element.has_non_element_extensions()
        || element.direct_elements().any(|child| {
            if child.name != "list" {
                return true;
            }
            !matches!(
                child.attributes.get("type").map(String::as_str),
                Some("flag" | "arrow")
            )
        })
        || flag_lists.len() > 1
        || arrow_lists.len() > 1;
    let battle = CanonicalBattlePresentation {
        name,
        series,
        level,
        display_order,
        center_x,
        center_y,
        age,
        age_x,
        age_y,
        victory,
        great_victory,
        victory_condition,
        victory_target,
        great_victory_condition,
        great_victory_target,
        title,
        title_visible,
        panel_mode,
        button_image,
        title_image,
        background,
        cover_asset: None,
        flags,
        arrows,
        source_attributes: attributes,
        source_extensions_present,
    };
    validate_battle_presentation(&battle)?;
    Ok(battle)
}

fn parse_victory_condition(
    value: Option<String>,
    fallback: CanonicalBattleVictoryConditionType,
    field: &str,
) -> Result<CanonicalBattleVictoryConditionType, CommandError> {
    match value.as_deref() {
        None | Some("") => Ok(fallback),
        Some("eliminateEnemies") => Ok(CanonicalBattleVictoryConditionType::EliminateEnemies),
        Some("occupyArea") => Ok(CanonicalBattleVictoryConditionType::OccupyArea),
        Some("defeatArmy") => Ok(CanonicalBattleVictoryConditionType::DefeatArmy),
        Some("turnLimit") => Ok(CanonicalBattleVictoryConditionType::TurnLimit),
        Some(_) => Err(field_error(field, "胜利条件类型不受支持")),
    }
}

fn parse_global_rules(
    attributes: &mut BattlePresentationSourceAttributes,
) -> CanonicalBattleGlobalRules {
    let boolean = |attributes: &mut BattlePresentationSourceAttributes, name: &str| {
        attributes
            .remove(name)
            .and_then(|value| value.parse::<i32>().ok())
            .is_some_and(|value| value != 0)
    };
    let rate = |attributes: &mut BattlePresentationSourceAttributes, name: &str| {
        attributes
            .remove(name)
            .and_then(|value| value.parse::<i32>().ok())
            .map_or(10, |value| value.clamp(0, 100) as u8)
    };
    CanonicalBattleGlobalRules {
        world_wrap: boolean(attributes, "defaultWorldWrap"),
        maintenance_money_enabled: boolean(attributes, "defaultMaintenanceMoneyEnabled"),
        maintenance_money_rate: rate(attributes, "defaultMaintenanceMoneyRate"),
        maintenance_industry_enabled: boolean(
            attributes,
            "defaultMaintenanceIndustryEnabled",
        ),
        maintenance_industry_rate: rate(attributes, "defaultMaintenanceIndustryRate"),
    }
}

pub(super) fn marker_lists<'a>(element: &'a XmlElement, marker_type: &str) -> Vec<&'a XmlElement> {
    element
        .direct_elements()
        .filter(|child| {
            child.name == "list"
                && child.attributes.get("type").map(String::as_str) == Some(marker_type)
        })
        .collect()
}

pub(super) fn canonical_marker_list(
    lists: &[&XmlElement],
    marker_type: &str,
) -> Result<CanonicalBattlePresentationMarkerList, CommandError> {
    let Some(list) = lists.first().copied() else {
        return Ok(CanonicalBattlePresentationMarkerList {
            source_present: false,
            markers: Vec::new(),
            source_attributes: BattlePresentationSourceAttributes::new(),
            source_extensions_present: false,
            editing_blocked_reason: None,
        });
    };
    let mut source_attributes = list.attributes.clone();
    source_attributes.remove("type");
    validate_source_attributes(&source_attributes, &["type"], "marker list")?;
    let marker_elements = list
        .direct_elements()
        .filter(|child| child.name == marker_type)
        .collect::<Vec<_>>();
    if marker_elements.len() > MAX_MARKERS_PER_LIST {
        return Err(invalid(format!(
            "{marker_type} 标记数量超过 {MAX_MARKERS_PER_LIST} 个安全上限"
        )));
    }
    let markers = marker_elements
        .into_iter()
        .enumerate()
        .map(|(ordinal, element)| canonical_marker(element, ordinal))
        .collect::<Result<Vec<_>, _>>()?;
    let source_extensions_present = !source_attributes.is_empty()
        || list.has_non_element_extensions()
        || list
            .direct_elements()
            .any(|child| child.name != marker_type);
    Ok(CanonicalBattlePresentationMarkerList {
        source_present: true,
        markers,
        source_attributes,
        source_extensions_present,
        editing_blocked_reason: (lists.len() > 1).then(|| {
            format!(
                "发现 {} 个 type=\"{marker_type}\" 列表；字段编辑仍可用，但标记修改因来源歧义被阻断",
                lists.len()
            )
        }),
    })
}

pub(super) fn canonical_marker(
    element: &XmlElement,
    ordinal: usize,
) -> Result<CanonicalBattlePresentationMarker, CommandError> {
    let mut attributes = element.attributes.clone();
    let name = attributes.remove("name");
    let x = attributes.remove("x");
    let y = attributes.remove("y");
    let rotation = attributes.remove("rot");
    let scale = attributes.remove("scale");
    validate_source_attributes(&attributes, MARKER_ATTRIBUTES, "marker")?;
    Ok(CanonicalBattlePresentationMarker {
        source_ordinal: Some(
            u32::try_from(ordinal).map_err(|_| invalid("marker 来源序号超过 u32 范围"))?,
        ),
        name,
        x,
        y,
        rotation,
        scale,
        source_extensions_present: !attributes.is_empty()
            || element.has_non_element_extensions()
            || element.direct_elements().next().is_some(),
        source_attributes: attributes,
    })
}

pub(super) fn parse_xml_document(bytes: &[u8]) -> Result<XmlDocument, CommandError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_BATTLE_PRESENTATION_BYTES {
        return Err(invalid("battlelist.xml 大小不在安全范围内"));
    }
    std::str::from_utf8(bytes).map_err(|_| invalid("battlelist.xml 必须使用 UTF-8 编码"))?;
    let (source, base_offset) = if let Some(source) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        (source, 3usize)
    } else {
        (bytes, 0usize)
    };
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<XmlElement>::new();
    let mut outer_nodes = Vec::<XmlNode>::new();
    let mut element_count = 0usize;
    let mut declaration_seen = false;

    loop {
        let event_start = base_offset.saturating_add(reader.buffer_position() as usize);
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析 battlelist.xml：{error}")))?;
        let event_end = base_offset.saturating_add(reader.buffer_position() as usize);
        match event {
            Event::Start(start) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_XML_ELEMENTS || stack.len() >= MAX_XML_DEPTH {
                    return Err(invalid("battlelist.xml 的元素数量或嵌套深度超过安全上限"));
                }
                stack.push(xml_element(&reader, &start, event_start..event_end, false)?);
            }
            Event::Empty(start) => {
                element_count = element_count.saturating_add(1);
                if element_count > MAX_XML_ELEMENTS {
                    return Err(invalid("battlelist.xml 的元素数量超过安全上限"));
                }
                append_xml_node(
                    &mut outer_nodes,
                    &mut stack,
                    XmlNode::Element(xml_element(&reader, &start, event_start..event_end, true)?),
                );
            }
            Event::End(end) => {
                let mut element = stack
                    .pop()
                    .ok_or_else(|| invalid("battlelist.xml 的结束标签不平衡"))?;
                if element.name.as_bytes() != end.name().as_ref() {
                    return Err(invalid("battlelist.xml 的结束标签与起始标签不一致"));
                }
                element.closing_start = Some(event_start);
                element.range.end = event_end;
                append_xml_node(&mut outer_nodes, &mut stack, XmlNode::Element(element));
            }
            Event::Text(text) => {
                let value = std::str::from_utf8(text.as_ref())
                    .map_err(|_| invalid("battlelist.xml 文本不是 UTF-8"))?;
                append_xml_node(
                    &mut outer_nodes,
                    &mut stack,
                    XmlNode::Text {
                        non_whitespace: !value.trim().is_empty(),
                    },
                );
            }
            Event::CData(_) | Event::Comment(_) | Event::PI(_) => {
                append_xml_node(&mut outer_nodes, &mut stack, XmlNode::Extension);
            }
            Event::Decl(_) => {
                if declaration_seen || !stack.is_empty() || !outer_nodes.is_empty() {
                    return Err(invalid("battlelist.xml 的 XML 声明位置或数量无效"));
                }
                declaration_seen = true;
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("battlelist.xml 禁止 DTD 和实体引用"));
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(invalid("battlelist.xml 存在未闭合元素"));
    }
    let root_count = outer_nodes
        .iter()
        .filter(|node| matches!(node, XmlNode::Element(_)))
        .count();
    if root_count != 1 {
        return Err(invalid("battlelist.xml 必须且只能包含一个根元素"));
    }
    if outer_nodes.iter().any(|node| {
        matches!(
            node,
            XmlNode::Text {
                non_whitespace: true
            }
        )
    }) {
        return Err(invalid(
            "battlelist.xml 根元素外只能包含空白、注释或处理指令",
        ));
    }
    let outer_extensions_present = outer_nodes
        .iter()
        .any(|node| matches!(node, XmlNode::Extension));
    let root = outer_nodes
        .into_iter()
        .find_map(|node| match node {
            XmlNode::Element(element) => Some(element),
            XmlNode::Text { .. } | XmlNode::Extension => None,
        })
        .expect("前面已经验证唯一根元素");
    Ok(XmlDocument {
        root,
        outer_extensions_present,
    })
}

pub(super) fn xml_element(
    reader: &Reader<&[u8]>,
    start: &BytesStart<'_>,
    range: Range<usize>,
    empty: bool,
) -> Result<XmlElement, CommandError> {
    let name = std::str::from_utf8(start.name().as_ref())
        .map_err(|_| invalid("battlelist.xml 元素名不是 UTF-8"))?
        .to_owned();
    if name.is_empty()
        || name.len() > 128
        || name
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
    {
        return Err(invalid("battlelist.xml 包含无效元素名"));
    }
    let attributes = collect_attributes(reader, start)?;
    Ok(XmlElement {
        name,
        attributes,
        children: Vec::new(),
        range,
        closing_start: None,
        empty,
    })
}

pub(super) fn append_xml_node(outer_nodes: &mut Vec<XmlNode>, stack: &mut [XmlElement], node: XmlNode) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else {
        outer_nodes.push(node);
    }
}
