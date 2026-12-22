use super::*;

#[derive(Debug)]
pub(super) struct AtlasRepackGroup {
    pub(super) sprites: Vec<AtlasSpriteContract>,
    pub(super) pixels: RgbaImage,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rebuild_atlas_with_sprite(
    root: &Path,
    contract: &CountryVisualResourceContract,
    atlas: &CountryVisualAtlasContract,
    spec: AtlasSpec<'_>,
    mutation: &CountryVisualSpriteMutation,
    source: RgbaImage,
    width: u32,
    height: u32,
    reference_x: i32,
    reference_y: i32,
    original: RgbaImage,
) -> Result<GeneratedCountryVisualSpriteUpdate, CommandError> {
    if let Some(update) = preserve_atlas_with_relocated_sprite(
        root,
        contract,
        atlas,
        spec,
        mutation,
        &source,
        width,
        height,
        reference_x,
        reference_y,
        &original,
    )? {
        return Ok(update);
    }

    ensure_untracked_pixels_transparent(&original, atlas)?;
    let mut grouped = BTreeMap::<(u32, u32, u32, u32), Vec<AtlasSpriteContract>>::new();
    let mut original_pixels = BTreeMap::<String, Vec<u8>>::new();
    for sprite in atlas.sprites.values() {
        original_pixels.insert(sprite.name.clone(), sprite_pixels(&original, sprite));
        if sprite.name == mutation.sprite_name {
            continue;
        }
        grouped
            .entry((sprite.x, sprite.y, sprite.width, sprite.height))
            .or_default()
            .push(sprite.clone());
    }
    let mut groups = grouped
        .into_iter()
        .map(|((x, y, width, height), sprites)| AtlasRepackGroup {
            pixels: original.view(x, y, width, height).to_image(),
            sprites,
        })
        .collect::<Vec<_>>();
    groups.push(AtlasRepackGroup {
        sprites: vec![AtlasSpriteContract {
            name: mutation.sprite_name.clone(),
            x: 0,
            y: 0,
            width,
            height,
            reference_x,
            reference_y,
        }],
        pixels: source.clone(),
    });
    if groups.len() > MAX_ATLAS_REPACK_GROUPS {
        return Err(visual_error(
            "国家视觉 Atlas 重排项数量超过 10000 个安全上限",
        ));
    }
    groups.sort_by(|left, right| {
        right
            .pixels
            .height()
            .cmp(&left.pixels.height())
            .then_with(|| right.pixels.width().cmp(&left.pixels.width()))
            .then_with(|| left.sprites[0].name.cmp(&right.sprites[0].name))
    });

    let (texture_width, used_height, placements) = pack_atlas_groups(&groups, atlas.texture_width)?;
    let texture_height = used_height
        .max(atlas.texture_height)
        .min(MAX_TEXTURE_DIMENSION);
    let pixel_count = u64::from(texture_width)
        .checked_mul(u64::from(texture_height))
        .ok_or_else(|| visual_error("重排后的国家视觉纹理像素数量溢出"))?;
    if pixel_count > MAX_TEXTURE_PIXELS {
        return Err(visual_error("重排后的国家视觉纹理超过 6400 万像素安全上限"));
    }
    let mut rebuilt = RgbaImage::from_pixel(texture_width, texture_height, Rgba([0, 0, 0, 0]));
    let mut rewritten_sprites = BTreeMap::new();
    for (group, (x, y)) in groups.iter_mut().zip(placements) {
        rebuilt
            .copy_from(&group.pixels, x, y)
            .map_err(|error| visual_error(format!("无法重排国家视觉纹理：{error}")))?;
        for sprite in &mut group.sprites {
            sprite.x = x;
            sprite.y = y;
            if rewritten_sprites
                .insert(sprite.name.clone(), sprite.clone())
                .is_some()
            {
                return Err(CommandError::internal("国家视觉重排阶段出现重复 Sprite"));
            }
        }
    }
    if rewritten_sprites.len()
        != atlas.sprites.len() + usize::from(!atlas.sprites.contains_key(&mutation.sprite_name))
    {
        return Err(CommandError::internal("国家视觉重排后的 Sprite 数量不一致"));
    }

    let descriptor_bytes =
        read_visual_file(root, spec.descriptor, MAX_DESCRIPTOR_BYTES, "Atlas 描述")?;
    let parsed = parse_atlas_descriptor(&descriptor_bytes, spec.descriptor)?;
    if parsed.texture_file != atlas.texture_file || parsed.sprites != atlas.sprites {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉重排前的 XML 与冻结 Atlas 合约不一致",
            false,
        ));
    }
    let rewritten_descriptor = rewrite_atlas_sprites(
        &descriptor_bytes,
        parsed.images_content_start,
        parsed.images_end_start,
        rewritten_sprites.values(),
    )?;
    let verified_descriptor = parse_atlas_descriptor(&rewritten_descriptor, spec.descriptor)?;
    if verified_descriptor.texture_file != atlas.texture_file
        || verified_descriptor.sprites != rewritten_sprites
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉重排后的 XML 与声明式 Sprite 合约不一致",
            false,
        ));
    }

    let encoded_texture = encode_texture_bytes(&rebuilt, spec.format, spec.texture)?;
    let verified_texture = decode_texture_bytes(&encoded_texture, spec.texture)?;
    if verified_texture.dimensions() != (texture_width, texture_height) {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉重排后的纹理尺寸与声明不一致",
            false,
        ));
    }
    for sprite in rewritten_sprites.values() {
        let actual = sprite_pixels(&verified_texture, sprite);
        if sprite.name == mutation.sprite_name {
            if actual != source.as_raw().as_slice() {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "国家视觉重排后的目标 Sprite 像素与输入不一致",
                    false,
                ));
            }
        } else if original_pixels.get(&sprite.name) != Some(&actual) {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("国家视觉重排意外改变非目标 Sprite {}", sprite.name),
                false,
            ));
        }
    }
    for (file_name, file) in &contract.files {
        if file_name != spec.descriptor && file_name != spec.texture {
            let current = read_visual_file(root, file_name, file_limit(file_name), "国家视觉资源")?;
            if current.len() as u64 != file.byte_len || sha256_hex(&current) != file.sha256 {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    format!("国家视觉重排前非目标文件 {file_name} 已改变"),
                    false,
                ));
            }
        }
    }
    Ok(GeneratedCountryVisualSpriteUpdate {
        state_files: vec![
            CountryVisualStateFile {
                relative_path: spec.descriptor.to_owned(),
                bytes: rewritten_descriptor,
            },
            CountryVisualStateFile {
                relative_path: spec.texture.to_owned(),
                bytes: encoded_texture,
            },
        ],
        changed: true,
    })
}

