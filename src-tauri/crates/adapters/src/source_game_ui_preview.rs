use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Component, Path, PathBuf},
};

use domain::CommandError;
use image::{
    imageops::{overlay, resize, FilterType},
    ImageFormat, ImageReader, RgbaImage,
};
use quick_xml::{events::BytesStart, events::Event, Reader};

use crate::managed_image_preview::encode_exact_preview;
use crate::native_source::decode_pkm_etc1;

const MAX_SOURCE_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_SOURCE_XML_BYTES: u64 = 2 * 1024 * 1024;
const MAX_SOURCE_DIMENSION: u32 = 8_192;
const MAX_SOURCE_PIXELS: u64 = 33_554_432;
const MAX_ATLAS_EVENTS: usize = 20_000;
const BATTLE_PANEL_MAP_WIDTH: u32 = 2_000;
const BATTLE_PANEL_MAP_HEIGHT: u32 = 1_000;
const BATTLE_PANEL_TILE_SIZE: u32 = 500;
const BATTLE_PANEL_MARKER_CANVAS_SIZE: u32 = 256;
const BATTLE_PANEL_MARKER_ANCHOR: i64 = (BATTLE_PANEL_MARKER_CANVAS_SIZE / 2) as i64;

const EVENT_BOARD_WIDTH: u32 = 960;
const EVENT_BOARD_HEIGHT: u32 = 640;
const EVENT_CONFIRM_BUTTON: SpriteRect = SpriteRect {
    x: 1011,
    y: 103,
    width: 135,
    height: 72,
    reference_x: 0,
    reference_y: 0,
};
const EVENT_CONFIRM_ICON: SpriteRect = SpriteRect {
    x: 251,
    y: 977,
    width: 53,
    height: 42,
    reference_x: 0,
    reference_y: 0,
};

#[derive(Clone, Copy)]
struct SpriteRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    reference_x: i32,
    reference_y: i32,
}

pub(crate) type CroppedAtlasPlacement<'a> =
    (&'a str, u32, u32, u32, u32, i32, i32, u32, u32);

pub(crate) struct ImageBackedAtlasPreview<'a> {
    pub(crate) background_path: &'a str,
    pub(crate) xml_path: &'a str,
    pub(crate) canvas_size: (u32, u32),
    pub(crate) background_size: (u32, u32),
    pub(crate) covered_top: u32,
    pub(crate) placements: &'a [CroppedAtlasPlacement<'a>],
    pub(crate) label: &'a str,
}

pub fn render_source_event_popup_board_preview(root: &Path) -> Result<Vec<u8>, CommandError> {
    let label = "事件弹窗原版信笺";
    let source = load_source_image(root, "board_intro@2x.webp", label)?;
    if source.width() != EVENT_BOARD_WIDTH || source.height() != EVENT_BOARD_HEIGHT {
        return Err(preview_failed(format!(
            "{label} 尺寸必须是 {EVENT_BOARD_WIDTH}x{EVENT_BOARD_HEIGHT}"
        )));
    }
    let mut board = source.clone();
    copy_region(&source, &mut board, (196, 395, 74, 125), (292, 395), label)?;
    copy_region(&source, &mut board, (316, 170, 117, 12), (316, 153), label)?;
    copy_region(&source, &mut board, (532, 170, 114, 12), (532, 153), label)?;
    copy_region(&source, &mut board, (316, 365, 117, 11), (316, 379), label)?;
    copy_region(&source, &mut board, (532, 365, 114, 11), (532, 379), label)?;
    encode_exact_preview(&board, label)
}

pub fn render_source_battle_intro_board_preview(root: &Path) -> Result<Vec<u8>, CommandError> {
    let label = "原版战役胜利条件信笺";
    let source = load_source_image(root, "board_intro@2x.webp", label)?;
    if source.width() != EVENT_BOARD_WIDTH || source.height() != EVENT_BOARD_HEIGHT {
        return Err(preview_failed(format!(
            "{label} 尺寸必须是 {EVENT_BOARD_WIDTH}x{EVENT_BOARD_HEIGHT}"
        )));
    }
    encode_exact_preview(&source, label)
}

pub fn render_source_event_popup_confirm_preview(root: &Path) -> Result<Vec<u8>, CommandError> {
    render_source_confirm_button_preview(root, "事件弹窗原版确认按钮")
}

pub fn render_source_battle_intro_confirm_preview(root: &Path) -> Result<Vec<u8>, CommandError> {
    render_source_confirm_button_preview(root, "原版战役胜利条件确认按钮")
}

fn render_source_confirm_button_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let atlas = load_source_image(root, "ui1_hd.webp", label)?;
    let mut button = crop_sprite(&atlas, EVENT_CONFIRM_BUTTON, label)?;
    let icon = crop_sprite(&atlas, EVENT_CONFIRM_ICON, label)?;
    let x = i64::from((button.width() - icon.width()) / 2);
    let y = i64::from((button.height() - icon.height()) / 2);
    overlay(&mut button, &icon, x, y);
    encode_exact_preview(&button, label)
}

fn copy_region(
    source: &RgbaImage,
    target: &mut RgbaImage,
    region: (u32, u32, u32, u32),
    destination: (u32, u32),
    label: &str,
) -> Result<(), CommandError> {
    let patch = crop_sprite(
        source,
        SpriteRect {
            x: region.0,
            y: region.1,
            width: region.2,
            height: region.3,
            reference_x: 0,
            reference_y: 0,
        },
        label,
    )?;
    overlay(
        target,
        &patch,
        i64::from(destination.0),
        i64::from(destination.1),
    );
    Ok(())
}

