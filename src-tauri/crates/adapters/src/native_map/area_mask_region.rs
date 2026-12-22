use super::*;
use domain::MapVisualAreaMaskRegion;
use std::ops::Range;

const MAX_REGION_BYTES: u64 = 16 * 1024 * 1024;

pub fn render_native_map_visual_area_mask_region(
    root: &Path,
    map: &NativeMapVisualGeometry,
    region: &MapVisualAreaMaskRegion,
) -> Result<Vec<u8>, CommandError> {
    let (width, bytes) = region_layout(map, region)?;
    let manifest = inspect_native_map_visual_manifest(root, &map.metadata)?;
    let encode_coverage = map
        .area_bounds
        .keys()
        .all(|id| id.saturating_add(1) <= u32::from(PACKED_AREA_ID_MASK));
    let mut mask = vec![0; bytes];
    for atlas in &manifest.area_atlases {
        let mut frames = Vec::new();
        for frame in &atlas.frames {
                let bounds = map.area_bounds.get(&frame.area_id).ok_or_else(|| {
                    invalid(format!("地块蒙版引用了不存在的地块 {}", frame.area_id))
                })?;
            for (x, y) in frame_origins(map, bounds, frame) {
                let columns = sampled_range(
                    x,
                    (f64::from(frame.width) * frame.render_scale()).ceil() as u32,
                    region.left,
                    region.width,
                    region.sample_step,
                )?;
                let rows = sampled_range(
                    y,
                    (f64::from(frame.height) * frame.render_scale()).ceil() as u32,
                    region.top,
                    region.height,
                    region.sample_step,
                )?;
                frames.push((frame, x, y, columns, rows));
            }
        }
        if !frames
            .iter()
            .any(|(_, _, _, columns, rows)| !columns.is_empty() && !rows.is_empty())
        {
            continue;
        }
        
        let texture = decode_area_atlas(root, atlas)?;
        for (frame, x, y, columns, rows) in frames {
            composite_region_frame(
                &mut mask,
                width,
                region,
                &texture,
                frame,
                x,
                y,
                columns,
                rows,
                encode_coverage,
            )?;
        }
    }
    Ok(mask)
}

pub(super) fn region_layout(
    map: &NativeMapVisualGeometry,
    region: &MapVisualAreaMaskRegion,
) -> Result<(u32, usize), CommandError> {
    if region.sample_step == 0
        || region.width == 0
        || region.height == 0
        || region
            .left
            .checked_add(region.width)
            .is_none_or(|right| right > map.metadata.width)
        || region
            .top
            .checked_add(region.height)
            .is_none_or(|bottom| bottom > map.metadata.height)
    {
        return Err(invalid("地块蒙版请求区域或采样步长无效"));
    }
    let width = region.width.div_ceil(region.sample_step);
    let height = region.height.div_ceil(region.sample_step);
    let bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(2))
        .filter(|bytes| *bytes <= MAX_REGION_BYTES)
        .and_then(|bytes| usize::try_from(bytes).ok())
        .ok_or_else(|| invalid("地块蒙版请求区域超过 16 MiB 响应上限"))?;
    Ok((width, bytes))
}

pub(super) fn frame_origins(map: &NativeMapVisualGeometry, bounds: &CanonicalRect, frame: &MapVisualAreaFrame) -> impl Iterator<Item = (f64, f64)> {
    let (x, y) = frame_origin(bounds, frame);
    let mut origins = [Some((x, y)), None];
    if map.wrap_x && map.metadata.width > 0 {
        let width = f64::from(map.metadata.width);
        let x = x.rem_euclid(width);
        origins[0] = Some((x, y));
        if x + f64::from(frame.width) * frame.render_scale() > width {
            origins[1] = Some((x - width, y));
        }
    }
    origins.into_iter().flatten()
}

pub(super) fn frame_origin(bounds: &CanonicalRect, frame: &MapVisualAreaFrame) -> (f64, f64) {
    let x = bounds.x - f64::from(frame.reference_x) * frame.render_scale();
    let y = bounds.y - f64::from(frame.reference_y) * frame.render_scale();
    
    if (x - x.round()).abs() <= 0.000_001 && (y - y.round()).abs() <= 0.000_001 {
        (x.round(), y.round())
    } else {
        (x, y)
    }
}

