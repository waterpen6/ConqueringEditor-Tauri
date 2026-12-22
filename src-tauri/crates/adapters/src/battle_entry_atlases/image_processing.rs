use super::*;

pub(super) fn load_external_source(path: &Path) -> Result<DynamicImage, CommandError> {
    let (canonical, bytes) = read_external_file(path)?;
    let (decoded, _) = decode_external_source(&canonical, &bytes)?;
    Ok(decoded)
}

pub(super) fn decode_external_source(
    _canonical: &Path,
    bytes: &[u8],
) -> Result<(DynamicImage, ImageFormat), CommandError> {
    let format = image::guess_format(bytes)
        .map_err(|error| invalid(format!("无法识别待导入入口图片格式：{error}")))?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) {
        return Err(invalid(
            "入口源图只允许 PNG、JPEG 或 WebP",
        ));
    }
    let dimensions = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|error| invalid(format!("无法读取入口源图尺寸：{error}")))?;
    validate_dimensions(
        dimensions.0,
        dimensions.1,
        MAX_SOURCE_DIMENSION,
        MAX_SOURCE_PIXELS,
        "入口源图",
    )?;
    let decoded = image::load_from_memory_with_format(bytes, format)
        .map_err(|error| invalid(format!("入口源图无法完整解码：{error}")))?;
    if decoded.dimensions() != dimensions {
        return Err(invalid("入口源图的图片头尺寸与解码尺寸不一致"));
    }
    Ok((decoded, format))
}

pub(super) fn decode_generated_title_raster(
    bytes: &[u8],
    expected_height: u32,
) -> Result<RgbaImage, CommandError> {
    if bytes.is_empty() || bytes.len() > MAX_GENERATED_TITLE_BYTES {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_TITLE_RASTER",
            "生成的战役入口标题 PNG 为空或超过 4 MiB",
            false,
        ));
    }
    let format = image::guess_format(bytes).map_err(|error| {
        CommandError::new(
            "INVALID_BATTLE_ENTRY_TITLE_RASTER",
            format!("无法识别生成的战役入口标题 PNG：{error}"),
            false,
        )
    })?;
    if format != ImageFormat::Png {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_TITLE_RASTER",
            "生成的战役入口标题必须是真实 PNG",
            false,
        ));
    }
    let dimensions = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png)
        .into_dimensions()
        .map_err(|error| {
            CommandError::new(
                "INVALID_BATTLE_ENTRY_TITLE_RASTER",
                format!("无法读取生成标题的尺寸：{error}"),
                false,
            )
        })?;
    if dimensions.0 == 0
        || dimensions.0 > MAX_GENERATED_TITLE_WIDTH
        || expected_height == 0
        || expected_height > MAX_GENERATED_TITLE_HEIGHT
        || dimensions.1 != expected_height
    {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_TITLE_RASTER",
            format!(
                "生成标题必须为 1..={MAX_GENERATED_TITLE_WIDTH} 像素宽且高度严格等于 {expected_height}"
            ),
            false,
        ));
    }
    let decoded = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|error| {
            CommandError::new(
                "INVALID_BATTLE_ENTRY_TITLE_RASTER",
                format!("生成的战役入口标题无法完整解码：{error}"),
                false,
            )
        })?
        .to_rgba8();
    if decoded.dimensions() != dimensions {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_TITLE_RASTER",
            "生成标题的图片头尺寸与解码尺寸不一致",
            false,
        ));
    }
    let mut visible = false;
    let mut transparent = false;
    for pixel in decoded.pixels() {
        visible |= pixel.0[3] != 0;
        transparent |= pixel.0[3] == 0;
    }
    if !visible || !transparent {
        return Err(CommandError::new(
            "INVALID_BATTLE_ENTRY_TITLE_RASTER",
            "生成标题必须同时包含可见文字像素和透明背景",
            false,
        ));
    }
    Ok(decoded)
}

