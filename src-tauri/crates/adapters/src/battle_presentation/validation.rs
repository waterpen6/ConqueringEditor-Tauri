use super::*;

pub(super) fn validate_replacement_boundary(
    current: &CanonicalBattlePresentation,
    replacement: &CanonicalBattlePresentation,
) -> Result<(), CommandError> {
    if current.name != replacement.name
        || current.series != replacement.series
        || current.level != replacement.level
    {
        return Err(read_only_error(
            "battle",
            "战役 name、series 和 level 是 v1 只读身份；新增、删除和重编号属于跨资源事务",
        ));
    }
    if current.source_attributes != replacement.source_attributes
        || current.source_extensions_present != replacement.source_extensions_present
    {
        return Err(read_only_error(
            "battle.sourceAttributes",
            "战役未知属性和未知直接子节点是只读来源扩展，不能修改或删除",
        ));
    }
    if current.button_image != replacement.button_image
        || current.title_image != replacement.title_image
    {
        return Err(read_only_error(
            "battle.buttonImage",
            "战役入口按钮和标题 Atlas 引用属于独立像素资源纵切，当前不能通过 battlelist.xml 单独修改",
        ));
    }
    if current.background != replacement.background {
        return Err(read_only_error(
            "battle.background",
            "单图封面需要与像素资产一起提交，当前不能只改 background 引用",
        ));
    }
    if current.cover_asset != replacement.cover_asset {
        return Err(read_only_error(
            "battle.coverAsset",
            "单图封面文件身份只能通过独立的封面资源事务修改",
        ));
    }
    if current.panel_mode != replacement.panel_mode {
        if let Some(mode) = replacement.panel_mode.as_deref() {
            if !matches!(mode, "original" | "image") {
                return Err(field_error(
                    "battle.panelMode",
                    "面板模式只能设置为 original、image 或缺失",
                ));
            }
        }
        if replacement.panel_mode.as_deref() == Some("image") && replacement.background.is_none() {
            return Err(CommandError::new(
                "BATTLE_PANEL_ASSET_REQUIRED",
                "切换到 image 模式必须与已验证单图封面资产一起提交；当前纵切不会创建悬空引用",
                false,
            )
            .field("battle.panelMode"));
        }
    }
    validate_marker_replacement(&current.flags, &replacement.flags, "flag")?;
    validate_marker_replacement(&current.arrows, &replacement.arrows, "arrow")?;
    Ok(())
}

pub(super) fn validate_cover_replacement_boundary(
    current: &CanonicalBattlePresentation,
    replacement: &CanonicalBattlePresentation,
) -> Result<(), CommandError> {
    let mut left = current.clone();
    let mut right = replacement.clone();
    left.panel_mode = None;
    left.background = None;
    left.cover_asset = None;
    right.panel_mode = None;
    right.background = None;
    right.cover_asset = None;
    if left != right {
        return Err(read_only_error(
            "battle.coverAsset",
            "封面事务只能修改 panelmode、background 和受管封面文件，其他舞台字段必须保持不变",
        ));
    }
    Ok(())
}