pub(crate) fn render_source_image_region_preview(
    root: &Path,
    relative_path: &str,
    region: (u32, u32, u32, u32),
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let image = load_source_image(root, relative_path, label)?;
    let (x, y, width, height) = region;
    let right = x
        .checked_add(width)
        .ok_or_else(|| preview_failed(format!("{label} 的横向裁剪区域溢出")))?;
    let bottom = y
        .checked_add(height)
        .ok_or_else(|| preview_failed(format!("{label} 的纵向裁剪区域溢出")))?;
    if width == 0 || height == 0 || right > image.width() || bottom > image.height() {
        return Err(preview_failed(format!("{label} 的裁剪区域越出原始图片")));
    }
    encode_exact_preview(&image::imageops::crop_imm(&image, x, y, width, height).to_image(), label)
}

pub(crate) fn render_source_image_region_cleared_preview(
    root: &Path,
    relative_path: &str,
    region: (u32, u32, u32, u32),
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut image = load_source_image(root, relative_path, label)?;
    let (x, y, width, height) = region;
    let right = x
        .checked_add(width)
        .ok_or_else(|| preview_failed(format!("{label} 的横向清除区域溢出")))?;
    let bottom = y
        .checked_add(height)
        .ok_or_else(|| preview_failed(format!("{label} 的纵向清除区域溢出")))?;
    if width < 2
        || height == 0
        || x < 2
        || right > image.width()
        || bottom > image.height()
        || image.width().saturating_sub(right) < 2
    {
        return Err(preview_failed(format!("{label} 的清除区域越出原始图片")));
    }
    let source = image.clone();
    let left_span = x;
    let right_span = image.width() - right;
    let blend_denominator = width - 1;
    for row in y..bottom {
        for column in 0..width {
            let left_offset = reflected_index(column, left_span);
            let right_distance = width - 1 - column;
            let right_offset = reflected_index(right_distance, right_span);
            let left = source.get_pixel(x - 1 - left_offset, row);
            let right = source.get_pixel(right + right_offset, row);
            let left_weight = blend_denominator - column;
            let right_weight = column;
            let mut blended = [0u8; 4];
            for channel in 0..4 {
                let value = u32::from(left[channel]) * left_weight
                    + u32::from(right[channel]) * right_weight;
                blended[channel] = ((value + blend_denominator / 2) / blend_denominator) as u8;
            }
            image.put_pixel(x + column, row, image::Rgba(blended));
        }
    }
    encode_exact_preview(&image, label)
}

fn reflected_index(distance: u32, span: u32) -> u32 {
    let period = 2 * (span - 1);
    let phase = distance % period;
    if phase < span { phase } else { period - phase }
}

pub(crate) fn render_source_atlas_sprite_preview(
    root: &Path,
    xml_path: &str,
    sprite_name: &str,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let (texture_path, sprites) = read_atlas(root, xml_path, &[sprite_name], label)?;
    let region = sprites
        .get(sprite_name)
        .ok_or_else(|| preview_unavailable(format!("{label} 在原游戏图集中不存在")))?;
    let texture = load_source_image(root, &texture_path, label)?;
    let sprite = crop_sprite(&texture, *region, label)?;
    encode_exact_preview(&sprite, label)
}

pub(crate) fn trim_transparent_preview(
    bytes: &[u8],
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let image = image::load_from_memory(bytes)
        .map_err(|error| preview_failed(format!("{label} 的透明边界检查失败：{error}")))?
        .into_rgba8();
    let mut left = image.width();
    let mut top = image.height();
    let mut right = 0u32;
    let mut bottom = 0u32;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] == 0 {
            continue;
        }
        left = left.min(x);
        top = top.min(y);
        right = right.max(x.saturating_add(1));
        bottom = bottom.max(y.saturating_add(1));
    }
    if left >= right || top >= bottom {
        return Err(preview_failed(format!("{label} 没有可见像素")));
    }
    if left == 0 && top == 0 && right == image.width() && bottom == image.height() {
        return Ok(bytes.to_vec());
    }
    let cropped = image::imageops::crop_imm(
        &image,
        left,
        top,
        right - left,
        bottom - top,
    )
    .to_image();
    encode_exact_preview(&cropped, label)
}