#[allow(clippy::too_many_arguments)]
fn preserve_atlas_with_relocated_sprite(
    root: &Path,
    contract: &CountryVisualResourceContract,
    atlas: &CountryVisualAtlasContract,
    spec: AtlasSpec<'_>,
    mutation: &CountryVisualSpriteMutation,
    source: &RgbaImage,
    width: u32,
    height: u32,
    reference_x: i32,
    reference_y: i32,
    original: &RgbaImage,
) -> Result<Option<GeneratedCountryVisualSpriteUpdate>, CommandError> {
    let insertion = find_transparent_insertion_position(atlas, original, width, height);
    let (mut edited, x, y) = match insertion {
        Some((x, y)) => (original.clone(), x, y),
        None => {
            let texture_width = original.width().max(width.saturating_add(2));
            let x = 1;
            let y = original
                .height()
                .checked_add(1)
                .ok_or_else(|| visual_error("国家视觉 Atlas 扩容后的纵坐标溢出"))?;
            let texture_height = y
                .checked_add(height)
                .and_then(|bottom| bottom.checked_add(1))
                .ok_or_else(|| visual_error("国家视觉 Atlas 扩容后的高度溢出"))?;
            let pixel_count = u64::from(texture_width)
                .checked_mul(u64::from(texture_height))
                .ok_or_else(|| visual_error("国家视觉 Atlas 扩容后的像素数量溢出"))?;
            if texture_width > MAX_TEXTURE_DIMENSION
                || texture_height > MAX_TEXTURE_DIMENSION
                || pixel_count > MAX_TEXTURE_PIXELS
            {
                return Ok(None);
            }
            let mut expanded =
                RgbaImage::from_pixel(texture_width, texture_height, Rgba([0, 0, 0, 0]));
            expanded
                .copy_from(original, 0, 0)
                .map_err(|error| visual_error(format!("无法保留原国家视觉纹理：{error}")))?;
            (expanded, x, y)
        }
    };

    let target = AtlasSpriteContract {
        name: mutation.sprite_name.clone(),
        x,
        y,
        width,
        height,
        reference_x,
        reference_y,
    };
    edited
        .copy_from(source, target.x, target.y)
        .map_err(|error| visual_error(format!("无法写入追加的国家视觉 Sprite：{error}")))?;

    let mut rewritten_sprites = atlas.sprites.clone();
    rewritten_sprites.insert(target.name.clone(), target.clone());
    let descriptor_bytes =
        read_visual_file(root, spec.descriptor, MAX_DESCRIPTOR_BYTES, "Atlas 描述")?;
    let parsed = parse_atlas_descriptor(&descriptor_bytes, spec.descriptor)?;
    if parsed.texture_file != atlas.texture_file || parsed.sprites != atlas.sprites {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉保留式写入前的 XML 与冻结 Atlas 合约不一致",
            false,
        ));
    }
    let rewritten_descriptor = rewrite_atlas_sprites(
        &descriptor_bytes,
        parsed.images_content_start,
        parsed.images_end_start,
        rewritten_sprites.values(),
    )?;
    let verified_descriptor = parse_atlas_descriptor(&rewritten_descriptor, spec.descriptor)?;
    if verified_descriptor.texture_file != atlas.texture_file
        || verified_descriptor.sprites != rewritten_sprites
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉保留式写入后的 XML 与声明式 Sprite 合约不一致",
            false,
        ));
    }

    let encoded_texture = encode_texture_bytes(&edited, spec.format, spec.texture)?;
    let verified_texture = decode_texture_bytes(&encoded_texture, spec.texture)?;
    if verified_texture.dimensions() != edited.dimensions() {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉保留式写入后的纹理尺寸与声明不一致",
            false,
        ));
    }
    verify_original_texture_preserved(original, &verified_texture, &target)?;
    verify_sprite_pixels(&verified_texture, &target, source)?;
    verify_non_target_files_unchanged(root, contract, spec)?;

    Ok(Some(GeneratedCountryVisualSpriteUpdate {
        state_files: vec![
            CountryVisualStateFile {
                relative_path: spec.descriptor.to_owned(),
                bytes: rewritten_descriptor,
            },
            CountryVisualStateFile {
                relative_path: spec.texture.to_owned(),
                bytes: encoded_texture,
            },
        ],
        changed: true,
    }))
}

