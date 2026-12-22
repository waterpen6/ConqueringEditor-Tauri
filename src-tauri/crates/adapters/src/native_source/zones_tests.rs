use super::super::{geometry::SourceAreaRepairs, inventory::SourceKind};
use super::*;
use crate::native_atlas_packing::pack_native_atlas_pages;
use std::time::{SystemTime, UNIX_EPOCH};

fn prepared() -> PreparedSource {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("native-zone-test-{}-{stamp}", std::process::id()));
    fs::create_dir(&root).unwrap();
    PreparedSource {
        kind: SourceKind::Directory,
        root_label: "fixture".into(),
        root,
        selected_files: vec![],
        ignored_file_count: 0,
        ignored_files: vec![],
        source_fingerprint: String::new(),
        total_bytes: 0,
        source_paths_by_basename: BTreeMap::new(),
    }
}

fn geometry(sizes: Vec<(u32, u32)>) -> SourceGeometry {
    SourceGeometry {
        area_count: sizes.len() as u32,
        grid_size: 8,
        width: 3000,
        height: 1000,
        wrap_x: None,
        unmapped_area_ids: vec![],
        area_sizes: sizes,
        normalized_area: vec![],
        area_repairs: SourceAreaRepairs::default(),
    }
}

fn sprite(id: u32, width: u32, height: u32) -> LegacyAtlasSprite {
    LegacyAtlasSprite {
        placement: LegacyAtlasPlacement {
            area_id: id,
            x: 0,
            y: 0,
            width,
            height,
            ref_x: 0,
            ref_y: 0,
            render_scale_units: domain::MAP_VISUAL_SCALE_UNITS,
        },
        pixels: RgbaImage::from_pixel(width, height, image::Rgba([27, 89, 167, 255])),
        source_xml: "source.xml".into(),
        source_texture: "source.png".into(),
    }
}

#[test]
fn standard_atlas_preserves_fractional_scale_without_rebuilding_masks() {
    let source = prepared();
    let xml = "<Texture name='m1_zone1_1.webp'/><Images><Image name='0000.png' x='1' y='1' w='8' h='8' refx='0' refy='0' scale='1.23456789'/></Images>";
    fs::write(source.root.join("m1_zone1_1.xml"), xml).unwrap();
    let bytes = crate::native_raster::encode_runtime_webp(&RgbaImage::new(1024, 1024)).unwrap();
    fs::write(source.root.join("m1_zone1_1.webp"), &bytes).unwrap();
    let zones = BTreeMap::from([((1, 1), ZoneSourceSet {
        xml: Some("m1_zone1_1.xml".into()),
        textures: BTreeMap::from([(ZoneTextureFormat::WebP, "m1_zone1_1.webp".into())]),
    })]);
    let output = source.root.join("output");
    fs::create_dir(&output).unwrap();
    let staged = build_strict_zone_webp_files(&source, &output, 1, &zones, &geometry(vec![(8, 8)])).unwrap();
    assert_eq!(fs::read(output.join(&staged.files[0])).unwrap(), xml.as_bytes());
    assert_eq!(fs::read(output.join(&staged.files[1])).unwrap(), bytes);
    assert!(!output.join(".strict-atlases.partial").exists());
    let parsed = parse_legacy_atlas_xml(xml, 1).unwrap();
    assert_eq!(parsed.placements[0].render_scale_units, 123_456_789);
    for invalid_scale in ["NaN", "inf", "0.9", "64.1"] {
        assert!(parse_legacy_atlas_xml(&xml.replace("1.23456789", invalid_scale), 1).is_err());
    }
    let damaged_output = source.root.join("damaged-output");
    fs::create_dir(&damaged_output).unwrap();
    fs::write(source.root.join("m1_zone1_1.webp"), &bytes[..bytes.len() / 2]).unwrap();
    assert!(build_strict_zone_webp_files(&source, &damaged_output, 1, &zones, &geometry(vec![(8, 8)])).is_err());
    assert_eq!(fs::read_dir(&damaged_output).unwrap().count(), 0);
}

#[test]
fn overflowing_source_zone_uses_other_runtime_slots() {
    let zones = BTreeMap::from([(
        1,
        vec![
            sprite(0, 800, 800),
            sprite(1, 800, 800),
            sprite(2, 800, 800),
        ],
    )]);
    let (pages, _, redistributed) = pack_sprite_zones(&zones, 2).unwrap();
    assert!(redistributed);
    assert_eq!(pages.len(), 3);
    assert!(pages
        .keys()
        .all(|(zone, page)| *zone <= 2 && (1..=2).contains(page)));
    assert_eq!(
        pages
            .values()
            .flatten()
            .map(|p| p.key)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([0, 1, 2])
    );
    assert!(pack_sprite_zones(&zones, 1).is_err());
}

