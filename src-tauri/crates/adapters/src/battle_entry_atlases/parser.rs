use super::*;

pub(super) fn parse_atlas_xml(bytes: &[u8], spec: AtlasSpec) -> Result<ParsedAtlas, CommandError> {
    std::str::from_utf8(bytes).map_err(|_| invalid(format!("{} 必须使用 UTF-8", spec.xml_path)))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut texture_path = None;
    let mut images_open = false;
    let mut images_closed = false;
    let mut sprites = BTreeMap::new();
    let mut shadowed_sprites = Vec::new();
    let mut sprite_keys = BTreeMap::new();
    let mut source_extensions_present = false;
    let mut event_count = 0usize;

    loop {
        event_count += 1;
        if event_count > MAX_XML_EVENTS {
            return Err(invalid(format!(
                "{} XML 事件数量超过安全上限",
                spec.xml_path
            )));
        }
        match reader.read_event() {
            Ok(Event::Empty(element)) if element.name().as_ref() == b"Texture" => {
                if texture_path.is_some() || images_open || images_closed {
                    return Err(invalid(format!(
                        "{} 的 Texture 节点顺序无效",
                        spec.xml_path
                    )));
                }
                let mut values = attributes(&reader, &element, spec.xml_path)?;
                let path = take_required_text(&mut values, "name", spec.xml_path)?;
                validate_texture_path(&path, spec.xml_path)?;
                if Path::new(&path).file_stem() != Path::new(spec.texture_path).file_stem() {
                    return Err(invalid(format!(
                        "{} 的 Texture name 必须与 {} 使用相同的图集名（PNG 或 WebP）",
                        spec.xml_path, spec.texture_path
                    )));
                }
                source_extensions_present |= !values.is_empty();
                texture_path = Some(path);
            }
            Ok(Event::Start(element)) if element.name().as_ref() == b"Images" => {
                if texture_path.is_none() || images_open || images_closed {
                    return Err(invalid(format!("{} 的 Images 节点顺序无效", spec.xml_path)));
                }
                source_extensions_present |=
                    !attributes(&reader, &element, spec.xml_path)?.is_empty();
                images_open = true;
            }
            Ok(Event::Empty(element)) if element.name().as_ref() == b"Image" => {
                if !images_open || images_closed || sprites.len() + shadowed_sprites.len() >= MAX_SPRITES {
                    return Err(invalid(format!(
                        "{} 的精灵数量或节点位置无效",
                        spec.xml_path
                    )));
                }
                let mut values = attributes(&reader, &element, spec.xml_path)?;
                let name = take_required_text(&mut values, "name", spec.xml_path)?;
                validate_sprite_name(&name, spec.xml_path)?;
                let sprite = AtlasSprite {
                    name: name.clone(),
                    x: take_u32(&mut values, "x", spec.xml_path)?,
                    y: take_u32(&mut values, "y", spec.xml_path)?,
                    width: take_nonzero_u32(&mut values, "w", spec.xml_path)?,
                    height: take_nonzero_u32(&mut values, "h", spec.xml_path)?,
                    ref_x: take_optional_i32(&mut values, "refx", 0, spec.xml_path)?,
                    ref_y: take_optional_i32(&mut values, "refy", 0, spec.xml_path)?,
                };
                source_extensions_present |= !values.is_empty();
                let key = name.to_ascii_lowercase();
                if let Some(existing) = sprite_keys.insert(key, name.clone()) {
                    if existing == name {
                        shadowed_sprites.push(sprite);
                        continue;
                    }
                    return Err(invalid(format!(
                        "{} 的精灵名 {} 与 {} 发生大小写冲突",
                        spec.xml_path, existing, name
                    )));
                }
                sprites.insert(name, sprite);
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"Images" => {
                if !images_open || images_closed || sprites.is_empty() {
                    return Err(invalid(format!("{} 的 Images 结束标签无效", spec.xml_path)));
                }
                images_open = false;
                images_closed = true;
            }
            Ok(Event::Text(text)) => {
                let value = text
                    .decode()
                    .map_err(|error| invalid(format!("{} 文本无法解码：{error}", spec.xml_path)))?;
                if !value.trim().is_empty() {
                    return Err(invalid(format!("{} 只允许空白文本", spec.xml_path)));
                }
            }
            Ok(Event::Decl(_)) if texture_path.is_none() => {}
            Ok(Event::Comment(_)) => source_extensions_present = true,
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid(format!("{} 禁止 DTD 和实体引用", spec.xml_path)));
            }
            Ok(Event::CData(_) | Event::PI(_)) => {
                return Err(invalid(format!("{} 禁止 CDATA 和处理指令", spec.xml_path)));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {
                return Err(invalid(format!("{} 包含不受支持的额外结构", spec.xml_path)));
            }
            Err(error) => return Err(invalid(format!("无法解析 {}：{error}", spec.xml_path))),
        }
    }
    if texture_path.is_none() || images_open || !images_closed || sprites.is_empty() {
        return Err(invalid(format!(
            "{} 缺少完整 Texture + Images 片段",
            spec.xml_path
        )));
    }
    Ok(ParsedAtlas {
        texture_path: texture_path.expect("已在完整性检查中确认"),
        sprites,
        shadowed_sprites,
        source_extensions_present,
    })
}