pub(super) fn create_button_replacement(
    source: &DynamicImage,
    texture: &RgbaImage,
    target: &AtlasSprite,
) -> Result<RgbaImage, CommandError> {
    let fitted = cover_resize(source, target.width, target.height)?;
    let template = sprite_image(texture, target);
    let mut result = fitted;
    fill_transparent_rgb(&mut result)?;
    for y in 0..target.height {
        for x in 0..target.width {
            result.get_pixel_mut(x, y).0[3] = template.get_pixel(x, y).0[3];
        }
    }
    Ok(result)
}

pub(super) fn cover_resize(
    source: &DynamicImage,
    target_width: u32,
    target_height: u32,
) -> Result<RgbaImage, CommandError> {
    let source_width = source.width();
    let source_height = source.height();
    let source_cross = u64::from(source_width) * u64::from(target_height);
    let target_cross = u64::from(target_width) * u64::from(source_height);
    let (crop_x, crop_y, crop_width, crop_height) = if source_cross > target_cross {
        let crop_width = ((u64::from(source_height) * u64::from(target_width))
            / u64::from(target_height)) as u32;
        (
            (source_width - crop_width) / 2,
            0,
            crop_width,
            source_height,
        )
    } else {
        let crop_height =
            ((u64::from(source_width) * u64::from(target_height)) / u64::from(target_width)) as u32;
        (
            0,
            (source_height - crop_height) / 2,
            source_width,
            crop_height,
        )
    };
    if crop_width == 0 || crop_height == 0 {
        return Err(invalid("入口源图无法按目标比例安全裁切"));
    }
    Ok(source
        .crop_imm(crop_x, crop_y, crop_width, crop_height)
        .resize_exact(target_width, target_height, FilterType::Lanczos3)
        .to_rgba8())
}

pub(super) fn fill_transparent_rgb(image: &mut RgbaImage) -> Result<(), CommandError> {
    let width = image.width();
    let height = image.height();
    let mut queue = VecDeque::new();
    let mut visited = vec![false; (width as usize) * (height as usize)];
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            if image.get_pixel(x, y).0[3] >= 220 {
                visited[index] = true;
                queue.push_back((x, y));
            }
        }
    }
    if queue.is_empty() {
        return Err(invalid("战役入口按钮源图没有可用的不透明像素"));
    }
    while let Some((x, y)) = queue.pop_front() {
        let color = image.get_pixel(x, y).0;
        for (next_x, next_y) in neighbors(x, y, width, height) {
            let index = (next_y * width + next_x) as usize;
            if visited[index] {
                continue;
            }
            visited[index] = true;
            let pixel = image.get_pixel_mut(next_x, next_y);
            pixel.0[0..3].copy_from_slice(&color[0..3]);
            pixel.0[3] = 255;
            queue.push_back((next_x, next_y));
        }
    }
    Ok(())
}

pub(super) fn neighbors(x: u32, y: u32, width: u32, height: u32) -> Vec<(u32, u32)> {
    let mut result = Vec::with_capacity(4);
    if x > 0 {
        result.push((x - 1, y));
    }
    if x + 1 < width {
        result.push((x + 1, y));
    }
    if y > 0 {
        result.push((x, y - 1));
    }
    if y + 1 < height {
        result.push((x, y + 1));
    }
    result
}

pub(super) fn encode_texture(
    image: &RgbaImage,
    format: ImageFormat,
    path: &str,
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
                .map_err(|error| invalid(format!("无法编码 {path}：{error}")))?;
            output
        }
        ImageFormat::Png => {
            let mut output = Cursor::new(Vec::new());
            DynamicImage::ImageRgba8(image.clone())
                .write_to(&mut output, ImageFormat::Png)
                .map_err(|error| invalid(format!("无法编码 {path}：{error}")))?;
            output.into_inner()
        }
        _ => return Err(invalid(format!("{path} 使用了不受支持的纹理格式"))),
    };
    if output.is_empty() || output.len() as u64 > MAX_TEXTURE_BYTES {
        return Err(invalid(format!("重编码后的 {path} 为空或超过 32 MiB")));
    }
    Ok(output)
}