fn find_transparent_insertion_position(
    atlas: &CountryVisualAtlasContract,
    texture: &RgbaImage,
    width: u32,
    height: u32,
) -> Option<(u32, u32)> {
    let mut x_candidates = BTreeSet::from([1]);
    let mut y_candidates = BTreeSet::from([1]);
    for sprite in atlas.sprites.values() {
        x_candidates.insert(sprite.x.saturating_add(sprite.width).saturating_add(1));
        y_candidates.insert(sprite.y.saturating_add(sprite.height).saturating_add(1));
    }
    for y in y_candidates {
        for &x in &x_candidates {
            if insertion_region_available(atlas, texture, x, y, width, height) {
                return Some((x, y));
            }
        }
    }
    None
}

fn insertion_region_available(
    atlas: &CountryVisualAtlasContract,
    texture: &RgbaImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> bool {
    let Some(right) = x.checked_add(width) else {
        return false;
    };
    let Some(bottom) = y.checked_add(height) else {
        return false;
    };
    if x == 0
        || y == 0
        || right >= texture.width()
        || bottom >= texture.height()
        || atlas.sprites.values().any(|sprite| {
            rectangles_overlap(
                x.saturating_sub(1),
                y.saturating_sub(1),
                right.saturating_add(1),
                bottom.saturating_add(1),
                sprite.x,
                sprite.y,
                sprite.x.saturating_add(sprite.width),
                sprite.y.saturating_add(sprite.height),
            )
        })
    {
        return false;
    }
    (y - 1..=bottom)
        .all(|pixel_y| (x - 1..=right).all(|pixel_x| texture.get_pixel(pixel_x, pixel_y).0[3] == 0))
}

#[allow(clippy::too_many_arguments)]
fn rectangles_overlap(
    left_x1: u32,
    left_y1: u32,
    left_x2: u32,
    left_y2: u32,
    right_x1: u32,
    right_y1: u32,
    right_x2: u32,
    right_y2: u32,
) -> bool {
    left_x1 < right_x2 && left_x2 > right_x1 && left_y1 < right_y2 && left_y2 > right_y1
}

fn verify_original_texture_preserved(
    before: &RgbaImage,
    after: &RgbaImage,
    target: &AtlasSpriteContract,
) -> Result<(), CommandError> {
    if after.width() < before.width() || after.height() < before.height() {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉保留式写入意外缩小原纹理",
            false,
        ));
    }
    for y in 0..before.height() {
        for x in 0..before.width() {
            let inside_target = x >= target.x
                && x < target.x + target.width
                && y >= target.y
                && y < target.y + target.height;
            if !inside_target && before.get_pixel(x, y) != after.get_pixel(x, y) {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "国家视觉保留式写入意外改变目标之外的原纹理像素",
                    false,
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn verify_non_target_files_unchanged(
    root: &Path,
    contract: &CountryVisualResourceContract,
    spec: AtlasSpec<'_>,
) -> Result<(), CommandError> {
    for (file_name, file) in &contract.files {
        if file_name == spec.descriptor || file_name == spec.texture {
            continue;
        }
        let current = read_visual_file(root, file_name, file_limit(file_name), "国家视觉资源")?;
        if current.len() as u64 != file.byte_len || sha256_hex(&current) != file.sha256 {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("国家视觉保留式写入前非目标文件 {file_name} 已改变"),
                false,
            ));
        }
    }
    Ok(())
}

#[allow(clippy::type_complexity)]
pub(super) fn pack_atlas_groups(
    groups: &[AtlasRepackGroup],
    original_width: u32,
) -> Result<(u32, u32, Vec<(u32, u32)>), CommandError> {
    let widest = groups
        .iter()
        .map(|group| group.pixels.width().saturating_add(2))
        .max()
        .unwrap_or(1);
    let mut candidate_width = original_width.max(widest).min(MAX_TEXTURE_DIMENSION);
    loop {
        let mut placements = Vec::with_capacity(groups.len());
        let mut x = 1u32;
        let mut y = 1u32;
        let mut row_height = 0u32;
        let mut fits = true;
        for group in groups {
            let width = group.pixels.width();
            let height = group.pixels.height();
            if width.saturating_add(2) > candidate_width {
                fits = false;
                break;
            }
            if x.saturating_add(width).saturating_add(1) > candidate_width {
                x = 1;
                y = y.saturating_add(row_height).saturating_add(1);
                row_height = 0;
            }
            if y.saturating_add(height).saturating_add(1) > MAX_TEXTURE_DIMENSION {
                fits = false;
                break;
            }
            placements.push((x, y));
            x = x.saturating_add(width).saturating_add(1);
            row_height = row_height.max(height);
        }
        let used_height = y.saturating_add(row_height).saturating_add(1);
        if fits
            && used_height <= MAX_TEXTURE_DIMENSION
            && u64::from(candidate_width) * u64::from(used_height) <= MAX_TEXTURE_PIXELS
        {
            return Ok((candidate_width, used_height.max(1), placements));
        }
        if candidate_width >= MAX_TEXTURE_DIMENSION {
            return Err(CommandError::new(
                "COUNTRY_VISUAL_ATLAS_FULL",
                "国家视觉 Atlas 在 8192x8192 安全边界内没有足够空间",
                false,
            ));
        }
        candidate_width = candidate_width.saturating_mul(2).min(MAX_TEXTURE_DIMENSION);
    }
}

pub(super) fn rewrite_atlas_sprites<'a>(
    bytes: &[u8],
    images_content_start: usize,
    images_end_start: usize,
    sprites: impl Iterator<Item = &'a AtlasSpriteContract>,
) -> Result<Vec<u8>, CommandError> {
    if images_content_start > images_end_start || images_end_start > bytes.len() {
        return Err(CommandError::internal("Atlas Images 内容边界越出文档"));
    }
    let newline = if bytes.windows(2).any(|window| window == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut fragment = Vec::new();
    fragment.extend_from_slice(newline.as_bytes());
    for sprite in sprites {
        let name = quick_xml::escape::escape(&sprite.name);
        fragment.extend_from_slice(
            format!(
                "    <Image name=\"{name}\" x=\"{}\" y=\"{}\" w=\"{}\" h=\"{}\" refx=\"{}\" refy=\"{}\" />{newline}",
                sprite.x,
                sprite.y,
                sprite.width,
                sprite.height,
                sprite.reference_x,
                sprite.reference_y,
            )
            .as_bytes(),
        );
    }
    let output_length = bytes
        .len()
        .checked_sub(images_end_start - images_content_start)
        .and_then(|length| length.checked_add(fragment.len()))
        .ok_or_else(|| visual_error("国家视觉 Atlas 重写后的 XML 长度溢出"))?;
    if output_length as u64 > MAX_DESCRIPTOR_BYTES {
        return Err(visual_error(
            "国家视觉 Atlas 重写后的 XML 超过 16 MiB 安全上限",
        ));
    }
    let mut output = Vec::with_capacity(output_length);
    output.extend_from_slice(&bytes[..images_content_start]);
    output.extend_from_slice(&fragment);
    output.extend_from_slice(&bytes[images_end_start..]);
    Ok(output)
}

pub(super) fn load_replacement_image(path: &Path) -> Result<RgbaImage, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        visual_error(format!(
            "无法读取国家视觉替换图片 {}：{error}",
            path.display()
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(visual_error("国家视觉替换图片必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err(visual_error("国家视觉替换图片为空或超过 64 MiB 安全上限"));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| visual_error(format!("无法规范化国家视觉替换图片：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| visual_error(format!("无法读取国家视觉替换图片：{error}")))?;
    let format = image::guess_format(&bytes)
        .map_err(|error| visual_error(format!("无法识别国家视觉替换图片：{error}")))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(visual_error("国家视觉替换图片只支持 PNG、JPEG 或 WebP"));
    }
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| visual_error(format!("无法完整解码国家视觉替换图片：{error}")))?;
    validate_requested_sprite_geometry(decoded.width(), decoded.height())?;
    Ok(decoded.to_rgba8())
}

pub(super) fn trim_and_resize_source(
    source: RgbaImage,
    width: u32,
    height: u32,
) -> Result<RgbaImage, CommandError> {
    let trimmed = trim_transparent_source(source)?;
    if trimmed.dimensions() == (width, height) {
        Ok(trimmed)
    } else {
        Ok(image::imageops::resize(
            &trimmed,
            width,
            height,
            FilterType::Lanczos3,
        ))
    }
}



pub(super) fn stretch_whole_source(
    source: RgbaImage,
    width: u32,
    height: u32,
) -> Result<RgbaImage, CommandError> {
    if !source.pixels().any(|pixel| pixel.0[3] != 0) {
        return Err(visual_error("国家视觉替换图片不能是全透明图片"));
    }
    if source.dimensions() == (width, height) {
        return Ok(source);
    }
    let output = resize_premultiplied(&source, width, height);
    if !output.pixels().any(|pixel| pixel.0[3] != 0) {
        return Err(visual_error("拉伸后国家视觉替换图片的可见像素全部消失，请使用更大的图片"));
    }
    Ok(output)
}


pub(super) fn resize_existing_sprite(
    texture: &RgbaImage,
    sprite: &AtlasSpriteContract,
    width: u32,
    height: u32,
) -> Result<RgbaImage, CommandError> {
    if !sprite_geometry_within_texture(sprite, texture.width(), texture.height()) {
        return Err(visual_error("当前兵模是零尺寸或越界占位，请先导入兵模图片再调整尺寸"));
    }
    let current = texture
        .view(sprite.x, sprite.y, sprite.width, sprite.height)
        .to_image();
    if !current.pixels().any(|pixel| pixel.0[3] != 0) {
        return Err(visual_error("当前兵模没有可见像素，请先导入兵模图片再调整尺寸"));
    }
    if current.dimensions() == (width, height) {
        return Ok(current);
    }
    let output = resize_premultiplied(&current, width, height);
    if !output.pixels().any(|pixel| pixel.0[3] != 0) {
        return Err(visual_error("尺寸过小，缩放后兵模的可见像素全部消失"));
    }
    Ok(output)
}


pub(super) fn scale_sprite_reference(reference: i32, from: u32, to: u32) -> Result<i32, CommandError> {
    if from == 0 {
        return Err(visual_error("当前兵模尺寸无效，无法换算锚点"));
    }
    let numerator = i64::from(reference) * i64::from(to);
    let denominator = i64::from(from);
    let scaled = if numerator >= 0 {
        (numerator * 2 + denominator) / (denominator * 2)
    } else {
        -((-numerator * 2 + denominator) / (denominator * 2))
    };
    i32::try_from(scaled).map_err(|_| visual_error("缩放后的兵模锚点超出范围"))
}

fn resize_premultiplied(source: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    
    let mut premultiplied = image::Rgba32FImage::new(source.width(), source.height());
    for (target, pixel) in premultiplied.pixels_mut().zip(source.pixels()) {
        let alpha = f32::from(pixel.0[3]) / 255.0;
        *target = image::Rgba([
            f32::from(pixel.0[0]) / 255.0 * alpha,
            f32::from(pixel.0[1]) / 255.0 * alpha,
            f32::from(pixel.0[2]) / 255.0 * alpha,
            alpha,
        ]);
    }
    let resized = image::imageops::resize(&premultiplied, width, height, FilterType::Lanczos3);
    let mut output = RgbaImage::new(width, height);
    for (target, pixel) in output.pixels_mut().zip(resized.pixels()) {
        let alpha = pixel.0[3].clamp(0.0, 1.0);
        let channel = |value: f32| if alpha <= f32::EPSILON {
            0
        } else {
            ((value / alpha).clamp(0.0, 1.0) * 255.0).round() as u8
        };
        *target = image::Rgba([
            channel(pixel.0[0]),
            channel(pixel.0[1]),
            channel(pixel.0[2]),
            (alpha * 255.0).round() as u8,
        ]);
    }
    output
}

pub(super) fn trim_transparent_source(source: RgbaImage) -> Result<RgbaImage, CommandError> {
    let mut left = source.width();
    let mut top = source.height();
    let mut right = 0u32;
    let mut bottom = 0u32;
    let mut found = false;
    for (x, y, pixel) in source.enumerate_pixels() {
        if pixel.0[3] == 0 {
            continue;
        }
        found = true;
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    if !found {
        return Err(visual_error("国家视觉替换图片不能是全透明图片"));
    }
    Ok(source
        .view(left, top, right - left + 1, bottom - top + 1)
        .to_image())
}

pub(super) fn transform_replacement_source(
    source: RgbaImage,
    width: u32,
    height: u32,
    transform: CountryVisualSourceTransform,
    texture: &RgbaImage,
    template: &AtlasSpriteContract,
) -> Result<RgbaImage, CommandError> {
    if matches!(
        transform,
        CountryVisualSourceTransform::CountrySelectButton
            | CountryVisualSourceTransform::MapPoleFlag
            | CountryVisualSourceTransform::CopyTemplate
    ) && !sprite_geometry_within_texture(template, texture.width(), texture.height())
    {
        return Err(visual_error(
            "国家视觉变换模板是零尺寸或越界占位，请选择有效模板或使用普通拉伸",
        ));
    }
    match transform {
        CountryVisualSourceTransform::Stretch
        | CountryVisualSourceTransform::StretchCenteredReference => {
            stretch_whole_source(source, width, height)
        }
        CountryVisualSourceTransform::CountrySelectButton => {
            let mut content = cover_resize_source(source, width, height)?;
            let mask = template_image(texture, template, width, height);
            for (pixel, template_pixel) in content.pixels_mut().zip(mask.pixels()) {
                let mask_alpha = remap_template_alpha(template_pixel.0[3]);
                pixel.0[3] = ((u16::from(pixel.0[3]) * u16::from(mask_alpha)) / 255) as u8;
            }
            Ok(content)
        }
        CountryVisualSourceTransform::MapPoleFlag => {
            let mut output = template_image(texture, template, width, height);
            let cloth = scaled_flag_cloth_rect(width, height);
            let content = trim_and_resize_source(source, cloth.2, cloth.3)?;
            for y in 0..cloth.3 {
                for x in 0..cloth.2 {
                    let source_pixel = content.get_pixel(x, y);
                    let template_alpha = output.get_pixel(cloth.0 + x, cloth.1 + y).0[3];
                    let mut pixel = *source_pixel;
                    pixel.0[3] =
                        ((u16::from(source_pixel.0[3]) * u16::from(template_alpha)) / 255) as u8;
                    output.put_pixel(cloth.0 + x, cloth.1 + y, pixel);
                }
            }
            Ok(output)
        }
        CountryVisualSourceTransform::CopyTemplate => {
            Ok(template_image(texture, template, width, height))
        }
        CountryVisualSourceTransform::ResizeExisting => Err(visual_error(
            "调整兵模尺寸使用当前图集像素，不应读取外部图片",
        )),
        CountryVisualSourceTransform::CardInnerArtwork => card_inner_artwork(source, width, height),
        CountryVisualSourceTransform::CardCompleteArtwork => {
            visible_image_rect(&source)?;
            Ok(image::imageops::resize(&source, width, height, FilterType::Lanczos3))
        }
    }
}

pub(super) fn card_inner_artwork(
    source: RgbaImage,
    width: u32,
    height: u32,
) -> Result<RgbaImage, CommandError> {
    let visible = visible_image_rect(&source)?;
    let content = solid_border_trimmed_rect(&source, visible).unwrap_or(visible);
    let trim = ((content.3 as f64) * 0.18).round() as u32;
    let cropped_height = if trim > 0 && content.3.saturating_sub(trim) >= 8 {
        content.3 - trim
    } else {
        content.3
    };
    let cropped = source
        .view(content.0, content.1, content.2, cropped_height)
        .to_image();
    Ok(image::imageops::resize(
        &cropped,
        width,
        height,
        FilterType::Lanczos3,
    ))
}

pub(super) fn visible_image_rect(source: &RgbaImage) -> Result<(u32, u32, u32, u32), CommandError> {
    let mut left = source.width();
    let mut top = source.height();
    let mut right = 0u32;
    let mut bottom = 0u32;
    let mut found = false;
    for (x, y, pixel) in source.enumerate_pixels() {
        if pixel.0[3] <= 8 {
            continue;
        }
        found = true;
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    if !found {
        return Err(visual_error("国家视觉替换图片不能是全透明图片"));
    }
    Ok((left, top, right - left + 1, bottom - top + 1))
}

pub(super) fn solid_border_trimmed_rect(
    source: &RgbaImage,
    base: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let corners = [
        *source.get_pixel(0, 0),
        *source.get_pixel(source.width() - 1, 0),
        *source.get_pixel(0, source.height() - 1),
        *source.get_pixel(source.width() - 1, source.height() - 1),
    ];
    let mut border_colors = Vec::<Rgba<u8>>::new();
    for color in corners.into_iter().filter(|color| color.0[3] > 8) {
        if border_colors
            .iter()
            .all(|known| rgba_distance(*known, color) > 12)
        {
            border_colors.push(color);
        }
    }
    if border_colors.is_empty() {
        return None;
    }

    let mut left = base.0 + base.2;
    let mut top = base.1 + base.3;
    let mut right = base.0.saturating_sub(1);
    let mut bottom = base.1.saturating_sub(1);
    let mut found = false;
    for y in base.1..base.1 + base.3 {
        for x in base.0..base.0 + base.2 {
            let pixel = *source.get_pixel(x, y);
            if pixel.0[3] <= 8
                || border_colors
                    .iter()
                    .any(|border| rgba_distance(*border, pixel) <= 28)
            {
                continue;
            }
            found = true;
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
    }
    if !found {
        return None;
    }
    let result = (left, top, right - left + 1, bottom - top + 1);
    let minimum_width = 8u32.max(((source.width() as f64) * 0.18).ceil() as u32);
    let minimum_height = 8u32.max(((source.height() as f64) * 0.18).ceil() as u32);
    if result.2 < minimum_width
        || result.3 < minimum_height
        || (result.2 >= base.2.saturating_sub(2) && result.3 >= base.3.saturating_sub(2))
    {
        None
    } else {
        Some(result)
    }
}

pub(super) fn rgba_distance(left: Rgba<u8>, right: Rgba<u8>) -> u8 {
    left.0
        .into_iter()
        .zip(right.0)
        .map(|(left, right)| left.abs_diff(right))
        .max()
        .unwrap_or(0)
}

pub(super) fn cover_resize_source(
    source: RgbaImage,
    width: u32,
    height: u32,
) -> Result<RgbaImage, CommandError> {
    let source = trim_transparent_source(source)?;
    let source_width = source.width();
    let source_height = source.height();
    let source_ratio = u64::from(source_width) * u64::from(height);
    let target_ratio = u64::from(width) * u64::from(source_height);
    let cropped = if source_ratio > target_ratio {
        let crop_width = ((u64::from(source_height) * u64::from(width)) / u64::from(height))
            .clamp(1, u64::from(source_width)) as u32;
        source
            .view(
                (source_width - crop_width) / 2,
                0,
                crop_width,
                source_height,
            )
            .to_image()
    } else if source_ratio < target_ratio {
        let crop_height = ((u64::from(source_width) * u64::from(height)) / u64::from(width))
            .clamp(1, u64::from(source_height)) as u32;
        source
            .view(
                0,
                (source_height - crop_height) / 2,
                source_width,
                crop_height,
            )
            .to_image()
    } else {
        source
    };
    Ok(image::imageops::resize(
        &cropped,
        width,
        height,
        FilterType::Lanczos3,
    ))
}

pub(super) fn template_image(
    texture: &RgbaImage,
    template: &AtlasSpriteContract,
    width: u32,
    height: u32,
) -> RgbaImage {
    let image = texture
        .view(template.x, template.y, template.width, template.height)
        .to_image();
    if image.dimensions() == (width, height) {
        image
    } else {
        image::imageops::resize(&image, width, height, FilterType::Lanczos3)
    }
}

pub(super) fn remap_template_alpha(alpha: u8) -> u8 {
    match alpha {
        0..=104 => 0,
        152..=255 => 255,
        value => (((u16::from(value) - 104) * 255) / 48) as u8,
    }
}

pub(super) fn scaled_flag_cloth_rect(width: u32, height: u32) -> (u32, u32, u32, u32) {
    let x = ((u64::from(width) * 23 + 32) / 65).min(u64::from(width - 1)) as u32;
    let y = ((u64::from(height) * 20 + 57) / 115).min(u64::from(height - 1)) as u32;
    let cloth_width = ((u64::from(width) * 41 + 32) / 65).clamp(1, u64::from(width - x)) as u32;
    let cloth_height = ((u64::from(height) * 25 + 57) / 115).clamp(1, u64::from(height - y)) as u32;
    (x, y, cloth_width, cloth_height)
}

pub(super) fn validate_requested_sprite_geometry(
    width: u32,
    height: u32,
) -> Result<(), CommandError> {
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| visual_error("国家视觉图片像素数量溢出"))?;
    if width == 0
        || height == 0
        || width > MAX_TEXTURE_DIMENSION
        || height > MAX_TEXTURE_DIMENSION
        || pixels > MAX_TEXTURE_PIXELS
    {
        return Err(visual_error(format!(
            "国家视觉图片尺寸 {width}x{height} 超出安全上限"
        )));
    }
    Ok(())
}

pub(super) fn decode_texture_bytes(
    bytes: &[u8],
    file_name: &str,
) -> Result<RgbaImage, CommandError> {
    let format = image::guess_format(bytes)
        .map_err(|error| visual_error(format!("无法识别纹理 {file_name}：{error}")))?;
    let decoded = image::load_from_memory_with_format(bytes, format)
        .map_err(|error| visual_error(format!("纹理 {file_name} 无法完整解码：{error}")))?;
    validate_requested_sprite_geometry(decoded.width(), decoded.height())?;
    Ok(decoded.to_rgba8())
}

pub(super) fn encode_texture_bytes(
    image: &RgbaImage,
    format: ImageFormat,
    file_name: &str,
) -> Result<Vec<u8>, CommandError> {
    let output = match format {
        ImageFormat::WebP => {
            let mut output = Vec::new();
            WebPEncoder::new_lossless(&mut output)
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    ExtendedColorType::Rgba8,
                )
                .map_err(|error| visual_error(format!("无法编码纹理 {file_name}：{error}")))?;
            output
        }
        ImageFormat::Png => {
            let mut output = Cursor::new(Vec::new());
            DynamicImage::ImageRgba8(image.clone())
                .write_to(&mut output, ImageFormat::Png)
                .map_err(|error| visual_error(format!("无法编码纹理 {file_name}：{error}")))?;
            output.into_inner()
        }
        _ => return Err(visual_error("国家视觉核心纹理格式不受支持")),
    };
    if output.is_empty() || output.len() as u64 > MAX_TEXTURE_BYTES {
        return Err(visual_error(format!(
            "重编码后的纹理 {file_name} 为空或超过 64 MiB 安全上限"
        )));
    }
    Ok(output)
}

pub(super) fn sprite_pixels(image: &RgbaImage, sprite: &AtlasSpriteContract) -> Vec<u8> {
    if !sprite_geometry_within_texture(sprite, image.width(), image.height()) {
        return Vec::new();
    }
    let mut output = Vec::with_capacity((sprite.width * sprite.height * 4) as usize);
    for y in sprite.y..sprite.y + sprite.height {
        for x in sprite.x..sprite.x + sprite.width {
            output.extend_from_slice(&image.get_pixel(x, y).0);
        }
    }
    output
}

pub(super) fn verify_sprite_pixels(
    actual: &RgbaImage,
    target: &AtlasSpriteContract,
    expected: &RgbaImage,
) -> Result<(), CommandError> {
    if sprite_pixels(actual, target) != expected.as_raw().as_slice() {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "国家视觉纹理重编码后的目标 Sprite 像素与输入不一致",
            false,
        ));
    }
    Ok(())
}