#[test]
fn valid_source_zone_grouping_is_preserved() {
    let zones = BTreeMap::from([(2, vec![sprite(0, 8, 8)]), (3, vec![sprite(1, 8, 8)])]);
    let (pages, _, redistributed) = pack_sprite_zones(&zones, 3).unwrap();
    assert!(!redistributed);
    assert_eq!(
        pages.keys().copied().collect::<Vec<_>>(),
        vec![(2, 1), (3, 1)]
    );
}

#[test]
fn foreign_zone_number_is_remapped_without_changing_area_id() {
    let zones = BTreeMap::from([(99, vec![sprite(7, 8, 8)])]);
    let (pages, _, redistributed) = pack_sprite_zones(&zones, 1).unwrap();
    assert!(redistributed);
    assert_eq!(pages[&(1, 1)][0].key, 7);
}

#[test]
fn oversized_visible_sprite_is_not_silently_scaled() {
    assert!(pack_sprite_zones(&BTreeMap::from([(1, vec![sprite(0, 1025, 1)])]), 4).is_err());
}

#[test]
fn oversized_sprite_records_scale_and_preserves_reference_alignment() {
    let mut image = sprite(0, 706, 1982);
    image.placement.ref_x = -3;
    image.placement.ref_y = -5;
    assert!(normalize_oversized_sprite(&mut image).unwrap());
    assert_eq!(image.placement.render_scale_units, 2 * domain::MAP_VISUAL_SCALE_UNITS);
    assert_eq!((image.placement.ref_x, image.placement.ref_y), (-1, -2));
    assert_eq!((image.pixels.width(), image.pixels.height()), (354, 992));
    let packed = pack_native_atlas_pages(
        &[NativeAtlasPackItem {
            key: 0,
            width: image.pixels.width(),
            height: image.pixels.height(),
        }],
        2,
        1,
    )
    .unwrap();
    let xml = encode_repacked_zone_xml("m1_zone1_1.webp", &packed, &BTreeMap::from([(0, image)]))
        .unwrap();
    let parsed = parse_legacy_atlas_xml(std::str::from_utf8(&xml).unwrap(), 1).unwrap();
    assert_eq!(parsed.placements[0].render_scale_units, 2 * domain::MAP_VISUAL_SCALE_UNITS);
}

#[test]
fn ordinary_sprite_is_not_resampled() {
    let mut image = sprite(0, 1024, 16);
    let before = image.pixels.clone();
    assert!(!normalize_oversized_sprite(&mut image).unwrap());
    assert_eq!(before, image.pixels);
    assert_eq!(image.placement.render_scale_units, domain::MAP_VISUAL_SCALE_UNITS);
}

#[test]
fn legacy_texture_suffix_selects_only_the_same_stem() {
    let textures = BTreeMap::from([
        ("m1_zone1.pvr.ccz".into(), ("m1_zone1.pvr.ccz".into(), ZoneTextureFormat::PvrCcz)),
        ("m1_zone1.png".into(), ("m1_zone1.png".into(), ZoneTextureFormat::Png)),
        ("m1_zone1.webp".into(), ("m1_zone1.webp".into(), ZoneTextureFormat::WebP)),
    ]);
    assert_eq!(select_legacy_atlas_texture("M1_ZONE1.PVR.CCZ", &textures).unwrap().0, "m1_zone1.webp");
    assert_eq!(select_legacy_atlas_texture("m1_zone1.png", &textures).unwrap().0, "m1_zone1.png");
    assert!(select_legacy_atlas_texture("m1_zone2.pvr", &textures).is_none());
}

#[test]
fn failed_visual_conversion_leaves_no_partial_files_or_migrations() {
    let source = prepared();
    let model = grid_fixture(&source, false);
    fs::write(source.root.join("areamark1.raw"), [0; 8]).unwrap();
    let mut migrations = Vec::new();
    let result = copy_zone_files(
        ZoneFileCopyContext {
            prepared: &source,
            destination: &source.root,
            map_id: 1,
            zones: &BTreeMap::new(),
            area_masks: &BTreeMap::new(),
            geometry: &model,
        },
        &mut migrations,
        &mut Vec::new(),
    );
    assert!(result.is_err());
    assert!(migrations.is_empty());
    assert!(!source.root.join(".map1-visuals.partial").exists());
    assert_eq!(fs::read(source.root.join("areamark1.raw")).unwrap(), vec![0; 8]);
    assert_eq!(fs::read_dir(&source.root).unwrap().count(), 1);
}

