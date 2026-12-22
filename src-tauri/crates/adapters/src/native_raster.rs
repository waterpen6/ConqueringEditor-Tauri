use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use domain::{CanonicalArea, CanonicalMap, CommandError};
use image::{GenericImageView, ImageFormat, RgbaImage};
use quick_xml::{events::Event, Reader};
use webp::Encoder as RuntimeWebpEncoder;

use crate::{
    canonical_map::{encode_native_area_state, NativeAreaStateFiles},
    native_atlas_packing::{
        pack_native_atlas_pages, NativeAtlasPackItem, NATIVE_ATLAS_PADDING, NATIVE_ATLAS_SIZE,
    },
    native_package::{NativePackageContract, NativePackageMapManifestV3, MAX_ENTRY_BYTES},
};

const ATLAS_SIZE: u32 = NATIVE_ATLAS_SIZE;
const ATLAS_PADDING: u32 = NATIVE_ATLAS_PADDING;
const MAX_SPRITE_EDGE: u32 = ATLAS_SIZE - ATLAS_PADDING * 2;
const MAX_ATLAS_PAGES: usize = 512;
const RUNTIME_WEBP_QUALITY: f32 = 100.0;
const RENDER_SCALE_UNITS: u64 = domain::MAP_VISUAL_SCALE_UNITS;

mod resize;
mod sprite_source;
mod reference_layout;
use sprite_source::AreaSpriteSource;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeRasterAtlasStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeRasterStateFiles {
    pub area: NativeAreaStateFiles,
    pub mark_relative_path: String,
    pub mark_bytes: Vec<u8>,
    pub atlas_files: Vec<NativeRasterAtlasStateFile>,
}

pub fn validate_native_raster_edit_support(
    root: &Path,
    contract: &NativePackageContract,
    map: &CanonicalMap,
) -> Result<(), CommandError> {
    let descriptor = native_v3_map(contract, map.map_id)?;
    validate_map_identity(map, map, descriptor, false)?;
    let pages = load_atlas_pages(root, descriptor, map)?;
    index_area_sprites(&pages, map)?;
    let reference_aware = reference_layout::required(&pages, map)?;
    for page in pages.values() {
        if reference_aware {
            reference_layout::pack_page(page, map, map, &BTreeSet::new())?;
        } else {
            pack_atlas_page(page, map)?;
        }
    }
    Ok(())
}