pub(super) fn verify_outside_target_unchanged(
    before: &RgbaImage,
    after: &RgbaImage,
    target: &AtlasSpriteContract,
) -> Result<(), CommandError> {
    if before.dimensions() != after.dimensions() {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "固定矩形替换意外改变国家视觉纹理尺寸",
            false,
        ));
    }
    for y in 0..before.height() {
        for x in 0..before.width() {
            let inside = x >= target.x
                && x < target.x + target.width
                && y >= target.y
                && y < target.y + target.height;
            if !inside && before.get_pixel(x, y) != after.get_pixel(x, y) {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "固定矩形替换意外改变目标 Sprite 之外的像素",
                    false,
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn ensure_untracked_pixels_transparent(
    texture: &RgbaImage,
    atlas: &CountryVisualAtlasContract,
) -> Result<(), CommandError> {
    if let Some(sprite) = atlas
        .sprites
        .values()
        .find(|sprite| !sprite_geometry_within_texture(sprite, texture.width(), texture.height()))
    {
        return Err(CommandError::new(
            "COUNTRY_VISUAL_REPACK_BLOCKED",
            format!(
                "国家视觉 Atlas 的 {} 是零尺寸或越界占位；只能通过保留式追加修复，不能执行全图重排",
                sprite.name
            ),
            false,
        ));
    }
    let mut covered = vec![false; (texture.width() * texture.height()) as usize];
    for sprite in atlas.sprites.values() {
        for y in sprite.y..sprite.y + sprite.height {
            for x in sprite.x..sprite.x + sprite.width {
                covered[(y * texture.width() + x) as usize] = true;
            }
        }
    }
    for y in 0..texture.height() {
        for x in 0..texture.width() {
            if !covered[(y * texture.width() + x) as usize] && texture.get_pixel(x, y).0[3] != 0 {
                return Err(CommandError::new(
                    "COUNTRY_VISUAL_REPACK_BLOCKED",
                    "国家视觉 Atlas 含未被 XML Sprite 覆盖的不透明像素，无法证明重排无损",
                    false,
                ));
            }
        }
    }
    Ok(())
}
