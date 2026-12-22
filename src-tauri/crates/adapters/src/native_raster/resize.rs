use super::*;

pub(super) fn encode(
    root: &Path,
    descriptor: &NativePackageMapManifestV3,
    before: &CanonicalMap,
    after: &CanonicalMap,
) -> Result<NativeRasterStateFiles, CommandError> {
    let pages = load_atlas_pages(root, descriptor, before)?;
    let mut sprites = AreaSpriteSource::new(root, &pages, before)?;
    let reference_aware = reference_layout::required(&pages, before)?;
    let mut layouts = BTreeMap::new();
    let columns = after.width.div_ceil(1_000);
    let mut zones = BTreeMap::<u32, Vec<NativeAtlasPackItem>>::new();
    for area in after.areas.values() {
        let bounds = integer_bounds(after, area)?;
        let layout = if reference_aware {
            reference_layout::resize_layout(sprites.placement(area.id)?, before, after)?
        } else {
            let layout = sprite_layout(bounds);
            AtlasPlacement {
                area_id: area.id, name_width: 4, include_reference: true, ref_x: 0, ref_y: 0,
                include_render_scale: layout.render_scale_units > RENDER_SCALE_UNITS,
                render_scale_units: layout.render_scale_units,
                x: 0, y: 0, width: layout.width, height: layout.height,
            }
        };
        layouts.insert(area.id, layout);
        let zone = (bounds.y / 1_000) * columns + bounds.x / 1_000 + 1;
        zones.entry(zone).or_default().push(NativeAtlasPackItem {
            key: area.id,
            width: layout.width,
            height: layout.height,
        });
    }
    let mut files = Vec::new();
    let mut encoded_bytes = 0usize;
    let maximum_zone = columns.checked_mul(after.height.div_ceil(1_000))
        .ok_or_else(|| limit("目标地图 zone 数量溢出"))?;
    let (packed_pages, _, _) = crate::native_atlas_packing::pack_native_atlas_zones(&zones, maximum_zone)
        .map_err(|error| CommandError::new("MAP_RESIZE_ATLAS_CAPACITY",
            format!("目标地图的全部图集容量不足：{}", error.message), false))?;
    for ((zone, page), packed) in packed_pages {
            let placements = packed
                .iter()
                .map(|item| {
                    let layout = layouts[&item.key];
                    Ok(AtlasPlacement {
                        x: item.x,
                        y: item.y,
                        width: item.width,
                        height: item.height,
                        ..layout
                    })
                })
                .collect::<Result<Vec<_>, CommandError>>()?;
            if placements.is_empty() {
                continue;
            }
            if files.len() / 2 >= MAX_ATLAS_PAGES {
                return Err(limit("目标地图图集超过 512 页"));
            }
            let mut texture = RgbaImage::new(ATLAS_SIZE, ATLAS_SIZE);
            for placement in &placements {
                let source_placement = sprites.placement(placement.area_id)?;
                let source = sprites.get(placement.area_id)?;
                let sprite = if reference_aware {
                    reference_layout::resize_sprite(&*source, source_placement, before, after, placement)?
                } else {
                    scale_sprite(&*source, before, after, placement)?
                };
                image::imageops::replace(
                    &mut texture,
                    &sprite,
                    i64::from(placement.x),
                    i64::from(placement.y),
                );
            }
            let stem = format!("m{}_zone{zone}_{page}", after.map_id);
            let webp = encode_runtime_webp(&texture)?;
            encoded_bytes += webp.len();
            if encoded_bytes > 256 * 1024 * 1024 {
                return Err(limit("目标地图编码图集超过 256 MiB，请减小实际尺寸"));
            }
            files.push(NativeRasterAtlasStateFile {
                relative_path: format!("{stem}.xml"),
                bytes: encode_atlas_xml(
                    &format!("{stem}.webp"),
                    AtlasDialect::TextureImages,
                    None,
                    &placements,
                ),
            });
            files.push(NativeRasterAtlasStateFile {
                relative_path: format!("{stem}.webp"),
                bytes: webp,
            });
    }
    let area = after
        .areas
        .values()
        .next()
        .ok_or_else(|| invalid("地图没有地块"))?;
    Ok(NativeRasterStateFiles {
        area: encode_native_area_state(after, area)?.preserve_source_tax(root)?,
        mark_relative_path: format!("areamark{}.raw", after.map_id),
        mark_bytes: encode_area_mark(after)?,
        atlas_files: files,
    })
}

