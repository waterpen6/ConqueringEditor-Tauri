
use std::{collections::BTreeMap, fs, path::Path};

use domain::{ArtifactFileMigration, CommandError, ValidationIssue};
use image::{
    codecs::webp::WebPEncoder, imageops::FilterType, DynamicImage, ExtendedColorType,
    ImageEncoder, ImageFormat, RgbaImage,
};

use crate::native_package::MAX_ENTRY_BYTES;
use super::geometry::SourceGeometry;
use super::inventory::{source_logical_path, BackgroundFormat, BackgroundSource, PreparedSource};
use super::pkm::decode_pkm_etc1;
use super::support::{invalid, limit, write_new_file, MAX_IMAGE_DIMENSION, MAX_IMAGE_PIXELS};

const MAP_TILE_SIZE: u32 = 500;
const RUNTIME_TEXTURE_SIZE: u32 = 512;
const RUNTIME_TEXTURE_INSET: u32 = 6;
const MAP_OVERVIEW_SCALE: f64 = 0.25;
const MAP_OVERVIEW_MAX_DIMENSION: u32 = 3_072;
const MAP_OVERVIEW_MAX_PIXELS: u64 = 6_291_456;

pub(super) fn materialize_backgrounds(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    geometry: &SourceGeometry,
    backgrounds: &BTreeMap<u32, BTreeMap<u32, BackgroundSource>>,
    converted_files: &mut Vec<ArtifactFileMigration>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<(Vec<String>, bool), CommandError> {
    let columns = geometry.width.div_ceil(MAP_TILE_SIZE);
    let rows = geometry.height.div_ceil(MAP_TILE_SIZE);
    let target_count = columns
        .checked_mul(rows)
        .ok_or_else(|| limit("背景瓦片数量计算溢出"))?;
    let source_selection = if let Some(own) = backgrounds.get(&map_id) {
        (map_id, own)
    } else if map_id != 1 {
        let Some(shared) = backgrounds.get(&1) else {
            warnings.push(ValidationIssue::warning(
                "NATIVE_SOURCE_BACKGROUND_MISSING",
                format!("地图 {map_id} 缺少背景瓦片，已使用纯地块 ID 调色板导入"),
            ));
            return Ok((Vec::new(), false));
        };
        (1, shared)
    } else {
        warnings.push(ValidationIssue::warning(
            "NATIVE_SOURCE_BACKGROUND_MISSING",
            "地图 1 缺少背景瓦片，已使用纯地块 ID 调色板导入",
        ));
        return Ok((Vec::new(), false));
    };
    let (background_map_id, source) = source_selection;
    if source.is_empty() {
        return Err(invalid(format!("地图 {background_map_id} 的背景瓦片为空")));
    }
    let source_count =
        u32::try_from(source.len()).map_err(|_| limit("背景瓦片数量超出 u32 范围"))?;
    let legacy_rows = geometry.height / MAP_TILE_SIZE;
    let legacy_count = columns
        .checked_mul(legacy_rows)
        .ok_or_else(|| limit("旧版背景瓦片数量计算溢出"))?;
    let legacy_layout = !geometry.height.is_multiple_of(MAP_TILE_SIZE)
        && legacy_rows > 0
        && source_count == legacy_count;
    if source_count != target_count && !legacy_layout {
        if background_map_id != map_id {
            warnings.push(ValidationIssue::warning(
                "NATIVE_SOURCE_BACKGROUND_MISSING",
                format!("地图 {map_id} 缺少自己的背景，地图 {background_map_id} 的 {source_count} 张共享瓦片也不符合所需的 {target_count} 张布局。已保留几何数据，未借用不匹配的图片；补齐原图前不能部署此地图。"),
            ));
            return Ok((Vec::new(), false));
        }
        return Err(invalid(format!(
            "地图 {background_map_id} 的背景瓦片数量为 {source_count}，目标几何要求 {target_count}，且不符合旧版末行布局"
        )));
    }
    for index in 1..=source_count {
        if !source.contains_key(&index) {
            return Err(invalid(format!(
                "地图 {background_map_id} 的背景瓦片编号不连续，缺少 {index}"
            )));
        }
    }

    let mut runtime_files = Vec::with_capacity(target_count as usize);
    let indices = (1..=target_count).collect::<Vec<_>>();
    let largest_input = source.values().try_fold(0, |largest, tile| {
        fs::metadata(prepared.root.join(&tile.basename))
            .map(|metadata| largest.max(metadata.len()))
            .map_err(|error| invalid(format!("无法检查背景瓦片 {}：{error}", tile.basename)))
    })?;
    
    
    crate::resource_parallel::for_each(&indices, largest_input + 24 * 1024 * 1024, |&target_index| {
        materialize_background_tile(prepared, destination, map_id, geometry, source,
            source_count, columns, legacy_rows, target_index)
    }, |_, materialized| {
        if let Some(migration) = materialized.migration {
            converted_files.push(migration);
        }
        runtime_files.push(materialized.target_name);
        Ok(())
    })?;
    Ok((runtime_files, true))
}

struct MaterializedBackgroundTile {
    target_name: String,
    migration: Option<ArtifactFileMigration>,
}

#[allow(clippy::too_many_arguments)]
fn materialize_background_tile(
    prepared: &PreparedSource,
    destination: &Path,
    map_id: u32,
    geometry: &SourceGeometry,
    source: &BTreeMap<u32, BackgroundSource>,
    source_count: u32,
    columns: u32,
    legacy_rows: u32,
    target_index: u32,
) -> Result<MaterializedBackgroundTile, CommandError> {
    let target_name;
    let (output, migration) = if target_index <= source_count {
        let source_tile = source
            .get(&target_index)
            .ok_or_else(|| invalid(format!("背景瓦片编号不连续，缺少 {target_index}")))?;
        let bytes = fs::read(prepared.root.join(&source_tile.basename)).map_err(|error| {
            invalid(format!(
                "无法读取背景瓦片 {}：{error}",
                source_tile.basename
            ))
        })?;
        let decoded = decode_background(&bytes, source_tile)?;
        target_name = crate::background_texture::name(map_id, target_index, decoded.width() / 512);
        let original_dimensions = if source_tile.format == BackgroundFormat::WebP {
            Some(image::ImageReader::with_format(std::io::Cursor::new(&bytes), ImageFormat::WebP)
                .into_dimensions().map_err(|error| invalid(error.to_string()))?)
        } else { None };
        let output = if original_dimensions == Some(decoded.dimensions()) {
            bytes
        } else {
            encode_lossless_webp(&decoded)?
        };
        let operation = match source_tile.format {
            BackgroundFormat::Png if source_tile.high_density => {
                "preserve-2x-png-to-lossless-webp"
            }
            BackgroundFormat::Png => "png-to-lossless-webp",
            BackgroundFormat::Pkm => "etc1-pkm-to-lossless-webp",
            BackgroundFormat::WebP if source_tile.high_density => {
                "preserve-2x-webp"
            }
            BackgroundFormat::WebP => {
                if source_tile.map_id == map_id && source_tile.basename == target_name {
                    "preserve-webp"
                } else {
                    "rename-webp"
                }
            }
        };
        let migration = (operation != "preserve-webp").then(|| ArtifactFileMigration {
            source_path: source_logical_path(prepared, &source_tile.basename),
            target_path: target_name.clone(),
            operation: operation.into(),
        });
        (output, migration)
    } else {
        let column = (target_index - 1) % columns;
        let source_index = (legacy_rows - 1) * columns + column + 1;
        let source_tile = source
            .get(&source_index)
            .ok_or_else(|| invalid(format!("旧版末行背景瓦片缺少 {source_index}")))?;
        let bytes = fs::read(prepared.root.join(&source_tile.basename)).map_err(|error| {
            invalid(format!(
                "无法读取旧版末行背景瓦片 {}：{error}",
                source_tile.basename
            ))
        })?;
        let decoded = decode_background(&bytes, source_tile)?;
        target_name = crate::background_texture::name(map_id, target_index, decoded.width() / 512);
        let tail = create_legacy_tail_texture(&decoded, geometry.height % MAP_TILE_SIZE)?;
        (
            encode_lossless_webp(&tail)?,
            Some(ArtifactFileMigration {
                source_path: source_logical_path(prepared, &source_tile.basename),
                target_path: target_name.clone(),
                operation: "legacy-tail-row-split".into(),
            }),
        )
    };
    write_new_file(&destination.join(&target_name), &output)?;
    Ok(MaterializedBackgroundTile {
        target_name,
        migration,
    })
}

pub(super) fn materialize_map_overview(
    destination: &Path,
    map_id: u32,
    geometry: &SourceGeometry,
) -> Result<Vec<String>, CommandError> {
    let target_path = format!("maps/{map_id}/assets/minimap-overview.webp");
    write_new_file(
        &destination.join(&target_path),
        &render_map_overview(destination, map_id, geometry.width, geometry.height)?,
    )?;
    Ok(vec![target_path])
}

pub(crate) fn render_map_overview(
    working_copy: &Path,
    map_id: u32,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, CommandError> {
    let (pixel_width, pixel_height) = map_overview_dimensions(width, height)?;
    let mut overview = RgbaImage::new(pixel_width, pixel_height);
    let columns = width.div_ceil(MAP_TILE_SIZE);
    let rows = height.div_ceil(MAP_TILE_SIZE);
    let tiles = (0..rows * columns).collect::<Vec<_>>();
    crate::resource_parallel::for_each(&tiles, 32 * 1024 * 1024, |&tile| {
        let row = tile / columns;
        let column = tile % columns;
        let world_top = row * MAP_TILE_SIZE;
        let world_height = MAP_TILE_SIZE.min(height - world_top);
        let target_top = map_overview_edge(world_top, height, pixel_height)?;
        let target_bottom = map_overview_edge(world_top + world_height, height, pixel_height)?;
        let world_left = column * MAP_TILE_SIZE;
        let world_width = MAP_TILE_SIZE.min(width - world_left);
        let target_left = map_overview_edge(world_left, width, pixel_width)?;
        let target_right = map_overview_edge(world_left + world_width, width, pixel_width)?;
        if target_right <= target_left || target_bottom <= target_top {
            return Ok(None);
        }

        let index = row * columns + column + 1;
        let tile_name = crate::background_texture::resolve(working_copy, map_id, index);
        let density = crate::background_texture::density(&tile_name);
        let tile_path = working_copy.join(&tile_name);
        let bytes = fs::read(&tile_path)
            .map_err(|error| invalid(format!("无法读取规范背景瓦片 {tile_name}：{error}")))?;
        if image::guess_format(&bytes).ok() != Some(ImageFormat::WebP) {
            return Err(invalid(format!("规范背景瓦片 {tile_name} 不是 WebP")));
        }
        let expected_size = RUNTIME_TEXTURE_SIZE * density;
        let features = webp::BitstreamFeatures::new(&bytes)
            .ok_or_else(|| invalid(format!("规范背景瓦片 {tile_name} 无法读取")))?;
        if features.width() != expected_size || features.height() != expected_size {
            return Err(invalid(format!("规范背景瓦片 {tile_name} 的尺寸与地图几何不一致")));
        }
        let decoded = crate::map_webp::decode(&bytes)
            .map_err(|error| invalid(format!("规范背景瓦片 {tile_name} 无法解码：{error}")))?
            .to_rgba8();
        if decoded.width() != RUNTIME_TEXTURE_SIZE * density
            || decoded.height() != RUNTIME_TEXTURE_SIZE * density
            || (RUNTIME_TEXTURE_INSET + world_width) * density > decoded.width()
            || (RUNTIME_TEXTURE_INSET + world_height) * density > decoded.height()
        {
            return Err(invalid(format!(
                "规范背景瓦片 {tile_name} 的尺寸或有效区域与地图几何不一致"
            )));
        }
        let content = image::imageops::crop_imm(
            &decoded,
            RUNTIME_TEXTURE_INSET * density,
            RUNTIME_TEXTURE_INSET * density,
            world_width * density,
            world_height * density,
        )
        .to_image();
        let scaled = image::imageops::resize(
            &content,
            target_right - target_left,
            target_bottom - target_top,
            FilterType::Lanczos3,
        );
        Ok(Some((target_left, target_top, scaled)))
    }, |_, tile| {
        if let Some((target_left, target_top, scaled)) = tile {
            image::imageops::replace(
                &mut overview,
                &scaled,
                i64::from(target_left),
                i64::from(target_top),
            );
        }
        Ok(())
    })?;

    encode_lossless_webp(&overview)
}

fn map_overview_edge(
    world_edge: u32,
    world_size: u32,
    overview_size: u32,
) -> Result<u32, CommandError> {
    if world_size == 0 || world_edge > world_size || overview_size == 0 {
        return Err(invalid("地图概览边界参数无效"));
    }
    let scaled = u64::from(world_edge) * u64::from(overview_size) / u64::from(world_size);
    u32::try_from(scaled).map_err(|_| limit("地图概览边界超出 u32 范围"))
}

pub(crate) fn map_overview_dimensions(width: u32, height: u32) -> Result<(u32, u32), CommandError> {
    let world_pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| limit("地图概览像素数量计算溢出"))?;
    let scale = MAP_OVERVIEW_SCALE
        .min(f64::from(MAP_OVERVIEW_MAX_DIMENSION) / f64::from(width))
        .min(f64::from(MAP_OVERVIEW_MAX_DIMENSION) / f64::from(height))
        .min((MAP_OVERVIEW_MAX_PIXELS as f64 / world_pixels as f64).sqrt());
    if !scale.is_finite() || scale <= 0.0 {
        return Err(limit("地图概览缩放比例无效"));
    }
    let pixel_width = (f64::from(width) * scale).floor().max(1.0) as u32;
    let pixel_height = (f64::from(height) * scale).floor().max(1.0) as u32;
    Ok((pixel_width, pixel_height))
}

fn decode_background(bytes: &[u8], source: &BackgroundSource) -> Result<RgbaImage, CommandError> {
    let (width, height) = match source.format {
        BackgroundFormat::Pkm if bytes.len() >= 16 => (
            u32::from(u16::from_be_bytes([bytes[12], bytes[13]])),
            u32::from(u16::from_be_bytes([bytes[14], bytes[15]])),
        ),
        BackgroundFormat::Pkm => return Err(invalid("背景 PKM 文件头不完整")),
        format => image::ImageReader::with_format(std::io::Cursor::new(bytes),
            if format == BackgroundFormat::Png { ImageFormat::Png } else { ImageFormat::WebP })
            .into_dimensions().map_err(|error| invalid(format!("无法读取背景尺寸：{error}")))?,
    };
    
    if width != height || !matches!(width, 500 | 512 | 1000 | 1024) {
        return Err(invalid("背景尺寸必须为 500/512/1000/1024 的正方形"));
    }
    let decoded = match source.format {
        BackgroundFormat::Png => {
            if image::guess_format(bytes).ok() != Some(ImageFormat::Png) {
                return Err(invalid(format!(
                    "背景纹理 {} 的扩展名与内容不匹配",
                    source.basename
                )));
            }
            image::load_from_memory_with_format(bytes, ImageFormat::Png).map_err(|error| {
                invalid(format!("背景纹理 {} 无法解码：{error}", source.basename))
            })?
        }
        BackgroundFormat::Pkm => DynamicImage::ImageRgba8(decode_pkm_etc1(bytes)?),
        BackgroundFormat::WebP => {
            if image::guess_format(bytes).ok() != Some(ImageFormat::WebP) {
                return Err(invalid(format!(
                    "背景纹理 {} 的扩展名与内容不匹配",
                    source.basename
                )));
            }
            crate::map_webp::decode(bytes).map_err(|error| {
                invalid(format!("背景纹理 {} 无法解码：{error}", source.basename))
            })?
        }
    };
    let pixels = u64::from(decoded.width()) * u64::from(decoded.height());
    if decoded.width() != decoded.height()
        || !matches!(
            decoded.width(),
            MAP_TILE_SIZE | RUNTIME_TEXTURE_SIZE | 1000 | 1024
        )
        || decoded.width() > MAX_IMAGE_DIMENSION
        || pixels > MAX_IMAGE_PIXELS
    {
        return Err(invalid(format!(
            "背景纹理 {} 必须是 500/512 或对应的 1000/1024 高密度方形纹理",
            source.basename
        )));
    }
    if source.high_density && !matches!(decoded.width(), 1000 | 1024) {
        return Err(invalid(format!(
            "高密度背景纹理 {} 必须是 1000x1000 或 1024x1024",
            source.basename
        )));
    }
    Ok(match decoded.width() {
        RUNTIME_TEXTURE_SIZE | 1024 => decoded.to_rgba8(),
        MAP_TILE_SIZE | 1000 => pad_background_content(&decoded.to_rgba8()),
        _ => unreachable!("背景尺寸已经过前置校验"),
    })
}

fn pad_background_content(source: &RgbaImage) -> RgbaImage {
    let density = source.width() / MAP_TILE_SIZE;
    let size = RUNTIME_TEXTURE_SIZE * density;
    let mut target = RgbaImage::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let source_x = x
                .saturating_sub(RUNTIME_TEXTURE_INSET * density)
                .min(source.width() - 1);
            let source_y = y
                .saturating_sub(RUNTIME_TEXTURE_INSET * density)
                .min(source.height() - 1);
            target.put_pixel(x, y, *source.get_pixel(source_x, source_y));
        }
    }
    target
}