pub(crate) fn render_source_atlas_composition_preview(
    root: &Path,
    xml_path: &str,
    canvas_width: u32,
    canvas_height: u32,
    placements: &[(&str, u32, u32, u32, u32)],
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let placements = placements
        .iter()
        .map(|(name, x, y, width, height)| -> Result<_, CommandError> {
            Ok((
                *name,
                i32::try_from(*x)
                    .map_err(|_| preview_failed(format!("{label} 的横向位置无效")))?,
                i32::try_from(*y)
                    .map_err(|_| preview_failed(format!("{label} 的纵向位置无效")))?,
                *width,
                *height,
            ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    render_source_atlas_layered_composition_preview(
        root,
        xml_path,
        canvas_width,
        canvas_height,
        &placements,
        label,
    )
}

pub(crate) fn render_source_image_backed_atlas_cropped_composition_preview(
    root: &Path,
    preview: ImageBackedAtlasPreview<'_>,
) -> Result<Vec<u8>, CommandError> {
    let ImageBackedAtlasPreview {
        background_path,
        xml_path,
        canvas_size: (canvas_width, canvas_height),
        background_size: (background_width, background_height),
        covered_top,
        placements,
        label,
    } = preview;
    if canvas_width == 0
        || canvas_height == 0
        || background_width == 0
        || background_height == 0
        || background_width > canvas_width
        || background_height > canvas_height
        || covered_top > background_height
        || u64::from(canvas_width) * u64::from(canvas_height) > MAX_SOURCE_PIXELS
    {
        return Err(preview_failed(format!("{label} 的图片图集组合画布越出安全预算")));
    }

    let background = load_source_image(root, background_path, label)?;
    let mut background = resize(
        &background,
        background_width,
        background_height,
        FilterType::Lanczos3,
    );
    for pixel in background
        .rows_mut()
        .take(usize::try_from(covered_top).unwrap_or(usize::MAX))
        .flatten()
    {
        pixel.0[3] = 0;
    }

    let mut canvas = RgbaImage::new(canvas_width, canvas_height);
    overlay(&mut canvas, &background, 0, 0);
    overlay_cropped_atlas_placements(root, xml_path, placements, &mut canvas, label)?;
    encode_exact_preview(&canvas, label)
}

fn overlay_cropped_atlas_placements(
    root: &Path,
    xml_path: &str,
    placements: &[CroppedAtlasPlacement<'_>],
    canvas: &mut RgbaImage,
    label: &str,
) -> Result<(), CommandError> {
    let names = placements.iter().map(|placement| placement.0).collect::<Vec<_>>();
    let (texture_path, sprites) = read_atlas(root, xml_path, &names, label)?;
    let texture = load_source_image(root, &texture_path, label)?;
    for (
        sprite_name,
        crop_x,
        crop_y,
        crop_width,
        crop_height,
        destination_x,
        destination_y,
        destination_width,
        destination_height,
    ) in placements
    {
        let region = sprites
            .get(*sprite_name)
            .ok_or_else(|| preview_unavailable(format!("{label} 缺少精灵 {sprite_name}")))?;
        let crop_right = crop_x
            .checked_add(*crop_width)
            .ok_or_else(|| preview_failed(format!("{label} 的精灵内部横向裁剪溢出")))?;
        let crop_bottom = crop_y
            .checked_add(*crop_height)
            .ok_or_else(|| preview_failed(format!("{label} 的精灵内部纵向裁剪溢出")))?;
        if *crop_width == 0
            || *crop_height == 0
            || crop_right > region.width
            || crop_bottom > region.height
        {
            return Err(preview_failed(format!(
                "{label} 的精灵 {sprite_name} 内部裁剪区域越界"
            )));
        }
        let sprite = crop_sprite(&texture, *region, label)?;
        let cropped = image::imageops::crop_imm(
            &sprite,
            *crop_x,
            *crop_y,
            *crop_width,
            *crop_height,
        )
        .to_image();
        let scaled = resize(
            &cropped,
            *destination_width,
            *destination_height,
            FilterType::Lanczos3,
        );
        overlay(
            canvas,
            &scaled,
            i64::from(*destination_x),
            i64::from(*destination_y),
        );
    }
    Ok(())
}

pub(crate) fn render_source_atlas_layered_composition_preview(
    root: &Path,
    xml_path: &str,
    canvas_width: u32,
    canvas_height: u32,
    placements: &[(&str, i32, i32, u32, u32)],
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    if canvas_width == 0
        || canvas_height == 0
        || u64::from(canvas_width) * u64::from(canvas_height) > MAX_SOURCE_PIXELS
    {
        return Err(preview_failed(format!("{label} 的组合画布越出安全预算")));
    }
    let names = placements.iter().map(|placement| placement.0).collect::<Vec<_>>();
    let (texture_path, sprites) = read_atlas(root, xml_path, &names, label)?;
    let texture = load_source_image(root, &texture_path, label)?;
    let mut canvas = RgbaImage::new(canvas_width, canvas_height);
    for (sprite_name, x, y, width, height) in placements {
        let region = sprites
            .get(*sprite_name)
            .ok_or_else(|| preview_unavailable(format!("{label} 缺少精灵 {sprite_name}")))?;
        let sprite = crop_sprite(&texture, *region, label)?;
        let scaled = resize(&sprite, *width, *height, FilterType::Lanczos3);
        overlay(&mut canvas, &scaled, i64::from(*x), i64::from(*y));
    }
    encode_exact_preview(&canvas, label)
}

pub(crate) fn render_source_atlas_anchored_composition_preview(
    root: &Path,
    xml_path: &str,
    sprite_names: &[&str],
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    if sprite_names.is_empty() {
        return Err(preview_failed(format!("{label} 的锚点组合不能为空")));
    }
    let (texture_path, sprites) = read_atlas(root, xml_path, sprite_names, label)?;
    let texture = load_source_image(root, &texture_path, label)?;
    let mut bounds: Option<(i64, i64, i64, i64)> = None;
    for sprite_name in sprite_names {
        let region = sprites
            .get(*sprite_name)
            .ok_or_else(|| preview_unavailable(format!("{label} 缺少精灵 {sprite_name}")))?;
        let left = -i64::from(region.reference_x);
        let top = -i64::from(region.reference_y);
        let right = left + i64::from(region.width);
        let bottom = top + i64::from(region.height);
        bounds = Some(match bounds {
            Some((min_x, min_y, max_x, max_y)) => (
                min_x.min(left),
                min_y.min(top),
                max_x.max(right),
                max_y.max(bottom),
            ),
            None => (left, top, right, bottom),
        });
    }
    let (min_x, min_y, max_x, max_y) = bounds.expect("非空精灵集合必须产生边界");
    let width = u32::try_from(max_x - min_x)
        .map_err(|_| preview_failed(format!("{label} 的组合宽度无效")))?;
    let height = u32::try_from(max_y - min_y)
        .map_err(|_| preview_failed(format!("{label} 的组合高度无效")))?;
    if width == 0
        || height == 0
        || width > MAX_SOURCE_DIMENSION
        || height > MAX_SOURCE_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS
    {
        return Err(preview_failed(format!("{label} 的锚点组合越出安全预算")));
    }
    let mut canvas = RgbaImage::new(width, height);
    for sprite_name in sprite_names {
        let region = sprites
            .get(*sprite_name)
            .expect("已验证的精灵必须存在于图集索引");
        let sprite = crop_sprite(&texture, *region, label)?;
        let x = -i64::from(region.reference_x) - min_x;
        let y = -i64::from(region.reference_y) - min_y;
        overlay(&mut canvas, &sprite, x, y);
    }
    encode_exact_preview(&canvas, label)
}

pub(crate) fn render_source_cross_atlas_anchored_composition_preview(
    root: &Path,
    layers: &[(&str, &str)],
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    if layers.is_empty() {
        return Err(preview_failed(format!("{label} 的跨图集组合不能为空")));
    }
    let mut sprites = Vec::with_capacity(layers.len());
    let mut bounds: Option<(i64, i64, i64, i64)> = None;
    for (xml_path, sprite_name) in layers {
        let (texture_path, atlas) = read_atlas(root, xml_path, &[*sprite_name], label)?;
        let region = *atlas
            .get(*sprite_name)
            .ok_or_else(|| preview_unavailable(format!("{label} 缺少精灵 {sprite_name}")))?;
        let texture = load_source_image(root, &texture_path, label)?;
        let sprite = crop_sprite(&texture, region, label)?;
        let left = -i64::from(region.reference_x);
        let top = -i64::from(region.reference_y);
        let right = left + i64::from(region.width);
        let bottom = top + i64::from(region.height);
        bounds = Some(match bounds {
            Some((min_x, min_y, max_x, max_y)) => (
                min_x.min(left),
                min_y.min(top),
                max_x.max(right),
                max_y.max(bottom),
            ),
            None => (left, top, right, bottom),
        });
        sprites.push((sprite, region));
    }
    let (min_x, min_y, max_x, max_y) = bounds.expect("非空组合必须产生边界");
    let width = u32::try_from(max_x - min_x)
        .map_err(|_| preview_failed(format!("{label} 的组合宽度无效")))?;
    let height = u32::try_from(max_y - min_y)
        .map_err(|_| preview_failed(format!("{label} 的组合高度无效")))?;
    if width == 0
        || height == 0
        || width > MAX_SOURCE_DIMENSION
        || height > MAX_SOURCE_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS
    {
        return Err(preview_failed(format!("{label} 的跨图集组合越出安全预算")));
    }
    let mut canvas = RgbaImage::new(width, height);
    for (sprite, region) in sprites {
        overlay(
            &mut canvas,
            &sprite,
            -i64::from(region.reference_x) - min_x,
            -i64::from(region.reference_y) - min_y,
        );
    }
    encode_exact_preview(&canvas, label)
}

#[derive(Debug)]
struct ConquestFlagPlacement {
    country: String,
    x: f32,
    y: f32,
    scale: f32,
}

pub(crate) fn render_source_conquest_country_flags_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let placements = read_first_conquest_flag_placements(root, label)?;
    let sprite_names = placements
        .iter()
        .map(|placement| format!("sflag_{}.png", placement.country))
        .collect::<Vec<_>>();
    let mut requested = sprite_names.iter().map(String::as_str).collect::<Vec<_>>();
    requested.push("sflag_shadow.png");
    let (texture_path, sprites) = read_atlas(root, "selcountry_hd.xml", &requested, label)?;
    let texture = load_source_image(root, &texture_path, label)?;
    let shadow_region = *sprites
        .get("sflag_shadow.png")
        .ok_or_else(|| preview_unavailable(format!("{label} 缺少旗帜阴影")))?;
    let shadow = crop_sprite(&texture, shadow_region, label)?;
    let mut canvas = RgbaImage::new(640, 360);

    
    const FLAG_SCALE_X: f32 = 1.132_529;
    const FLAG_OFFSET_X: f32 = 0.126;
    const FLAG_SCALE_Y: f32 = 1.088_851;
    const FLAG_OFFSET_Y: f32 = -79.890;
    for (placement, sprite_name) in placements.iter().zip(sprite_names.iter()) {
        let region = *sprites
            .get(sprite_name)
            .ok_or_else(|| preview_unavailable(format!("{label} 缺少旗帜 {sprite_name}")))?;
        let sprite = crop_sprite(&texture, region, label)?;
        let runtime_scale = 0.5 * placement.scale;
        let width = ((region.width as f32) * runtime_scale).round().max(1.0) as u32;
        let height = ((region.height as f32) * runtime_scale).round().max(1.0) as u32;
        let shadow_width = ((shadow_region.width as f32) * runtime_scale).round().max(1.0) as u32;
        let shadow_height = ((shadow_region.height as f32) * runtime_scale).round().max(1.0) as u32;
        let left = placement.x * FLAG_SCALE_X + FLAG_OFFSET_X;
        let top = placement.y * FLAG_SCALE_Y + FLAG_OFFSET_Y;
        let center_x = left + width as f32 * 0.5;
        let center_y = top + height as f32 * 0.5;
        let shadow = resize(&shadow, shadow_width, shadow_height, FilterType::Lanczos3);
        overlay(
            &mut canvas,
            &shadow,
            (center_x - shadow_width as f32 * 0.5).round() as i64,
            (center_y - shadow_height as f32 * 0.5).round() as i64,
        );
        let sprite = resize(&sprite, width, height, FilterType::Lanczos3);
        overlay(
            &mut canvas,
            &sprite,
            (center_x - width as f32 * 0.5).round() as i64,
            (center_y - height as f32 * 0.5).round() as i64,
        );
    }
    encode_exact_preview(&canvas, label)
}

pub(crate) fn render_source_conquest_country_list_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    const COUNTRIES: [&str; 7] = ["de", "ru", "gb", "fr", "it", "pl", "es"];
    let names = COUNTRIES
        .iter()
        .map(|country| format!("button_{country}.png"))
        .collect::<Vec<_>>();
    let requested = names.iter().map(String::as_str).collect::<Vec<_>>();
    let (texture_path, sprites) = read_atlas(root, "selcountry_hd.xml", &requested, label)?;
    let texture = load_source_image(root, &texture_path, label)?;
    let mut canvas = RgbaImage::new(92, 327);
    for (index, name) in names.iter().enumerate() {
        let region = *sprites
            .get(name)
            .ok_or_else(|| preview_unavailable(format!("{label} 缺少国家入口 {name}")))?;
        let sprite = crop_sprite(&texture, region, label)?;
        let sprite = resize(&sprite, 76, 53, FilterType::Lanczos3);
        overlay(&mut canvas, &sprite, 17, 8 + index as i64 * 52);
    }
    encode_exact_preview(&canvas, label)
}

pub(crate) fn render_source_conquest_country_list_background_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    const CANDIDATES: [&str; 3] = [
        "board_selbattle_iPad.webp",
        "board_selbattle@2x.webp",
        "board_selbattle.webp",
    ];
    for candidate in CANDIDATES {
        if !root.join(candidate).is_file() {
            continue;
        }
        let source = load_source_image(root, candidate, label)?;
        let background = resize(&source, 92, 360, FilterType::Lanczos3);
        return encode_exact_preview(&background, label);
    }
    Err(preview_unavailable(format!(
        "{label} 缺少 board_selbattle 右侧背景资源"
    )))
}




pub(crate) fn render_source_country_select_new_flag_strip_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    
    
    
    const CODES: [&str; 8] = ["Nazi", "USA", "PRC", "es", "gb", "FF", "CCCP", "Fasc"];
    let mut canvas = RgbaImage::new(640, 132);
    let shadow = load_source_image(root, "ew3_choose_flag_shadow.png", label).ok();
    let mut rendered = 0usize;
    for (index, code) in CODES.iter().enumerate() {
        let path = format!("ew3stylecountryflag_{code}@2x.png");
        let Ok(source) = load_source_image(root, &path, label) else {
            continue;
        };
        let x = 8i64 + (index as i64 * 79);
        let y = if index == 0 { 0i64 } else { 5i64 };
        if let Some(shadow_source) = shadow.as_ref() {
            let shadow = resize(shadow_source, 96, 141, FilterType::Lanczos3);
            overlay(&mut canvas, &shadow, x - 7, y - 1);
        }
        let card = resize(&source, 82, 127, FilterType::Lanczos3);
        overlay(&mut canvas, &card, x, y);
        rendered += 1;
    }
    if rendered == 0 {
        return Err(preview_unavailable(format!(
            "{label} 缺少 ew3stylecountryflag_* 竖旗资源"
        )));
    }
    encode_exact_preview(&canvas, label)
}

pub(crate) fn render_source_country_select_new_background_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    const CANDIDATES: [&str; 4] = [
        "ew3_country_select_background-640h@2x.png",
        "ew3_country_select_background-714h@2x.png",
        "commonbg-640h@2x.png",
        "commonbg_iPad.png",
    ];
    for candidate in CANDIDATES {
        if !root.join(candidate).is_file() {
            continue;
        }
        let image = load_source_image(root, candidate, label)?;
        return encode_exact_preview(&image, label);
    }
    Err(preview_unavailable(format!(
        "{label} 缺少可用的 commonbg/EW3 背景资源"
    )))
}

