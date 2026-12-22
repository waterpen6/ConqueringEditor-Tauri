use super::*;

pub(super) fn generate_battle_entry_sprite_file(
    source_path: &Path,
    identity: &BattlePresentationIdentity,
    kind: BattleEntryAtlasKind,
    locale: Option<BattleEntryTitleLocale>,
    current_root: &Path,
    current: &BattleEntryAtlasInspection,
) -> Result<BattleEntryAtlasStateFile, CommandError> {
    let actual = inspect_battle_entry_atlases(current_root)?;
    if &actual != current {
        return Err(working_copy_error(
            "战役入口 Atlas 的磁盘内容与注册状态不一致",
        ));
    }
    if !current.project.complete {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLASES_INCOMPLETE",
            "七份战役入口 Atlas 必须完整后才能执行精灵级替换",
            false,
        ));
    }
    let canonical_target = current
        .project
        .sprites
        .iter()
        .find(|sprite| {
            sprite.identity == *identity && sprite.kind == kind && sprite.locale == locale
        })
        .ok_or_else(|| {
            CommandError::new(
                "BATTLE_ENTRY_SPRITE_NOT_FOUND",
                "目标战役在指定入口 Atlas 中没有可替换的原版精灵",
                false,
            )
        })?;
    let spec = ATLAS_SPECS
        .iter()
        .copied()
        .find(|spec| spec.xml_path == canonical_target.xml_path)
        .ok_or_else(|| working_copy_error("目标入口精灵指向未注册 Atlas"))?;
    let xml_bytes = read_required_regular_file(
        &current_root.join(spec.xml_path),
        MAX_XML_BYTES,
        spec.xml_path,
    )?;
    let parsed = parse_atlas_xml(&xml_bytes, spec)?;
    if parsed.texture_path != canonical_target.texture_path {
        return Err(working_copy_error("目标入口 Atlas 的纹理声明发生变化"));
    }
    let target = parsed
        .sprites
        .get(&canonical_target.sprite_name)
        .ok_or_else(|| working_copy_error("目标入口精灵从 XML 中消失"))?;
    ensure_target_does_not_overlap(&parsed, target, spec.xml_path)?;
    let texture_bytes = read_required_regular_file(
        &current_root.join(&parsed.texture_path),
        MAX_TEXTURE_BYTES,
        &parsed.texture_path,
    )?;
    let (original, format) = decode_texture(&texture_bytes, &parsed.texture_path)?;
    validate_sprite_bounds(&parsed, original.width(), original.height(), spec.xml_path)?;
    let source = load_external_source(source_path)?;
    let replacement = match kind {
        BattleEntryAtlasKind::Button => create_button_replacement(&source, &original, target)?,
        BattleEntryAtlasKind::Title => source
            .resize_exact(target.width, target.height, FilterType::Lanczos3)
            .to_rgba8(),
    };
    let mut edited = original.clone();
    edited
        .copy_from(&replacement, target.x, target.y)
        .map_err(|error| invalid(format!("无法写入战役入口目标精灵：{error}")))?;
    let encoded = encode_texture(&edited, format, &parsed.texture_path)?;
    let (verified, verified_format) = decode_texture(&encoded, &parsed.texture_path)?;
    if verified_format != format || verified.dimensions() != original.dimensions() {
        return Err(working_copy_error(
            "战役入口纹理重编码后的格式或尺寸发生变化",
        ));
    }
    verify_target_pixels(&verified, target, &replacement)?;
    verify_outside_unchanged(&original, &verified, target)?;
    Ok(BattleEntryAtlasStateFile {
        relative_path: parsed.texture_path,
        bytes: encoded,
    })
}