fn encode_lossless_webp(image: &RgbaImage) -> Result<Vec<u8>, CommandError> {
    let mut output = Vec::new();
    WebPEncoder::new_lossless(&mut output)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|error| invalid(format!("无法编码原生地图背景 WebP：{error}")))?;
    if output.is_empty() || output.len() as u64 > MAX_ENTRY_BYTES {
        return Err(limit("生成的背景 WebP 为空或超过 64 MiB"));
    }
    Ok(output)
}

fn create_legacy_tail_texture(
    source: &RgbaImage,
    tail_height: u32,
) -> Result<RgbaImage, CommandError> {
    if !matches!(source.width(), 512 | 1024)
        || source.height() != source.width()
        || !(1..MAP_TILE_SIZE).contains(&tail_height)
    {
        return Err(invalid("旧版末行背景纹理或尾部高度无效"));
    }
    let density = source.width() / RUNTIME_TEXTURE_SIZE;
    let inset = RUNTIME_TEXTURE_INSET * density;
    let tail_height = tail_height * density;
    let mut target = RgbaImage::new(source.width(), source.height());
    let source_start = inset + MAP_TILE_SIZE * density - tail_height;
    for y in 0..source.height() {
        let content_y = if y < inset {
            0
        } else if y >= inset + tail_height {
            tail_height - 1
        } else {
            y - inset
        };
        let source_y = source_start + content_y;
        for x in 0..source.width() {
            let source_x = x.clamp(
                inset,
                inset + MAP_TILE_SIZE * density - 1,
            );
            target.put_pixel(x, y, *source.get_pixel(source_x, source_y));
        }
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_map_background_does_not_borrow_a_different_layout() {
        use super::super::inventory::SourceKind;
        let temp = tempfile::tempdir().unwrap();
        let prepared = PreparedSource {
            kind: SourceKind::Directory, root_label: "legacy mod".into(), root: temp.path().into(),
            selected_files: vec![], ignored_file_count: 0, ignored_files: vec![],
            source_fingerprint: String::new(), total_bytes: 0, source_paths_by_basename: BTreeMap::new(),
        };
        let geometry = SourceGeometry { area_count: 1, grid_size: 8, width: 1000, height: 500,
            wrap_x: None, unmapped_area_ids: vec![], area_sizes: vec![], normalized_area: vec![],
            area_repairs: Default::default() };
        let backgrounds = BTreeMap::from([(1, BTreeMap::from([(1, source(false))]))]);
        let mut migrations = vec![];
        let mut warnings = vec![];
        let (files, complete) = materialize_backgrounds(&prepared, temp.path(), 2, &geometry,
            &backgrounds, &mut migrations, &mut warnings).unwrap();
        assert!(!complete);
        assert!(files.is_empty() && migrations.is_empty());
        assert_eq!(warnings[0].code, "NATIVE_SOURCE_BACKGROUND_MISSING");
        assert!(fs::read_dir(temp.path()).unwrap().next().is_none());
        
        assert!(materialize_backgrounds(&prepared, temp.path(), 1, &geometry,
            &backgrounds, &mut migrations, &mut warnings).is_err());
    }

    fn source(high_density: bool) -> BackgroundSource {
        BackgroundSource { basename: "map1_1@2x.webp".into(), map_id: 1,
            format: BackgroundFormat::WebP, high_density }
    }

    #[test]
    fn hd_pixels_survive_normalization_without_downsampling() {
        let original = RgbaImage::from_fn(1024, 1024, |x, y|
            image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x + y) % 2 * 255) as u8, 255]));
        let encoded = encode_lossless_webp(&original).unwrap();
        for tagged in [false, true] {
            assert_eq!(decode_background(&encoded, &source(tagged)).unwrap(), original);
        }
        let standard = RgbaImage::new(512, 512);
        assert!(decode_background(&encode_lossless_webp(&standard).unwrap(), &source(true)).is_err());
    }

    #[test]
    fn hd_content_padding_and_legacy_tail_use_twelve_pixel_inset() {
        let content = RgbaImage::from_fn(1000, 1000, |x, y|
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 0, 255]));
        let padded = pad_background_content(&content);
        assert_eq!(padded.dimensions(), (1024, 1024));
        assert_eq!(padded.get_pixel(12, 12), content.get_pixel(0, 0));
        assert_eq!(padded.get_pixel(1011, 1011), content.get_pixel(999, 999));
        let tail = create_legacy_tail_texture(&padded, 8).unwrap();
        assert_eq!(tail.dimensions(), (1024, 1024));
        assert_eq!(tail.get_pixel(12, 12), content.get_pixel(0, 984));
        assert_eq!(tail.get_pixel(12, 27), content.get_pixel(0, 999));
    }
}
