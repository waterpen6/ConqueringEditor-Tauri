use super::*;



fn scale(placement: AtlasPlacement) -> f64 {
    placement.render_scale_units as f64 / RENDER_SCALE_UNITS as f64
}

fn rectangle(placement: AtlasPlacement, bounds: IntegerBounds) -> [f64; 4] {
    let factor = scale(placement);
    let left = f64::from(bounds.x) - f64::from(placement.ref_x) * factor;
    let top = f64::from(bounds.y) - f64::from(placement.ref_y) * factor;
    [left, top, left + f64::from(placement.width) * factor,
        top + f64::from(placement.height) * factor]
}

pub(super) fn validate_source(placement: &AtlasPlacement, bounds: IntegerBounds) -> Result<(), CommandError> {
    let [left, top, right, bottom] = rectangle(*placement, bounds);
    if right <= f64::from(bounds.x) || bottom <= f64::from(bounds.y)
        || left >= f64::from(bounds.x) + f64::from(bounds.width)
        || top >= f64::from(bounds.y) + f64::from(bounds.height)
    {
        return Err(invalid(format!("地块 {} 的图集参考点使原图完全脱离地块边界", placement.area_id)));
    }
    Ok(())
}

pub(super) fn required(pages: &BTreeMap<AtlasPageKey, AtlasPage>, map: &CanonicalMap) -> Result<bool, CommandError> {
    for placement in pages.values().flat_map(|page| &page.placements) {
        let layout = sprite_layout(integer_bounds(map, &map.areas[&placement.area_id])?);
        if placement.ref_x != 0 || placement.ref_y != 0
            || placement.width != layout.width || placement.height != layout.height
            || placement.render_scale_units != layout.render_scale_units
            || placement.include_render_scale != (layout.render_scale_units > RENDER_SCALE_UNITS)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn fit(mut placement: AtlasPlacement, anchor: IntegerBounds, rect: [f64; 4]) -> Result<AtlasPlacement, CommandError> {
    let [left, top, right, bottom] = rect;
    if rect.iter().any(|value| !value.is_finite()) || right <= left || bottom <= top {
        return Err(invalid("地块原图显示范围无效"));
    }
    let initial = ((right-left).max(bottom-top) / f64::from(MAX_SPRITE_EDGE)).ceil().max(1.0);
    if initial > 64.0 { return Err(limit("地块原图显示范围超出 64 倍图集缩放预算")); }
    for factor in initial as u32..=64 {
        let scale = f64::from(factor);
        let rx = ((f64::from(anchor.x)-left)/scale).ceil();
        let ry = ((f64::from(anchor.y)-top)/scale).ceil();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&rx)
            || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&ry) {
            return Err(limit("地块原图参考点超出 i32"));
        }
        let width = ((right-f64::from(anchor.x))/scale+rx).ceil();
        let height = ((bottom-f64::from(anchor.y))/scale+ry).ceil();
        if width > f64::from(MAX_SPRITE_EDGE) || height > f64::from(MAX_SPRITE_EDGE) { continue; }
        placement.ref_x = rx as i32;
        placement.ref_y = ry as i32;
        placement.width = width.max(1.0) as u32;
        placement.height = height.max(1.0) as u32;
        placement.render_scale_units = u64::from(factor) * RENDER_SCALE_UNITS;
        placement.include_reference = true;
        placement.include_render_scale = factor > 1;
        return Ok(placement);
    }
    Err(limit("地块原图无法在图集单页预算内保留完整显示范围"))
}