pub(super) fn append_atlas_sprite_definition(
    source: &[u8],
    before: &ParsedAtlas,
    target: &AtlasSprite,
    spec: AtlasSpec,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut last_image_start = None;
    let closing_start = loop {
        let event_start = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Empty(element)) if element.name().as_ref() == b"Image" => {
                last_image_start = Some(event_start);
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"Images" => {
                break event_start;
            }
            Ok(Event::Eof) => {
                return Err(working_copy_error(format!(
                    "{} 缺少可追加的 Images 结束标签",
                    spec.xml_path
                )));
            }
            Ok(_) => {}
            Err(error) => {
                return Err(working_copy_error(format!(
                    "无法定位 {} 的 Images 结束标签：{error}",
                    spec.xml_path
                )));
            }
        }
    };
    let last_image_start = last_image_start.ok_or_else(|| {
        working_copy_error(format!("{} 缺少可继承缩进的 Image 节点", spec.xml_path))
    })?;
    let closing_line_start = xml_line_start(source, closing_start);
    let closing_prefix = &source[closing_line_start..closing_start];
    let closing_on_own_line = closing_prefix
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t'));
    let image_line_start = xml_line_start(source, last_image_start);
    let image_prefix = &source[image_line_start..last_image_start];
    let image_indent = if image_prefix
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t'))
    {
        image_prefix
    } else {
        &[]
    };

    let attributes = [
        ("name", target.name.clone()),
        ("x", target.x.to_string()),
        ("y", target.y.to_string()),
        ("w", target.width.to_string()),
        ("h", target.height.to_string()),
        ("refx", target.ref_x.to_string()),
        ("refy", target.ref_y.to_string()),
    ];
    let mut element = BytesStart::new("Image");
    for (key, value) in &attributes {
        element.push_attribute((*key, value.as_str()));
    }
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Empty(element))
        .map_err(|error| invalid(format!("无法编码新增入口 Image 节点：{error}")))?;
    let encoded_element = writer.into_inner();

    let insertion_offset = if closing_on_own_line {
        closing_line_start
    } else {
        closing_start
    };
    let mut fragment = Vec::new();
    if closing_on_own_line {
        fragment.extend_from_slice(image_indent);
    }
    fragment.extend_from_slice(&encoded_element);
    if closing_on_own_line {
        fragment.extend_from_slice(xml_newline_before(source, closing_line_start));
    }
    let output_length = source
        .len()
        .checked_add(fragment.len())
        .ok_or_else(|| invalid(format!("{} 新增长度溢出", spec.xml_path)))?;
    if output_length as u64 > MAX_XML_BYTES {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLAS_FULL",
            format!("新增精灵后的 {} 超过 2 MiB 安全上限", spec.xml_path),
            false,
        ));
    }
    let mut output = Vec::with_capacity(output_length);
    output.extend_from_slice(&source[..insertion_offset]);
    output.extend_from_slice(&fragment);
    output.extend_from_slice(&source[insertion_offset..]);

    let after = parse_atlas_xml(&output, spec)?;
    verify_appended_atlas(before, &after, target, spec.xml_path)?;
    Ok(output)
}

pub(super) fn remove_atlas_sprite_definition(
    source: &[u8],
    before: &ParsedAtlas,
    target: &AtlasSprite,
    spec: AtlasSpec,
) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut target_range = None;
    let mut event_count = 0usize;
    loop {
        event_count += 1;
        if event_count > MAX_XML_EVENTS {
            return Err(invalid(format!(
                "{} XML 事件数量超过安全上限",
                spec.xml_path
            )));
        }
        let event_start = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Empty(element)) if element.name().as_ref() == b"Image" => {
                let event_end = reader.buffer_position() as usize;
                let mut values = attributes(&reader, &element, spec.xml_path)?;
                let name = take_required_text(&mut values, "name", spec.xml_path)?;
                if name.as_str() != target.name.as_str() {
                    continue;
                }
                let located = AtlasSprite {
                    name,
                    x: take_u32(&mut values, "x", spec.xml_path)?,
                    y: take_u32(&mut values, "y", spec.xml_path)?,
                    width: take_nonzero_u32(&mut values, "w", spec.xml_path)?,
                    height: take_nonzero_u32(&mut values, "h", spec.xml_path)?,
                    ref_x: take_optional_i32(&mut values, "refx", 0, spec.xml_path)?,
                    ref_y: take_optional_i32(&mut values, "refy", 0, spec.xml_path)?,
                };
                if &located != target || !values.is_empty() || target_range.is_some() {
                    return Err(CommandError::new(
                        "BATTLE_ENTRY_SPRITE_REMOVAL_BLOCKED",
                        format!(
                            "{} 的目标精灵 {} 含未知扩展、重复定义或与已解析状态不一致",
                            spec.xml_path, target.name
                        ),
                        false,
                    ));
                }
                target_range = Some(xml_event_removal_range(source, event_start, event_end));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => {
                return Err(working_copy_error(format!(
                    "无法定位 {} 的目标 Image 节点：{error}",
                    spec.xml_path
                )));
            }
        }
    }
    let (remove_start, remove_end) = target_range.ok_or_else(|| {
        working_copy_error(format!(
            "{} 未定位到待删除精灵 {} 的 XML 节点",
            spec.xml_path, target.name
        ))
    })?;
    let mut output = Vec::with_capacity(source.len() - (remove_end - remove_start));
    output.extend_from_slice(&source[..remove_start]);
    output.extend_from_slice(&source[remove_end..]);
    let after = parse_atlas_xml(&output, spec)?;
    verify_removed_atlas(before, &after, target, spec.xml_path)?;
    Ok(output)
}

