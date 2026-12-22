use super::*;

pub(super) fn validate_addition_identity(
    identity: &BattlePresentationIdentity,
) -> Result<(), CommandError> {
    if identity.series.is_empty()
        || identity.series.len() > 24
        || !identity.series.bytes().all(|byte| byte.is_ascii_lowercase())
    {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_IDENTITY",
            "新增战役入口的系列必须由 1 到 24 个小写英文字母组成",
            false,
        ));
    }
    if !(1..=999).contains(&identity.level) {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_IDENTITY",
            "新增战役入口的关卡编号必须位于 1..999",
            false,
        ));
    }
    Ok(())
}

pub(super) fn validate_removal_identity(
    identity: &BattlePresentationIdentity,
) -> Result<(), CommandError> {
    if identity.series.is_empty()
        || identity.series.len() > 64
        || !identity
            .series
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        || !(1..=999).contains(&identity.level)
    {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_IDENTITY",
            "待删除战役入口的系列或关卡编号不符合已验证精灵身份约束",
            false,
        ));
    }
    Ok(())
}

pub(super) fn validate_addition_candidates(
    candidates: &[BattleEntryAtlasAdditionCandidate],
) -> Result<
    BTreeMap<(BattleEntryAtlasKind, Option<BattleEntryTitleLocale>), &Path>,
    CommandError,
> {
    if candidates.len() != ATLAS_SPECS.len() {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_CANDIDATES",
            "战役创建必须显式提供一个按钮候选和六个 locale 标题候选",
            false,
        ));
    }
    let expected = ATLAS_SPECS
        .iter()
        .map(|spec| (spec.kind, spec.locale))
        .collect::<BTreeSet<_>>();
    let mut indexed = BTreeMap::new();
    for candidate in candidates {
        let key = (candidate.kind, candidate.locale);
        if !expected.contains(&key) {
            return Err(CommandError::new(
                "INVALID_BATTLE_ENTRY_CANDIDATES",
                "战役入口候选包含不受支持的 kind 与 locale 组合",
                false,
            ));
        }
        if indexed.insert(key, candidate.source_path.as_path()).is_some() {
            return Err(CommandError::new(
                "INVALID_BATTLE_ENTRY_CANDIDATES",
                "战役入口候选包含重复的 kind 与 locale 映射",
                false,
            ));
        }
    }
    if indexed.keys().copied().collect::<BTreeSet<_>>() != expected {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_CANDIDATES",
            "战役入口候选的六语言 locale 映射不完整",
            false,
        ));
    }
    Ok(indexed)
}

pub(super) fn generate_battle_entry_atlas_addition_pair(
    source_path: &Path,
    identity: &BattlePresentationIdentity,
    spec: AtlasSpec,
    current_root: &Path,
) -> Result<[BattleEntryAtlasStateFile; 2], CommandError> {
    generate_battle_entry_atlas_addition_pair_with_growth(source_path, identity, spec, current_root, false)
}

