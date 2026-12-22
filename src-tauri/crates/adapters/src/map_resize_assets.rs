
use crate::{
    native_package::{
        is_map_resize_texture, parse_native_package_manifest_v3, NativePackageMapManifestV3,
    },
    native_raster::encode_runtime_webp,
    ProjectArtifactContract,
};
use domain::CommandError;
use image::{ImageFormat, Rgba, RgbaImage};
use std::{collections::BTreeSet, fs, path::Path};

const TILE: u32 = 500;
const TEXTURE: u32 = 512;
const INSET: i64 = 6;

pub fn materialize_project_map_resize_assets(
    source: &Path,
    staged: &Path,
    previous: &ProjectArtifactContract,
    map_id: u32,
    mut write: impl FnMut(&str, Option<&[u8]>) -> Result<(), CommandError>,
) -> Result<BTreeSet<String>, CommandError> {
    let ProjectArtifactContract::Native(contract) = previous else {
        return Ok(BTreeSet::new());
    };
    let before = contract
        .v3_manifest()
        .and_then(|manifest| manifest.maps.iter().find(|map| map.map_id == map_id))
        .ok_or_else(|| invalid("缺少来源地图清单"))?;
    let bytes =
        fs::read(staged.join("manifest.json")).map_err(|error| invalid(error.to_string()))?;
    let manifest = parse_native_package_manifest_v3(&bytes)?;
    let after = manifest
        .maps
        .iter()
        .find(|map| map.map_id == map_id)
        .ok_or_else(|| invalid("缺少目标地图清单"))?;
    let mut changed = BTreeSet::new();
    let background_prefix = format!("map{map_id}_");
    if before
        .files
        .runtime
        .iter()
        .any(|path| path.starts_with(&background_prefix))
    {
        let density = if before.files.runtime.iter().any(|path|
            crate::background_texture::index(path, map_id).is_some() && crate::background_texture::density(path) == 2
        ) { 2 } else { 1 };
        let mut sampler = BackgroundSampler {
            source,
            map: before,
            cache: (0..=before.width.div_ceil(TILE) * before.height.div_ceil(TILE))
                .map(|_| None)
                .collect(),
            loaded: 0,
            clock: 0,
            density,
        };
        let columns = after.width.div_ceil(TILE);
        for row in 0..after.height.div_ceil(TILE) {
            for column in 0..columns {
                let mut image = RgbaImage::new(TEXTURE * density, TEXTURE * density);
                for y in 0..TEXTURE * density {
                    let world_y =
                        (i64::from(row * TILE * density + y) - INSET * i64::from(density)).clamp(0, i64::from(after.height * density - 1));
                    let sy = (world_y as f64 + 0.5) * f64::from(before.height)
                        / f64::from(after.height)
                        - 0.5;
                    for x in 0..TEXTURE * density {
                        let world_x = (i64::from(column * TILE * density + x) - INSET * i64::from(density))
                            .clamp(0, i64::from(after.width * density - 1));
                        let sx = (world_x as f64 + 0.5) * f64::from(before.width)
                            / f64::from(after.width)
                            - 0.5;
                        image.put_pixel(x, y, sampler.sample(sx, sy)?);
                    }
                }
                let name = crate::background_texture::name(map_id, row * columns + column + 1, density);
                write(&name, Some(&encode_runtime_webp(&image)?))?;
                changed.insert(name);
            }
        }
    }
    let overview = format!("maps/{map_id}/assets/minimap-overview.webp");
    if before.files.editor_assets.contains(&overview) {
        let path = source.join(&overview);
        let metadata = fs::symlink_metadata(&path).map_err(|error| invalid(error.to_string()))?;
        if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 16 * 1024 * 1024 {
            return Err(invalid("地图概览不是有效的受控图片"));
        }
        let bytes = fs::read(path).map_err(|error| invalid(error.to_string()))?;
        let (old_width, old_height) = image::ImageReader::with_format(std::io::Cursor::new(&bytes), ImageFormat::WebP)
            .into_dimensions().map_err(|error| invalid(error.to_string()))?;
        if u64::from(old_width) * u64::from(old_height) > 16 * 1024 * 1024 {
            return Err(invalid("地图概览像素数量超出范围"));
        }
        let (width, height) = crate::native_source::map_overview_dimensions(after.width, after.height)?;
        let original = crate::map_webp::decode(&bytes).map_err(invalid)?.to_rgba8();
        let resized = image::imageops::resize(&original, width, height, image::imageops::FilterType::Lanczos3);
        write(&overview, Some(&encode_runtime_webp(&resized)?))?;
        changed.insert(overview);
    }
    let roundtrip_path = format!("maps/{map_id}/roundtrip.json");
    if before.files.metadata.contains(&roundtrip_path) {
        let bytes = fs::read(source.join(&roundtrip_path)).map_err(|error| invalid(error.to_string()))?;
        let mut metadata: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| invalid(error.to_string()))?;
        scale_roundtrip_transform(&mut metadata, f64::from(after.width) / f64::from(before.width),
            f64::from(after.height) / f64::from(before.height))?;
        let encoded = serde_json::to_vec_pretty(&metadata).map_err(|error| invalid(error.to_string()))?;
        write(&roundtrip_path, Some(&encoded))?;
        changed.insert(roundtrip_path);
    }
    let native_path = format!("maps/{map_id}/native-visuals.json");
    if before.files.metadata.contains(&native_path) {
        let bytes = fs::read(source.join(&native_path)).map_err(|error| invalid(error.to_string()))?;
        let mut metadata: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| invalid(error.to_string()))?;
        if metadata.get("canvasBounds").is_some() {
            scale_optional_bounds(&mut metadata, "canvasBounds", f64::from(after.width) / f64::from(before.width),
                f64::from(after.height) / f64::from(before.height))?;
            let encoded = serde_json::to_vec_pretty(&metadata).map_err(|error| invalid(error.to_string()))?;
            write(&native_path, Some(&encoded))?;
            changed.insert(native_path);
        }
    }
    let retained = after.files.runtime.iter().collect::<BTreeSet<_>>();
    for path in &before.files.runtime {
        if !retained.contains(path) {
            if !is_map_resize_texture(path, map_id) {
                return Err(invalid("尺寸事务不能移除非地图纹理资源"));
            }
            write(path, None)?;
            changed.insert(path.clone());
        }
    }
    Ok(changed)
}