pub(super) fn validate_marker_replacement(
    current: &CanonicalBattlePresentationMarkerList,
    replacement: &CanonicalBattlePresentationMarkerList,
    marker_type: &str,
) -> Result<(), CommandError> {
    if current.source_attributes != replacement.source_attributes
        || current.source_extensions_present != replacement.source_extensions_present
        || current.editing_blocked_reason != replacement.editing_blocked_reason
    {
        return Err(read_only_error(
            format!("battle.{marker_type}s.sourceAttributes"),
            "marker 列表的未知属性、未知节点和来源歧义状态是只读数据",
        ));
    }
    if current.source_present && !replacement.source_present {
        return Err(read_only_error(
            format!("battle.{marker_type}s.sourcePresent"),
            "v1 不删除 marker 列表容器；可删除列表内受管 marker",
        ));
    }
    if !replacement.source_present && !replacement.markers.is_empty() {
        return Err(field_error(
            format!("battle.{marker_type}s.sourcePresent"),
            "包含 marker 的列表必须设置 sourcePresent=true",
        ));
    }
    if current.editing_blocked_reason.is_some() && current != replacement {
        return Err(CommandError::new(
            "BATTLE_MARKER_EDIT_BLOCKED",
            current
                .editing_blocked_reason
                .clone()
                .unwrap_or_else(|| "marker 来源结构存在歧义".into()),
            false,
        )
        .field(format!("battle.{marker_type}s")));
    }

    let mut last_ordinal = None;
    let mut new_marker_seen = false;
    let mut ordinals = BTreeSet::new();
    for marker in &replacement.markers {
        match marker.source_ordinal {
            Some(ordinal) => {
                if new_marker_seen || last_ordinal.is_some_and(|last| ordinal <= last) {
                    return Err(CommandError::new(
                        "BATTLE_MARKER_REORDER_BLOCKED",
                        "v1 保留来源 marker 的稳定顺序；新 marker 只能追加到列表末尾",
                        false,
                    )
                    .field(format!("battle.{marker_type}s.markers")));
                }
                if !ordinals.insert(ordinal) {
                    return Err(field_error(
                        format!("battle.{marker_type}s.markers"),
                        "marker sourceOrdinal 不能重复",
                    ));
                }
                let source = current
                    .markers
                    .iter()
                    .find(|candidate| candidate.source_ordinal == Some(ordinal))
                    .ok_or_else(|| {
                        field_error(
                            format!("battle.{marker_type}s.markers"),
                            "marker sourceOrdinal 不属于当前工作副本",
                        )
                    })?;
                if source.source_attributes != marker.source_attributes
                    || source.source_extensions_present != marker.source_extensions_present
                {
                    return Err(read_only_error(
                        format!("battle.{marker_type}s.markers.sourceAttributes"),
                        "marker 未知属性和子节点是只读来源扩展",
                    ));
                }
                last_ordinal = Some(ordinal);
            }
            None => {
                new_marker_seen = true;
                if !marker.source_attributes.is_empty() || marker.source_extensions_present {
                    return Err(read_only_error(
                        format!("battle.{marker_type}s.markers.sourceAttributes"),
                        "新 marker 不能伪造未知来源扩展",
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn validate_marker_list(
    list: &CanonicalBattlePresentationMarkerList,
    marker_type: &str,
) -> Result<(), CommandError> {
    if list.markers.len() > MAX_MARKERS_PER_LIST {
        return Err(field_error(
            format!("battle.{marker_type}s.markers"),
            format!("marker 数量不能超过 {MAX_MARKERS_PER_LIST}"),
        ));
    }
    if !list.source_present && !list.markers.is_empty() {
        return Err(field_error(
            format!("battle.{marker_type}s.sourcePresent"),
            "缺失来源列表时 markers 必须为空",
        ));
    }
    validate_source_attributes(&list.source_attributes, &["type"], "marker list")?;
    for marker in &list.markers {
        validate_marker(marker, marker_type)?;
    }
    Ok(())
}

pub(super) fn validate_marker(
    marker: &CanonicalBattlePresentationMarker,
    marker_type: &str,
) -> Result<(), CommandError> {
    validate_optional_text(&marker.name, &format!("{marker_type}.name"), 128)?;
    validate_optional_decimal(
        &marker.x,
        &format!("{marker_type}.x"),
        -100_000.0,
        100_000.0,
    )?;
    validate_optional_decimal(
        &marker.y,
        &format!("{marker_type}.y"),
        -100_000.0,
        100_000.0,
    )?;
    validate_optional_decimal(
        &marker.rotation,
        &format!("{marker_type}.rotation"),
        -10_000.0,
        10_000.0,
    )?;
    validate_optional_decimal(
        &marker.scale,
        &format!("{marker_type}.scale"),
        -100.0,
        100.0,
    )?;
    if marker.source_ordinal.is_none()
        && (marker.name.as_deref().is_none_or(str::is_empty)
            || marker.x.as_deref().is_none_or(str::is_empty)
            || marker.y.as_deref().is_none_or(str::is_empty))
    {
        return Err(field_error(
            format!("{marker_type}.name"),
            "新 marker 必须包含非空 name、x 和 y",
        ));
    }
    validate_source_attributes(&marker.source_attributes, MARKER_ATTRIBUTES, "marker")
}

pub(super) fn validate_optional_integer(
    value: &Option<String>,
    field: &str,
    minimum: i64,
    maximum: i64,
    allow_empty: bool,
) -> Result<(), CommandError> {
    let Some(raw) = value else {
        return Ok(());
    };
    let text = raw.trim();
    if text.is_empty() && allow_empty {
        return Ok(());
    }
    let parsed = text.parse::<i64>().map_err(|_| {
        field_error(
            field,
            format!("{field} 必须是 {minimum} 到 {maximum} 之间的十进制整数"),
        )
    })?;
    if !(minimum..=maximum).contains(&parsed) {
        return Err(field_error(
            field,
            format!("{field} 必须在 {minimum} 到 {maximum} 之间"),
        ));
    }
    Ok(())
}

pub(super) fn validate_optional_decimal(
    value: &Option<String>,
    field: &str,
    minimum: f64,
    maximum: f64,
) -> Result<(), CommandError> {
    let Some(raw) = value else {
        return Ok(());
    };
    let text = raw.trim();
    if text.is_empty() {
        return Ok(());
    }
    let parsed = text.parse::<f64>().map_err(|_| {
        field_error(
            field,
            format!("{field} 必须是有限十进制数，当前原始词法将被保留而不会自动默认"),
        )
    })?;
    if !parsed.is_finite() || parsed < minimum || parsed > maximum {
        return Err(field_error(
            field,
            format!("{field} 必须在 {minimum} 到 {maximum} 之间"),
        ));
    }
    Ok(())
}

pub(super) fn validate_optional_text(
    value: &Option<String>,
    field: &str,
    maximum: usize,
) -> Result<(), CommandError> {
    if value.as_ref().is_some_and(|value| {
        value.len() > maximum
            || value
                .chars()
                .any(|character| character.is_control() && !matches!(character, '\t' | '\n' | '\r'))
    }) {
        return Err(field_error(
            field,
            format!("{field} 超过 {maximum} 字节或包含控制字符"),
        ));
    }
    Ok(())
}

pub(super) fn validate_source_attributes(
    attributes: &BattlePresentationSourceAttributes,
    reserved: &[&str],
    label: &str,
) -> Result<(), CommandError> {
    let reserved = reserved.iter().copied().collect::<BTreeSet<_>>();
    for (name, value) in attributes {
        if name.is_empty()
            || name.len() > 128
            || reserved.contains(name.as_str())
            || name
                .bytes()
                .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        {
            return Err(field_error(
                "sourceAttributes",
                format!("{label} 包含无效或冲突的来源属性 {name}"),
            ));
        }
        if value.len() > MAX_SOURCE_ATTRIBUTE_LENGTH
            || value
                .chars()
                .any(|character| character.is_control() && !matches!(character, '\t' | '\n' | '\r'))
        {
            return Err(field_error(
                "sourceAttributes",
                format!("{label} 的来源属性 {name} 包含无效值"),
            ));
        }
    }
    Ok(())
}

pub(super) fn collect_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<BattlePresentationSourceAttributes, CommandError> {
    let mut values = BattlePresentationSourceAttributes::new();
    for attribute in element.attributes().with_checks(true) {
        let attribute =
            attribute.map_err(|error| invalid(format!("battlelist.xml 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("battlelist.xml 属性名不是 UTF-8"))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("battlelist.xml 属性 {name} 无法解码：{error}")))?
            .into_owned();
        if values.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("battlelist.xml 包含重复属性 {name}")));
        }
    }
    Ok(values)
}

pub(super) fn attribute_value(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    target: &str,
) -> Result<Option<String>, CommandError> {
    for attribute in element.attributes().with_checks(true) {
        let attribute =
            attribute.map_err(|error| invalid(format!("battlelist.xml 属性无效：{error}")))?;
        if attribute.key.as_ref() == target.as_bytes() {
            return attribute
                .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
                .map(|value| Some(value.into_owned()))
                .map_err(|error| {
                    invalid(format!("battlelist.xml 属性 {target} 无法解码：{error}"))
                });
        }
    }
    Ok(None)
}