pub(crate) fn render_source_country_select_new_portrait_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    const CANDIDATES: [&str; 3] = [
        "ew3stylecountryphoto_de@2x.png",
        "commander@2x.png",
        "general_player@2x.webp",
    ];
    for candidate in CANDIDATES {
        if !root.join(candidate).is_file() {
            continue;
        }
        let image = load_source_image(root, candidate, label)?;
        return encode_exact_preview(&image, label);
    }
    Err(preview_unavailable(format!("{label} 缺少人物图片资源")))
}

pub(crate) fn render_source_country_select_new_description_board_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    const CANDIDATES: [&str; 3] = [
        "ew3_choosecountry_intorboard@2x.png",
        "choosecountry_intorboard@2x.png",
        "choosecountry_intorboard.png",
    ];
    for candidate in CANDIDATES {
        if !root.join(candidate).is_file() {
            continue;
        }
        let image = load_source_image(root, candidate, label)?;
        return encode_exact_preview(&image, label);
    }
    Err(preview_unavailable(format!(
        "{label} 缺少 EW3/原版描述底板资源"
    )))
}

pub(crate) fn render_country_portrait_source(root: &Path, code: &str, label: &str) -> Result<Vec<u8>, CommandError> {
    let code = code.to_ascii_lowercase();
    let base = code.trim_end_matches(|value: char| value.is_ascii_digit());
    for id in [code.as_str(), base] {
        for suffix in ["@2x.png", ".png", "@2x.webp", ".webp"] {
            let file = format!("ew3stylecountryphoto_{id}{suffix}");
            if !root.join(&file).is_file() { continue; }
            return encode_exact_preview(&load_source_image(root, &file, label)?, label);
        }
    }
    for file in ["commander@2x.png", "general_player@2x.webp"] {
        if root.join(file).is_file() { return encode_exact_preview(&load_source_image(root, file, label)?, label); }
    }
    Err(preview_unavailable(format!("{label} 没有对应的国家图片")))
}

