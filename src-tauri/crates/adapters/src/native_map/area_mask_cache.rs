use super::area_mask_region::{
    composite_region_frame, frame_origins, region_layout, sampled_range,
};
use super::*;
use domain::MapVisualAreaMaskRegion;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

const RAW: u32 = 1 << 31;
const CACHE_BYTES: usize = 96 * 1024 * 1024;


const CACHE_ATLASES: usize = 4096;


struct AlphaRows {
    rows: Vec<u32>,
    pixels: Vec<u8>,
}

impl AlphaRows {
    fn from_image(image: &RgbaImage) -> Self {
        Self::from_rgba(image.as_raw(), image.width() as usize, image.height() as usize)
    }

    fn from_rgba(pixels: &[u8], width: usize, height: usize) -> Self {
        let mut result = Self {
            rows: Vec::with_capacity(height + 1),
            pixels: Vec::new(),
        };
        let mut runs = Vec::with_capacity(width);
        for row in pixels.chunks_exact(width * 4) {
            runs.clear();
            let mut x = 0usize;
            while x < width {
                let alpha = row[x * 4 + 3];
                x += 1;
                while x < width && row[x * 4 + 3] == alpha {
                    x += 1;
                }
                runs.extend_from_slice(&(x as u16).to_le_bytes());
                runs.push(alpha);
                
                
                if runs.len() >= width { break; }
            }
            let offset = result.pixels.len() as u32;
            if runs.len() < width {
                result.rows.push(offset);
                result.pixels.extend_from_slice(&runs);
            } else {
                result.rows.push(offset | RAW);
                result
                    .pixels
                    .extend(row.iter().skip(3).step_by(4).copied());
            }
        }
        result.rows.push(result.pixels.len() as u32);
        result.rows.shrink_to_fit();
        result.pixels.shrink_to_fit();
        result
    }

    fn bytes(&self) -> usize {
        self.rows.capacity() * 4 + self.pixels.capacity()
    }

    fn from_webp(bytes: &[u8]) -> Result<Self, CommandError> {
        let features = webp::BitstreamFeatures::new(bytes).ok_or_else(|| invalid("地块图集 WebP 文件头无效"))?;
        if features.has_animation() {
            let image = crate::map_webp::decode(bytes).map_err(invalid)?.into_rgba8();
            return Ok(Self::from_image(&image));
        }
        let image = webp::Decoder::new(bytes).decode().ok_or_else(|| invalid("地块图集像素数据无法完整解码"))?;
        if image.is_alpha() {
            return Ok(Self::from_rgba(&image, image.width() as usize, image.height() as usize));
        }
        
        let mut pixels = Vec::with_capacity(image.height() as usize * 3);
        for _ in 0..image.height() {
            pixels.extend_from_slice(&(image.width() as u16).to_le_bytes());
            pixels.push(255);
        }
        Ok(Self { rows: (0..=image.height()).map(|row| row * 3).collect(), pixels })
    }
}

impl AreaAlphaTexture for AlphaRows {
    fn alpha(&self, x: u32, y: u32) -> u8 {
        let row = self.rows[y as usize];
        let offset = (row & !RAW) as usize;
        if row & RAW != 0 {
            return self.pixels[offset + x as usize];
        }
        let end = (self.rows[y as usize + 1] & !RAW) as usize;
        let mut left = 0;
        let mut right = (end - offset) / 3;
        while left < right {
            let mid = (left + right) / 2;
            let start = offset + mid * 3;
            let run_end = u16::from_le_bytes([self.pixels[start], self.pixels[start + 1]]);
            if u32::from(run_end) <= x {
                left = mid + 1;
            } else {
                right = mid;
            }
        }
        self.pixels[offset + left * 3 + 2]
    }
}

#[derive(Default)]
struct AlphaCache {
    entries: VecDeque<(String, String, Arc<AlphaRows>)>,
    bytes: usize,
}

impl AlphaCache {
    fn get(&mut self, key: &str, asset: &str) -> Option<Arc<AlphaRows>> {
        let index = self
            .entries
            .iter()
            .position(|(stored, name, _)| stored == key && name == asset)?;
        let entry = self.entries.remove(index).expect("located alpha atlas");
        let result = entry.2.clone();
        self.entries.push_back(entry);
        Some(result)
    }
}

fn alpha_cache() -> &'static Mutex<AlphaCache> {
    static CACHE: OnceLock<Mutex<AlphaCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(AlphaCache::default()))
}

struct VisibleFrame<'a> {
    frame: &'a MapVisualAreaFrame,
    x: f64,
    y: f64,
    columns: std::ops::Range<u32>,
    rows: std::ops::Range<u32>,
}

struct VisibleAtlas<'a> {
    atlas: &'a MapVisualAreaAtlas,
    frames: Vec<VisibleFrame<'a>>,
}