pub(super) fn generate_battle_entry_atlas_addition_pair_with_growth(
    source_path: &Path,
    identity: &BattlePresentationIdentity,
    spec: AtlasSpec,
    current_root: &Path,
    allow_growth: bool,
) -> Result<[BattleEntryAtlasStateFile; 2], CommandError> {
    let xml_bytes = read_required_regular_file(
        &current_root.join(spec.xml_path),
        MAX_XML_BYTES,
        spec.xml_path,
    )?;
    let parsed = parse_atlas_xml(&xml_bytes, spec)?;
    if parsed.sprites.len() + parsed.shadowed_sprites.len() >= MAX_SPRITES {
        return Err(CommandError::new(
            "BATTLE_ENTRY_ATLAS_FULL",
            format!("{} 已达到 {} 个精灵的安全上限", spec.xml_path, MAX_SPRITES),
            false,
        ));
    }
    ensure_atlas_sprites_do_not_overlap(&parsed, spec.xml_path)?;

    let target_name = battle_entry_sprite_name(spec, identity);
    if parsed
        .sprites
        .keys()
        .any(|name| name.eq_ignore_ascii_case(&target_name))
    {
        return Err(CommandError::new(
            "BATTLE_ENTRY_SPRITE_ALREADY_EXISTS",
            format!("{} 已包含目标精灵 {}", spec.xml_path, target_name),
            false,
        ));
    }
    let template_name = format!("{}axis_01.png", spec.sprite_prefix);
    let series_template_name = format!("{}{}_01.png", spec.sprite_prefix, identity.series);
    let template = (if allow_growth { parsed.sprites.get(&series_template_name) } else { None })
        .or_else(|| parsed.sprites.get(&template_name)).ok_or_else(|| {
        CommandError::new(
            "BATTLE_ENTRY_TEMPLATE_MISSING",
            format!("{} 缺少受信布局模板 {}", spec.xml_path, template_name),
            false,
        )
    })?;
    ensure_target_does_not_overlap(&parsed, template, spec.xml_path)?;

    let texture_bytes = read_required_regular_file(
        &current_root.join(&parsed.texture_path),
        MAX_TEXTURE_BYTES,
        &parsed.texture_path,
    )?;
    let (original, format) = decode_texture(&texture_bytes, &parsed.texture_path)?;
    validate_sprite_bounds(&parsed, original.width(), original.height(), spec.xml_path)?;
    let source = load_external_source(source_path)?;
    let replacement = match spec.kind {
        BattleEntryAtlasKind::Button => {
            create_button_replacement(&source, &original, template)?
        }
        BattleEntryAtlasKind::Title => source
            .resize_exact(template.width, template.height, FilterType::Lanczos3)
            .to_rgba8(),
    };
    if !replacement.pixels().any(|pixel| pixel.0[3] != 0) {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_CANDIDATE",
            format!("{} 的候选图片没有可见像素", spec.xml_path),
            false,
        ));
    }
    let available = find_transparent_insertion_target(
        &parsed,
        &original,
        target_name.clone(),
        template,
        spec.xml_path,
    );
    let (target, dimensions) = match available {
        Ok(target) => (target, original.dimensions()),
        Err(error) if allow_growth && error.code == "BATTLE_ENTRY_ATLAS_FULL" => {
            expanded_sprite_target(&original, target_name, template, spec.xml_path)?
        }
        Err(error) => return Err(error),
    };
    let mut edited = if dimensions == original.dimensions() {
        original.clone()
    } else {
        let mut expanded = RgbaImage::new(dimensions.0, dimensions.1);
        expanded.copy_from(&original, 0, 0)
            .map_err(|error| working_copy_error(format!("无法保留扩容前的入口纹理：{error}")))?;
        expanded
    };
    edited
        .copy_from(&replacement, target.x, target.y)
        .map_err(|error| invalid(format!("无法写入新增战役入口精灵：{error}")))?;
    let encoded_texture = encode_texture(&edited, format, &parsed.texture_path)?;
    drop(edited);
    let (verified_texture, verified_format) =
        decode_texture(&encoded_texture, &parsed.texture_path)?;
    if verified_format != format || verified_texture.dimensions() != dimensions {
        return Err(working_copy_error(
            "新增入口纹理重编码后的格式或尺寸发生变化",
        ));
    }
    verify_target_pixels(&verified_texture, &target, &replacement)?;
    if dimensions == original.dimensions() {
        verify_outside_unchanged(&original, &verified_texture, &target)?;
    } else {
        verify_expanded_sprite_pixels(&original, &verified_texture, &target)?;
    }

    let encoded_xml = append_atlas_sprite_definition(&xml_bytes, &parsed, &target, spec)?;
    Ok([
        BattleEntryAtlasStateFile {
            relative_path: spec.xml_path.into(),
            bytes: encoded_xml,
        },
        BattleEntryAtlasStateFile {
            relative_path: parsed.texture_path,
            bytes: encoded_texture,
        },
    ])
}