#[test]
fn incomplete_atlas_preserves_existing_sprite_and_rebuilds_only_missing_id() {
    let source = prepared();
    let mut model = grid_fixture(&source, false);
    model.area_count = 2;
    model.area_sizes = vec![(8, 8); 2];
    model.normalized_area.resize(92, 0);
    model.normalized_area[0..4].copy_from_slice(&2i32.to_le_bytes());
    model.normalized_area[48..52].copy_from_slice(&8i32.to_le_bytes());
    let mut mark = fs::read(source.root.join("areamark1.raw")).unwrap();
    mark[10..12].copy_from_slice(&1i16.to_le_bytes());
    fs::write(source.root.join("areamark1.raw"), mark).unwrap();
    let texture = RgbaImage::from_pixel(8, 8, image::Rgba([43, 137, 221, 127]));
    fs::write(source.root.join("m1_zone1.png"), encode_area_mask_png(&texture).unwrap()).unwrap();
    fs::write(source.root.join("m1_zone1.xml"),
        "<Texture name='m1_zone1.png'/><Images><Image name='0000.png' x='0' y='0' w='8' h='8' refx='-2' refy='-3'/></Images>").unwrap();
    let zones = BTreeMap::from([((1, 0), ZoneSourceSet {
        xml: Some("m1_zone1.xml".into()),
        textures: BTreeMap::from([(ZoneTextureFormat::Png, "m1_zone1.png".into())]),
    })]);
    let repacked = repack_legacy_zone_visuals(&source, &source.root, 1, &zones, &model).unwrap();
    assert_eq!(repacked.rebuilt_area_count, 1);
    let xml = &repacked.files.iter().find(|(name, _)| name.ends_with(".xml")).unwrap().1;
    let parsed = parse_legacy_atlas_xml(std::str::from_utf8(xml).unwrap(), 2).unwrap();
    assert_eq!(parsed.placements.len(), 2);
    let original = &parsed.placements[0];
    assert_eq!((original.ref_x, original.ref_y), (-2, -3));
    let webp = &repacked.files.iter().find(|(name, _)| name.ends_with(".webp")).unwrap().1;
    let decoded = image::load_from_memory_with_format(webp, ImageFormat::WebP).unwrap().to_rgba8();
    assert_eq!(decoded.get_pixel(original.x, original.y).0[3], 127);
    assert!(repacked.migrations.iter().all(|migration| migration.operation == "rebuild-area-visuals-from-verified-grid"));
}

fn grid_fixture(source: &PreparedSource, wrap: bool) -> SourceGeometry {
    let mut model = geometry(vec![(16, 8)]);
    model.width = 16;
    model.height = 8;
    model.wrap_x = Some(wrap);
    model.normalized_area = vec![0; 48];
    model.normalized_area[0..4].copy_from_slice(&1i32.to_le_bytes());
    if wrap {
        model.normalized_area[4..8].copy_from_slice(&8i32.to_le_bytes());
    }
    let mut mark = Vec::new();
    mark.extend_from_slice(&2i32.to_le_bytes());
    mark.extend_from_slice(&1i32.to_le_bytes());
    mark.extend_from_slice(&0i16.to_le_bytes());
    mark.extend_from_slice(&(if wrap { 0i16 } else { -1i16 }).to_le_bytes());
    fs::write(source.root.join("areamark1.raw"), mark).unwrap();
    model
}

#[test]
fn missing_atlas_is_rebuilt_from_logical_cells() {
    let source = prepared();
    let model = grid_fixture(&source, false);
    let result = grid::rebuild_grid_visuals(&source, &source.root, 1, &model).unwrap();
    let (_, xml) = result
        .files
        .iter()
        .find(|(name, _)| name.ends_with(".xml"))
        .unwrap();
    let parsed = parse_legacy_atlas_xml(std::str::from_utf8(xml).unwrap(), 1).unwrap();
    let p = &parsed.placements[0];
    assert_eq!((p.width, p.height, p.ref_x, p.ref_y), (8, 8, 0, 0));
    assert!(result
        .migrations
        .iter()
        .all(|entry| entry.operation == "rebuild-area-visuals-from-verified-grid"));
}