fn read_first_conquest_flag_placements(
    root: &Path,
    label: &str,
) -> Result<Vec<ConquestFlagPlacement>, CommandError> {
    let bytes = read_source_file(root, "conquestlist.xml", MAX_SOURCE_XML_BYTES, label)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut in_target_battle = false;
    let mut in_flag_list = false;
    let mut placements = Vec::new();
    let mut event_count = 0usize;
    loop {
        event_count = event_count.saturating_add(1);
        if event_count > MAX_ATLAS_EVENTS {
            return Err(preview_failed(format!("{label} 的 conquestlist.xml 事件过多")));
        }
        match reader.read_event() {
            Ok(Event::Start(event)) if event.name().as_ref() == b"battle" => {
                let values = attributes(&reader, &event, label)?;
                in_target_battle = values.get("name").is_some_and(|name| name == "conquest 1");
            }
            Ok(Event::Start(event)) if in_target_battle && event.name().as_ref() == b"list" => {
                let values = attributes(&reader, &event, label)?;
                in_flag_list = values.get("type").is_some_and(|value| value == "flag");
            }
            Ok(Event::Empty(event)) if in_target_battle
                && in_flag_list
                && event.name().as_ref() == b"flag" =>
            {
                let values = attributes(&reader, &event, label)?;
                let country = values
                    .get("name")
                    .filter(|value| {
                        !value.is_empty()
                            && value.len() <= 16
                            && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
                    })
                    .cloned()
                    .ok_or_else(|| preview_failed(format!("{label} 包含无效旗帜国家代号")))?;
                let x = finite_f32_attribute(&values, "x", label)?;
                let y = finite_f32_attribute(&values, "y", label)?;
                let scale = values
                    .get("scale")
                    .map(|value| value.parse::<f32>())
                    .transpose()
                    .map_err(|_| preview_failed(format!("{label} 的旗帜 scale 无效")))?
                    .unwrap_or(1.0);
                if !scale.is_finite() || !(0.1..=4.0).contains(&scale) {
                    return Err(preview_failed(format!("{label} 的旗帜 scale 越界")));
                }
                placements.push(ConquestFlagPlacement { country, x, y, scale });
            }
            Ok(Event::End(event)) if event.name().as_ref() == b"list" => {
                in_flag_list = false;
            }
            Ok(Event::End(event)) if event.name().as_ref() == b"battle" && in_target_battle => {
                break;
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(preview_failed(format!("{label} 禁止 DTD 和实体引用")));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(preview_failed(format!("无法解析 {label}：{error}"))),
        }
    }
    if placements.is_empty() {
        return Err(preview_unavailable(format!("{label} 的 conquest 1 没有旗帜坐标")));
    }
    Ok(placements)
}

fn finite_f32_attribute(
    values: &BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<f32, CommandError> {
    let value = values
        .get(key)
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .ok_or_else(|| preview_failed(format!("{label} 的旗帜 {key} 无效")))?;
    Ok(value)
}

pub(crate) fn render_source_conquest_country_map_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    const TILE_SIZE: u32 = 500;
    const COLUMNS: u32 = 4;
    const ROWS: u32 = 2;
    let mut overview = RgbaImage::new(TILE_SIZE * COLUMNS, TILE_SIZE * ROWS);
    for index in 0..(COLUMNS * ROWS) {
        let path = format!("minimap1_{}@2x.pkm", index + 1);
        let bytes = read_source_file(root, &path, MAX_SOURCE_IMAGE_BYTES, label)?;
        let decoded = decode_pkm_etc1(&bytes)?;
        let tile = resize(&decoded, TILE_SIZE, TILE_SIZE, FilterType::Lanczos3);
        overlay(
            &mut overview,
            &tile,
            i64::from((index % COLUMNS) * TILE_SIZE),
            i64::from((index / COLUMNS) * TILE_SIZE),
        );
    }
    let overview = resize(&overview, 2_308, 1_152, FilterType::Lanczos3);
    let mut canvas = RgbaImage::new(640, 360);
    
    overlay(&mut canvas, &overview, -7, -93);
    encode_exact_preview(&canvas, label)
}

pub fn render_source_battle_panel_map_preview(
    root: &Path,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let mut overview = RgbaImage::new(BATTLE_PANEL_MAP_WIDTH, BATTLE_PANEL_MAP_HEIGHT);
    for index in 0..8u32 {
        let path = format!("minimap1_{}@2x.pkm", index + 1);
        let bytes = read_source_file(root, &path, MAX_SOURCE_IMAGE_BYTES, label)?;
        let decoded = decode_pkm_etc1(&bytes)?;
        let texture_scale = if decoded.width() >= 1_000 { 2 } else { 1 };
        let inset = 6 * texture_scale;
        let source_size = BATTLE_PANEL_TILE_SIZE * texture_scale;
        let right = inset.saturating_add(source_size);
        if decoded.width() < right || decoded.height() < right {
            return Err(preview_failed(format!(
                "{label} 的小地图瓦片 {path} 尺寸不足，无法按原版 6 像素内边距裁切"
            )));
        }
        let tile = image::imageops::crop_imm(
            &decoded,
            inset,
            inset,
            source_size,
            source_size,
        )
        .to_image();
        let tile = if texture_scale == 1 {
            tile
        } else {
            resize(
                &tile,
                BATTLE_PANEL_TILE_SIZE,
                BATTLE_PANEL_TILE_SIZE,
                FilterType::Lanczos3,
            )
        };
        overlay(
            &mut overview,
            &tile,
            i64::from((index % 4) * BATTLE_PANEL_TILE_SIZE),
            i64::from((index / 4) * BATTLE_PANEL_TILE_SIZE),
        );
    }
    encode_exact_preview(&overview, label)
}

pub fn render_source_battle_panel_marker_preview(
    root: &Path,
    marker_kind: &str,
    marker_name: &str,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    if marker_name.is_empty()
        || marker_name.len() > 64
        || !marker_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(preview_failed(format!("{label} 的标记资源名无效")));
    }
    let (sprite_name, fallback_name, shadow_name) = match marker_kind {
        "flag" => (
            format!("sflag_{marker_name}.png"),
            "sflag_de.png".to_owned(),
            Some("sflag_shadow.png".to_owned()),
        ),
        "arrow" => (
            format!("maparrow_{marker_name}.png"),
            "maparrow_red_01.png".to_owned(),
            None,
        ),
        _ => return Err(preview_failed(format!("{label} 的标记类型无效"))),
    };
    let mut requested = vec![sprite_name.as_str(), fallback_name.as_str()];
    if let Some(shadow_name) = shadow_name.as_deref() {
        requested.push(shadow_name);
    }
    let (texture_path, sprites) = read_atlas(root, "selbattle_hd.xml", &requested, label)?;
    let texture = load_source_image(root, &texture_path, label)?;
    let sprite = sprites
        .get(&sprite_name)
        .or_else(|| sprites.get(&fallback_name))
        .ok_or_else(|| preview_unavailable(format!("{label} 的原版标记精灵不存在")))?;
    let mut canvas = RgbaImage::new(
        BATTLE_PANEL_MARKER_CANVAS_SIZE,
        BATTLE_PANEL_MARKER_CANVAS_SIZE,
    );
    if let Some(shadow) = shadow_name.as_deref().and_then(|name| sprites.get(name)) {
        overlay_anchored_sprite(&texture, &mut canvas, *shadow, label)?;
    }
    overlay_anchored_sprite(&texture, &mut canvas, *sprite, label)?;
    encode_exact_preview(&canvas, label)
}