fn expanded_sprite_target(
    original: &RgbaImage, name: String, template: &AtlasSprite, label: &str,
) -> Result<(AtlasSprite, (u32, u32)), CommandError> {
    
    let candidates = [
        (1, original.height() + 1, original.width().max(template.width + 2), original.height() + template.height + 2),
        (original.width() + 1, 1, original.width() + template.width + 2, original.height().max(template.height + 2)),
    ];
    let (x, y, width, height) = candidates.into_iter()
        .filter(|(_, _, width, height)| *width <= MAX_TEXTURE_DIMENSION && *height <= MAX_TEXTURE_DIMENSION
            && u64::from(*width) * u64::from(*height) <= MAX_TEXTURE_PIXELS)
        .min_by_key(|(_, _, width, height)| u64::from(*width) * u64::from(*height))
        .ok_or_else(|| CommandError::new("BATTLE_ENTRY_ATLAS_FULL", format!("{label} 已达到图集安全尺寸上限，原资源已保留"), false))?;
    Ok((AtlasSprite { name, x, y, width: template.width, height: template.height,
        ref_x: template.ref_x, ref_y: template.ref_y }, (width, height)))
}

fn verify_expanded_sprite_pixels(
    before: &RgbaImage, after: &RgbaImage, target: &AtlasSprite,
) -> Result<(), CommandError> {
    for (x, y, pixel) in after.enumerate_pixels() {
        if x >= target.x && x < target.x + target.width && y >= target.y && y < target.y + target.height {
            continue;
        }
        let expected = if x < before.width() && y < before.height() { *before.get_pixel(x, y) }
            else { image::Rgba([0, 0, 0, 0]) };
        if *pixel != expected {
            return Err(working_copy_error(format!("入口图集扩容后非目标像素 ({x}, {y}) 发生变化")));
        }
    }
    Ok(())
}

pub(super) fn generate_battle_entry_atlas_removal_pair(
    identity: &BattlePresentationIdentity,
    spec: AtlasSpec,
    current_root: &Path,
) -> Result<[BattleEntryAtlasStateFile; 2], CommandError> {
    let xml_bytes = read_required_regular_file(
        &current_root.join(spec.xml_path),
        MAX_XML_BYTES,
        spec.xml_path,
    )?;
    let parsed = parse_atlas_xml(&xml_bytes, spec)?;
    ensure_atlas_sprites_do_not_overlap(&parsed, spec.xml_path)?;
    let mut target = None;
    for sprite in parsed.sprites.values() {
        if sprite_identity(&sprite.name, spec.sprite_prefix)?.as_ref() == Some(identity)
            && target.replace(sprite).is_some()
        {
            return Err(CommandError::new(
                "BATTLE_ENTRY_SPRITE_SET_INCOMPLETE",
                format!(
                    "{} 对战役入口 {}_{} 包含重复身份",
                    spec.xml_path, identity.series, identity.level
                ),
                false,
            ));
        }
    }
    let target = target.ok_or_else(|| {
        CommandError::new(
            "BATTLE_ENTRY_SPRITE_SET_INCOMPLETE",
            format!(
                "{} 缺少待删除战役入口 {}_{}",
                spec.xml_path, identity.series, identity.level
            ),
            false,
        )
    })?;
    ensure_target_does_not_overlap(&parsed, target, spec.xml_path)?;

    let texture_bytes = read_required_regular_file(
        &current_root.join(&parsed.texture_path),
        MAX_TEXTURE_BYTES,
        &parsed.texture_path,
    )?;
    let (original, format) = decode_texture(&texture_bytes, &parsed.texture_path)?;
    validate_sprite_bounds(&parsed, original.width(), original.height(), spec.xml_path)?;
    let mut edited = original.clone();
    for y in target.y..target.y + target.height {
        for x in target.x..target.x + target.width {
            edited.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
        }
    }
    let encoded_texture = encode_texture(&edited, format, &parsed.texture_path)?;
    let (verified_texture, verified_format) =
        decode_texture(&encoded_texture, &parsed.texture_path)?;
    if verified_format != format || verified_texture.dimensions() != original.dimensions() {
        return Err(working_copy_error(
            "删除入口后的纹理重编码格式或尺寸发生变化",
        ));
    }
    verify_target_cleared(&verified_texture, target)?;
    verify_outside_unchanged(&original, &verified_texture, target)?;

    let encoded_xml = remove_atlas_sprite_definition(&xml_bytes, &parsed, target, spec)?;
    Ok([
        BattleEntryAtlasStateFile {
            relative_path: spec.xml_path.into(),
            bytes: encoded_xml,
        },
        BattleEntryAtlasStateFile {
            relative_path: parsed.texture_path,
            bytes: encoded_texture,
        },
    ])
}

