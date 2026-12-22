use super::*;
use domain::{CanonicalAreaAnchors, CanonicalAreaEffects, CanonicalPoint, CanonicalRect, CanonicalAreaType, CanonicalTerrain};

fn tiled_map() -> CanonicalMap {
    let areas = (0..256).map(|id| {
        let x = f64::from(id % 16 * 32);
        let y = f64::from(id / 16 * 32);
        let anchor = CanonicalPoint { x: x + 16.0, y: y + 16.0 };
        (id, CanonicalArea {
            id, name: id.to_string(), color: "#ffffff".into(), uses_global_color: false,
            terrain: CanonicalTerrain::Land, visual_terrain: None,
            movement_cost: 1, entry_costs: BTreeMap::new(), unit_capacity: 4,
            attack_bonus: None, defense_bonus: None, area_type: CanonicalAreaType::Normal,
            tax: 1, industry: 1, bounds: CanonicalRect {x, y, width: 32.0, height: 32.0},
            anchors: CanonicalAreaAnchors {army: anchor, construction: anchor, installation: anchor},
            tags: Vec::new(), effects: CanonicalAreaEffects {
                opacity: 1.0, contrast: 0.0, exposure: 0.0, gaussian_blur: 0.0, sharpen: 0.0,
                noise: 0.0, dust_and_scratches: 0.0, emboss: 0.0, pointillize: 0.0,
                high_pass: 0.0, stylize: 0.0, extrude: 0.0, wave: 0.0, ripple: 0.0,
                squeeze: 0.0, distort: 0.0, stretch: 0.0,
            },
        })
    }).collect();
    let mut area_ids = (0..4096).map(|cell| ((cell % 64) / 4 + (cell / 64) / 4 * 16) as i16).collect::<Vec<_>>();
    area_ids[0] = -1;
    CanonicalMap {map_id: 1, name: "grid".into(), width: 512, height: 512, grid_size: 8,
        wrap_x: None, area_ids, areas, adjacency: BTreeMap::new(), blocked_edges: Vec::new(),
        one_way_edges: Vec::new(), labels: Vec::new(), annotations: Vec::new(),
        annotation_assets: Vec::new(), presentation: None}
}

fn query() -> ViewportQuery {
    ViewportQuery {operation_id: "parallel-test".into(), import_id: "map".into(), map_id: 1,
        revision: 1, left: 0.0, top: 0.0, right: 512.0, bottom: 512.0, zoom: 1.0,
        layers: vec!["areas".into(), "labels".into()]}
}

#[test]
fn parallel_regions_preserve_serial_geometry_order_and_binary_output() {
    let map = tiled_map();
    let index = ViewportIndex::build(&map, 1).unwrap();
    let patch = prepare_viewport_patch(&map, &index, &query(), 1).unwrap();
    assert_eq!(patch.areas.len(), 256);
    for (id, prepared) in patch.areas.iter().enumerate() {
        assert_eq!(prepared.area.id, id as u32);
        assert_eq!(prepared.flag_regions, flag_regions::for_area(&map, &map.areas[&(id as u32)]));
    }
    assert_eq!(patch.encode().unwrap(), prepare_viewport_patch(&map, &index, &query(), 1).unwrap().encode().unwrap());
}

#[test]
fn unknown_area_references_remain_rejected() {
    let mut map = tiled_map();
    let index = ViewportIndex::build(&map, 1).unwrap();
    map.area_ids[0] = 9999;
    assert!(prepare_viewport_patch(&map, &index, &query(), 1).is_err());
}

#[test]
fn prewarmed_display_regions_preserve_complete_binary_output() {
    let map = tiled_map();
    let cold = ViewportIndex::build(&map, 1).unwrap();
    let warm = ViewportIndex::build(&map, 1).unwrap();
    warm.warm_display_regions(&map).unwrap();
    assert_eq!(encode_viewport_patch(&map, &cold, &query(), 1).unwrap(),
        encode_viewport_patch(&map, &warm, &query(), 1).unwrap());
    let mut changed = map.clone();
    changed.width *= 2;
    assert!(warm.warm_display_regions(&changed).is_err());
}

#[test]
fn region_cache_is_invalidated_by_raster_updates_and_isolated_between_indexes() {
    let map = tiled_map();
    let index = ViewportIndex::build(&map, 1).unwrap();
    let old = index.flag_regions.get(&map, &map.areas[&1]);
    let mut changed = map.clone();
    for y in 0..4 { for x in 4..6 { changed.area_ids[y * 64 + x] = -1; } }
    let mut changed_index = index.clone();
    assert_eq!(changed_index.flag_regions.get(&map, &map.areas[&1]), old);
    let chunks = changed_index.dirty_chunks_for_area(1).unwrap();
    let update = changed_index.prepare_chunk_version_update(&chunks, 2).unwrap();
    changed_index.commit_chunk_version_update(update);
    let regions = changed_index.flag_regions.get(&changed, &changed.areas[&1]);
    assert_eq!(regions, flag_regions::for_area(&changed, &changed.areas[&1]));
    assert_ne!(regions, old);
    assert_eq!(index.flag_regions.get(&map, &map.areas[&1]), old);
}
