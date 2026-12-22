use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    thread,
};

use domain::{
    CanonicalMap, CanonicalRect, CommandError, MapVisualAreaAtlas, MapVisualAreaFrame,
    MapVisualBackgroundTile, MapVisualManifest, MapVisualOverview,
};
use image::{ImageFormat, RgbaImage};
use sha2::{Digest, Sha256};

use crate::native_package::NativePackageMapManifestV3;

mod area_mask_region;
mod display_bounds;
pub use area_mask_region::render_native_map_visual_area_mask_region;
mod area_mask_cache;
pub use area_mask_cache::{prepare_native_map_area_mask_cache, render_cached_native_map_area_mask_region};

const AREA_RECORD_SIZE: usize = 44;
const ATLAS_SIZE: i32 = 1024;
const MAP_TILE_SIZE: u32 = 500;
const MAP_TILE_TEXTURE_OFFSET: u32 = 6;
const MAX_VISUAL_ASSET_BYTES: usize = 8 * 1024 * 1024;
const MAX_OVERVIEW_ASSET_BYTES: usize = 16 * 1024 * 1024;
const MAP_OVERVIEW_MAX_DIMENSION: u32 = 3_072;
const MAP_OVERVIEW_MAX_PIXELS: u64 = 6_291_456;
const MAX_AREA_MASK_BYTES: usize = 128 * 1024 * 1024;
const MAX_AREA_ATLAS_DECODE_WORKERS: usize = 2;
const PACKED_AREA_ID_MASK: u16 = 0x0fff;
const PACKED_AREA_COVERAGE_SHIFT: u32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeMapVisualMetadata {
    pub map_id: u32,
    pub width: u32,
    pub height: u32,
    pub area_count: u32,
}