fn cached_manifest(
    root: &Path,
    map: &NativeMapVisualGeometry,
    verified_key: &str,
) -> Result<Arc<Vec<MapVisualAreaAtlas>>, CommandError> {
    type Manifests = VecDeque<(String, Arc<Vec<MapVisualAreaAtlas>>)>;
    static CACHE: OnceLock<Mutex<Manifests>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(VecDeque::new()))
        .lock()
        .map_err(|_| invalid("地图图集清单缓存锁已损坏"))?;
    if let Some(index) = cache.iter().position(|(key, _)| key == verified_key) {
        let entry = cache.remove(index).expect("located manifest");
        let result = entry.1.clone();
        cache.push_back(entry);
        return Ok(result);
    }
    let manifest = inspect_native_map_visual_manifest(root, &map.metadata)?;
    let result = Arc::new(manifest.area_atlases);
    if cache.len() >= 4 {
        cache.pop_front();
    }
    cache.push_back((verified_key.to_owned(), result.clone()));
    Ok(result)
}

fn cached_alpha(
    root: &Path,
    atlas: &MapVisualAreaAtlas,
    verified_key: &str,
    read_micros: &std::sync::atomic::AtomicU64,
    alpha_micros: &std::sync::atomic::AtomicU64,
) -> Result<Arc<AlphaRows>, CommandError> {
    
    
    let mut cache = alpha_cache()
        .lock()
        .map_err(|_| invalid("地图透明度缓存锁已损坏"))?;
    if let Some(result) = cache.get(verified_key, &atlas.asset_key) {
        return Ok(result);
    }
    drop(cache);
    let started = std::time::Instant::now();
    let bytes = read_area_atlas_bytes(root, atlas)?;
    read_micros.fetch_add(started.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
    let started = std::time::Instant::now();
    let result = Arc::new(AlphaRows::from_webp(&bytes)?);
    alpha_micros.fetch_add(started.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
    let bytes = result.bytes();
    let mut cache = alpha_cache()
        .lock()
        .map_err(|_| invalid("地图透明度缓存锁已损坏"))?;
    if let Some(existing) = cache.get(verified_key, &atlas.asset_key) {
        return Ok(existing);
    }
    if bytes <= CACHE_BYTES {
        while cache.bytes + bytes > CACHE_BYTES || cache.entries.len() >= CACHE_ATLASES {
            let (_, _, retired) = cache.entries.pop_front().expect("cache exceeds limits");
            cache.bytes -= retired.bytes();
        }
        cache.bytes += bytes;
        cache.entries.push_back((
            verified_key.to_owned(),
            atlas.asset_key.clone(),
            result.clone(),
        ));
    }
    Ok(result)
}


pub fn prepare_native_map_area_mask_cache(
    root: &Path,
    map: &NativeMapVisualGeometry,
    verified_key: &str,
) -> Result<(), CommandError> {
    
    cached_manifest(root, map, verified_key).map(drop)
}

pub fn render_cached_native_map_area_mask_region(
    root: &Path,
    map: &NativeMapVisualGeometry,
    region: &MapVisualAreaMaskRegion,
    verified_key: &str,
) -> Result<Vec<u8>, CommandError> {
    let started = std::time::Instant::now();
    let decode_micros = std::sync::atomic::AtomicU64::new(0);
    let read_micros = std::sync::atomic::AtomicU64::new(0);
    let alpha_micros = std::sync::atomic::AtomicU64::new(0);
    let mut composite_micros = 0u128;
    let (width, bytes) = region_layout(map, region)?;
    let atlases = cached_manifest(root, map, verified_key)?;
    let mut mask = vec![0; bytes];
    let encode_coverage = map
        .area_bounds
        .keys()
        .all(|id| id.saturating_add(1) <= u32::from(PACKED_AREA_ID_MASK));
    let mut visible_atlases = Vec::new();
    for atlas in atlases.iter() {
        let mut visible_frames = Vec::new();
        for frame in &atlas.frames {
            let bounds = map
                .area_bounds
                .get(&frame.area_id)
                .ok_or_else(|| invalid(format!("地块蒙版引用了不存在的地块 {}", frame.area_id)))?;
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
                if columns.is_empty() || rows.is_empty() {
                    continue;
                }
                visible_frames.push(VisibleFrame {
                    frame,
                    x,
                    y,
                    columns,
                    rows,
                });
            }
        }
        if !visible_frames.is_empty() {
            visible_atlases.push(VisibleAtlas {
                atlas,
                frames: visible_frames,
            });
        }
    }
    let warmed = {
        let mut cache = alpha_cache()
            .lock()
            .map_err(|_| invalid("地图透明度缓存锁已损坏"))?;
        visible_atlases.iter().map(|work| cache.get(verified_key, &work.atlas.asset_key))
            .collect::<Option<Vec<_>>>()
    };
    let manifest_ms = started.elapsed().as_millis();
    let mut consume = |work: &VisibleAtlas<'_>, alpha: Arc<AlphaRows>| -> Result<(), CommandError> {
        let started = std::time::Instant::now();
        
        for item in &work.frames {
            composite_region_frame(&mut mask, width, region, alpha.as_ref(), item.frame,
                item.x, item.y, item.columns.clone(), item.rows.clone(), encode_coverage)?;
        }
        composite_micros += started.elapsed().as_micros();
        Ok(())
    };
    if let Some(warmed) = warmed {
        
        for (work, alpha) in visible_atlases.iter().zip(warmed) {
            consume(work, alpha)?;
        }
    } else {
        crate::resource_parallel::for_each_buffered(
            &visible_atlases,
            32 * 1024 * 1024,
            2 * 1024 * 1024,
            |work| {
                let started = std::time::Instant::now();
                let result = cached_alpha(root, work.atlas, verified_key, &read_micros, &alpha_micros);
                decode_micros.fetch_add(started.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                result
            },
            consume,
        )?;
    }
    if let Some(path) = std::env::var_os("CE_OPEN_PROFILE") {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "[mask-profile] map={} step={} atlases={} manifest={}ms decode-total={}ms read={}ms alpha={}ms composite={}ms total={}ms", map.metadata.map_id, region.sample_step, visible_atlases.len(), manifest_ms, decode_micros.load(std::sync::atomic::Ordering::Relaxed) / 1000, read_micros.load(std::sync::atomic::Ordering::Relaxed) / 1000, alpha_micros.load(std::sync::atomic::Ordering::Relaxed) / 1000, composite_micros / 1000, started.elapsed().as_millis());
        }
    }
    Ok(mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_alpha_matches_source_pixels_and_rejects_incomplete_data() {
        for transparent in [false, true] {
            let image = RgbaImage::from_fn(128, 128, |x, y| image::Rgba([
                x as u8, y as u8, (x ^ y) as u8,
                if transparent { ((x * 7 + y * 13) % 256) as u8 } else { 255 },
            ]));
            let mut bytes = webp::Encoder::from_rgba(image.as_raw(), 128, 128).encode_lossless().to_vec();
            assert_eq!(webp::BitstreamFeatures::new(&bytes).unwrap().has_alpha(), transparent);
            let alpha = AlphaRows::from_webp(&bytes).unwrap();
            for (x, y, pixel) in image.enumerate_pixels() {
                assert_eq!(alpha.alpha(x, y), pixel[3]);
            }
            bytes.truncate(bytes.len() / 2);
            assert!(AlphaRows::from_webp(&bytes).is_err());
        }
    }

    #[test]
    fn alpha_cache_keeps_source_identity_and_refreshes_recency() {
        let alpha = Arc::new(AlphaRows::from_image(&RgbaImage::from_pixel(
            8,
            8,
            image::Rgba([0, 0, 0, 255]),
        )));
        let mut cache = AlphaCache::default();
        cache
            .entries
            .push_back(("source-a".into(), "one.webp".into(), alpha.clone()));
        cache
            .entries
            .push_back(("source-a".into(), "two.webp".into(), alpha.clone()));
        assert!(cache.get("source-b", "one.webp").is_none());
        assert!(cache.get("source-a", "missing.webp").is_none());
        assert!(Arc::ptr_eq(
            &cache.get("source-a", "one.webp").unwrap(),
            &alpha
        ));
        assert_eq!(cache.entries.back().unwrap().1, "one.webp");
    }

    #[test]
    fn alpha_rows_preserve_every_pixel_including_partial_edges() {
        let mut image = RgbaImage::new(35, 33);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            pixel[3] = if x < 16 {
                255
            } else {
                ((x * 7 + y * 13) % 256) as u8
            };
        }
        let blocks = AlphaRows::from_image(&image);
        for (x, y, pixel) in image.enumerate_pixels() {
            assert_eq!(blocks.alpha(x, y), pixel[3]);
        }
    }

    #[test]
    fn compressed_rows_preserve_fractional_sampling_and_transparency() {
        let mut image = RgbaImage::from_pixel(64, 64, image::Rgba([0, 0, 0, 255]));
        image.put_pixel(31, 32, image::Rgba([0, 0, 0, 73]));
        let alpha = AlphaRows::from_image(&image);
        assert!(alpha.bytes() < 1024);
        let frame = MapVisualAreaFrame {
            area_id: 0,
            x: 0,
            y: 0,
            width: 64,
            height: 64,
            reference_x: 0,
            reference_y: 0,
            render_scale_units: 125_000_000,
        };
        for x in [-1.0, 0.0, 38.75, 39.2, 79.9, 80.0] {
            for y in [0.0, 39.5, 40.0, 40.75, 80.0] {
                assert_eq!(
                    sample_frame_alpha(&alpha, &frame, x, y),
                    sample_frame_alpha(&image, &frame, x, y)
                );
            }
        }
    }
}