pub(crate) fn validate_native_map_resize_support(
    root: &Path, contract: &NativePackageContract, map: &CanonicalMap,
) -> Result<(), CommandError> {
    let descriptor = native_v3_map(contract, map.map_id)?;
    validate_map_identity(map, map, descriptor, false)?;
    let pages = load_atlas_pages(root, descriptor, map)?;
    index_area_sprites(&pages, map)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct AtlasPageKey {
    zone: u32,
    page: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtlasDialect {
    TextureImages,
    TextureAtlas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AtlasPlacement {
    area_id: u32,
    name_width: u8,
    include_reference: bool,
    ref_x: i32,
    ref_y: i32,
    include_render_scale: bool,
    render_scale_units: u64,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

#[derive(Debug)]
struct AtlasPage {
    key: AtlasPageKey,
    dialect: AtlasDialect,
    declaration: Option<Vec<u8>>,
    xml_path: String,
    webp_path: String,
    placements: Vec<AtlasPlacement>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IntegerBounds {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    wraps_x: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpriteLayout {
    width: u32,
    height: u32,
    render_scale_units: u64,
}

pub fn encode_native_raster_state(
    root: &Path,
    contract: &NativePackageContract,
    before_map: &CanonicalMap,
    after_map: &CanonicalMap,
    affected_area_ids: &[u32],
) -> Result<NativeRasterStateFiles, CommandError> {
    encode_native_raster_state_inner(
        root,
        contract,
        before_map,
        after_map,
        affected_area_ids,
        false,
    )
}

pub fn encode_native_map_resize_state(
    root: &Path,
    contract: &NativePackageContract,
    before_map: &CanonicalMap,
    after_map: &CanonicalMap,
    affected_area_ids: &[u32],
) -> Result<NativeRasterStateFiles, CommandError> {
    let descriptor = native_v3_map(contract, after_map.map_id)?;
    validate_map_identity(before_map, after_map, descriptor, true)?;
    validate_affected_areas(before_map, after_map, affected_area_ids)?;
    resize::encode(root, descriptor, before_map, after_map)
}

fn encode_native_raster_state_inner(
    root: &Path,
    contract: &NativePackageContract,
    before_map: &CanonicalMap,
    after_map: &CanonicalMap,
    affected_area_ids: &[u32],
    allow_resize: bool,
) -> Result<NativeRasterStateFiles, CommandError> {
    let descriptor = native_v3_map(contract, after_map.map_id)?;
    validate_map_identity(before_map, after_map, descriptor, allow_resize)?;
    let affected = validate_affected_areas(before_map, after_map, affected_area_ids)?;
    let pages = load_atlas_pages(root, descriptor, before_map)?;
    let mut old_sprites = AreaSpriteSource::new(root, &pages, before_map)?;
    let reference_aware = reference_layout::required(&pages, before_map)?;
    let mut atlas_files = Vec::with_capacity(pages.len() * 2);

    for page in pages.values() {
        if reference_aware && !page.placements.iter().any(|p| affected.contains(&p.area_id)) {
            continue;
        }
        let placements = if reference_aware {
            reference_layout::pack_page(page, before_map, after_map, &affected)?
        } else {
            pack_atlas_page(page, after_map)?
        };
        let mut texture = RgbaImage::new(ATLAS_SIZE, ATLAS_SIZE);
        for placement in &placements {
            let after_area = after_map
                .areas
                .get(&placement.area_id)
                .ok_or_else(|| invalid(format!("目标图缺少地块 {}", placement.area_id)))?;
            let sprite = if affected.contains(&placement.area_id) {
                if reference_aware {
                    reference_layout::rebuild(&mut old_sprites, before_map, after_map, placement)?
                } else {
                    rebuild_area_sprite(&mut old_sprites, before_map, after_map, after_area, placement)?
                }
            } else {
                old_sprites
                    .get(placement.area_id)?
                    .to_image()
            };
            if sprite.width() != placement.width || sprite.height() != placement.height {
                return Err(invalid(format!(
                    "地图 {} 地块 {} 的图集像素尺寸与更新后边界不一致",
                    after_map.map_id, placement.area_id
                )));
            }
            image::imageops::overlay(
                &mut texture,
                &sprite,
                i64::from(placement.x),
                i64::from(placement.y),
            );
        }
        let xml = encode_atlas_xml(
            &page.webp_path,
            page.dialect,
            page.declaration.as_deref(),
            &placements,
        );
        let webp = encode_runtime_webp(&texture)?;
        atlas_files.push(NativeRasterAtlasStateFile {
            relative_path: page.xml_path.clone(),
            bytes: xml,
        });
        atlas_files.push(NativeRasterAtlasStateFile {
            relative_path: page.webp_path.clone(),
            bytes: webp,
        });
    }

    let first_area = after_map
        .areas
        .values()
        .next()
        .ok_or_else(|| invalid(format!("地图 {} 没有可编码地块", after_map.map_id)))?;
    let area = encode_native_area_state(after_map, first_area)?.preserve_source_tax(root)?;
    Ok(NativeRasterStateFiles {
        area,
        mark_relative_path: format!("areamark{}.raw", after_map.map_id),
        mark_bytes: encode_area_mark(after_map)?,
        atlas_files,
    })
}

fn pack_atlas_page(
    page: &AtlasPage,
    map: &CanonicalMap,
) -> Result<Vec<AtlasPlacement>, CommandError> {
    let items = page
        .placements
        .iter()
        .map(|placement| {
            let area = map.areas.get(&placement.area_id).ok_or_else(|| {
                invalid(format!(
                    "地图 {} 的图集引用了不存在的地块 {}",
                    map.map_id, placement.area_id
                ))
            })?;
            let bounds = integer_bounds(map, area)?;
            let layout = sprite_layout(bounds);
            Ok(NativeAtlasPackItem {
                key: placement.area_id,
                width: layout.width,
                height: layout.height,
            })
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    let packed = pack_native_atlas_pages(&items, 1, NATIVE_ATLAS_PADDING).map_err(|error| {
        CommandError::new(
            "NATIVE_RASTER_ATLAS_CAPACITY_EXCEEDED",
            format!(
                "地图 {} 的图集 zone {} page {} 无法在现有 1024x1024 页面内无损容纳地块：{}",
                map.map_id, page.key.zone, page.key.page, error.message
            ),
            false,
        )
    })?;
    packed
        .into_iter()
        .map(|placement| {
            let source = page
                .placements
                .iter()
                .find(|source| source.area_id == placement.key)
                .ok_or_else(|| invalid("图集重排结果引用未知地块"))?;
            let area = map
                .areas
                .get(&placement.key)
                .ok_or_else(|| invalid("图集重排结果引用不存在的地块"))?;
            let layout = sprite_layout(integer_bounds(map, area)?);
            Ok(AtlasPlacement {
                area_id: placement.key,
                name_width: source.name_width,
                include_reference: source.include_reference,
                ref_x: 0,
                ref_y: 0,
                include_render_scale: layout.render_scale_units > RENDER_SCALE_UNITS,
                render_scale_units: layout.render_scale_units,
                x: placement.x,
                y: placement.y,
                width: placement.width,
                height: placement.height,
            })
        })
        .collect()
}

fn native_v3_map(
    contract: &NativePackageContract,
    map_id: u32,
) -> Result<&NativePackageMapManifestV3, CommandError> {
    contract
        .v3_manifest()
        .ok_or_else(|| {
            CommandError::new(
                "UNSUPPORTED_CAPABILITY",
                "native v1-v2 缺少可验证编辑元数据，栅格写回只对完整 native-v3/v4 开放",
                false,
            )
        })?
        .maps
        .iter()
        .find(|map| map.map_id == map_id)
        .ok_or_else(|| invalid(format!("native-v3/v4 清单缺少地图 {map_id}")))
}

fn validate_map_identity(
    before: &CanonicalMap,
    after: &CanonicalMap,
    descriptor: &NativePackageMapManifestV3,
    allow_resize: bool,
) -> Result<(), CommandError> {
    if before.map_id != after.map_id
        || after.map_id != descriptor.map_id
        || (!allow_resize && before.width != after.width)
        || (!allow_resize && before.height != after.height)
        || before.grid_size != after.grid_size
        || before.wrap_x != after.wrap_x
        || before.areas.keys().ne(after.areas.keys())
        || before.width != descriptor.width
        || before.height != descriptor.height
        || after.grid_size != descriptor.grid_size
        || after.areas.len() != descriptor.area_count as usize
    {
        return Err(invalid(
            "native 栅格写回期间地图身份、尺寸或地块集合发生变化",
        ));
    }
    Ok(())
}

fn validate_affected_areas(
    before: &CanonicalMap,
    after: &CanonicalMap,
    affected_area_ids: &[u32],
) -> Result<BTreeSet<u32>, CommandError> {
    let affected = affected_area_ids.iter().copied().collect::<BTreeSet<_>>();
    if affected.is_empty() || affected.len() != affected_area_ids.len() {
        return Err(invalid("native 栅格写回的受影响地块列表为空或包含重复项"));
    }
    for area_id in &affected {
        if !before.areas.contains_key(area_id) || !after.areas.contains_key(area_id) {
            return Err(invalid(format!("native 栅格写回引用未知地块 {area_id}")));
        }
    }
    Ok(affected)
}

fn load_atlas_pages(
    root: &Path,
    descriptor: &NativePackageMapManifestV3,
    map: &CanonicalMap,
) -> Result<BTreeMap<AtlasPageKey, AtlasPage>, CommandError> {
    let runtime = descriptor
        .files
        .runtime
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut pages = BTreeMap::new();
    for xml_path in descriptor
        .files
        .runtime
        .iter()
        .filter(|path| path.starts_with(&format!("m{}_zone", map.map_id)) && path.ends_with(".xml"))
    {
        let Some(key) = parse_atlas_page_key(xml_path, map.map_id) else {
            return Err(invalid(format!(
                "native 运行时清单包含未知 XML：{xml_path}"
            )));
        };
        if pages.len() >= MAX_ATLAS_PAGES {
            return Err(limit(format!(
                "地图 {} 的地块图集页面超过 {MAX_ATLAS_PAGES}",
                map.map_id
            )));
        }
        let webp_path = xml_path
            .strip_suffix(".xml")
            .expect("已过滤 XML 后缀")
            .to_owned()
            + ".webp";
        if !runtime.contains(&webp_path) {
            return Err(invalid(format!(
                "地块图集 {xml_path} 缺少配对纹理 {webp_path}"
            )));
        }
        let xml_bytes = read_regular_file(root, xml_path)?;
        let xml = String::from_utf8(xml_bytes)
            .map_err(|_| invalid(format!("地块图集 {xml_path} 必须使用 UTF-8")))?;
        let parsed = parse_atlas_xml(&xml, &webp_path, map.area_count())?;
        let page = AtlasPage {
            key,
            dialect: parsed.dialect,
            declaration: parsed.declaration,
            xml_path: xml_path.clone(),
            webp_path,
            placements: parsed.placements,
        };
        
        
        drop(read_atlas_texture(root, &page)?);
        if pages.insert(key, page).is_some() {
            return Err(invalid(format!(
                "地图 {} 重复声明图集 zone {} page {}",
                map.map_id, key.zone, key.page
            )));
        }
    }
    if pages.is_empty() {
        return Err(invalid(format!("地图 {} 缺少地块图集页面", map.map_id)));
    }
    Ok(pages)
}

fn read_atlas_texture(root: &Path, page: &AtlasPage) -> Result<RgbaImage, CommandError> {
    let webp_path = &page.webp_path;
    let webp = read_regular_file(root, webp_path)?;
    if image::guess_format(&webp).ok() != Some(ImageFormat::WebP) {
        return Err(invalid(format!("地块图集纹理 {webp_path} 不是 WebP")));
    }
    let dimensions = image::ImageReader::with_format(std::io::Cursor::new(&webp), ImageFormat::WebP)
        .into_dimensions().map_err(|error| invalid(format!("无法读取图集尺寸：{error}")))?;
    if dimensions != (ATLAS_SIZE, ATLAS_SIZE) {
        return Err(invalid(format!("地块图集纹理 {webp_path} 必须为 1024x1024")));
    }
    let texture = crate::map_webp::decode(&webp)
        .map_err(|error| invalid(format!("无法解码地块图集纹理 {webp_path}：{error}")))?
        .into_rgba8();
    if texture.dimensions() != (ATLAS_SIZE, ATLAS_SIZE) {
        return Err(invalid(format!("地块图集纹理 {webp_path} 必须为 1024x1024")));
    }
    validate_declared_atlas_pixels(&page.xml_path, &texture, &page.placements)?;
    Ok(texture)
}

fn validate_declared_atlas_pixels(
    xml_path: &str,
    texture: &RgbaImage,
    placements: &[AtlasPlacement],
) -> Result<(), CommandError> {
    let mut covered = vec![false; (ATLAS_SIZE * ATLAS_SIZE) as usize];
    for placement in placements {
        for y in placement.y..placement.y + placement.height {
            for x in placement.x..placement.x + placement.width {
                let index = (y * ATLAS_SIZE + x) as usize;
                if std::mem::replace(&mut covered[index], true) {
                    return Err(CommandError::new(
                        "NATIVE_RASTER_ATLAS_EXTENSION_BLOCKED",
                        format!(
                            "地块图集 {xml_path} 的 Image 矩形在像素 ({x}, {y}) 重叠，不能证明重排语义"
                        ),
                        false,
                    ));
                }
            }
        }
    }
    for (index, pixel) in texture.pixels().enumerate() {
        
        
        if !covered[index] && pixel.0[3] != 0 {
            let x = index as u32 % ATLAS_SIZE;
            let y = index as u32 / ATLAS_SIZE;
            return Err(CommandError::new(
                "NATIVE_RASTER_ATLAS_EXTENSION_BLOCKED",
                format!("地块图集 {xml_path} 在未声明像素 ({x}, {y}) 包含 RGBA 数据，不能静默丢弃"),
                false,
            ));
        }
    }
    Ok(())
}

fn index_area_sprites(
    pages: &BTreeMap<AtlasPageKey, AtlasPage>,
    map: &CanonicalMap,
) -> Result<BTreeMap<u32, (AtlasPageKey, AtlasPlacement)>, CommandError> {
    let mut sprites = BTreeMap::new();
    for page in pages.values() {
        for placement in &page.placements {
            let area = map
                .areas
                .get(&placement.area_id)
                .ok_or_else(|| invalid(format!("图集引用未知地块 {}", placement.area_id)))?;
            reference_layout::validate_source(placement, integer_bounds(map, area)?)?;
            if sprites.insert(placement.area_id, (page.key, *placement)).is_some() {
                return Err(invalid(format!(
                    "地块图集重复包含地块 {}",
                    placement.area_id
                )));
            }
        }
    }
    let expected = map.areas.keys().copied().collect::<BTreeSet<_>>();
    let actual = sprites.keys().copied().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(invalid(format!(
            "地块图集覆盖与地图地块集合不一致；缺失：{}；多余：{}",
            expected
                .difference(&actual)
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            actual
                .difference(&expected)
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    Ok(sprites)
}

fn rebuild_area_sprite(
    source_sprites: &mut AreaSpriteSource<'_>,
    before_map: &CanonicalMap,
    after_map: &CanonicalMap,
    after_area: &CanonicalArea,
    placement: &AtlasPlacement,
) -> Result<RgbaImage, CommandError> {
    let after = integer_bounds(after_map, after_area)?;
    let grid_size = u32::from(after_map.grid_size);
    let grid_width = after_map.width / grid_size;
    let grid_height = after_map.height / grid_size;
    let before_grid_width = before_map.width / grid_size;
    let before_grid_height = before_map.height / grid_size;
    let mut target = RgbaImage::new(placement.width, placement.height);
    for y in 0..placement.height {
        let logical_y = scaled_sample_coordinate(y, placement.height, after.height);
        let world_y = after
            .y
            .checked_add(logical_y)
            .ok_or_else(|| limit("地块图集世界 y 坐标溢出"))?;
        let cell_y = world_y / grid_size;
        if cell_y >= grid_height {
            return Err(invalid(format!(
                "地块 {} 的新边界越过地图高度",
                after_area.id
            )));
        }
        for x in 0..placement.width {
            let logical_x = scaled_sample_coordinate(x, placement.width, after.width);
            let unwrapped_world_x = after
                .x
                .checked_add(logical_x)
                .ok_or_else(|| limit("地块图集世界 x 坐标溢出"))?;
            let world_x = if after.wraps_x {
                unwrapped_world_x % after_map.width
            } else {
                unwrapped_world_x
            };
            let cell_x = world_x / grid_size;
            if cell_x >= grid_width {
                return Err(invalid(format!(
                    "地块 {} 的新边界越过地图宽度",
                    after_area.id
                )));
            }
            let index = usize::try_from(cell_y * grid_width + cell_x)
                .map_err(|_| limit("地块图集栅格索引超出平台范围"))?;
            if after_map.area_ids.get(index).copied() != Some(after_area.id as i16) {
                continue;
            }
            let before_cell_x = scaled_sample_coordinate(cell_x, grid_width, before_grid_width);
            let before_cell_y = scaled_sample_coordinate(cell_y, grid_height, before_grid_height);
            let before_index = usize::try_from(before_cell_y * before_grid_width + before_cell_x)
                .map_err(|_| limit("变更前地块图集栅格索引超出平台范围"))?;
            let before_owner = before_map
                .area_ids
                .get(before_index)
                .copied()
                .ok_or_else(|| {
                    invalid(format!(
                        "地块 {} 的目标像素无法映射到变更前栅格",
                        after_area.id
                    ))
                })?;
            let before_owner = u32::try_from(before_owner).map_err(|_| {
                CommandError::new(
                    "NATIVE_RASTER_SOURCE_PIXELS_MISSING",
                    format!(
                        "地块 {} 的新区域来自变更前空单元，不能无损继承图集像素",
                        after_area.id
                    ),
                    false,
                )
            })?;
            let before_area = before_map
                .areas
                .get(&before_owner)
                .ok_or_else(|| invalid(format!("变更前栅格引用未知地块 {before_owner}")))?;
            let before_bounds = integer_bounds(before_map, before_area)?;
            let source = source_sprites
                .get(before_owner)?;
            let before_world_x =
                scaled_sample_coordinate(world_x, after_map.width, before_map.width);
            let before_world_y =
                scaled_sample_coordinate(world_y, after_map.height, before_map.height);
            let Some((old_world_x, old_world_y)) =
                horizontal_bounds_offset(before_world_x, before_bounds, before_map.width)
                    .zip(before_world_y.checked_sub(before_bounds.y))
                    .filter(|(old_x, old_y)| {
                        *old_x < before_bounds.width && *old_y < before_bounds.height
                    })
            else {
                return Err(CommandError::new(
                    "NATIVE_RASTER_SOURCE_PIXELS_MISSING",
                    format!(
                        "地块 {} 的目标像素无法从变更前地块 {} 图集中定位",
                        after_area.id, before_owner
                    ),
                    false,
                ));
            };
            let old_x = scaled_sample_coordinate(old_world_x, before_bounds.width, source.width());
            let old_y =
                scaled_sample_coordinate(old_world_y, before_bounds.height, source.height());
            let pixel = source.get_pixel(old_x, old_y);
            target.put_pixel(x, y, pixel);
        }
    }
    if target.pixels().all(|pixel| pixel[3] == 0) {
        return Err(invalid(format!("地块 {} 的重建图集为空", after_area.id)));
    }
    Ok(target)
}

fn integer_bounds(map: &CanonicalMap, area: &CanonicalArea) -> Result<IntegerBounds, CommandError> {
    let x = exact_u32(area.bounds.x, "地块边界 x")?;
    let y = exact_u32(area.bounds.y, "地块边界 y")?;
    let width = exact_positive_u32(area.bounds.width, "地块边界宽度")?;
    let height = exact_positive_u32(area.bounds.height, "地块边界高度")?;
    let right = x.checked_add(width).ok_or_else(|| {
        invalid(format!(
            "地图 {} 地块 {} 的水平边界溢出",
            map.map_id, area.id
        ))
    })?;
    let wraps_x = right > map.width;
    if x >= map.width
        || width > map.width
        || (wraps_x && map.wrap_x != Some(true))
        || y.checked_add(height)
            .is_none_or(|bottom| bottom > map.height)
    {
        return Err(invalid(format!(
            "地图 {} 地块 {} 的边界越界",
            map.map_id, area.id
        )));
    }
    Ok(IntegerBounds {
        x,
        y,
        width,
        height,
        wraps_x,
    })
}

fn horizontal_bounds_offset(world_x: u32, bounds: IntegerBounds, map_width: u32) -> Option<u32> {
    if bounds.wraps_x && world_x < bounds.x {
        map_width.checked_sub(bounds.x)?.checked_add(world_x)
    } else {
        world_x.checked_sub(bounds.x)
    }
}

fn sprite_layout(bounds: IntegerBounds) -> SpriteLayout {
    let render_scale = f64::max(
        1.0,
        f64::max(
            f64::from(bounds.width) / f64::from(MAX_SPRITE_EDGE),
            f64::from(bounds.height) / f64::from(MAX_SPRITE_EDGE),
        ),
    );
    SpriteLayout {
        width: ((f64::from(bounds.width) / render_scale).ceil() as u32).clamp(1, MAX_SPRITE_EDGE),
        height: ((f64::from(bounds.height) / render_scale).ceil() as u32).clamp(1, MAX_SPRITE_EDGE),
        render_scale_units: (render_scale * RENDER_SCALE_UNITS as f64).round() as u64,
    }
}

fn scaled_sample_coordinate(index: u32, source_length: u32, target_length: u32) -> u32 {
    let numerator = (u64::from(index) * 2 + 1) * u64::from(target_length);
    let denominator = u64::from(source_length) * 2;
    u32::try_from(numerator / denominator)
        .unwrap_or(u32::MAX)
        .min(target_length.saturating_sub(1))
}

fn format_render_scale(units: u64) -> String {
    format!(
        "{}.{:08}",
        units / RENDER_SCALE_UNITS,
        units % RENDER_SCALE_UNITS
    )
}

pub(crate) fn parse_render_scale(value: &str) -> Result<u64, CommandError> {
    let scale = value
        .parse::<f64>()
        .map_err(|_| invalid("地块图集 scale 不是有效数字"))?;
    if !scale.is_finite() || !(1.0..=64.0).contains(&scale) {
        return Err(invalid("地块图集 scale 必须位于 1 到 64 之间"));
    }
    Ok((scale * RENDER_SCALE_UNITS as f64).round() as u64)
}

fn exact_u32(value: f64, label: &str) -> Result<u32, CommandError> {
    if !value.is_finite() || value.fract() != 0.0 || value < 0.0 || value > f64::from(u32::MAX) {
        return Err(invalid(format!("{label} 无法无损表达为 u32")));
    }
    Ok(value as u32)
}

fn exact_positive_u32(value: f64, label: &str) -> Result<u32, CommandError> {
    let value = exact_u32(value, label)?;
    if value == 0 {
        return Err(invalid(format!("{label} 必须大于 0")));
    }
    Ok(value)
}

fn encode_area_mark(map: &CanonicalMap) -> Result<Vec<u8>, CommandError> {
    let grid_width = map.width / u32::from(map.grid_size);
    let grid_height = map.height / u32::from(map.grid_size);
    let expected = usize::try_from(u64::from(grid_width) * u64::from(grid_height))
        .map_err(|_| limit("areamark 单元数量超出平台范围"))?;
    if map.area_ids.len() != expected {
        return Err(invalid(format!(
            "地图 {} 的规范栅格长度与尺寸不一致",
            map.map_id
        )));
    }
    let mut bytes = Vec::with_capacity(8 + expected * 2);
    bytes.extend_from_slice(
        &i32::try_from(grid_width)
            .map_err(|_| limit("areamark 宽度超出 i32 范围"))?
            .to_le_bytes(),
    );
    bytes.extend_from_slice(
        &i32::try_from(grid_height)
            .map_err(|_| limit("areamark 高度超出 i32 范围"))?
            .to_le_bytes(),
    );
    for &area_id in &map.area_ids {
        if area_id < -1 || area_id >= map.area_count() as i16 {
            return Err(invalid(format!(
                "地图 {} 的 areamark 包含越界地块 {}",
                map.map_id, area_id
            )));
        }
        bytes.extend_from_slice(&area_id.to_le_bytes());
    }
    Ok(bytes)
}

fn parse_atlas_page_key(path: &str, map_id: u32) -> Option<AtlasPageKey> {
    let body = path.strip_prefix(&format!("m{map_id}_zone"))?;
    let body = body.strip_suffix(".xml")?;
    let (zone, page) = body.split_once('_')?;
    let zone = zone.parse::<u32>().ok().filter(|value| *value > 0)?;
    let page = page
        .parse::<u8>()
        .ok()
        .filter(|value| matches!(value, 1 | 2))?;
    Some(AtlasPageKey { zone, page })
}

struct ParsedAtlas {
    dialect: AtlasDialect,
    declaration: Option<Vec<u8>>,
    placements: Vec<AtlasPlacement>,
}

fn parse_atlas_xml(
    source: &str,
    expected_texture: &str,
    area_count: u32,
) -> Result<ParsedAtlas, CommandError> {
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid("地块图集 XML 包含不允许的声明"));
    }
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(true);
    let mut declaration = None;
    let mut dialect = None;
    let mut texture_seen = false;
    let mut images_depth = 0u8;
    let mut texture_atlas_depth = 0u8;
    let mut placements = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Decl(event)) => {
                if declaration.is_some() || dialect.is_some() || !placements.is_empty() {
                    return Err(invalid("地块图集 XML 声明位置或数量无效"));
                }
                let version = event
                    .version()
                    .map_err(|error| invalid(format!("地块图集 XML 版本声明无效：{error}")))?;
                if version.as_ref() != b"1.0" {
                    return Err(CommandError::new(
                        "NATIVE_RASTER_ATLAS_EXTENSION_BLOCKED",
                        "地块图集 XML 不是 1.0；当前 writer 不能证明其它版本语义",
                        false,
                    ));
                }
                if let Some(encoding) = event.encoding() {
                    let encoding = encoding
                        .map_err(|error| invalid(format!("地块图集 XML 编码声明无效：{error}")))?;
                    if !encoding.as_ref().eq_ignore_ascii_case(b"utf-8") {
                        return Err(invalid("地块图集 XML 声明编码必须为 UTF-8"));
                    }
                }
                declaration = Some(event.as_ref().to_vec());
            }
            Ok(Event::Comment(_)) => {
                return Err(CommandError::new(
                    "NATIVE_RASTER_ATLAS_EXTENSION_BLOCKED",
                    "地块图集 XML 包含注释；当前 writer 不能保持其相对位置",
                    false,
                ))
            }
            Ok(Event::Empty(event)) if event.name().as_ref() == b"Texture" => {
                if dialect.is_some() || texture_seen || images_depth != 0 {
                    return Err(invalid("地块图集 Texture 节点位置或数量无效"));
                }
                let attributes = attributes(&event)?;
                if attributes.len() != 1
                    || attributes.get("name").map(String::as_str) != Some(expected_texture)
                {
                    return Err(invalid(format!(
                        "地块图集 Texture 必须仅引用 {expected_texture}"
                    )));
                }
                dialect = Some(AtlasDialect::TextureImages);
                texture_seen = true;
            }
            Ok(Event::Start(event)) if event.name().as_ref() == b"Images" => {
                if dialect != Some(AtlasDialect::TextureImages)
                    || !texture_seen
                    || images_depth != 0
                    || !attributes(&event)?.is_empty()
                {
                    return Err(invalid("地块图集 Images 节点无效"));
                }
                images_depth = 1;
            }
            Ok(Event::End(event)) if event.name().as_ref() == b"Images" => {
                if images_depth != 1 {
                    return Err(invalid("地块图集 Images 节点未正确配对"));
                }
                images_depth = 2;
            }
            Ok(Event::Start(event)) if event.name().as_ref() == b"TextureAtlas" => {
                if dialect.is_some() || texture_atlas_depth != 0 {
                    return Err(invalid("地块图集 TextureAtlas 节点位置或数量无效"));
                }
                let attributes = attributes(&event)?;
                if attributes.len() != 1
                    || attributes.get("name").map(String::as_str) != Some(expected_texture)
                {
                    return Err(invalid(format!(
                        "地块图集 TextureAtlas 必须仅引用 {expected_texture}"
                    )));
                }
                dialect = Some(AtlasDialect::TextureAtlas);
                texture_atlas_depth = 1;
            }
            Ok(Event::End(event)) if event.name().as_ref() == b"TextureAtlas" => {
                if texture_atlas_depth != 1 {
                    return Err(invalid("地块图集 TextureAtlas 节点未正确配对"));
                }
                texture_atlas_depth = 2;
            }
            Ok(Event::Empty(event)) if event.name().as_ref() == b"Image" => {
                let allow_omitted_reference = match dialect {
                    Some(AtlasDialect::TextureImages) if images_depth == 1 => false,
                    Some(AtlasDialect::TextureAtlas) if texture_atlas_depth == 1 => true,
                    _ => {
                        return Err(invalid(
                            "地块图集 Image 必须位于 Images 或 TextureAtlas 节点内",
                        ))
                    }
                };
                placements.push(parse_placement(
                    &event,
                    area_count,
                    allow_omitted_reference,
                )?);
            }
            Ok(Event::Text(event)) if event.as_ref().iter().all(u8::is_ascii_whitespace) => {}
            Ok(Event::Eof) => break,
            Ok(event) => return Err(invalid(format!("地块图集包含不支持的 XML 事件：{event:?}"))),
            Err(error) => return Err(invalid(format!("无法解析地块图集 XML：{error}"))),
        }
    }
    let dialect = dialect.ok_or_else(|| invalid("地块图集缺少受支持的容器节点"))?;
    match dialect {
        AtlasDialect::TextureImages if !texture_seen || images_depth != 2 => {
            return Err(invalid("地块图集缺少 Texture、Images 或 Image 节点"))
        }
        AtlasDialect::TextureAtlas if texture_atlas_depth != 2 => {
            return Err(invalid("地块图集 TextureAtlas 节点未闭合"))
        }
        _ => {}
    }
    if placements.is_empty() {
        return Err(invalid("地块图集不包含 Image 节点"));
    }
    placements.sort_by_key(|placement| placement.area_id);
    let mut seen = BTreeSet::new();
    for placement in &placements {
        if !seen.insert(placement.area_id) {
            return Err(invalid(format!(
                "地块图集重复声明地块 {}",
                placement.area_id
            )));
        }
    }
    Ok(ParsedAtlas {
        dialect,
        declaration,
        placements,
    })
}

fn attributes(
    event: &quick_xml::events::BytesStart<'_>,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut result = BTreeMap::new();
    for attribute in event.attributes() {
        let attribute =
            attribute.map_err(|error| invalid(format!("图集 XML 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("图集 XML 属性名不是 UTF-8"))?
            .to_owned();
        let raw_value = std::str::from_utf8(attribute.value.as_ref())
            .map_err(|_| invalid("图集 XML 属性值不是 UTF-8"))?;
        let value = quick_xml::escape::unescape(raw_value)
            .map_err(|error| invalid(format!("图集 XML 属性值无效：{error}")))?
            .into_owned();
        if result.insert(key.clone(), value).is_some() {
            return Err(invalid(format!("图集 XML 重复声明属性 {key}")));
        }
    }
    Ok(result)
}

fn parse_placement(
    event: &quick_xml::events::BytesStart<'_>,
    area_count: u32,
    allow_omitted_reference: bool,
) -> Result<AtlasPlacement, CommandError> {
    let attributes = attributes(event)?;
    let expected = BTreeSet::from(["name", "x", "y", "w", "h", "refx", "refy"]);
    let expected_without_reference = BTreeSet::from(["name", "x", "y", "w", "h"]);
    let mut actual = attributes
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let include_render_scale = actual.remove("scale");
    let include_reference = actual == expected;
    if !include_reference && !(allow_omitted_reference && actual == expected_without_reference) {
        return Err(CommandError::new(
            "NATIVE_RASTER_ATLAS_EXTENSION_BLOCKED",
            "地块图集 Image 包含未知或缺失属性，不能在写回时静默丢失",
            false,
        ));
    }
    let name = attributes["name"]
        .strip_suffix(".png")
        .ok_or_else(|| invalid("地块图集 Image 名称必须以 .png 结尾"))?;
    if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid("地块图集 Image 名称必须是十进制地块 ID"));
    }
    let area_id = name
        .parse::<u32>()
        .ok()
        .filter(|value| *value < area_count)
        .ok_or_else(|| invalid("地块图集 Image 名称不是有效地块 ID"))?;
    let reference = |key: &str| -> Result<i32, CommandError> {
        attributes.get(key).map(|value| value.parse::<i32>()
            .map_err(|_| invalid(format!("地块图集属性 {key} 不是 i32"))))
            .transpose().map(|value| value.unwrap_or(0))
    };
    let parse = |key: &str| {
        attributes[key]
            .parse::<u32>()
            .map_err(|_| invalid(format!("地块图集属性 {key} 不是 u32")))
    };
    let placement = AtlasPlacement {
        area_id,
        name_width: u8::try_from(name.len()).map_err(|_| invalid("地块图集 Image 名称过长"))?,
        include_reference,
        ref_x: reference("refx")?,
        ref_y: reference("refy")?,
        include_render_scale,
        render_scale_units: match attributes.get("scale") {
            Some(value) => parse_render_scale(value)?,
            None => RENDER_SCALE_UNITS,
        },
        x: parse("x")?,
        y: parse("y")?,
        width: parse("w")?,
        height: parse("h")?,
    };
    if placement.width == 0
        || placement.height == 0
        || placement
            .x
            .checked_add(placement.width)
            .is_none_or(|right| right > ATLAS_SIZE)
        || placement
            .y
            .checked_add(placement.height)
            .is_none_or(|bottom| bottom > ATLAS_SIZE)
    {
        return Err(invalid("地块图集 Image 尺寸或位置越界"));
    }
    Ok(placement)
}

fn encode_atlas_xml(
    texture: &str,
    dialect: AtlasDialect,
    declaration: Option<&[u8]>,
    placements: &[AtlasPlacement],
) -> Vec<u8> {
    let mut output = declaration
        .map(|declaration| format!("<?{}?>\n", String::from_utf8_lossy(declaration)))
        .unwrap_or_default();
    output.push_str(&match dialect {
        AtlasDialect::TextureImages => format!("<Texture name=\"{texture}\" />\n<Images>\n"),
        AtlasDialect::TextureAtlas => format!("<TextureAtlas name=\"{texture}\">\n"),
    });
    for placement in placements {
        let name = format!(
            "{:0width$}.png",
            placement.area_id,
            width = usize::from(placement.name_width)
        );
        let reference = if placement.include_reference {
            format!(" refx=\"{}\" refy=\"{}\"", placement.ref_x, placement.ref_y)
        } else {
            String::new()
        };
        let render_scale = if placement.include_render_scale {
            format!(
                " scale=\"{}\"",
                format_render_scale(placement.render_scale_units)
            )
        } else {
            String::new()
        };
        output.push_str(&format!(
            "    <Image name=\"{name}\" x=\"{}\" y=\"{}\" w=\"{}\" h=\"{}\"{reference}{render_scale} />\n",
            placement.x, placement.y, placement.width, placement.height,
        ));
    }
    output.push_str(match dialect {
        AtlasDialect::TextureImages => "</Images>\n",
        AtlasDialect::TextureAtlas => "</TextureAtlas>\n",
    });
    output.into_bytes()
}

pub fn native_map_requires_scaled_visuals(
    root: &Path,
    map: &crate::native_package::NativePackageMapManifestV3,
) -> Result<bool, CommandError> {
    let mut required = false;
    for path in map.files.runtime.iter().filter(|path| {
        path.starts_with(&format!("m{}_zone", map.map_id)) && path.ends_with(".xml")
    }) {
        let bytes = read_regular_file(root, path)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| invalid("地块图集 XML 不是 UTF-8"))?;
        let mut reader = quick_xml::Reader::from_str(text);
        loop {
            match reader.read_event() {
                Ok(quick_xml::events::Event::Empty(event) | quick_xml::events::Event::Start(event))
                    if event.name().as_ref() == b"Image" => {
                        if let Some(value) = attributes(&event)?.get("scale") {
                            required |= parse_render_scale(value)? > RENDER_SCALE_UNITS;
                        }
                    }
                Ok(quick_xml::events::Event::Eof) => break,
                Err(error) => return Err(invalid(format!("无法解析地块缩放信息：{error}"))),
                _ => {}
            }
        }
    }
    Ok(required)
}

pub(crate) fn encode_runtime_webp(image: &RgbaImage) -> Result<Vec<u8>, CommandError> {
    
    
    let output = RuntimeWebpEncoder::from_rgba(image.as_raw(), image.width(), image.height())
        .encode(RUNTIME_WEBP_QUALITY)
        .to_vec();
    if output.is_empty() || output.len() as u64 > MAX_ENTRY_BYTES {
        return Err(limit("生成的 native 地块图集为空或超过 64 MiB"));
    }
    validate_runtime_webp(&output, image.pixels().any(|pixel| pixel.0[3] != u8::MAX))?;
    Ok(output)
}

fn validate_runtime_webp(bytes: &[u8], requires_alpha: bool) -> Result<(), CommandError> {
    if bytes.len() < 20 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err(invalid("生成的 native 地块图集不是有效的 WebP RIFF"));
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if declared.checked_add(8) != Some(bytes.len()) {
        return Err(invalid("生成的 native 地块图集 RIFF 长度不一致"));
    }

    let mut offset = 12usize;
    let mut has_vp8 = false;
    let mut has_alpha = false;
    let mut has_vp8l = false;
    while offset < bytes.len() {
        if bytes.len() - offset < 8 {
            return Err(invalid("生成的 native 地块图集 WebP 块头被截断"));
        }
        let chunk = &bytes[offset..offset + 4];
        let length = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let padded = length
            .checked_add(length & 1)
            .ok_or_else(|| invalid("生成的 native 地块图集 WebP 块长度溢出"))?;
        offset = offset
            .checked_add(8)
            .and_then(|value| value.checked_add(padded))
            .ok_or_else(|| invalid("生成的 native 地块图集 WebP 块长度溢出"))?;
        if offset > bytes.len() {
            return Err(invalid("生成的 native 地块图集 WebP 块越界"));
        }
        has_vp8 |= chunk == b"VP8 ";
        has_alpha |= chunk == b"ALPH";
        has_vp8l |= chunk == b"VP8L";
    }
    if !has_vp8 || has_vp8l || (requires_alpha && !has_alpha) {
        return Err(invalid(
            "生成的 native 地块图集不是 WC2 兼容的 VP8 + Alpha 格式",
        ));
    }
    Ok(())
}

fn read_regular_file(root: &Path, relative: &str) -> Result<Vec<u8>, CommandError> {
    let path = root.join(relative);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| invalid(format!("无法读取 {relative}：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid(format!("{relative} 不是普通文件")));
    }
    if metadata.len() > MAX_ENTRY_BYTES {
        return Err(limit(format!("{relative} 超过 64 MiB")));
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法解析工作副本目录：{error}")))?;
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法解析 {relative}：{error}")))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(invalid(format!("{relative} 越过工作副本目录")));
    }
    fs::read(canonical).map_err(|error| invalid(format!("无法读取 {relative}：{error}")))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_RASTER", message, false)
}

fn limit(message: impl Into<String>) -> CommandError {
    CommandError::new("NATIVE_RASTER_LIMIT_EXCEEDED", message, false)
}