fn overlay_anchored_sprite(
    texture: &RgbaImage,
    target: &mut RgbaImage,
    sprite: SpriteRect,
    label: &str,
) -> Result<(), CommandError> {
    let image = crop_sprite(texture, sprite, label)?;
    overlay(
        target,
        &image,
        BATTLE_PANEL_MARKER_ANCHOR - i64::from(sprite.reference_x),
        BATTLE_PANEL_MARKER_ANCHOR - i64::from(sprite.reference_y),
    );
    Ok(())
}

fn read_atlas(
    root: &Path,
    xml_path: &str,
    requested_sprites: &[&str],
    label: &str,
) -> Result<(String, BTreeMap<String, SpriteRect>), CommandError> {
    let bytes = read_source_file(root, xml_path, MAX_SOURCE_XML_BYTES, label)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut texture_path = None;
    let mut sprites = BTreeMap::new();
    let mut event_count = 0usize;
    loop {
        event_count = event_count.saturating_add(1);
        if event_count > MAX_ATLAS_EVENTS {
            return Err(preview_failed(format!("{label} 的图集 XML 事件过多")));
        }
        match reader.read_event() {
            Ok(Event::Start(event) | Event::Empty(event)) if event.name().as_ref() == b"Texture" => {
                let attributes = attributes(&reader, &event, label)?;
                let value = attributes
                    .get("name")
                    .ok_or_else(|| preview_failed(format!("{label} 的 Texture 缺少 name")))?;
                validate_source_relative_path(value, label)?;
                if texture_path.replace(value.clone()).is_some() {
                    return Err(preview_failed(format!("{label} 含重复 Texture")));
                }
            }
            Ok(Event::Start(event) | Event::Empty(event)) if event.name().as_ref() == b"Image" => {
                let attributes = attributes(&reader, &event, label)?;
                let Some(name) = attributes.get("name") else {
                    continue;
                };
                if !requested_sprites.contains(&name.as_str()) {
                    continue;
                }
                let rect = SpriteRect {
                    x: required_u32(&attributes, "x", label)?,
                    y: required_u32(&attributes, "y", label)?,
                    width: required_u32(&attributes, "w", label)?,
                    height: required_u32(&attributes, "h", label)?,
                    reference_x: optional_i32(&attributes, "refx", label)?,
                    reference_y: optional_i32(&attributes, "refy", label)?,
                };
                if sprites.insert(name.clone(), rect).is_some() {
                    return Err(preview_failed(format!("{label} 的精灵 {name} 重复")));
                }
            }
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(preview_failed(format!("{label} 禁止 DTD 和实体引用")));
            }
            Ok(Event::CData(_) | Event::PI(_)) => {
                return Err(preview_failed(format!("{label} 禁止 CDATA 和处理指令")));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(preview_failed(format!("无法解析 {label}：{error}"))),
        }
    }
    let texture_path = texture_path
        .ok_or_else(|| preview_failed(format!("{label} 缺少 Texture 声明")))?;
    Ok((texture_path, sprites))
}