pub(super) fn replace_atlas_sprite_definition(
    source: &[u8],
    before: &ParsedAtlas,
    current: &AtlasSprite,
    replacement: &AtlasSprite,
    spec: AtlasSpec,
) -> Result<Vec<u8>, CommandError> {
    if current.name != replacement.name {
        return Err(working_copy_error(
            "标题精灵迁移不能改变 XML 精灵名称",
        ));
    }
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut target_range = None;
    let mut event_count = 0usize;
    loop {
        event_count += 1;
        if event_count > MAX_XML_EVENTS {
            return Err(invalid(format!(
                "{} XML 事件数量超过安全上限",
                spec.xml_path
            )));
        }
        let event_start = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Empty(element)) if element.name().as_ref() == b"Image" => {
                let event_end = reader.buffer_position() as usize;
                let mut values = attributes(&reader, &element, spec.xml_path)?;
                let name = take_required_text(&mut values, "name", spec.xml_path)?;
                if name.as_str() != current.name.as_str() {
                    continue;
                }
                let located = AtlasSprite {
                    name,
                    x: take_u32(&mut values, "x", spec.xml_path)?,
                    y: take_u32(&mut values, "y", spec.xml_path)?,
                    width: take_nonzero_u32(&mut values, "w", spec.xml_path)?,
                    height: take_nonzero_u32(&mut values, "h", spec.xml_path)?,
                    ref_x: take_optional_i32(&mut values, "refx", 0, spec.xml_path)?,
                    ref_y: take_optional_i32(&mut values, "refy", 0, spec.xml_path)?,
                };
                if &located != current || !values.is_empty() || target_range.is_some() {
                    return Err(CommandError::new(
                        "BATTLE_ENTRY_TITLE_RELOCATION_BLOCKED",
                        format!(
                            "{} 的目标精灵 {} 含未知扩展、重复定义或与冻结状态不一致",
                            spec.xml_path, current.name
                        ),
                        false,
                    ));
                }
                target_range = Some((event_start, event_end));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => {
                return Err(working_copy_error(format!(
                    "无法定位 {} 的目标 Image 节点：{error}",
                    spec.xml_path
                )));
            }
        }
    }
    let (start, end) = target_range.ok_or_else(|| {
        working_copy_error(format!(
            "{} 未定位到待迁移标题精灵 {} 的 XML 节点",
            spec.xml_path, current.name
        ))
    })?;
    let attributes = [
        ("name", replacement.name.clone()),
        ("x", replacement.x.to_string()),
        ("y", replacement.y.to_string()),
        ("w", replacement.width.to_string()),
        ("h", replacement.height.to_string()),
        ("refx", replacement.ref_x.to_string()),
        ("refy", replacement.ref_y.to_string()),
    ];
    let mut element = BytesStart::new("Image");
    for (key, value) in &attributes {
        element.push_attribute((*key, value.as_str()));
    }
    let mut writer = Writer::new(Vec::new());
    writer
        .write_event(Event::Empty(element))
        .map_err(|error| invalid(format!("无法编码迁移后的入口 Image 节点：{error}")))?;
    let encoded = writer.into_inner();
    let output_length = source
        .len()
        .checked_sub(end - start)
        .and_then(|length| length.checked_add(encoded.len()))
        .ok_or_else(|| invalid(format!("{} 标题迁移后的 XML 长度溢出", spec.xml_path)))?;
    if output_length as u64 > MAX_XML_BYTES {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLAS_FULL",
            format!("标题迁移后的 {} 超过 2 MiB 安全上限", spec.xml_path),
            false,
        ));
    }
    let mut output = Vec::with_capacity(output_length);
    output.extend_from_slice(&source[..start]);
    output.extend_from_slice(&encoded);
    output.extend_from_slice(&source[end..]);
    let after = parse_atlas_xml(&output, spec)?;
    verify_replaced_atlas(before, &after, current, replacement, spec.xml_path)?;
    Ok(output)
}