#[test]
fn grid_fallback_preserves_horizontal_wrapping() {
    let source = prepared();
    let model = grid_fixture(&source, true);
    let result = grid::rebuild_grid_visuals(&source, &source.root, 1, &model).unwrap();
    let (_, xml) = result
        .files
        .iter()
        .find(|(name, _)| name.ends_with(".xml"))
        .unwrap();
    let parsed = parse_legacy_atlas_xml(std::str::from_utf8(xml).unwrap(), 1).unwrap();
    assert_eq!(parsed.placements[0].width, 16);
}

#[test]
fn grid_fallback_rejects_changed_logical_data() {
    let source = prepared();
    let model = grid_fixture(&source, false);
    fs::write(source.root.join("areamark1.raw"), [0; 8]).unwrap();
    assert!(grid::rebuild_grid_visuals(&source, &source.root, 1, &model).is_err());
}

#[test]
fn deployment_scale_detection_reads_xml_attributes() {
    use crate::native_package::{NativePackageFileInventoryV3, NativePackageMapManifestV3};
    let source = prepared();
    let map = NativePackageMapManifestV3 {
        map_id: 1,
        name: "fixture".into(),
        width: 16,
        height: 8,
        grid_size: 8,
        area_count: 1,
        source_map_included: false,
        compatibility: None,
        files: NativePackageFileInventoryV3 {
            native: vec![],
            runtime: vec!["m1_zone1_1.xml".into()],
            metadata: vec![],
            editor_assets: vec![],
            source: None,
        },
    };
    let xml_path = source.root.join("m1_zone1_1.xml");
    fs::write(
        &xml_path,
        "<Images><Image name='0000.png' scale='2'/></Images>",
    )
    .unwrap();
    assert!(crate::native_raster::native_map_requires_scaled_visuals(&source.root, &map).unwrap());
    fs::write(
        &xml_path,
        "<Images><!-- scale='2' --><Image name='0000.png'/></Images>",
    )
    .unwrap();
    assert!(!crate::native_raster::native_map_requires_scaled_visuals(&source.root, &map).unwrap());
    fs::write(
        &xml_path,
        "<Images><Image name='0000.png' scale='NaN'/></Images>",
    )
    .unwrap();
    assert!(crate::native_raster::native_map_requires_scaled_visuals(&source.root, &map).is_err());
}

#[test]
fn independent_mask_preserves_alpha_and_world_offset_in_runtime_encoding() {
    let source = prepared();
    let mut mask = RgbaImage::new(2048, 8);
    let pixel = image::Rgba([43, 137, 221, 127]);
    mask.put_pixel(1500, 3, pixel);
    fs::write(
        source.root.join("0000.png"),
        encode_area_mask_png(&mask).unwrap(),
    )
    .unwrap();
    let repacked = repack_existing_area_masks(
        &source,
        1,
        &BTreeMap::from([(0, "0000.png".into())]),
        &geometry(vec![(2048, 8)]),
    )
    .unwrap();
    let (_, xml) = repacked
        .files
        .iter()
        .find(|(name, _)| name.ends_with(".xml"))
        .unwrap();
    let parsed = parse_legacy_atlas_xml(std::str::from_utf8(xml).unwrap(), 1).unwrap();
    let placement = &parsed.placements[0];
    assert_eq!((placement.ref_x, placement.ref_y), (-1500, -3));
    assert_eq!((placement.width, placement.height), (1, 1));
    let (_, webp) = repacked
        .files
        .iter()
        .find(|(name, _)| name.ends_with(".webp"))
        .unwrap();
    let texture = image::load_from_memory_with_format(webp, ImageFormat::WebP)
        .unwrap()
        .to_rgba8();
    let (restored, _) = rebuild_legacy_area_mask(&texture, placement, (2048, 8), 1).unwrap();
    assert!(restored
        .pixels()
        .zip(mask.pixels())
        .all(|(actual, expected)| actual.0[3] == expected.0[3]));
    assert!(webp.windows(4).any(|chunk| chunk == b"VP8 "));
    assert!(webp.windows(4).any(|chunk| chunk == b"ALPH"));
    assert!(!webp.windows(4).any(|chunk| chunk == b"VP8L"));
}

#[test]
fn incomplete_masks_do_not_become_runtime_complete() {
    let source = prepared();
    assert!(
        repack_existing_area_masks(&source, 1, &BTreeMap::new(), &geometry(vec![(8, 8)])).is_err()
    );
}