fn attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    label: &str,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut values = BTreeMap::new();
    for attribute in element.attributes() {
        let attribute = attribute
            .map_err(|error| preview_failed(format!("{label} 的 XML 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| preview_failed(format!("{label} 的 XML 属性名不是 UTF-8")))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| preview_failed(format!("{label} 的属性 {key} 无法解码：{error}")))?
            .into_owned();
        if values.insert(key.clone(), value).is_some() {
            return Err(preview_failed(format!("{label} 的属性 {key} 重复")));
        }
    }
    Ok(values)
}

fn required_u32(
    attributes: &BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<u32, CommandError> {
    attributes
        .get(key)
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| preview_failed(format!("{label} 的 {key} 不是合法非负整数")))
}

fn optional_i32(
    attributes: &BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<i32, CommandError> {
    attributes.get(key).map_or(Ok(0), |value| {
        value
            .parse::<i32>()
            .map_err(|_| preview_failed(format!("{label} 的 {key} 不是合法整数")))
    })
}

fn crop_sprite(
    texture: &RgbaImage,
    region: SpriteRect,
    label: &str,
) -> Result<RgbaImage, CommandError> {
    let right = region
        .x
        .checked_add(region.width)
        .ok_or_else(|| preview_failed(format!("{label} 的精灵横向区域溢出")))?;
    let bottom = region
        .y
        .checked_add(region.height)
        .ok_or_else(|| preview_failed(format!("{label} 的精灵纵向区域溢出")))?;
    if right > texture.width() || bottom > texture.height() {
        return Err(preview_failed(format!("{label} 的精灵越出原始纹理")));
    }
    
    if region.width == 0 || region.height == 0 {
        return Ok(RgbaImage::new(1, 1));
    }
    Ok(image::imageops::crop_imm(
        texture,
        region.x,
        region.y,
        region.width,
        region.height,
    )
    .to_image())
}

fn load_source_image(
    root: &Path,
    relative_path: &str,
    label: &str,
) -> Result<RgbaImage, CommandError> {
    let bytes = read_source_file(root, relative_path, MAX_SOURCE_IMAGE_BYTES, label)?;
    let format = image::guess_format(&bytes)
        .map_err(|error| preview_failed(format!("无法识别 {label} 的图片格式：{error}")))?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) {
        return Err(preview_failed(format!("{label} 不是 PNG、JPEG 或 WebP 图片")));
    }
    let reader = ImageReader::new(Cursor::new(bytes.as_slice()))
        .with_guessed_format()
        .map_err(|error| preview_failed(format!("无法识别 {label} 的图片头：{error}")))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| preview_failed(format!("无法读取 {label} 的图片尺寸：{error}")))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| preview_failed(format!("{label} 的像素数量溢出")))?;
    if width == 0
        || height == 0
        || width > MAX_SOURCE_DIMENSION
        || height > MAX_SOURCE_DIMENSION
        || pixels > MAX_SOURCE_PIXELS
    {
        return Err(preview_failed(format!("{label} 的尺寸或像素数量超过安全上限")));
    }
    image::load_from_memory_with_format(&bytes, format)
        .map(|image| image.to_rgba8())
        .map_err(|error| preview_failed(format!("无法完整解码 {label}：{error}")))
}