pub(super) fn verify_appended_atlas(
    before: &ParsedAtlas,
    after: &ParsedAtlas,
    target: &AtlasSprite,
    label: &str,
) -> Result<(), CommandError> {
    if after.texture_path != before.texture_path
        || after.source_extensions_present != before.source_extensions_present
        || after.shadowed_sprites != before.shadowed_sprites
        || after.sprites.len() != before.sprites.len() + 1
        || after.sprites.get(&target.name) != Some(target)
        || before
            .sprites
            .iter()
            .any(|(name, sprite)| after.sprites.get(name) != Some(sprite))
    {
        return Err(working_copy_error(format!(
            "{label} 追加精灵后改变了非目标 XML 领域投影"
        )));
    }
    Ok(())
}

pub(super) fn verify_removed_atlas(
    before: &ParsedAtlas,
    after: &ParsedAtlas,
    target: &AtlasSprite,
    label: &str,
) -> Result<(), CommandError> {
    if after.texture_path != before.texture_path
        || after.source_extensions_present != before.source_extensions_present
        || after.shadowed_sprites != before.shadowed_sprites
        || after.sprites.len() + 1 != before.sprites.len()
        || after.sprites.contains_key(&target.name)
        || before
            .sprites
            .iter()
            .filter(|(name, _)| name.as_str() != target.name.as_str())
            .any(|(name, sprite)| after.sprites.get(name) != Some(sprite))
    {
        return Err(working_copy_error(format!(
            "{label} 删除精灵后改变了非目标 XML 领域投影"
        )));
    }
    Ok(())
}

pub(super) fn verify_replaced_atlas(
    before: &ParsedAtlas,
    after: &ParsedAtlas,
    current: &AtlasSprite,
    replacement: &AtlasSprite,
    label: &str,
) -> Result<(), CommandError> {
    if after.texture_path != before.texture_path
        || after.source_extensions_present != before.source_extensions_present
        || after.shadowed_sprites != before.shadowed_sprites
        || after.sprites.len() != before.sprites.len()
        || after.sprites.get(&replacement.name) != Some(replacement)
        || before
            .sprites
            .iter()
            .filter(|(name, _)| name.as_str() != current.name.as_str())
            .any(|(name, sprite)| after.sprites.get(name) != Some(sprite))
    {
        return Err(working_copy_error(format!(
            "{label} 迁移标题精灵后改变了非目标 XML 领域投影"
        )));
    }
    Ok(())
}

pub(super) fn xml_line_start(source: &[u8], position: usize) -> usize {
    let mut start = position.min(source.len());
    while start > 0 && !matches!(source[start - 1], b'\n' | b'\r') {
        start -= 1;
    }
    start
}

pub(super) fn xml_event_removal_range(source: &[u8], event_start: usize, event_end: usize) -> (usize, usize) {
    let line_start = xml_line_start(source, event_start);
    if source[line_start..event_start]
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t'))
    {
        let mut line_end = event_end;
        while line_end < source.len() && matches!(source[line_end], b' ' | b'\t') {
            line_end += 1;
        }
        if line_end + 1 < source.len()
            && source[line_end] == b'\r'
            && source[line_end + 1] == b'\n'
        {
            return (line_start, line_end + 2);
        }
        if source
            .get(line_end)
            .is_some_and(|byte| matches!(*byte, b'\n' | b'\r'))
        {
            return (line_start, line_end + 1);
        }
    }
    (event_start, event_end)
}

pub(super) fn xml_newline_before(source: &[u8], position: usize) -> &'static [u8] {
    let prefix = &source[..position.min(source.len())];
    if prefix.ends_with(b"\r\n") {
        b"\r\n"
    } else if prefix.ends_with(b"\n") {
        b"\n"
    } else if prefix.ends_with(b"\r") {
        b"\r"
    } else {
        b"\n"
    }
}
