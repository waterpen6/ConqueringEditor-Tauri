
use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};

use domain::CommandError;
use image::RgbaImage;

use super::super::{
    geometry::SourceGeometry,
    inventory::PreparedSource,
    support::{invalid, limit, read_i32_le, MAX_IMAGE_DIMENSION, MAX_IMAGE_PIXELS},
};
use super::{
    encode_sprite_zones, trim_transparent_atlas_sprite, LegacyAtlasPlacement, LegacyAtlasSprite,
    RepackedLegacyZoneVisuals,
};
use crate::native_package::MAX_ARCHIVE_BYTES;

pub(super) fn rebuild_grid_visuals(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    geometry: &SourceGeometry,
) -> Result<RepackedLegacyZoneVisuals, CommandError> {
    let area_ids = (0..geometry.area_count)
        .filter(|id| !geometry.unmapped_area_ids.contains(id))
        .collect();
    let sprites = rebuild_grid_sprites(destination, map_id, geometry, &area_ids)?;
    let mut repacked = encode_sprite_zones(
        prepared,
        map_id,
        geometry.width.div_ceil(1_000) * geometry.height.div_ceil(1_000),
        BTreeMap::from([(1, sprites)]),
        0,
        0,
    )?;
    for migration in &mut repacked.migrations {
        migration.operation = "rebuild-area-visuals-from-verified-grid".into();
    }
    Ok(repacked)
}

pub(super) fn rebuild_grid_sprites(
    destination: &Path,
    map_id: u32,
    geometry: &SourceGeometry,
    area_ids: &BTreeSet<u32>,
) -> Result<Vec<LegacyAtlasSprite>, CommandError> {
    let name = format!("areamark{map_id}.raw");
    let mark = fs::read(destination.join(&name))
        .map_err(|error| invalid(format!("无法读取地块标记 {name}：{error}")))?;
    let grid = u32::from(geometry.grid_size);
    let columns = geometry.width / grid;
    let rows = geometry.height / grid;
    if mark.len() as u64 != 8 + u64::from(columns) * u64::from(rows) * 2
        || read_i32_le(&mark, 0) != Some(columns as i32)
        || read_i32_le(&mark, 4) != Some(rows as i32)
    {
        return Err(invalid("重建遮罩时 areamark 尺寸与已验证几何不一致"));
    }
    let mut sprites = Vec::new();
    let mut retained_bytes = 0u64;
    for area_id in 0..geometry.area_count {
        if !area_ids.contains(&area_id) || geometry.unmapped_area_ids.contains(&area_id) {
            continue;
        }
        let offset = 4 + area_id as usize * 44;
        let left = read_i32_le(&geometry.normalized_area, offset)
            .ok_or_else(|| invalid("重建遮罩时 area 横向坐标缺失"))?;
        let top = read_i32_le(&geometry.normalized_area, offset + 4)
            .ok_or_else(|| invalid("重建遮罩时 area 纵向坐标缺失"))?;
        let (width, height) = geometry.area_sizes[area_id as usize];
        if width == 0
            || height == 0
            || width > MAX_IMAGE_DIMENSION
            || height > MAX_IMAGE_DIMENSION
            || u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS
        {
            return Err(limit("重建地块遮罩尺寸超过安全上限"));
        }
        retained_bytes += u64::from(width) * u64::from(height) * 4;
        if retained_bytes > MAX_ARCHIVE_BYTES {
            return Err(limit("重建地块遮罩解码像素超过 2 GiB"));
        }
        let mut pixels = RgbaImage::new(width, height);
        let mut visible = false;
        for y in 0..height {
            let world_y = i64::from(top) + i64::from(y);
            if !(0..i64::from(geometry.height)).contains(&world_y) {
                continue;
            }
            let row = world_y as u32 / grid;
            for x in 0..width {
                let mut world_x = i64::from(left) + i64::from(x);
                if geometry.wrap_x == Some(true) {
                    world_x = world_x.rem_euclid(i64::from(geometry.width));
                }
                if !(0..i64::from(geometry.width)).contains(&world_x) {
                    continue;
                }
                let column = world_x as u32 / grid;
                let cell = 8 + (row as usize * columns as usize + column as usize) * 2;
                let id = i16::from_le_bytes([mark[cell], mark[cell + 1]]);
                if i32::from(id) == area_id as i32 {
                    pixels.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
                    visible = true;
                }
            }
        }
        if !visible {
            return Err(invalid(format!(
                "地块 {area_id} 的边界与 areamark 没有可重建的交集"
            )));
        }
        let (pixels, trim_left, trim_top) = trim_transparent_atlas_sprite(pixels);
        sprites.push(LegacyAtlasSprite {
            placement: LegacyAtlasPlacement {
                area_id,
                x: 0,
                y: 0,
                width: pixels.width(),
                height: pixels.height(),
                ref_x: -(trim_left as i32),
                ref_y: -(trim_top as i32),
                render_scale_units: domain::MAP_VISUAL_SCALE_UNITS,
            },
            pixels,
            source_xml: name.clone(),
            source_texture: name.clone(),
        });
    }
    Ok(sprites)
}