#[test]
fn redistribution_uses_more_than_255_runtime_pages_without_changing_ids() {
    let sprites = (0..300).map(|area_id| LegacyAtlasSprite {
        placement: LegacyAtlasPlacement { area_id, x: 0, y: 0,
            width: NATIVE_ATLAS_SIZE, height: NATIVE_ATLAS_SIZE,
            ref_x: 0, ref_y: 0, render_scale_units: domain::MAP_VISUAL_SCALE_UNITS },
        pixels: RgbaImage::new(0, 0), source_xml: String::new(), source_texture: String::new(),
    }).collect();
    let (pages, _, redistributed) = pack_sprite_zones(&BTreeMap::from([(1, sprites)]), 200).unwrap();
    assert!(redistributed);
    assert_eq!(pages.len(), 300);
    assert!(pages.keys().all(|(zone, page)| *zone <= 200 && (1..=2).contains(page)));
    let ids = pages.values().flatten().map(|item| item.key).collect::<BTreeSet<_>>();
    assert_eq!(ids, (0..300).collect());
}

#[test]
fn malformed_mask_and_size_mismatch_are_rejected() {
    assert!(validate_existing_area_mask_bytes(b"invalid", "0000.png", (8, 8)).is_err());
    let bytes = encode_area_mask_png(&RgbaImage::new(8, 8)).unwrap();
    assert!(validate_existing_area_mask_bytes(&bytes, "0000.png", (16, 8)).is_err());
}

#[test]
fn legacy_four_pixel_padding_preserves_source_and_exact_visible_rectangle() {
    let source = prepared();
    let mut padded = RgbaImage::from_pixel(12, 12, image::Rgba([230, 15, 10, 255]));
    for y in 0..8 { for x in 0..8 { padded.put_pixel(x, y, image::Rgba([x as u8, y as u8, 71, 127])); } }
    let bytes = encode_area_mask_png(&padded).unwrap();
    fs::write(source.root.join("0000.png"), &bytes).unwrap();
    let visible = validate_existing_area_mask_bytes(&bytes, "0000.png", (8, 8)).unwrap();
    assert_eq!(visible, image::imageops::crop_imm(&padded, 0, 0, 8, 8).to_image());
    repack_existing_area_masks(&source, 1, &BTreeMap::from([(0, "0000.png".into())]), &geometry(vec![(8, 8)])).unwrap();
    assert_eq!(fs::read(source.root.join("0000.png")).unwrap(), bytes);
    assert!(validate_existing_area_mask_bytes(&bytes, "0000.png", (11, 11)).is_err());
    assert!(validate_existing_area_mask_bytes(&bytes, "0000.png", (0, 0)).is_err());
}

#[test]
fn transparent_source_padding_is_removed_before_capacity_check() {
    let source = prepared();
    let mut zones = BTreeMap::new();
    for page in 1..=3 {
        let texture_name = format!("m1_zone1_{page}.png");
        let xml_name = format!("m1_zone1_{page}.xml");
        let mut texture = RgbaImage::new(2048, 8);
        texture.put_pixel(1400, 2, image::Rgba([25, 88, 193, 255]));
        fs::write(
            source.root.join(&texture_name),
            encode_area_mask_png(&texture).unwrap(),
        )
        .unwrap();
        fs::write(source.root.join(&xml_name), format!(
            "<Texture name=\"{texture_name}\"/><Images><Image name=\"{:04}.png\" x=\"0\" y=\"0\" w=\"2048\" h=\"8\"/></Images>", page - 1)).unwrap();
        zones.insert(
            (1, page),
            ZoneSourceSet {
                xml: Some(xml_name),
                textures: BTreeMap::from([(ZoneTextureFormat::Png, texture_name)]),
            },
        );
    }
    let repacked =
        repack_legacy_zone_visuals(&source, &source.root, 1, &zones, &geometry(vec![(2048, 8); 3])).unwrap();
    assert_eq!(repacked.files.len(), 2);
    let (_, xml) = repacked
        .files
        .iter()
        .find(|(name, _)| name.ends_with(".xml"))
        .unwrap();
    let parsed = parse_legacy_atlas_xml(std::str::from_utf8(xml).unwrap(), 3).unwrap();
    assert_eq!(parsed.placements.len(), 3);
    assert!(parsed
        .placements
        .iter()
        .all(|p| p.ref_x == -1400 && p.ref_y == -2));
}