pub(crate) fn scale_roundtrip_transform(metadata: &mut serde_json::Value, sx: f64, sy: f64) -> Result<(), CommandError> {
    let object = metadata.as_object_mut().ok_or_else(|| invalid("地图往返记录必须是对象"))?;
    let transform = object.entry("transform").or_insert_with(|| serde_json::json!({
        "scaleX": 1.0, "scaleY": 1.0, "offsetX": 0.0, "offsetY": 0.0,
    })).as_object_mut()
        .ok_or_else(|| invalid("地图往返记录缺少坐标转换"))?;
    for (key, scale) in [("scaleX", sx), ("scaleY", sy), ("offsetX", sx), ("offsetY", sy)] {
        let value = transform.get(key).and_then(serde_json::Value::as_f64)
            .ok_or_else(|| invalid(format!("地图往返记录 {key} 无效")))?;
        let number = serde_json::Number::from_f64(value * scale)
            .ok_or_else(|| invalid("地图往返坐标转换溢出"))?;
        transform.insert(key.into(), serde_json::Value::Number(number));
    }
    Ok(())
}

pub(crate) fn scale_optional_bounds(value: &mut serde_json::Value, key: &str, sx: f64, sy: f64) -> Result<(), CommandError> {
    let Some(bounds) = value.get_mut(key) else { return Ok(()); };
    let bounds = bounds.as_object_mut().ok_or_else(|| invalid("图片定位范围必须是对象"))?;
    for (key, scale) in [("x", sx), ("y", sy), ("width", sx), ("height", sy)] {
        let value = bounds.get(key).and_then(serde_json::Value::as_f64)
            .ok_or_else(|| invalid(format!("图片定位范围 {key} 无效")))?;
        let number = serde_json::Number::from_f64(value * scale)
            .ok_or_else(|| invalid("图片定位范围转换溢出"))?;
        bounds.insert(key.into(), serde_json::Value::Number(number));
    }
    Ok(())
}