impl From<&CanonicalMap> for NativeMapVisualMetadata {
    fn from(map: &CanonicalMap) -> Self {
        Self {
            map_id: map.map_id,
            width: map.width,
            height: map.height,
            area_count: map.area_count(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NativeMapVisualGeometry {
    pub metadata: NativeMapVisualMetadata,
    pub wrap_x: bool,
    pub area_bounds: BTreeMap<u32, CanonicalRect>,
}

impl From<&CanonicalMap> for NativeMapVisualGeometry {
    fn from(map: &CanonicalMap) -> Self {
        Self {
            metadata: NativeMapVisualMetadata::from(map),
            wrap_x: map.wrap_x == Some(true),
            area_bounds: map
                .areas
                .iter()
                .map(|(area_id, area)| (*area_id, area.bounds))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeAreaRecord {
    pub bounds: [i32; 4],
    pub anchors: [[i32; 2]; 3],
    pub sea: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeRuntimeMap {
    pub areas: Vec<NativeAreaRecord>,
    pub adjacency: Vec<Vec<u32>>,
    pub area_ids: Vec<i16>,
}

pub fn validate_native_map_files(
    root: &Path,
    deployed_map_id: u32,
    map: &NativePackageMapManifestV3,
    files: &[String],
    topology_source_root: &Path,
) -> Result<(), CommandError> {
    load_native_map_files_with_padding(root, deployed_map_id, map, files, true, Some(topology_source_root)).map(|_| ())
}

pub(crate) fn load_native_map_files_compatible(
    root: &Path,
    deployed_map_id: u32,
    map: &NativePackageMapManifestV3,
    files: &[String],
    topology_source_root: Option<&Path>,
) -> Result<NativeRuntimeMap, CommandError> {
    load_native_map_files_with_padding(root, deployed_map_id, map, files, false, topology_source_root)
}

fn load_native_map_files_with_padding(
    root: &Path,
    deployed_map_id: u32,
    map: &NativePackageMapManifestV3,
    files: &[String],
    require_canonical_padding: bool,
    topology_source_root: Option<&Path>,
) -> Result<NativeRuntimeMap, CommandError> {
    crate::resource_parallel::for_each_bounded(files, 64 * 1024, 8,
        |name| validate_regular_file(&root.join(name)), |_, ()| Ok(()))?;

    let area_path = root.join(format!("area{deployed_map_id}.bin"));
    let area = fs::read(&area_path).map_err(|error| read_error(&area_path, error))?;
    let expected_area_bytes = 4usize
        .checked_add(map.area_count as usize * AREA_RECORD_SIZE)
        .ok_or_else(|| invalid("area 文件长度计算溢出"))?;
    if area.len() != expected_area_bytes || read_i32(&area, 0) != Some(map.area_count as i32) {
        return Err(invalid("area 数据与清单不一致"));
    }
    let mut area_records = Vec::with_capacity(map.area_count as usize);
    for area_id in 0..map.area_count as usize {
        let offset = 4 + area_id * AREA_RECORD_SIZE;
        let bounds = [
            read_i32(&area, offset).ok_or_else(|| invalid("area 数据被截断"))?,
            read_i32(&area, offset + 4).ok_or_else(|| invalid("area 数据被截断"))?,
            read_i32(&area, offset + 8).ok_or_else(|| invalid("area 数据被截断"))?,
            read_i32(&area, offset + 12).ok_or_else(|| invalid("area 数据被截断"))?,
        ];
        let terrain = read_i32(&area, 4 + area_id * AREA_RECORD_SIZE + 40)
            .ok_or_else(|| invalid("area 数据被截断"))?;
        if !matches!(terrain, 0 | 1) {
            return Err(invalid("area 地形数据无效"));
        }
        area_records.push(NativeAreaRecord {
            bounds,
            anchors: [
                [
                    read_i32(&area, offset + 16).ok_or_else(|| invalid("area 数据被截断"))?,
                    read_i32(&area, offset + 20).ok_or_else(|| invalid("area 数据被截断"))?,
                ],
                [
                    read_i32(&area, offset + 24).ok_or_else(|| invalid("area 数据被截断"))?,
                    read_i32(&area, offset + 28).ok_or_else(|| invalid("area 数据被截断"))?,
                ],
                [
                    read_i32(&area, offset + 32).ok_or_else(|| invalid("area 数据被截断"))?,
                    read_i32(&area, offset + 36).ok_or_else(|| invalid("area 数据被截断"))?,
                ],
            ],
            sea: terrain == 1,
        });
    }

    let adjacency_path = root.join(format!("adjion{deployed_map_id}.bin"));
    let adjacency =
        fs::read(&adjacency_path).map_err(|error| read_error(&adjacency_path, error))?;
    let adjacency_rows = crate::native_adjacency::decode_native_adjacency(
        &adjacency, map.area_count, require_canonical_padding,
    )?;
    let topology_path = format!("maps/{}/adjacency.json", map.map_id);
    if let Some(source_root) = topology_source_root.filter(|_| map.files.metadata.contains(&topology_path)) {
        crate::canonical_map::validate_native_topology_rows(source_root, map, &adjacency_rows)?;
    } else if !map.directed_adjacency() {
        let neighbor_sets: Vec<BTreeSet<usize>> = adjacency_rows.iter()
            .map(|row| row.iter().map(|&id| id as usize).collect()).collect();
        for (area_id, neighbors) in neighbor_sets.iter().enumerate() {
            for neighbor in neighbors {
                if !neighbor_sets[*neighbor].contains(&area_id) {
                    return Err(invalid("邻接数据不对称"));
                }
            }
        }
    }

    let mark_path = root.join(format!("areamark{deployed_map_id}.raw"));
    let mark = fs::read(&mark_path).map_err(|error| read_error(&mark_path, error))?;
    let grid_width = map.width / u32::from(map.grid_size);
    let grid_height = map.height / u32::from(map.grid_size);
    let expected_mark_bytes = 8usize
        .checked_add(grid_width as usize * grid_height as usize * 2)
        .ok_or_else(|| invalid("地块标记长度计算溢出"))?;
    if mark.len() != expected_mark_bytes
        || read_i32(&mark, 0) != Some(grid_width as i32)
        || read_i32(&mark, 4) != Some(grid_height as i32)
    {
        return Err(invalid("地块标记尺寸与清单不一致"));
    }
    let mut area_ids = Vec::with_capacity(grid_width as usize * grid_height as usize);
    let mut used_area_ids = vec![false; map.area_count as usize];
    for bytes in mark[8..].chunks_exact(2) {
        let area_id = i16::from_le_bytes([bytes[0], bytes[1]]);
        if area_id < -1 || area_id >= map.area_count as i16 {
            return Err(invalid("地块标记 ID 无效"));
        }
        area_ids.push(area_id);
        if area_id >= 0 {
            used_area_ids[area_id as usize] = true;
        }
    }
    let actual_unmapped = used_area_ids
        .iter()
        .enumerate()
        .filter_map(|(area_id, used)| (!*used).then_some(area_id as u32))
        .collect::<BTreeSet<_>>();
    let expected_unmapped = map
        .unmapped_area_ids()
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    if actual_unmapped != expected_unmapped {
        return Err(invalid("地块标记的未映射 ID 与清单不一致"));
    }

    let tax_path = root.join(format!("areatax{deployed_map_id}.xml"));
    let tax = fs::read_to_string(&tax_path).map_err(|error| read_error(&tax_path, error))?;
    reject_unsafe_xml(&tax, "地块经济 XML")?;
    if !tax.contains("<areas") {
        return Err(invalid("地块经济 XML 缺少 areas 根节点"));
    }

    if map.uses_area_mask_visuals() {
        for area_id in 0..map.area_count {
            if expected_unmapped.contains(&area_id) {
                continue;
            }
            let area = area_records
                .get(area_id as usize)
                .ok_or_else(|| invalid("独立地块遮罩尺寸索引越界"))?;
            let width = u32::try_from(area.bounds[2])
                .ok()
                .filter(|value| *value > 0)
                .ok_or_else(|| invalid("独立地块遮罩对应的地块宽度无效"))?;
            let height = u32::try_from(area.bounds[3])
                .ok()
                .filter(|value| *value > 0)
                .ok_or_else(|| invalid("独立地块遮罩对应的地块高度无效"))?;
            let relative_path = format!("map{deployed_map_id}/{area_id:04}.png");
            validate_area_mask_png(&root.join(&relative_path), width, height)?;
        }
    }

    let mut atlas_area_ids = vec![false; map.area_count as usize];
    crate::resource_parallel::for_each_bounded(files, 2 * crate::native_package::MAX_ENTRY_BYTES, 8, |name| {
        if name.ends_with(".webp") {
            validate_webp(&root.join(name))?;
            if crate::background_texture::index(name, deployed_map_id).is_some() {
                validate_background_dimensions(&root.join(name), crate::background_texture::density(name))?;
            }
            return Ok(None);
        }
        if !name.starts_with(&format!("m{deployed_map_id}_zone")) || !name.ends_with(".xml") {
            return Ok(None);
        }
        let source = fs::read_to_string(root.join(name))
            .map_err(|error| invalid(format!("无法读取地块图集 XML {name}：{error}")))?;
        reject_unsafe_xml(&source, "地块图集 XML")?;
        let expected_texture = name.strip_suffix(".xml").unwrap().to_owned() + ".webp";
        if !source.contains(&expected_texture) {
            return Err(invalid(format!(
                "地块图集 XML 未引用配对纹理 {expected_texture}"
            )));
        }
        Ok(Some(source))
    }, |_, source| {
        if let Some(source) = source {
            validate_atlas_entries(&source, map.area_count, &mut atlas_area_ids)?;
        }
        Ok(())
    })?;
    if map.runtime_visuals_complete()
        && !map.uses_area_mask_visuals()
        && atlas_area_ids
            .iter()
            .enumerate()
            .any(|(area_id, covered)| !covered && !expected_unmapped.contains(&(area_id as u32)))
    {
        return Err(invalid("地块图集未覆盖全部已映射地块"));
    }
    Ok(NativeRuntimeMap {
        areas: area_records,
        adjacency: adjacency_rows,
        area_ids,
    })
}

pub fn inspect_native_map_visual_manifest(
    root: &Path,
    map: &NativeMapVisualMetadata,
) -> Result<MapVisualManifest, CommandError> {
    let mut overview = inspect_native_map_visual_overview(root, map)?;
    let mut texture_dimensions = BTreeMap::new();
    let columns = map.width.div_ceil(MAP_TILE_SIZE);
    let rows = map.height.div_ceil(MAP_TILE_SIZE);
    let tile_count = columns
        .checked_mul(rows)
        .ok_or_else(|| invalid("地图背景瓦片数量计算溢出"))?;
    let first_background = root.join(crate::background_texture::resolve(root, map.map_id, 1));
    let background_available = first_background.is_file();
    if overview.is_none() && background_available {
        
        
        
        let (pixel_width, pixel_height) = crate::native_source::map_overview_dimensions(map.width, map.height)?;
        overview = Some(MapVisualOverview {
            asset_key: format!("maps/{}/assets/minimap-overview.webp", map.map_id),
            pixel_width,
            pixel_height,
        });
    }
    if let Some(overview) = &overview {
        texture_dimensions.insert(overview.asset_key.clone(), [overview.pixel_width, overview.pixel_height]);
    }
    let mut background_tiles = Vec::with_capacity(if background_available {
        tile_count as usize
    } else {
        0
    });
    if background_available {
        let tiles = (0..tile_count).collect::<Vec<_>>();
        crate::resource_parallel::for_each_bounded(&tiles, 16 * 1024 * 1024, 16, |&zero_based| {
            let index = zero_based + 1;
            let x = (zero_based % columns) * MAP_TILE_SIZE;
            let y = (zero_based / columns) * MAP_TILE_SIZE;
            let asset_key = crate::background_texture::resolve(root, map.map_id, index);
            let density = crate::background_texture::density(&asset_key);
            validate_regular_file(&root.join(&asset_key))?;
            validate_background_dimensions(&root.join(&asset_key), density)?;
            Ok((density, MapVisualBackgroundTile {
                asset_key,
                x,
                y,
                width: MAP_TILE_SIZE.min(map.width - x),
                height: MAP_TILE_SIZE.min(map.height - y),
                texture_x: MAP_TILE_TEXTURE_OFFSET * density,
                texture_y: MAP_TILE_TEXTURE_OFFSET * density,
            }))
        }, |_, (density, tile)| {
            texture_dimensions.insert(tile.asset_key.clone(), [512 * density, 512 * density]);
            background_tiles.push(tile);
            Ok(())
        })?;
    }

    let mut descriptor_paths = Vec::new();
    for entry in fs::read_dir(root).map_err(|error| read_error(root, error))? {
        let entry = entry.map_err(|error| read_error(root, error))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Some(order) = parse_zone_descriptor_name(&name, map.map_id) else {
            continue;
        };
        descriptor_paths.push((order, name, entry.path()));
    }
    descriptor_paths.sort_by_key(|left| left.0);
    let mut covered = vec![false; map.area_count as usize];
    let mut area_atlases = Vec::with_capacity(descriptor_paths.len());
    crate::resource_parallel::for_each_bounded(&descriptor_paths, 16 * 1024 * 1024, 16, |(_, descriptor_name, descriptor_path)| {
        validate_regular_file(&descriptor_path)?;
        let source = fs::read_to_string(&descriptor_path)
            .map_err(|error| read_error(&descriptor_path, error))?;
        reject_unsafe_xml(&source, "地块图集 XML")?;
        let asset_key = atlas_texture_name(&source, &descriptor_name)?;
        let expected_texture = descriptor_name
            .strip_suffix(".xml")
            .map(|stem| format!("{stem}.webp"))
            .ok_or_else(|| invalid("地块图集描述文件扩展名无效"))?;
        if asset_key != expected_texture {
            return Err(invalid(format!(
                "地块图集 {descriptor_name} 引用了非配对纹理 {asset_key}"
            )));
        }
        validate_regular_file(&root.join(&asset_key))?;
        let mut page_covered = vec![false; map.area_count as usize];
        let frames = parse_visual_area_frames(&source, map.area_count, &mut page_covered)?;
        let (width, height) = image::image_dimensions(root.join(&asset_key))
            .map_err(|error| invalid(format!("无法读取地块图集尺寸：{error}")))?;
        Ok(([width, height], MapVisualAreaAtlas { asset_key, frames }))
    }, |_, (dimensions, atlas)| {
        for frame in &atlas.frames {
            if std::mem::replace(&mut covered[frame.area_id as usize], true) {
                return Err(invalid("地块图集重复声明地块"));
            }
        }
        texture_dimensions.insert(atlas.asset_key.clone(), dimensions);
        area_atlases.push(atlas);
        Ok(())
    })?;

    Ok(MapVisualManifest {
        texture_dimensions,
        map_id: map.map_id,
        width: map.width,
        height: map.height,
        display_bounds: display_bounds::inspect(root, map, &background_tiles)?,
        overview,
        background_tiles,
        area_atlases,
        retained_background: None,
    })
}

fn inspect_native_map_visual_overview(
    root: &Path,
    map: &NativeMapVisualMetadata,
) -> Result<Option<MapVisualOverview>, CommandError> {
    let asset_key = format!("maps/{}/assets/minimap-overview.webp", map.map_id);
    let path = root.join(&asset_key);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(read_error(&path, error)),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid(format!(
            "地图概览资源不是普通文件：{}",
            path.display()
        )));
    }
    if metadata.len() == 0 || metadata.len() > MAX_OVERVIEW_ASSET_BYTES as u64 {
        return Err(invalid("地图概览资源为空或超过 16 MiB 安全上限"));
    }
    validate_webp(&path)?;
    let (pixel_width, pixel_height) = image::image_dimensions(&path)
        .map_err(|error| invalid(format!("无法读取地图概览尺寸 {}：{error}", path.display())))?;
    let pixel_count = u64::from(pixel_width)
        .checked_mul(u64::from(pixel_height))
        .ok_or_else(|| invalid("地图概览像素数量计算溢出"))?;
    let aspect_delta = (u64::from(pixel_width) * u64::from(map.height))
        .abs_diff(u64::from(pixel_height) * u64::from(map.width));
    let aspect_tolerance = u64::from(map.width) + u64::from(map.height);
    if pixel_width == 0
        || pixel_height == 0
        || pixel_width > MAP_OVERVIEW_MAX_DIMENSION
        || pixel_height > MAP_OVERVIEW_MAX_DIMENSION
        || pixel_count > MAP_OVERVIEW_MAX_PIXELS
        || aspect_delta > aspect_tolerance
    {
        return Err(invalid(format!(
            "地图 {} 的概览尺寸 {pixel_width}x{pixel_height} 与地图几何或像素预算不一致",
            map.map_id
        )));
    }
    Ok(Some(MapVisualOverview {
        asset_key,
        pixel_width,
        pixel_height,
    }))
}

pub fn read_native_map_visual_asset(
    root: &Path,
    map: &NativeMapVisualMetadata,
    asset_key: &str,
) -> Result<Vec<u8>, CommandError> {
    let overview_key = format!("maps/{}/assets/minimap-overview.webp", map.map_id);
    let overview_valid = asset_key == overview_key;
    if asset_key.is_empty()
        || asset_key.trim() != asset_key
        || asset_key.len() > 128
        || asset_key
            .bytes()
            .any(|byte| matches!(byte, b'\\' | b'\0'))
        || (asset_key.contains('/') && !overview_valid)
    {
        return Err(invalid("地图渲染资源键无效"));
    }
    let background_count = map
        .width
        .div_ceil(MAP_TILE_SIZE)
        .checked_mul(map.height.div_ceil(MAP_TILE_SIZE))
        .ok_or_else(|| invalid("地图背景瓦片数量计算溢出"))?;
    let background_valid = parse_background_texture_name(asset_key, map.map_id)
        .is_some_and(|index| (1..=background_count).contains(&index));
    let zone_valid = if parse_zone_texture_name(asset_key, map.map_id).is_some() {
        let descriptor_name = format!("{}.xml", asset_key.trim_end_matches(".webp"));
        let descriptor_path = root.join(descriptor_name);
        validate_regular_file(&descriptor_path)?;
        let source = fs::read_to_string(&descriptor_path)
            .map_err(|error| read_error(&descriptor_path, error))?;
        reject_unsafe_xml(&source, "地块图集 XML")?;
        atlas_texture_name(&source, "地块图集").is_ok_and(|name| name == asset_key)
    } else {
        false
    };
    if !overview_valid && !background_valid && !zone_valid {
        return Err(invalid("请求的文件不属于当前地图的渲染资源白名单"));
    }

    if overview_valid {
        match fs::symlink_metadata(root.join(asset_key)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let bytes = crate::native_source::render_map_overview(root, map.map_id, map.width, map.height)?;
                if bytes.is_empty() || bytes.len() > MAX_OVERVIEW_ASSET_BYTES {
                    return Err(invalid("地图概览资源为空或超过 16 MiB 安全上限"));
                }
                return Ok(bytes);
            }
            Err(error) => return Err(read_error(&root.join(asset_key), error)),
            Ok(_) => {}
        }
    }

    read_native_map_visual_webp(
        root,
        asset_key,
        if overview_valid {
            MAX_OVERVIEW_ASSET_BYTES
        } else {
            MAX_VISUAL_ASSET_BYTES
        },
    )
}

pub fn native_map_visual_area_source_identity(
    root: &Path,
    map: &NativeMapVisualMetadata,
) -> Result<[u8; 32], CommandError> {
    let manifest = inspect_native_map_visual_manifest(root, map)?;
    let mut digest = new_area_source_digest(manifest.area_atlases.len());
    for atlas in &manifest.area_atlases {
        let bytes =
            read_native_map_visual_webp(root, &atlas.asset_key, MAX_VISUAL_ASSET_BYTES)?;
        update_area_source_digest(&mut digest, atlas, &bytes);
    }
    Ok(digest.finalize().into())
}

fn new_area_source_digest(atlas_count: usize) -> Sha256 {
    let mut digest = Sha256::new();
    digest.update(b"conquering-editor-map-area-mask-visual-source");
    digest.update((atlas_count as u64).to_le_bytes());
    digest
}

fn update_area_source_digest(digest: &mut Sha256, atlas: &MapVisualAreaAtlas, bytes: &[u8]) {
    digest.update((atlas.asset_key.len() as u64).to_le_bytes());
    digest.update(atlas.asset_key.as_bytes());
    digest.update((atlas.frames.len() as u64).to_le_bytes());
    for frame in &atlas.frames {
        digest.update(frame.area_id.to_le_bytes());
        digest.update(frame.x.to_le_bytes());
        digest.update(frame.y.to_le_bytes());
        digest.update(frame.width.to_le_bytes());
        digest.update(frame.height.to_le_bytes());
        digest.update(frame.reference_x.to_le_bytes());
        digest.update(frame.reference_y.to_le_bytes());
        digest.update(frame.render_scale_units.to_le_bytes());
    }
    digest.update((bytes.len() as u64).to_le_bytes());
    digest.update(bytes);
}

fn read_native_map_visual_webp(
    root: &Path,
    asset_key: &str,
    maximum_bytes: usize,
) -> Result<Vec<u8>, CommandError> {
    let path = root.join(asset_key);
    validate_regular_file(&path)?;
    let metadata = fs::metadata(&path).map_err(|error| read_error(&path, error))?;
    if metadata.len() == 0 || metadata.len() > maximum_bytes as u64 {
        return Err(invalid(format!(
            "地图渲染资源为空或超过 {} MiB 安全上限",
            maximum_bytes / (1024 * 1024)
        )));
    }
    let bytes = fs::read(&path).map_err(|error| read_error(&path, error))?;
    validate_webp_bytes(&bytes, &path)?;
    Ok(bytes)
}

pub fn render_native_map_visual_area_mask(
    root: &Path,
    map: &NativeMapVisualGeometry,
) -> Result<Vec<u8>, CommandError> {
    let byte_length = usize::try_from(map.metadata.width)
        .ok()
        .and_then(|width| {
            usize::try_from(map.metadata.height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(2))
        .filter(|bytes| *bytes <= MAX_AREA_MASK_BYTES)
        .ok_or_else(|| invalid("地图真实地块蒙版超过 128 MiB 安全上限"))?;
    let manifest = inspect_native_map_visual_manifest(root, &map.metadata)?;
    let encode_coverage = map
        .area_bounds
        .keys()
        .all(|area_id| area_id.saturating_add(1) <= u32::from(PACKED_AREA_ID_MASK));
    let mut mask = vec![0u8; byte_length];

    decode_and_composite_area_atlases(
        root,
        map,
        &manifest.area_atlases,
        &mut mask,
        encode_coverage,
    )?;
    Ok(mask)
}

fn decode_and_composite_area_atlases(
    root: &Path,
    map: &NativeMapVisualGeometry,
    atlases: &[MapVisualAreaAtlas],
    mask: &mut [u8],
    encode_coverage: bool,
) -> Result<(), CommandError> {
    if atlases.is_empty() {
        return Ok(());
    }
    let worker_count = thread::available_parallelism()
        .map(|parallelism| parallelism.get())
        .unwrap_or(1)
        .min(MAX_AREA_ATLAS_DECODE_WORKERS)
        .min(atlases.len());
    for batch in atlases.chunks(worker_count) {
        let decoded = thread::scope(|scope| {
            let handles = batch
                .iter()
                .map(|atlas| scope.spawn(move || decode_area_atlas(root, atlas)))
                .collect::<Vec<_>>();
            let mut decoded = Vec::with_capacity(handles.len());
            let mut first_error = None;
            for handle in handles {
                match handle.join() {
                    Ok(Ok(texture)) if first_error.is_none() => decoded.push(texture),
                    Ok(Ok(_)) => {}
                    Ok(Err(error)) if first_error.is_none() => first_error = Some(error),
                    Ok(Err(_)) => {}
                    Err(_) if first_error.is_none() => {
                        first_error = Some(CommandError::internal(
                            "地块图集并行解码线程意外终止",
                        ));
                    }
                    Err(_) => {}
                }
            }
            first_error.map_or(Ok(decoded), Err)
        })?;

        for (atlas, texture) in batch.iter().zip(decoded) {
            composite_area_atlas(mask, map, atlas, &texture, encode_coverage)?;
        }
    }
    Ok(())
}

fn decode_area_atlas(
    root: &Path,
    atlas: &MapVisualAreaAtlas,
) -> Result<RgbaImage, CommandError> {
    let bytes = read_area_atlas_bytes(root, atlas)?;
    let texture = crate::map_webp::decode(&bytes)
        .map_err(|error| invalid(format!("无法解码地块图集 {}：{error}", atlas.asset_key)))?
        .into_rgba8();
    if texture.width() != ATLAS_SIZE as u32 || texture.height() != ATLAS_SIZE as u32 {
        return Err(invalid("地块图集的解码尺寸不是 1024x1024"));
    }
    Ok(texture)
}

fn read_area_atlas_bytes(root: &Path, atlas: &MapVisualAreaAtlas) -> Result<Vec<u8>, CommandError> {
    let path = root.join(&atlas.asset_key);
    validate_regular_file(&path)?;
    let metadata = fs::metadata(&path).map_err(|error| read_error(&path, error))?;
    if metadata.len() == 0 || metadata.len() > MAX_VISUAL_ASSET_BYTES as u64 {
        return Err(invalid("地块图集为空或超过 4 MiB 安全上限"));
    }
    let bytes = fs::read(&path).map_err(|error| read_error(&path, error))?;
    validate_webp_bytes(&bytes, &path)?;
    let dimensions = webp::BitstreamFeatures::new(&bytes)
        .ok_or_else(|| invalid("地块图集 WebP 文件头无效"))?;
    if dimensions.width() != ATLAS_SIZE as u32 || dimensions.height() != ATLAS_SIZE as u32 {
        return Err(invalid("地块图集尺寸不是 1024x1024"));
    }
    Ok(bytes)
}

fn composite_area_atlas(
    mask: &mut [u8],
    map: &NativeMapVisualGeometry,
    atlas: &MapVisualAreaAtlas,
    texture: &RgbaImage,
    encode_coverage: bool,
) -> Result<(), CommandError> {
    for frame in &atlas.frames {
        let area = map
            .area_bounds
            .get(&frame.area_id)
            .ok_or_else(|| invalid(format!("地块蒙版引用了不存在的地块 {}", frame.area_id)))?;
        for (origin_x, origin_y) in area_mask_region::frame_origins(map, area, frame) {
        composite_area_frame(
            mask,
            map.metadata.width,
            map.metadata.height,
            texture,
            frame,
            origin_x,
            origin_y,
            encode_coverage,
        )?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn composite_area_frame(
    mask: &mut [u8],
    map_width: u32,
    map_height: u32,
    atlas: &RgbaImage,
    frame: &MapVisualAreaFrame,
    origin_x: f64,
    origin_y: f64,
    encode_coverage: bool,
) -> Result<(), CommandError> {
    if !origin_x.is_finite() || !origin_y.is_finite() {
        return Err(invalid("地块蒙版世界坐标不是有限数"));
    }
    let encoded_id = frame
        .area_id
        .checked_add(1)
        .and_then(|value| u16::try_from(value).ok())
        .ok_or_else(|| invalid(format!("地块 {} 超出 RG16 蒙版编码范围", frame.area_id)))?;
    if encode_coverage && encoded_id > PACKED_AREA_ID_MASK {
        return Err(invalid(format!("地块 {} 超出带覆盖率蒙版编码范围", frame.area_id)));
    }

    let rounded_x = origin_x.round();
    let rounded_y = origin_y.round();
    let snap_origin = (origin_x - rounded_x).abs() <= 0.000_001
        && (origin_y - rounded_y).abs() <= 0.000_001;
    
    let origin_x = if snap_origin { rounded_x } else { origin_x };
    let origin_y = if snap_origin { rounded_y } else { origin_y };
    if frame.render_scale_units == domain::MAP_VISUAL_SCALE_UNITS
        && snap_origin {
        let origin_x = rounded_x as i64;
        let origin_y = rounded_y as i64;
        for source_y in 0..frame.height {
            let target_y = origin_y + i64::from(source_y);
            if target_y < 0 || target_y >= i64::from(map_height) {
                continue;
            }
            for source_x in 0..frame.width {
                let target_x = origin_x + i64::from(source_x);
                if target_x < 0 || target_x >= i64::from(map_width) {
                    continue;
                }
                let alpha = atlas.get_pixel(frame.x + source_x, frame.y + source_y)[3];
                write_area_mask_pixel(
                    mask,
                    map_width,
                    target_x as u32,
                    target_y as u32,
                    encoded_id,
                    alpha,
                    encode_coverage,
                );
            }
        }
        return Ok(());
    }

    let left = origin_x.floor() as i64;
    let top = origin_y.floor() as i64;
    let right = (origin_x + f64::from(frame.width) * frame.render_scale()).ceil() as i64;
    let bottom = (origin_y + f64::from(frame.height) * frame.render_scale()).ceil() as i64;
    for target_y in top.max(0)..bottom.min(i64::from(map_height)) {
        for target_x in left.max(0)..right.min(i64::from(map_width)) {
            let source_x = target_x as f64 - origin_x;
            let source_y = target_y as f64 - origin_y;
            let alpha = sample_frame_alpha(atlas, frame, source_x, source_y);
            write_area_mask_pixel(
                mask,
                map_width,
                target_x as u32,
                target_y as u32,
                encoded_id,
                alpha,
                encode_coverage,
            );
        }
    }
    Ok(())
}

trait AreaAlphaTexture {
    fn alpha(&self, x: u32, y: u32) -> u8;
}

impl AreaAlphaTexture for RgbaImage {
    fn alpha(&self, x: u32, y: u32) -> u8 {
        self.get_pixel(x, y)[3]
    }
}

fn sample_frame_alpha(
    atlas: &impl AreaAlphaTexture,
    frame: &MapVisualAreaFrame,
    source_x: f64,
    source_y: f64,
) -> u8 {
    let source_x = source_x / frame.render_scale();
    let source_y = source_y / frame.render_scale();
    let left = source_x.floor() as i64;
    let top = source_y.floor() as i64;
    let fraction_x = source_x - left as f64;
    let fraction_y = source_y - top as f64;
    let alpha = |x: i64, y: i64| -> f64 {
        if x < 0 || y < 0 || x >= i64::from(frame.width) || y >= i64::from(frame.height) {
            return 0.0;
        }
        f64::from(atlas.alpha(frame.x + x as u32, frame.y + y as u32))
    };
    if fraction_x == 0.0 && fraction_y == 0.0 {
        return alpha(left, top) as u8;
    }
    let top_alpha = alpha(left, top) * (1.0 - fraction_x)
        + alpha(left + 1, top) * fraction_x;
    let bottom_alpha = alpha(left, top + 1) * (1.0 - fraction_x)
        + alpha(left + 1, top + 1) * fraction_x;
    (top_alpha * (1.0 - fraction_y) + bottom_alpha * fraction_y)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn write_area_mask_pixel(
    mask: &mut [u8],
    map_width: u32,
    x: u32,
    y: u32,
    encoded_id: u16,
    alpha: u8,
    encode_coverage: bool,
) {
    if alpha == 0 {
        return;
    }
    let offset = (y as usize * map_width as usize + x as usize) * 2;
    let packed = if encode_coverage {
        let coverage = ((u16::from(alpha) * 15 + 127) / 255).max(1);
        let existing = u16::from_le_bytes([mask[offset], mask[offset + 1]]);
        if coverage < (existing >> PACKED_AREA_COVERAGE_SHIFT) {
            return;
        }
        (coverage << PACKED_AREA_COVERAGE_SHIFT) | encoded_id
    } else {
        if alpha < 128 {
            return;
        }
        encoded_id
    };
    let bytes = packed.to_le_bytes();
    mask[offset] = bytes[0];
    mask[offset + 1] = bytes[1];
}

fn parse_visual_area_frames(
    source: &str,
    area_count: u32,
    covered: &mut [bool],
) -> Result<Vec<MapVisualAreaFrame>, CommandError> {
    let mut cursor = 0usize;
    let mut frames = Vec::new();
    while let Some(relative) = source[cursor..].find("<Image") {
        let start = cursor + relative;
        let after_name = source.as_bytes().get(start + 6).copied();
        if after_name.is_some_and(|byte| !byte.is_ascii_whitespace() && byte != b'>') {
            cursor = start + 6;
            continue;
        }
        let end = source[start..]
            .find('>')
            .map(|relative| start + relative)
            .ok_or_else(|| invalid("地块图集 Image 标签未闭合"))?;
        let tag = &source[start..=end];
        let name = attribute(tag, "name").ok_or_else(|| invalid("地块图集条目缺少 name"))?;
        let area_id = name
            .strip_suffix(".png")
            .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|value| *value < area_count)
            .ok_or_else(|| invalid("地块图集条目名称无效"))?;
        let x = visual_u32_attribute(tag, "x", 0)?;
        let y = visual_u32_attribute(tag, "y", 0)?;
        let width = visual_u32_attribute(tag, "w", 1)?;
        let height = visual_u32_attribute(tag, "h", 1)?;
        if x.checked_add(width).is_none_or(|right| right > ATLAS_SIZE as u32)
            || y.checked_add(height).is_none_or(|bottom| bottom > ATLAS_SIZE as u32)
        {
            return Err(invalid("地块图集条目超出纹理范围"));
        }
        let reference_x = visual_i32_attribute(tag, "refx", 0)?;
        let reference_y = visual_i32_attribute(tag, "refy", 0)?;
        let render_scale_units = attribute(tag, "scale")
            .map(crate::native_raster::parse_render_scale).transpose()?
            .unwrap_or(domain::MAP_VISUAL_SCALE_UNITS);
        if covered[area_id as usize] {
            return Err(invalid("地块图集重复声明地块"));
        }
        covered[area_id as usize] = true;
        frames.push(MapVisualAreaFrame {
            area_id,
            x,
            y,
            width,
            height,
            reference_x,
            reference_y,
            render_scale_units,
        });
        cursor = end + 1;
    }
    if frames.is_empty() {
        return Err(invalid("地块图集 XML 不包含 Image 条目"));
    }
    frames.sort_by_key(|frame| frame.area_id);
    Ok(frames)
}

fn atlas_texture_name(source: &str, label: &str) -> Result<String, CommandError> {
    let start = source
        .find("<Texture")
        .ok_or_else(|| invalid(format!("{label} 缺少 Texture 标签")))?;
    let end = source[start..]
        .find('>')
        .map(|relative| start + relative)
        .ok_or_else(|| invalid(format!("{label} Texture 标签未闭合")))?;
    let name = attribute(&source[start..=end], "name")
        .filter(|value| {
            !value.is_empty()
                && value.len() <= 128
                && !value
                    .bytes()
                    .any(|byte| matches!(byte, b'/' | b'\\' | b'\0'))
                && value.ends_with(".webp")
        })
        .ok_or_else(|| invalid(format!("{label} Texture name 无效")))?;
    Ok(name.to_owned())
}

fn visual_u32_attribute(tag: &str, name: &str, minimum: u32) -> Result<u32, CommandError> {
    attribute(tag, name)
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value >= minimum)
        .ok_or_else(|| invalid(format!("地块图集属性 {name} 无效")))
}

fn visual_i32_attribute(tag: &str, name: &str, fallback: i32) -> Result<i32, CommandError> {
    match attribute(tag, name) {
        Some(value) => value
            .parse::<i32>()
            .map_err(|_| invalid(format!("地块图集属性 {name} 无效"))),
        None => Ok(fallback),
    }
}

fn parse_background_texture_name(name: &str, map_id: u32) -> Option<u32> {
    crate::background_texture::index(name, map_id)
}

fn validate_background_dimensions(path: &Path, density: u32) -> Result<(), CommandError> {
    let file = fs::File::open(path).map_err(|error| read_error(path, error))?;
    let dimensions = image::ImageReader::with_format(std::io::BufReader::new(file), ImageFormat::WebP)
        .into_dimensions().map_err(|error| invalid(format!("背景纹理尺寸无效：{error}")))?;
    if dimensions != (512 * density, 512 * density) {
        return Err(invalid(format!("背景纹理 {} 的尺寸与密度命名不一致", path.display())));
    }
    Ok(())
}

fn parse_zone_descriptor_name(name: &str, map_id: u32) -> Option<(u32, u8)> {
    parse_zone_file_stem(name.strip_suffix(".xml")?, map_id)
}

fn parse_zone_texture_name(name: &str, map_id: u32) -> Option<(u32, u8)> {
    parse_zone_file_stem(name.strip_suffix(".webp")?, map_id)
}

fn parse_zone_file_stem(stem: &str, map_id: u32) -> Option<(u32, u8)> {
    let value = stem.strip_prefix(&format!("m{map_id}_zone"))?;
    let (zone, page) = value
        .split_once('_')
        .map_or((value, "0"), |(zone, page)| (zone, page));
    let zone = zone.parse::<u32>().ok().filter(|value| *value > 0)?;
    let page = page.parse::<u8>().ok().filter(|value| *value <= 2)?;
    Some((zone, page))
}

fn validate_atlas_entries(
    source: &str,
    area_count: u32,
    covered: &mut [bool],
) -> Result<(), CommandError> {
    let mut cursor = 0usize;
    let mut entry_count = 0usize;
    while let Some(relative) = source[cursor..].find("<Image") {
        let start = cursor + relative;
        let after_name = source.as_bytes().get(start + 6).copied();
        if after_name.is_some_and(|byte| !byte.is_ascii_whitespace() && byte != b'>') {
            cursor = start + 6;
            continue;
        }
        let end = source[start..]
            .find('>')
            .map(|relative| start + relative)
            .ok_or_else(|| invalid("地块图集 Image 标签未闭合"))?;
        let tag = &source[start..=end];
        let name = attribute(tag, "name").ok_or_else(|| invalid("地块图集条目缺少 name"))?;
        let area_id = name
            .strip_suffix(".png")
            .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|value| *value < area_count as usize)
            .ok_or_else(|| invalid("地块图集条目名称无效"))?;
        if covered[area_id] {
            return Err(invalid("地块图集重复声明地块"));
        }
        for (name, minimum) in [("x", 0), ("y", 0), ("w", 1), ("h", 1)] {
            let value = attribute(tag, name)
                .and_then(|value| value.parse::<i32>().ok())
                .filter(|value| *value >= minimum)
                .ok_or_else(|| invalid("地块图集坐标或尺寸无效"))?;
            if matches!(name, "x" | "y") && value >= ATLAS_SIZE {
                return Err(invalid("地块图集坐标超出纹理范围"));
            }
        }
        let x = attribute(tag, "x").unwrap().parse::<i32>().unwrap();
        let y = attribute(tag, "y").unwrap().parse::<i32>().unwrap();
        let width = attribute(tag, "w").unwrap().parse::<i32>().unwrap();
        let height = attribute(tag, "h").unwrap().parse::<i32>().unwrap();
        if x.checked_add(width).is_none_or(|right| right > ATLAS_SIZE)
            || y.checked_add(height)
                .is_none_or(|bottom| bottom > ATLAS_SIZE)
        {
            return Err(invalid("地块图集条目超出纹理范围"));
        }
        covered[area_id] = true;
        entry_count += 1;
        cursor = end + 1;
    }
    if entry_count == 0 {
        return Err(invalid("地块图集 XML 不包含 Image 条目"));
    }
    Ok(())
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let pattern = format!("{name}=");
    let start = tag.find(&pattern)? + pattern.len();
    let quote = *tag.as_bytes().get(start)?;
    if !matches!(quote, b'\'' | b'"') {
        return None;
    }
    let value_start = start + 1;
    let end = tag[value_start..].find(char::from(quote))? + value_start;
    Some(&tag[value_start..end])
}

fn validate_regular_file(path: &Path) -> Result<(), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| read_error(path, error))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid(format!(
            "地图运行文件不是普通文件：{}",
            path.display()
        )));
    }
    Ok(())
}

fn validate_webp(path: &Path) -> Result<(), CommandError> {
    let bytes = fs::read(path).map_err(|error| read_error(path, error))?;
    validate_webp_bytes(&bytes, path)
}

fn validate_area_mask_png(
    path: &Path,
    expected_width: u32,
    expected_height: u32,
) -> Result<(), CommandError> {
    let metadata = fs::metadata(path).map_err(|error| read_error(path, error))?;
    if metadata.len() > 64 * 1024 * 1024 {
        return Err(invalid(format!(
            "独立地块遮罩超过 64 MiB：{}",
            path.display()
        )));
    }
    let bytes = fs::read(path).map_err(|error| read_error(path, error))?;
    if image::guess_format(&bytes).ok() != Some(ImageFormat::Png) {
        return Err(invalid(format!(
            "独立地块遮罩不是 PNG：{}",
            path.display()
        )));
    }
    let image = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
        .map_err(|error| invalid(format!("独立地块遮罩无法解码 {}：{error}", path.display())))?;
    if image.width() != expected_width || image.height() != expected_height {
        return Err(invalid(format!(
            "独立地块遮罩尺寸与 area.bin 不一致：{}",
            path.display()
        )));
    }
    Ok(())
}

fn validate_webp_bytes(bytes: &[u8], path: &Path) -> Result<(), CommandError> {
    if bytes.len() < 20
        || &bytes[0..4] != b"RIFF"
        || &bytes[8..12] != b"WEBP"
        || !matches!(&bytes[12..16], b"VP8 " | b"VP8L" | b"VP8X")
    {
        return Err(invalid(format!("WebP 运行时资源无效：{}", path.display())));
    }
    let declared_size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let chunk_size = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
    if declared_size.checked_add(8) != Some(bytes.len())
        || 20usize
            .checked_add(chunk_size)
            .and_then(|value| value.checked_add(chunk_size % 2))
            .is_none_or(|minimum| minimum > bytes.len())
    {
        return Err(invalid(format!(
            "WebP 运行时资源长度无效：{}",
            path.display()
        )));
    }
    Ok(())
}

fn reject_unsafe_xml(source: &str, label: &str) -> Result<(), CommandError> {
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid(format!("{label} 包含不允许的声明")));
    }
    Ok(())
}

fn read_i32(bytes: &[u8], offset: usize) -> Option<i32> {
    bytes
        .get(offset..offset.checked_add(4)?)?
        .try_into()
        .ok()
        .map(i32::from_le_bytes)
}

fn read_error(path: &Path, error: std::io::Error) -> CommandError {
    invalid(format!("无法读取地图运行文件 {}：{error}", path.display()))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE", message, false)
}