pub(crate) fn read_source_file(
    root: &Path,
    relative_path: &str,
    maximum_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    validate_source_relative_path(relative_path, label)?;
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| preview_failed(format!("无法规范化 {label} 的素材根目录：{error}")))?;
    let candidate = canonical_root.join(relative_path);
    let metadata = fs::symlink_metadata(&candidate)
        .map_err(|_| preview_unavailable(format!("{label} 的原游戏素材不存在")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(preview_failed(format!("{label} 的原游戏素材不是普通文件")));
    }
    if metadata.len() == 0 || metadata.len() > maximum_bytes {
        return Err(preview_failed(format!("{label} 的原游戏素材越出文件大小预算")));
    }
    let canonical = fs::canonicalize(&candidate)
        .map_err(|error| preview_failed(format!("无法规范化 {label} 的原游戏素材：{error}")))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(preview_failed(format!("{label} 的原游戏素材越出工程素材目录")));
    }
    let bytes = fs::read(&canonical)
        .map_err(|error| preview_failed(format!("无法读取 {label} 的原游戏素材：{error}")))?;
    if bytes.len() as u64 != metadata.len() {
        return Err(preview_failed(format!("{label} 的原游戏素材在读取期间发生变化")));
    }
    Ok(bytes)
}

fn validate_source_relative_path(relative_path: &str, label: &str) -> Result<PathBuf, CommandError> {
    let path = Path::new(relative_path);
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(preview_failed(format!("{label} 的原游戏素材路径不安全")));
    }
    Ok(path.to_path_buf())
}

fn preview_failed(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_FAILED", message, false)
}

fn preview_unavailable(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_UNAVAILABLE", message, false).field("selector")
}

#[cfg(test)]
mod legacy_hidden_sprite_tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn hidden_sprites_render_empty_but_bounds_duplicates_and_frozen_integrity_remain_checked() {
        let root = tempfile::tempdir().unwrap();
        RgbaImage::from_pixel(2, 2, image::Rgba([12, 34, 56, 255]))
            .save(root.path().join("atlas.png")).unwrap();
        let atlas = r#"<Texture name="atlas.png"/><Images><Image name="hidden.png" x="1" y="1" w="0" h="0"/><Image name="visible.png" x="0" y="0" w="1" h="1"/></Images>"#;
        fs::write(root.path().join("atlas.xml"), atlas).unwrap();
        let hidden = render_source_atlas_sprite_preview(root.path(), "atlas.xml", "hidden.png", "legacy").unwrap();
        let decoded = image::load_from_memory(&hidden).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (1, 1));
        assert_eq!(decoded.get_pixel(0, 0).0[3], 0);
        let visible = render_source_atlas_sprite_preview(root.path(), "atlas.xml", "visible.png", "legacy").unwrap();
        assert_eq!(image::load_from_memory(&visible).unwrap().to_rgba8().get_pixel(0, 0).0, [12, 34, 56, 255]);
        fs::write(root.path().join("atlas.xml"), atlas.replace("x=\"1\"", "x=\"3\"")).unwrap();
        assert!(render_source_atlas_sprite_preview(root.path(), "atlas.xml", "hidden.png", "legacy").is_err());
        fs::write(root.path().join("atlas.xml"), atlas.replace("visible.png", "hidden.png")).unwrap();
        assert!(render_source_atlas_sprite_preview(root.path(), "atlas.xml", "hidden.png", "legacy").is_err());
        let bytes = fs::read(root.path().join("atlas.png")).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let source = || crate::managed_image_preview::FrozenImagePreviewSource {
            root: root.path(), relative_path: "atlas.png", expected_byte_length: bytes.len() as u64,
            expected_sha256: &digest, expected_width: 2, expected_height: 2,
            maximum_input_bytes: 1024, label: "legacy",
        };
        let region = || crate::managed_image_preview::FrozenImagePreviewRegion { x: 1, y: 1, width: 0, height: 0 };
        assert_eq!(crate::managed_image_preview::render_frozen_image_region_preview(source(), region()).unwrap_err().code,
            "MANAGED_RESOURCE_PREVIEW_UNAVAILABLE");
        fs::write(root.path().join("atlas.png"), b"corrupt").unwrap();
        assert_eq!(crate::managed_image_preview::render_frozen_image_region_preview(source(), region()).unwrap_err().code,
            "WORKING_COPY_VERIFICATION_FAILED");
    }
}