struct BackgroundSampler<'a> {
    source: &'a Path,
    map: &'a NativePackageMapManifestV3,
    cache: Vec<Option<(u64, RgbaImage)>>,
    loaded: usize,
    clock: u64,
    density: u32,
}

impl BackgroundSampler<'_> {
    fn pixel(&mut self, x: i64, y: i64) -> Result<Rgba<u8>, CommandError> {
        let x = x.clamp(0, i64::from(self.map.width * self.density - 1)) as u32;
        let y = y.clamp(0, i64::from(self.map.height * self.density - 1)) as u32;
        let tile = TILE * self.density;
        let index = ((y / tile) * self.map.width.div_ceil(TILE) + x / tile + 1) as usize;
        self.clock += 1;
        if self.cache[index].is_none() {
            if self.loaded >= (32 / (self.density * self.density)) as usize {
                let oldest = self
                    .cache
                    .iter()
                    .enumerate()
                    .filter_map(|(index, tile)| tile.as_ref().map(|(clock, _)| (index, *clock)))
                    .min_by_key(|(_, clock)| *clock)
                    .map(|(index, _)| index)
                    .expect("nonempty bounded cache");
                self.cache[oldest] = None;
                self.loaded -= 1;
            }
            let path = self
                .source
                .join(crate::background_texture::resolve(self.source, self.map.map_id, index as u32));
            let source_density = crate::background_texture::density(path.file_name().and_then(|name| name.to_str()).unwrap_or(""));
            let meta = fs::symlink_metadata(&path).map_err(|error| invalid(error.to_string()))?;
            if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 8 * 1024 * 1024 {
                return Err(invalid("来源背景不是有效的受控瓦片"));
            }
            let bytes = fs::read(&path).map_err(|error| invalid(error.to_string()))?;
            let dimensions =
                image::ImageReader::with_format(std::io::Cursor::new(&bytes), ImageFormat::WebP)
                    .into_dimensions()
                    .map_err(|error| invalid(error.to_string()))?;
            if dimensions != (TEXTURE * source_density, TEXTURE * source_density) {
                return Err(invalid("背景瓦片尺寸必须与普通版或 @2x 命名一致"));
            }
            let image = image::load_from_memory_with_format(&bytes, ImageFormat::WebP)
                .map_err(|error| invalid(error.to_string()))?
                .to_rgba8();
            self.cache[index] = Some((self.clock, image));
            self.loaded += 1;
        }
        let (clock, image) = self.cache[index].as_mut().expect("loaded tile");
        *clock = self.clock;
        let source_density = image.width() / TEXTURE;
        Ok(*image.get_pixel((x % tile) * source_density / self.density + INSET as u32 * source_density,
            (y % tile) * source_density / self.density + INSET as u32 * source_density))
    }

    fn sample(&mut self, x: f64, y: f64) -> Result<Rgba<u8>, CommandError> {
        let left = x.floor() as i64;
        let top = y.floor() as i64;
        let fx = x - left as f64;
        let fy = y - top as f64;
        let pixels = [
            self.pixel(left, top)?,
            self.pixel(left + 1, top)?,
            self.pixel(left, top + 1)?,
            self.pixel(left + 1, top + 1)?,
        ];
        Ok(Rgba(std::array::from_fn(|channel| {
            let a = f64::from(pixels[0][channel]) * (1.0 - fx) + f64::from(pixels[1][channel]) * fx;
            let b = f64::from(pixels[2][channel]) * (1.0 - fx) + f64::from(pixels[3][channel]) * fx;
            (a * (1.0 - fy) + b * fy).round().clamp(0.0, 255.0) as u8
        })))
    }
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_RESIZE_RESOURCE_INVALID", message, false)
}