pub(super) fn battle_entry_sprite_name(
    spec: AtlasSpec,
    identity: &BattlePresentationIdentity,
) -> String {
    format!(
        "{}{}_{:02}.png",
        spec.sprite_prefix, identity.series, identity.level
    )
}

pub(super) fn ensure_atlas_sprites_do_not_overlap(
    atlas: &ParsedAtlas,
    label: &str,
) -> Result<(), CommandError> {
    let sprites = atlas.all_sprites().collect::<Vec<_>>();
    for (index, left) in sprites.iter().enumerate() {
        if let Some(right) = sprites
            .iter()
            .skip(index + 1)
            .find(|right| rectangles_overlap(left, right))
        {
            return Err(CommandError::new(
                "BATTLE_ENTRY_ATLAS_OVERLAP",
                format!(
                    "{label} 的精灵 {} 与 {} 像素区域重叠，无法证明新增区域独立",
                    left.name, right.name
                ),
                false,
            ));
        }
    }
    Ok(())
}

pub(super) fn find_transparent_insertion_target(
    atlas: &ParsedAtlas,
    texture: &RgbaImage,
    name: String,
    template: &AtlasSprite,
    label: &str,
) -> Result<AtlasSprite, CommandError> {
    let mut x_candidates = BTreeSet::from([1]);
    let mut y_candidates = BTreeSet::from([1]);
    for sprite in atlas.all_sprites() {
        x_candidates.insert(sprite.x.saturating_add(sprite.width).saturating_add(1));
        y_candidates.insert(sprite.y.saturating_add(sprite.height).saturating_add(1));
    }
    for y in y_candidates {
        for &x in &x_candidates {
            let candidate = AtlasSprite {
                name: name.clone(),
                x,
                y,
                width: template.width,
                height: template.height,
                ref_x: template.ref_x,
                ref_y: template.ref_y,
            };
            if insertion_region_available(atlas, texture, &candidate) {
                return Ok(candidate);
            }
        }
    }
    Err(CommandError::new(
        "BATTLE_ENTRY_ATLAS_FULL",
        format!(
            "{label} 没有足够的透明空闲区域容纳 {}x{} 新精灵；拒绝扩容或覆盖未知像素",
            template.width, template.height
        ),
        false,
    ))
}

pub(super) fn insertion_region_available(
    atlas: &ParsedAtlas,
    texture: &RgbaImage,
    candidate: &AtlasSprite,
) -> bool {
    let Some(right) = candidate.x.checked_add(candidate.width) else {
        return false;
    };
    let Some(bottom) = candidate.y.checked_add(candidate.height) else {
        return false;
    };
    if candidate.x == 0
        || candidate.y == 0
        || right >= texture.width()
        || bottom >= texture.height()
        || atlas
            .all_sprites()
            .any(|sprite| rectangles_overlap_with_gutter(sprite, candidate, 1))
    {
        return false;
    }
    let start_x = candidate.x - 1;
    let start_y = candidate.y - 1;
    let end_x = (right + 1).min(texture.width());
    let end_y = (bottom + 1).min(texture.height());
    (start_y..end_y).all(|y| {
        (start_x..end_x).all(|x| texture.get_pixel(x, y).0[3] == 0)
    })
}