pub(super) fn pack_page(page: &AtlasPage, before: &CanonicalMap, after: &CanonicalMap,
    affected: &BTreeSet<u32>) -> Result<Vec<AtlasPlacement>, CommandError> {
    let mut layouts = BTreeMap::new();
    for source in &page.placements {
        let layout = if affected.contains(&source.area_id)
            && (before.areas[&source.area_id].bounds != after.areas[&source.area_id].bounds
                || before.area_ids != after.area_ids) {
            let old = integer_bounds(before, &before.areas[&source.area_id])?;
            let new = integer_bounds(after, &after.areas[&source.area_id])?;
            let rect = rectangle(*source, old);
            fit(*source, new, [rect[0].min(f64::from(new.x)), rect[1].min(f64::from(new.y)),
                rect[2].max(f64::from(new.x)+f64::from(new.width)),
                rect[3].max(f64::from(new.y)+f64::from(new.height))])?
        } else { *source };
        layouts.insert(source.area_id, layout);
    }
    
    
    if page.placements.iter().all(|p| layouts[&p.area_id].width == p.width
        && layouts[&p.area_id].height == p.height) {
        return Ok(page.placements.iter().map(|p| AtlasPlacement {
            x:p.x, y:p.y, ..layouts[&p.area_id]
        }).collect());
    }
    let items: Vec<_> = layouts.values().map(|p| NativeAtlasPackItem {
        key: p.area_id, width: p.width, height: p.height,
    }).collect();
    let packed = pack_native_atlas_pages(&items, 1, NATIVE_ATLAS_PADDING).map_err(|error|
        CommandError::new("NATIVE_RASTER_ATLAS_CAPACITY_EXCEEDED",
            format!("图集 zone {} page {} 无法容纳编辑后的完整原图：{}", page.key.zone, page.key.page, error.message), false))?;
    Ok(packed.into_iter().map(|p| AtlasPlacement { x:p.x, y:p.y, ..layouts[&p.key] }).collect())
}

fn owner(map: &CanonicalMap, mut x: f64, y: f64) -> Option<u32> {
    if map.wrap_x == Some(true) { x = x.rem_euclid(f64::from(map.width)); }
    if x < 0.0 || y < 0.0 || x >= f64::from(map.width) || y >= f64::from(map.height) { return None; }
    let grid = u32::from(map.grid_size);
    let index = (y as u32/grid)*(map.width/grid)+(x as u32/grid);
    map.area_ids.get(index as usize).copied().and_then(|id| u32::try_from(id).ok())
}

fn coordinates(source: AtlasPlacement, bounds: IntegerBounds, x: f64, y: f64,
    map: &CanonicalMap) -> (f64, f64) {
    let factor = scale(source);
    let mut local_x = x-f64::from(bounds.x);
    if map.wrap_x == Some(true) {
        let center = (f64::from(source.width)/2.0-f64::from(source.ref_x))*factor;
        local_x -= ((local_x-center)/f64::from(map.width)).round()*f64::from(map.width);
    }
    (local_x/factor+f64::from(source.ref_x)-0.5,
        (y-f64::from(bounds.y))/factor+f64::from(source.ref_y)-0.5)
}

fn sample(sprites: &mut AreaSpriteSource<'_>, map: &CanonicalMap, id: u32,
    x: f64, y: f64) -> Result<image::Rgba<u8>, CommandError> {
    let source = sprites.placement(id)?;
    let (sx, sy) = coordinates(source, integer_bounds(map, &map.areas[&id])?, x, y, map);
    let (sx, sy) = (sx.round(), sy.round());
    if sx < 0.0 || sy < 0.0 || sx >= f64::from(source.width) || sy >= f64::from(source.height) {
        return Ok(image::Rgba([0,0,0,0]));
    }
    Ok(sprites.get(id)?.get_pixel(sx as u32, sy as u32))
}

pub(super) fn rebuild(sprites: &mut AreaSpriteSource<'_>, before: &CanonicalMap,
    after: &CanonicalMap, placement: &AtlasPlacement) -> Result<RgbaImage, CommandError> {
    let bounds = integer_bounds(after, &after.areas[&placement.area_id])?;
    let mut target = RgbaImage::new(placement.width, placement.height);
    for y in 0..placement.height {
        let wy = f64::from(bounds.y)+(f64::from(y)-f64::from(placement.ref_y)+0.5)*scale(*placement);
        for x in 0..placement.width {
            let wx = f64::from(bounds.x)+(f64::from(x)-f64::from(placement.ref_x)+0.5)*scale(*placement);
            let previous = owner(before, wx, wy);
            let next = owner(after, wx, wy);
            let original = sample(sprites, before, placement.area_id, wx, wy)?;
            
            
            if previous == next && original[3] != 0 {
                target.put_pixel(x, y, original);
            } else if next == Some(placement.area_id) {
                let donor = previous.ok_or_else(|| CommandError::new("NATIVE_RASTER_SOURCE_PIXELS_MISSING",
                    "新增区域来自原图空单元，缺少可继承原图像素", false))?;
                target.put_pixel(x, y, sample(sprites, before, donor, wx, wy)?);
            }
        }
    }
    if target.pixels().all(|pixel| pixel[3] == 0)
        && sprites.get(placement.area_id)?.pixels().any(|(_,_,pixel)| pixel[3] != 0) {
        return Err(invalid(format!("地块 {} 的重建图集为空", placement.area_id)));
    }
    Ok(target)
}