fn scale_sprite(
    source: &impl GenericImageView<Pixel = image::Rgba<u8>>,
    before: &CanonicalMap,
    after: &CanonicalMap,
    placement: &AtlasPlacement,
) -> Result<RgbaImage, CommandError> {
    let old = integer_bounds(before, &before.areas[&placement.area_id])?;
    let new = integer_bounds(after, &after.areas[&placement.area_id])?;
    let mut output = RgbaImage::new(placement.width, placement.height);
    for y in 0..placement.height {
        let wy = f64::from(new.y)
            + (f64::from(y) + 0.5) * f64::from(new.height) / f64::from(placement.height);
        let sy = (wy * f64::from(before.height) / f64::from(after.height) - f64::from(old.y))
            * f64::from(source.height())
            / f64::from(old.height)
            - 0.5;
        for x in 0..placement.width {
            let wx = f64::from(new.x)
                + (f64::from(x) + 0.5) * f64::from(new.width) / f64::from(placement.width);
            let mut local_x =
                wx * f64::from(before.width) / f64::from(after.width) - f64::from(old.x);
            if old.wraps_x {
                local_x = local_x.rem_euclid(f64::from(before.width));
            }
            let sx = local_x * f64::from(source.width()) / f64::from(old.width) - 0.5;
            output.put_pixel(x, y, sample_rgba(source, sx, sy));
        }
    }
    if output.pixels().all(|pixel| pixel[3] == 0) {
        return Err(invalid(format!(
            "缩小会使地块 {} 的可见遮罩消失",
            placement.area_id
        )));
    }
    Ok(output)
}

pub(super) fn sample_rgba(image: &impl GenericImageView<Pixel = image::Rgba<u8>>, x: f64, y: f64) -> image::Rgba<u8> {
    let left = x.floor() as i64;
    let top = y.floor() as i64;
    let fx = x - left as f64;
    let fy = y - top as f64;
    let mut channels = [0.0; 4];
    for (dx, dy, weight) in [
        (0, 0, (1.0 - fx) * (1.0 - fy)),
        (1, 0, fx * (1.0 - fy)),
        (0, 1, (1.0 - fx) * fy),
        (1, 1, fx * fy),
    ] {
        let (sx, sy) = (left + dx, top + dy);
        if sx < 0 || sy < 0 || sx >= i64::from(image.width()) || sy >= i64::from(image.height()) {
            continue;
        }
        let pixel = image.get_pixel(sx as u32, sy as u32);
        let alpha = f64::from(pixel[3]) * weight;
        channels[3] += alpha;
        for c in 0..3 {
            channels[c] += f64::from(pixel[c]) * alpha;
        }
    }
    if channels[3] > 0.0 {
        for c in 0..3 {
            channels[c] /= channels[3];
        }
    }
    image::Rgba(channels.map(|value| value.round().clamp(0.0, 255.0) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_pixels_do_not_add_dark_resize_fringe() {
        let mut image = RgbaImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgba([255, 80, 40, 255]));
        assert_eq!(
            sample_rgba(&image, 0.5, 0.0),
            image::Rgba([255, 80, 40, 128])
        );
    }

    #[test]
    fn integer_pixel_sample_preserves_original_rgba() {
        let image = RgbaImage::from_pixel(2, 2, image::Rgba([35, 80, 130, 190]));
        assert_eq!(
            sample_rgba(&image, 1.0, 1.0),
            image::Rgba([35, 80, 130, 190])
        );
        assert_eq!(sample_rgba(&image, 3.0, 3.0), image::Rgba([0, 0, 0, 0]));
    }
}