pub(super) fn sampled_range(
    origin: f64,
    size: u32,
    start: u32,
    length: u32,
    step: u32,
) -> Result<Range<u32>, CommandError> {
    if !origin.is_finite() {
        return Err(invalid("地块蒙版世界坐标不是有限数"));
    }
    let left = origin.floor().max(f64::from(start));
    let right = (origin + f64::from(size))
        .ceil()
        .min(f64::from(start) + f64::from(length));
    if left >= right {
        return Ok(0..0);
    }
    let first = ((left - f64::from(start)) / f64::from(step)).ceil() as u32;
    let end = ((right - f64::from(start)) / f64::from(step)).ceil() as u32;
    Ok(first..end)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn composite_region_frame(
    mask: &mut [u8],
    width: u32,
    region: &MapVisualAreaMaskRegion,
    texture: &impl AreaAlphaTexture,
    frame: &MapVisualAreaFrame,
    x: f64,
    y: f64,
    columns: Range<u32>,
    rows: Range<u32>,
    encode_coverage: bool,
) -> Result<(), CommandError> {
    let encoded_id = frame
        .area_id
        .checked_add(1)
        .and_then(|id| u16::try_from(id).ok())
        .filter(|id| !encode_coverage || *id <= PACKED_AREA_ID_MASK)
        .ok_or_else(|| invalid("地块编号超过蒙版编码范围"))?;
    for row in rows {
        let world_y = region.top + row * region.sample_step;
        for column in columns.clone() {
            let world_x = region.left + column * region.sample_step;
            let alpha = sample_frame_alpha(
                texture,
                frame,
                f64::from(world_x) - x,
                f64::from(world_y) - y,
            );
            write_area_mask_pixel(mask, width, column, row, encoded_id, alpha, encode_coverage);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_frame_covers_both_edges_without_filling_the_middle() {
        let mut map = geometry(8, 4);
        map.wrap_x = true;
        let bounds = CanonicalRect { x: 6.0, y: 1.0, width: 4.0, height: 2.0 };
        let frame = MapVisualAreaFrame { area_id: 0, x: 0, y: 0, width: 4, height: 2,
            reference_x: 0, reference_y: 0, render_scale_units: domain::MAP_VISUAL_SCALE_UNITS };
        let origins = frame_origins(&map, &bounds, &frame).collect::<Vec<_>>();
        assert_eq!(origins, vec![(6.0, 1.0), (-2.0, 1.0)]);
        let atlas = RgbaImage::from_pixel(4, 2, image::Rgba([255, 255, 255, 255]));
        let mut full = vec![0; 8 * 4 * 2];
        let mut sampled = vec![0; full.len()];
        let region = MapVisualAreaMaskRegion { left: 0, top: 0, width: 8, height: 4, sample_step: 1 };
        for (x, y) in origins {
            composite_area_frame(&mut full, 8, 4, &atlas, &frame, x, y, false).unwrap();
            composite_region_frame(&mut sampled, 8, &region, &atlas, &frame, x, y,
                sampled_range(x, 4, 0, 8, 1).unwrap(), sampled_range(y, 2, 0, 4, 1).unwrap(), false).unwrap();
        }
        assert_eq!(full, sampled);
        for x in [0, 1, 6, 7] { assert_eq!(full[(8 + x) * 2], 1); }
        for x in 2..6 { assert_eq!(full[(8 + x) * 2], 0); }
        map.wrap_x = false;
        assert_eq!(frame_origins(&map, &bounds, &frame).collect::<Vec<_>>(), vec![(6.0, 1.0)]);
    }

    fn geometry(width: u32, height: u32) -> NativeMapVisualGeometry {
        NativeMapVisualGeometry {
            wrap_x: false,
            metadata: NativeMapVisualMetadata {
                map_id: 1,
                width,
                height,
                area_count: 2,
            },
            area_bounds: BTreeMap::new(),
        }
    }

    #[test]
    fn regional_pixels_match_full_composition_then_sampling() {
        let map = geometry(17, 13);
        let texture = RgbaImage::from_fn(8, 8, |x, y| {
            image::Rgba([0, 0, 0, ((x * 47 + y * 31) % 256) as u8])
        });
        for scale in [1.0, 1.5, 2.0] {
            for coverage in [false, true] {
                for (x, y) in [
                    (2.0, 1.0),
                    (1.25, 2.75),
                    (-2.5, -1.25),
                    (1.0000001, 2.0000001),
                    (1.0000001, 2.5),
                ] {
                    for step in [1, 2, 3, 8] {
                        let region = MapVisualAreaMaskRegion {
                            left: 1,
                            top: 1,
                            width: 11,
                            height: 9,
                            sample_step: step,
                        };
                        let (width, bytes) = region_layout(&map, &region).unwrap();
                        let mut full = vec![0; 17 * 13 * 2];
                        let mut partial = vec![0; bytes];
                        for id in [0, if coverage { 1 } else { 31388 }] {
                            let frame = MapVisualAreaFrame {
                                area_id: id,
                                x: 0,
                                y: 0,
                                width: 8,
                                height: 8,
                                reference_x: 1,
                                render_scale_units: (scale * domain::MAP_VISUAL_SCALE_UNITS as f64)
                                    as u64,
                                reference_y: -1,
                            };
                            let bounds = CanonicalRect {
                                x: x + scale,
                                y: y - scale,
                                width: 8.0 * scale,
                                height: 8.0 * scale,
                            };
                            let (origin_x, origin_y) = frame_origin(&bounds, &frame);
                            composite_area_frame(
                                &mut full, 17, 13, &texture, &frame, x, y, coverage,
                            )
                            .unwrap();
                            composite_region_frame(
                                &mut partial,
                                width,
                                &region,
                                &texture,
                                &frame,
                                origin_x,
                                origin_y,
                                sampled_range(
                                    origin_x,
                                    (8.0 * scale).ceil() as u32,
                                    region.left,
                                    region.width,
                                    step,
                                )
                                .unwrap(),
                                sampled_range(
                                    origin_y,
                                    (8.0 * scale).ceil() as u32,
                                    region.top,
                                    region.height,
                                    step,
                                )
                                .unwrap(),
                                coverage,
                            )
                            .unwrap();
                        }
                        let mut expected = Vec::new();
                        for row in (region.top..region.top + region.height).step_by(step as usize) {
                            for column in
                                (region.left..region.left + region.width).step_by(step as usize)
                            {
                                let index = (row * 17 + column) as usize * 2;
                                expected.extend_from_slice(&full[index..index + 2]);
                            }
                        }
                        assert_eq!(
                            partial, expected,
                            "origin=({x},{y}), step={step}, coverage={coverage}, scale={scale}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn scaled_frames_parse_and_legacy_frames_default_to_one() {
        let mut covered = vec![false; 1];
        let frames = parse_visual_area_frames(
            "<Image name=\"0000.png\" x=\"0\" y=\"0\" w=\"1\" h=\"1\" scale=\"2\"/>",
            1,
            &mut covered,
        )
        .unwrap();
        assert_eq!(frames[0].render_scale(), 2.0);
        let legacy: MapVisualAreaFrame = serde_json::from_str(
            r#"{"areaId":0,"x":0,"y":0,"width":1,"height":1,"referenceX":0,"referenceY":0}"#,
        )
        .unwrap();
        assert_eq!(legacy.render_scale(), 1.0);
        assert!(parse_visual_area_frames(
            "<Image name=\"0000.png\" x=\"0\" y=\"0\" w=\"1\" h=\"1\" scale=\"NaN\"/>",
            1,
            &mut [false],
        )
        .is_err());
    }

    #[test]
    fn large_map_region_is_bounded_without_full_map_allocation() {
        let map = geometry(32000, 14000);
        let region = MapVisualAreaMaskRegion {
            left: 0,
            top: 0,
            width: 32000,
            height: 14000,
            sample_step: 16,
        };
        assert_eq!(region_layout(&map, &region).unwrap(), (2000, 3_500_000));
        assert!(region_layout(
            &map,
            &MapVisualAreaMaskRegion {
                sample_step: 1,
                ..region.clone()
            }
        )
        .is_err());
        assert!(region_layout(
            &map,
            &MapVisualAreaMaskRegion {
                sample_step: 0,
                ..region.clone()
            }
        )
        .is_err());
        assert!(region_layout(
            &map,
            &MapVisualAreaMaskRegion {
                left: u32::MAX,
                ..region.clone()
            }
        )
        .is_err());
        assert!(region_layout(&map, &MapVisualAreaMaskRegion { width: 0, ..region }).is_err());
    }

    #[test]
    fn offscreen_frames_have_no_samples() {
        assert!(sampled_range(2000.0, 1024, 0, 512, 1).unwrap().is_empty());
        assert!(sampled_range(-2000.0, 1024, 0, 512, 1).unwrap().is_empty());
        assert!(sampled_range(1.0, 1, 0, 512, 16).unwrap().is_empty());
        assert!(sampled_range(f64::NAN, 1, 0, 512, 1).is_err());
    }

    #[test]
    #[ignore = "requires CONQUERING_TEST_MAP_ZIP pointing to a native package"]
    fn real_large_native_package_renders_bounded_regions() {
        let source = std::env::var_os("CONQUERING_TEST_MAP_ZIP").expect("native package path");
        let root = std::env::temp_dir().join(format!(
            "conquering-mask-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let inspection =
            crate::native_package::extract_native_package_archive_any(Path::new(&source), &root)
                .unwrap();
        let maps = crate::canonical_map::load_native_package_contract_working_copy(
            &root,
            &inspection.contract,
        )
        .unwrap();
        assert!(!maps.is_empty());
        for map in maps {
            let map = NativeMapVisualGeometry::from(&map);
            let region = MapVisualAreaMaskRegion {
                left: 0,
                top: 0,
                width: map.metadata.width,
                height: map.metadata.height,
                sample_step: 16,
            };
            let bytes = render_native_map_visual_area_mask_region(&root, &map, &region).unwrap();
            assert_eq!(bytes.len(), region_layout(&map, &region).unwrap().1);
            assert!(bytes.iter().any(|byte| *byte != 0));
            eprintln!(
                "map {}: {}x{}, region bytes={}",
                map.metadata.map_id,
                map.metadata.width,
                map.metadata.height,
                bytes.len()
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
}
