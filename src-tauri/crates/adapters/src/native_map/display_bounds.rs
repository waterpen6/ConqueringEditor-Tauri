use super::*;


pub(super) fn inspect(
    root: &Path,
    map: &NativeMapVisualMetadata,
    tiles: &[MapVisualBackgroundTile],
) -> Result<Option<[u32; 4]>, CommandError> {
    if tiles.is_empty() || map.area_count == 0 { return Ok(None); }
    let path = root.join(format!("area{}.bin", map.map_id));
    let areas = fs::read(&path).map_err(|error| read_error(&path, error))?;
    if areas.len() != 4 + map.area_count as usize * AREA_RECORD_SIZE
        || read_i32(&areas, 0) != Some(map.area_count as i32) {
        return Err(invalid("显示范围的地块证据与地图不一致"));
    }
    let mut occupied_right = 0i64;
    for area in areas[4..].chunks_exact(AREA_RECORD_SIZE) {
        let x = i64::from(read_i32(area, 0).unwrap());
        let width = i64::from(read_i32(area, 8).unwrap());
        occupied_right = occupied_right.max(x + width);
        for offset in [16, 24, 32] {
            occupied_right = occupied_right.max(i64::from(read_i32(area, offset).unwrap()));
        }
    }
    let minimum_right = (occupied_right + 16).clamp(0, i64::from(map.width)) as u32;
    if map.width.saturating_sub(minimum_right) < MAP_TILE_SIZE { return Ok(None); }

    let mut color = None;
    let mut right = map.width;
    let columns = map.width.div_ceil(MAP_TILE_SIZE);
    for column in (minimum_right / MAP_TILE_SIZE..columns).rev() {
        let x = column * MAP_TILE_SIZE;
        let mut column_right = x.max(minimum_right);
        for tile in tiles.iter().filter(|tile| tile.x == x) {
            let bytes = read_native_map_visual_asset(root, map, &tile.asset_key)?;
            let image = image::load_from_memory(&bytes)
                .map_err(|error| invalid(format!("无法读取背景空白边界 {}：{error}", tile.asset_key)))?
                .to_rgba8();
            let density = crate::background_texture::density(&tile.asset_key);
            let width = tile.width * density;
            let height = tile.height * density;
            if tile.texture_x + width > image.width() || tile.texture_y + height > image.height() {
                return Err(invalid("背景空白边界超出已解码纹理"));
            }
            let sample = *image.get_pixel(tile.texture_x + width - 1, tile.texture_y);
            let padding = *color.get_or_insert(sample);
            
            if padding.0[3] != 255 || padding.0[0] != padding.0[1] || padding.0[1] != padding.0[2] {
                return Ok(None);
            }
            let mut last_content = 0;
            for row in tile.texture_y..tile.texture_y + height {
                for px in (0..width).rev() {
                    if *image.get_pixel(tile.texture_x + px, row) != padding {
                        last_content = last_content.max(px + 1);
                        break;
                    }
                }
            }
            column_right = column_right.max(x + last_content.div_ceil(density));
            if column_right >= right { return Ok((right < map.width).then_some([0, 0, right, map.height])); }
        }
        right = column_right;
        if right > x { break; }
    }
    
    right = right.saturating_add(8).min(map.width);
    Ok((map.width.saturating_sub(right) >= MAP_TILE_SIZE).then_some([0, 0, right, map.height]))
}