pub(super) fn resize_layout(source: AtlasPlacement, before: &CanonicalMap,
    after: &CanonicalMap) -> Result<AtlasPlacement, CommandError> {
    let old = integer_bounds(before, &before.areas[&source.area_id])?;
    let new = integer_bounds(after, &after.areas[&source.area_id])?;
    let rect = rectangle(source, old);
    let sx = f64::from(after.width)/f64::from(before.width);
    let sy = f64::from(after.height)/f64::from(before.height);
    fit(source, new, [rect[0]*sx, rect[1]*sy, rect[2]*sx, rect[3]*sy])
}

pub(super) fn resize_sprite(image: &impl GenericImageView<Pixel=image::Rgba<u8>>, source: AtlasPlacement,
    before: &CanonicalMap, after: &CanonicalMap, placement: &AtlasPlacement) -> Result<RgbaImage, CommandError> {
    let old = integer_bounds(before, &before.areas[&placement.area_id])?;
    let new = integer_bounds(after, &after.areas[&placement.area_id])?;
    let mut target = RgbaImage::new(placement.width, placement.height);
    for y in 0..placement.height {
        let wy = (f64::from(new.y)+(f64::from(y)-f64::from(placement.ref_y)+0.5)*scale(*placement))
            *f64::from(before.height)/f64::from(after.height);
        for x in 0..placement.width {
            let wx = (f64::from(new.x)+(f64::from(x)-f64::from(placement.ref_x)+0.5)*scale(*placement))
                *f64::from(before.width)/f64::from(after.width);
            let (sx, sy) = coordinates(source, old, wx, wy, before);
            target.put_pixel(x, y, resize::sample_rgba(image, sx, sy));
        }
    }
    if target.pixels().all(|pixel| pixel[3] == 0)
        && image.pixels().any(|(_,_,pixel)| pixel[3] != 0) {
        return Err(invalid(format!("缩小会使地块 {} 的可见遮罩消失", placement.area_id)));
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_placement(ref_x: i32, ref_y: i32, width: u32, height: u32) -> AtlasPlacement {
        AtlasPlacement { area_id:0, name_width:4, include_reference:true, ref_x, ref_y,
            include_render_scale:false, render_scale_units:RENDER_SCALE_UNITS,
            x:1, y:1, width, height }
    }

    #[test]
    fn cropped_reference_xml_roundtrip_keeps_native_draw_position() {
        let source = image_placement(-4, -5, 102, 62);
        let xml = encode_atlas_xml("m1_zone1_1.webp", AtlasDialect::TextureImages, None, &[source]);
        let parsed = parse_atlas_xml(std::str::from_utf8(&xml).unwrap(), "m1_zone1_1.webp", 1).unwrap();
        assert_eq!(parsed.placements, vec![source]);
        let bounds = IntegerBounds { x:23, y:2320, width:113, height:79, wraps_x:false };
        validate_source(&source, bounds).unwrap();
        assert_eq!(rectangle(source, bounds), [27.0,2325.0,129.0,2387.0]);
    }

    #[test]
    fn visual_extent_outside_hit_bounds_is_retained() {
        let source = image_placement(0,0,192,155);
        let bounds = IntegerBounds { x:5828, y:501, width:192, height:145, wraps_x:false };
        validate_source(&source,bounds).unwrap();
        let fitted = fit(source,bounds,rectangle(source,bounds)).unwrap();
        assert_eq!(fitted.height,155);
        assert_eq!(rectangle(fitted,bounds),rectangle(source,bounds));
        assert!(validate_source(&image_placement(i32::MAX,0,192,155),bounds).is_err());
    }
}