#[cfg(test)]
#[test]
fn legacy_duplicate_atlas_keeps_first_and_validates_shadowed_regions() {
    let spec = ATLAS_SPECS[0];
    let xml = format!("<Texture name=\"{}\"/><Images><Image name=\"same.png\" x=\"0\" y=\"0\" w=\"2\" h=\"2\"/><Image name=\"same.png\" x=\"6\" y=\"6\" w=\"4\" h=\"4\"/></Images>", spec.texture_path.replace(".webp", ".png"));
    let atlas = parse_atlas_xml(xml.as_bytes(), spec).unwrap();
    assert_eq!(atlas.sprites["same.png"].width, 2);
    assert_eq!(atlas.shadowed_sprites.len(), 1);
    assert!(validate_sprite_bounds(&atlas, 10, 10, "legacy").is_ok());
    assert!(validate_sprite_bounds(&atlas, 8, 8, "legacy").is_err());
    let target = AtlasSprite { name: "new.png".into(), x: 7, y: 7, width: 1, height: 1, ref_x: 0, ref_y: 0 };
    assert!(ensure_target_does_not_overlap(&atlas, &target, "legacy").is_err());
}

pub(super) fn sprite_identity(
    sprite_name: &str,
    prefix: &str,
) -> Result<Option<BattlePresentationIdentity>, CommandError> {
    let Some(stem) = sprite_name
        .strip_prefix(prefix)
        .and_then(|value| value.strip_suffix(".png"))
    else {
        return Ok(None);
    };
    let Some((series, level)) = stem.rsplit_once('_') else {
        return Ok(None);
    };
    if series.is_empty()
        || series.len() > 64
        || !series
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        || level.is_empty()
        || !level.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid(format!("入口精灵名 {sprite_name} 的战役身份无效")));
    }
    let level = level
        .parse::<u32>()
        .map_err(|_| invalid(format!("入口精灵名 {sprite_name} 的关卡编号无效")))?;
    if level == 0 || level > 999 {
        return Err(invalid(format!(
            "入口精灵名 {sprite_name} 的关卡编号超出范围"
        )));
    }
    Ok(Some(BattlePresentationIdentity {
        series: series.into(),
        level,
    }))
}

pub(super) fn validate_sprite_bounds(
    atlas: &ParsedAtlas,
    texture_width: u32,
    texture_height: u32,
    label: &str,
) -> Result<(), CommandError> {
    for sprite in atlas.all_sprites() {
        if sprite
            .x
            .checked_add(sprite.width)
            .is_none_or(|right| right > texture_width)
            || sprite
                .y
                .checked_add(sprite.height)
                .is_none_or(|bottom| bottom > texture_height)
        {
            return Err(invalid(format!(
                "{label} 的精灵 {} 超出 {texture_width}x{texture_height} 纹理边界",
                sprite.name
            )));
        }
    }
    Ok(())
}

pub(super) fn ensure_target_does_not_overlap(
    atlas: &ParsedAtlas,
    target: &AtlasSprite,
    label: &str,
) -> Result<(), CommandError> {
    if let Some(other) = atlas
        .all_sprites()
        .find(|other| !std::ptr::eq(*other, target) && rectangles_overlap(target, other))
    {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLAS_OVERLAP",
            format!(
                "{label} 的目标精灵 {} 与 {} 像素区域重叠，拒绝修改共享纹理",
                target.name, other.name
            ),
            false,
        ));
    }
    Ok(())
}

pub(super) fn rectangles_overlap(left: &AtlasSprite, right: &AtlasSprite) -> bool {
    let left_x = u64::from(left.x);
    let left_y = u64::from(left.y);
    let left_right = left_x + u64::from(left.width);
    let left_bottom = left_y + u64::from(left.height);
    let right_x = u64::from(right.x);
    let right_y = u64::from(right.y);
    let right_right = right_x + u64::from(right.width);
    let right_bottom = right_y + u64::from(right.height);
    left_x < right_right
        && right_x < left_right
        && left_y < right_bottom
        && right_y < left_bottom
}

pub(super) fn decode_texture(bytes: &[u8], path: &str) -> Result<(RgbaImage, ImageFormat), CommandError> {
    let format = image::guess_format(bytes)
        .map_err(|error| invalid(format!("无法识别 {path} 的真实格式：{error}")))?;
    if !matches!(format, ImageFormat::Png | ImageFormat::WebP) {
        return Err(invalid(format!("{path} 只允许 PNG 或 WebP 纹理")));
    }
    let expected_extension = match format {
        ImageFormat::Png => "png",
        ImageFormat::WebP => "webp",
        _ => unreachable!(),
    };
    if Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .is_none_or(|value| !value.eq_ignore_ascii_case(expected_extension))
    {
        return Err(invalid(format!("{path} 的扩展名与真实格式不一致")));
    }
    let dimensions = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|error| invalid(format!("无法读取 {path} 的纹理尺寸：{error}")))?;
    validate_dimensions(
        dimensions.0,
        dimensions.1,
        MAX_TEXTURE_DIMENSION,
        MAX_TEXTURE_PIXELS,
        path,
    )?;
    let decoded = image::load_from_memory_with_format(bytes, format)
        .map_err(|error| invalid(format!("{path} 无法完整解码：{error}")))?;
    if decoded.dimensions() != dimensions {
        return Err(invalid(format!("{path} 的图片头尺寸与解码尺寸不一致")));
    }
    Ok((decoded.to_rgba8(), format))
}