pub(super) fn verify_target_pixels(
    actual: &RgbaImage,
    target: &AtlasSprite,
    expected: &RgbaImage,
) -> Result<(), CommandError> {
    for local_y in 0..target.height {
        for local_x in 0..target.width {
            if actual.get_pixel(target.x + local_x, target.y + local_y)
                != expected.get_pixel(local_x, local_y)
            {
                return Err(working_copy_error(
                    "战役入口纹理重编码后的目标精灵像素与输入不一致",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn verify_target_cleared(
    actual: &RgbaImage,
    target: &AtlasSprite,
) -> Result<(), CommandError> {
    for y in target.y..target.y + target.height {
        for x in target.x..target.x + target.width {
            if actual.get_pixel(x, y).0 != [0, 0, 0, 0] {
                return Err(working_copy_error(
                    "战役入口纹理重编码后的删除区域没有保持全透明零值",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn verify_outside_unchanged(
    before: &RgbaImage,
    after: &RgbaImage,
    target: &AtlasSprite,
) -> Result<(), CommandError> {
    if before.dimensions() != after.dimensions() {
        return Err(working_copy_error("战役入口共享纹理重编码后尺寸发生变化"));
    }
    for y in 0..before.height() {
        for x in 0..before.width() {
            let inside = x >= target.x
                && x < target.x + target.width
                && y >= target.y
                && y < target.y + target.height;
            if !inside && before.get_pixel(x, y) != after.get_pixel(x, y) {
                return Err(working_copy_error(format!(
                    "战役入口共享纹理的非目标像素在 ({x}, {y}) 发生变化"
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn verify_relocated_source_cleared(
    actual: &RgbaImage,
    previous: &AtlasSprite,
    replacement: &AtlasSprite,
) -> Result<(), CommandError> {
    for y in previous.y..previous.y + previous.height {
        for x in previous.x..previous.x + previous.width {
            if !point_inside_sprite(x, y, replacement)
                && actual.get_pixel(x, y).0 != [0, 0, 0, 0]
            {
                return Err(working_copy_error(
                    "标题精灵迁移后的旧区域没有保持全透明零值",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn verify_outside_regions_unchanged(
    before: &RgbaImage,
    after: &RgbaImage,
    targets: &[&AtlasSprite],
) -> Result<(), CommandError> {
    if before.dimensions() != after.dimensions() {
        return Err(working_copy_error("战役入口共享纹理重编码后尺寸发生变化"));
    }
    for y in 0..before.height() {
        for x in 0..before.width() {
            let inside = targets
                .iter()
                .any(|target| point_inside_sprite(x, y, target));
            if !inside && before.get_pixel(x, y) != after.get_pixel(x, y) {
                return Err(working_copy_error(format!(
                    "标题迁移影响了共享纹理的非目标像素 ({x}, {y})"
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn sprite_image(image: &RgbaImage, sprite: &AtlasSprite) -> RgbaImage {
    let mut output = RgbaImage::new(sprite.width, sprite.height);
    for y in 0..sprite.height {
        for x in 0..sprite.width {
            output.put_pixel(x, y, *image.get_pixel(sprite.x + x, sprite.y + y));
        }
    }
    output
}

pub(super) fn sprite_pixels(image: &RgbaImage, sprite: &AtlasSprite) -> Vec<u8> {
    let mut output = Vec::with_capacity((sprite.width * sprite.height * 4) as usize);
    for y in sprite.y..sprite.y + sprite.height {
        for x in sprite.x..sprite.x + sprite.width {
            output.extend_from_slice(&image.get_pixel(x, y).0);
        }
    }
    output
}