pub(super) fn find_resized_title_target(
    atlas: &ParsedAtlas,
    texture: &RgbaImage,
    current: &AtlasSprite,
    width: u32,
    height: u32,
    ref_x: i32,
    label: &str,
) -> Result<AtlasSprite, CommandError> {
    let mut without_target = atlas.clone();
    without_target.sprites.remove(&current.name);
    let preferred = AtlasSprite {
        name: current.name.clone(),
        x: current.x,
        y: current.y,
        width,
        height,
        ref_x,
        ref_y: current.ref_y,
    };
    if resized_region_available(&without_target, texture, current, &preferred) {
        return Ok(preferred);
    }

    let mut cleared = texture.clone();
    clear_sprite_region(&mut cleared, current);
    let template = AtlasSprite {
        name: current.name.clone(),
        x: 0,
        y: 0,
        width,
        height,
        ref_x,
        ref_y: current.ref_y,
    };
    find_transparent_insertion_target(
        &without_target,
        &cleared,
        current.name.clone(),
        &template,
        label,
    )
}

pub(super) fn resized_region_available(
    atlas_without_target: &ParsedAtlas,
    texture: &RgbaImage,
    current: &AtlasSprite,
    candidate: &AtlasSprite,
) -> bool {
    let Some(right) = candidate.x.checked_add(candidate.width) else {
        return false;
    };
    let Some(bottom) = candidate.y.checked_add(candidate.height) else {
        return false;
    };
    if right > texture.width()
        || bottom > texture.height()
        || atlas_without_target
            .all_sprites()
            .any(|sprite| rectangles_overlap(sprite, candidate))
    {
        return false;
    }
    let start_x = candidate.x.saturating_sub(1);
    let start_y = candidate.y.saturating_sub(1);
    let end_x = right.saturating_add(1).min(texture.width());
    let end_y = bottom.saturating_add(1).min(texture.height());
    (start_y..end_y).all(|y| {
        (start_x..end_x).all(|x| {
            point_inside_sprite(x, y, current) || texture.get_pixel(x, y).0[3] == 0
        })
    })
}

pub(super) fn point_inside_sprite(x: u32, y: u32, sprite: &AtlasSprite) -> bool {
    x >= sprite.x
        && x < sprite.x + sprite.width
        && y >= sprite.y
        && y < sprite.y + sprite.height
}

pub(super) fn adjusted_title_ref_x(
    current_ref_x: i32,
    current_width: u32,
    next_width: u32,
) -> Result<i32, CommandError> {
    let delta = i64::from(next_width) - i64::from(current_width);
    let adjustment = if delta >= 0 { (delta + 1) / 2 } else { delta / 2 };
    i64::from(current_ref_x)
        .checked_add(adjustment)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| invalid("标题宽度变化导致 refx 超出 i32 范围"))
}

pub(super) fn clear_sprite_region(texture: &mut RgbaImage, sprite: &AtlasSprite) {
    for y in sprite.y..sprite.y + sprite.height {
        for x in sprite.x..sprite.x + sprite.width {
            texture.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
        }
    }
}

pub(super) fn rectangles_overlap_with_gutter(
    left: &AtlasSprite,
    right: &AtlasSprite,
    gutter: u32,
) -> bool {
    let gutter = i64::from(gutter);
    let left_x = i64::from(left.x) - gutter;
    let left_y = i64::from(left.y) - gutter;
    let left_right = i64::from(left.x) + i64::from(left.width) + gutter;
    let left_bottom = i64::from(left.y) + i64::from(left.height) + gutter;
    let right_x = i64::from(right.x);
    let right_y = i64::from(right.y);
    let right_right = i64::from(right.x) + i64::from(right.width);
    let right_bottom = i64::from(right.y) + i64::from(right.height);
    left_x < right_right
        && right_x < left_right
        && left_y < right_bottom
        && right_y < left_bottom
}
