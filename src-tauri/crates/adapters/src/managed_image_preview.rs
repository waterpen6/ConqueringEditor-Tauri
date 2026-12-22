use std::{
    collections::VecDeque,
    fs,
    io::Cursor,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
    time::SystemTime,
};

use domain::CommandError;
use image::{imageops::FilterType, DynamicImage, GenericImageView, ImageFormat};
use sha2::{Digest, Sha256};

pub(crate) const MANAGED_IMAGE_PREVIEW_MAX_EDGE: u32 = 512;
pub(crate) const MANAGED_IMAGE_PREVIEW_MAX_BYTES: usize = 2 * 1024 * 1024;
const EXACT_IMAGE_PREVIEW_MAX_EDGE: u32 = 2_048;
const EXACT_IMAGE_PREVIEW_MAX_PIXELS: u64 = 4_194_304;
const EXACT_IMAGE_PREVIEW_MAX_BYTES: usize = 8 * 1024 * 1024;
const DECODED_IMAGE_CACHE_MAX_BYTES: usize = 128 * 1024 * 1024;
const DECODED_IMAGE_CACHE_MAX_ENTRIES: usize = 16;

#[derive(Clone, PartialEq, Eq)]
struct FrozenFileVersion {
    canonical_path: PathBuf,
    byte_length: u64,
    modified: SystemTime,
    created: Option<SystemTime>,
}

#[derive(Clone, PartialEq, Eq)]
struct DecodedImageCacheKey {
    file: FrozenFileVersion,
    sha256: String,
    width: u32,
    height: u32,
}

struct DecodedImageCacheEntry {
    key: DecodedImageCacheKey,
    image: Arc<image::RgbaImage>,
    byte_length: usize,
}

#[derive(Default)]
struct DecodedImageCache {
    entries: VecDeque<DecodedImageCacheEntry>,
    byte_length: usize,
    loading: Vec<(DecodedImageCacheKey, Weak<Mutex<()>>)>,
}

impl DecodedImageCache {
    fn loading_gate(&mut self, key: &DecodedImageCacheKey) -> Arc<Mutex<()>> {
        self.loading.retain(|(_, gate)| gate.strong_count() > 0);
        if let Some(gate) = self.loading.iter().find_map(|(candidate, gate)| {
            (candidate == key).then(|| gate.upgrade()).flatten()
        }) {
            return gate;
        }
        let gate = Arc::new(Mutex::new(()));
        self.loading.push((key.clone(), Arc::downgrade(&gate)));
        gate
    }

    fn get(&mut self, key: &DecodedImageCacheKey) -> Option<Arc<image::RgbaImage>> {
        let index = self.entries.iter().position(|entry| &entry.key == key)?;
        let entry = self.entries.remove(index)?;
        let image = Arc::clone(&entry.image);
        self.entries.push_back(entry);
        Some(image)
    }

    fn insert(&mut self, key: DecodedImageCacheKey, image: Arc<image::RgbaImage>) {
        let Some(byte_length) = image
            .width()
            .checked_mul(image.height())
            .and_then(|pixels| pixels.checked_mul(4))
            .and_then(|bytes| usize::try_from(bytes).ok())
        else {
            return;
        };
        if byte_length > DECODED_IMAGE_CACHE_MAX_BYTES {
            return;
        }
        if let Some(index) = self.entries.iter().position(|entry| entry.key == key) {
            if let Some(previous) = self.entries.remove(index) {
                self.byte_length -= previous.byte_length;
            }
        }
        self.byte_length = self.byte_length.saturating_add(byte_length);
        self.entries.push_back(DecodedImageCacheEntry {
            key,
            image,
            byte_length,
        });
        while self.entries.len() > DECODED_IMAGE_CACHE_MAX_ENTRIES
            || self.byte_length > DECODED_IMAGE_CACHE_MAX_BYTES
        {
            let Some(removed) = self.entries.pop_front() else {
                break;
            };
            self.byte_length = self.byte_length.saturating_sub(removed.byte_length);
        }
    }
}

static DECODED_IMAGE_CACHE: OnceLock<Mutex<DecodedImageCache>> = OnceLock::new();

pub(crate) struct FrozenFileSource<'a> {
    pub(crate) root: &'a Path,
    pub(crate) relative_path: &'a str,
    pub(crate) expected_byte_length: u64,
    pub(crate) expected_sha256: &'a str,
    pub(crate) maximum_input_bytes: u64,
    pub(crate) label: &'a str,
}

pub(crate) struct FrozenImagePreviewSource<'a> {
    pub(crate) root: &'a Path,
    pub(crate) relative_path: &'a str,
    pub(crate) expected_byte_length: u64,
    pub(crate) expected_sha256: &'a str,
    pub(crate) expected_width: u32,
    pub(crate) expected_height: u32,
    pub(crate) maximum_input_bytes: u64,
    pub(crate) label: &'a str,
}

pub(crate) struct FrozenImagePreviewRegion {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

pub(crate) fn render_frozen_image_preview(
    source: FrozenImagePreviewSource<'_>,
) -> Result<Vec<u8>, CommandError> {
    let image = load_frozen_image(&source)?;
    encode_preview(&image, source.label)
}

pub(crate) fn render_exact_frozen_image_preview(
    source: FrozenImagePreviewSource<'_>,
) -> Result<Vec<u8>, CommandError> {
    let image = load_frozen_image(&source)?;
    encode_exact_preview(&image, source.label)
}

pub(crate) fn render_frozen_image_region_preview(
    source: FrozenImagePreviewSource<'_>,
    region: FrozenImagePreviewRegion,
) -> Result<Vec<u8>, CommandError> {
    let image = load_frozen_image(&source)?;
    let right = region
        .x
        .checked_add(region.width)
        .ok_or_else(|| verification_error(format!("{} 的预览区域横向溢出", source.label)))?;
    let bottom = region
        .y
        .checked_add(region.height)
        .ok_or_else(|| verification_error(format!("{} 的预览区域纵向溢出", source.label)))?;
    if right > image.width() || bottom > image.height() {
        return Err(verification_error(format!(
            "{} 的预览区域越出冻结图片边界",
            source.label
        )));
    }
    if region.width == 0 || region.height == 0 {
        return Err(CommandError::new("MANAGED_RESOURCE_PREVIEW_UNAVAILABLE",
            format!("{} 是原工程主动隐藏的零尺寸精灵", source.label), false).field("selector"));
    }
    let cropped = image
        .view(region.x, region.y, region.width, region.height)
        .to_image();
    encode_preview(&cropped, source.label)
}

pub(crate) fn load_frozen_image(
    source: &FrozenImagePreviewSource<'_>,
) -> Result<Arc<image::RgbaImage>, CommandError> {
    let file_source = FrozenFileSource {
        root: source.root,
        relative_path: source.relative_path,
        expected_byte_length: source.expected_byte_length,
        expected_sha256: source.expected_sha256,
        maximum_input_bytes: source.maximum_input_bytes,
        label: source.label,
    };
    let key = DecodedImageCacheKey {
        file: frozen_file_version(&file_source)?,
        sha256: source.expected_sha256.to_ascii_lowercase(),
        width: source.expected_width,
        height: source.expected_height,
    };
    let cache = DECODED_IMAGE_CACHE.get_or_init(|| Mutex::new(DecodedImageCache::default()));
    let gate = {
        let mut cache = cache.lock()
            .map_err(|_| CommandError::internal("受管图片解码缓存锁已损坏"))?;
        if let Some(image) = cache.get(&key) {
            return Ok(image);
        }
        cache.loading_gate(&key)
    };
    
    
    let _loading = gate.lock()
        .map_err(|_| CommandError::internal("受管图片加载锁已损坏"))?;
    if let Some(image) = cache.lock()
        .map_err(|_| CommandError::internal("受管图片解码缓存锁已损坏"))?.get(&key) {
        return Ok(image);
    }
    let bytes = load_frozen_file(&file_source)?;
    if frozen_file_version(&file_source)? != key.file {
        return Err(verification_error(format!("{} 在图片读取期间发生变化", source.label)));
    }
    let format = image::guess_format(&bytes).map_err(|error| {
        verification_error(format!("无法识别 {} 图片格式：{error}", source.label))
    })?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(verification_error(format!(
            "{} 不是受支持的 PNG、JPEG 或 WebP 图片",
            source.label
        )));
    }
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| verification_error(format!("无法完整解码 {}：{error}", source.label)))?;
    if decoded.width() != source.expected_width || decoded.height() != source.expected_height {
        return Err(verification_error(format!(
            "{} 的图片尺寸与冻结库存不一致",
            source.label
        )));
    }

    let image = Arc::new(decoded.to_rgba8());
    cache.lock()
        .map_err(|_| CommandError::internal("受管图片解码缓存锁已损坏"))?
        .insert(key, Arc::clone(&image));
    Ok(image)
}

pub(crate) fn load_frozen_file(
    source: &FrozenFileSource<'_>,
) -> Result<Vec<u8>, CommandError> {
    let version = frozen_file_version(source)?;
    let bytes = fs::read(&version.canonical_path).map_err(|error| {
        verification_error(format!("无法读取 {} 冻结资源：{error}", source.label))
    })?;
    if bytes.len() as u64 != source.expected_byte_length
        || !sha256_matches(&bytes, source.expected_sha256)
        || frozen_file_version(source)? != version
    {
        return Err(verification_error(format!(
            "{} 的长度或 SHA-256 与冻结库存不一致",
            source.label
        )));
    }
    Ok(bytes)
}

fn frozen_file_version(source: &FrozenFileSource<'_>) -> Result<FrozenFileVersion, CommandError> {
    let relative_path = Path::new(source.relative_path);
    if relative_path.as_os_str().is_empty()
        || relative_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(verification_error(format!(
            "{} 的冻结资源路径不安全",
            source.label
        )));
    }
    if source.expected_byte_length == 0 || source.expected_byte_length > source.maximum_input_bytes
    {
        return Err(verification_error(format!(
            "{} 的冻结资源长度越出安全预算",
            source.label
        )));
    }

    let root = fs::canonicalize(source.root).map_err(|error| {
        verification_error(format!("无法规范化 {} 工作副本：{error}", source.label))
    })?;
    let candidate = root.join(relative_path);
    let metadata = fs::symlink_metadata(&candidate).map_err(|error| {
        verification_error(format!("无法读取 {} 冻结资源：{error}", source.label))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(verification_error(format!(
            "{} 的冻结资源不是普通文件",
            source.label
        )));
    }
    if metadata.len() != source.expected_byte_length {
        return Err(verification_error(format!(
            "{} 的冻结资源长度已经改变",
            source.label
        )));
    }
    let canonical = fs::canonicalize(&candidate).map_err(|error| {
        verification_error(format!("无法规范化 {} 冻结资源：{error}", source.label))
    })?;
    if canonical != candidate || !canonical.starts_with(&root) {
        return Err(verification_error(format!(
            "{} 的冻结资源越出受控工作副本",
            source.label
        )));
    }

    Ok(FrozenFileVersion {
        canonical_path: canonical,
        byte_length: metadata.len(),
        modified: metadata.modified().map_err(|error| {
            verification_error(format!("无法读取 {} 文件版本：{error}", source.label))
        })?,
        created: metadata.created().ok(),
    })
}

pub(crate) fn encode_preview(
    image: &image::RgbaImage,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let preview = if image.width() <= MANAGED_IMAGE_PREVIEW_MAX_EDGE
        && image.height() <= MANAGED_IMAGE_PREVIEW_MAX_EDGE
    {
        image.clone()
    } else {
        let (width, height) = preview_dimensions(image.width(), image.height());
        image::imageops::resize(image, width, height, FilterType::Lanczos3)
    };
    let expected_dimensions = preview.dimensions();
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(preview)
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|error| preview_error(format!("无法编码 {label} PNG 预览：{error}")))?;
    let output = output.into_inner();
    if output.len() > MANAGED_IMAGE_PREVIEW_MAX_BYTES {
        return Err(CommandError::new(
            "MANAGED_RESOURCE_PREVIEW_TOO_LARGE",
            format!("{label} 的 PNG 预览超过 2 MiB 安全上限"),
            false,
        ));
    }
    let verified = image::load_from_memory_with_format(&output, ImageFormat::Png)
        .map_err(|error| preview_error(format!("无法复检 {label} PNG 预览：{error}")))?;
    if verified.dimensions() != expected_dimensions {
        return Err(preview_error(format!(
            "{label} 的 PNG 预览编码后尺寸发生变化"
        )));
    }
    Ok(output)
}

pub(crate) fn encode_exact_preview(
    image: &image::RgbaImage,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    let pixels = u64::from(image.width())
        .checked_mul(u64::from(image.height()))
        .ok_or_else(|| preview_error(format!("{label} 的原尺寸预览像素数量溢出")))?;
    if image.width() == 0
        || image.height() == 0
        || image.width() > EXACT_IMAGE_PREVIEW_MAX_EDGE
        || image.height() > EXACT_IMAGE_PREVIEW_MAX_EDGE
        || pixels > EXACT_IMAGE_PREVIEW_MAX_PIXELS
    {
        return Err(preview_error(format!("{label} 的原尺寸预览超过安全尺寸")));
    }
    let expected_dimensions = image.dimensions();
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|error| preview_error(format!("无法编码 {label} 原尺寸 PNG 预览：{error}")))?;
    let output = output.into_inner();
    if output.len() > EXACT_IMAGE_PREVIEW_MAX_BYTES {
        return Err(CommandError::new(
            "MANAGED_RESOURCE_PREVIEW_TOO_LARGE",
            format!("{label} 的原尺寸 PNG 预览超过 8 MiB 安全上限"),
            false,
        ));
    }
    let verified = image::load_from_memory_with_format(&output, ImageFormat::Png)
        .map_err(|error| preview_error(format!("无法复检 {label} 原尺寸 PNG 预览：{error}")))?;
    if verified.dimensions() != expected_dimensions {
        return Err(preview_error(format!(
            "{label} 的原尺寸 PNG 预览编码后尺寸发生变化"
        )));
    }
    Ok(output)
}

fn preview_dimensions(width: u32, height: u32) -> (u32, u32) {
    if width >= height {
        (
            MANAGED_IMAGE_PREVIEW_MAX_EDGE,
            ((u64::from(height) * u64::from(MANAGED_IMAGE_PREVIEW_MAX_EDGE) / u64::from(width))
                as u32)
                .max(1),
        )
    } else {
        (
            ((u64::from(width) * u64::from(MANAGED_IMAGE_PREVIEW_MAX_EDGE) / u64::from(height))
                as u32)
                .max(1),
            MANAGED_IMAGE_PREVIEW_MAX_EDGE,
        )
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn sha256_matches(bytes: &[u8], expected: &str) -> bool {
    expected.len() == 64
        && expected.bytes().all(|byte| byte.is_ascii_hexdigit())
        && sha256_hex(bytes).eq_ignore_ascii_case(expected)
}

fn verification_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

fn preview_error(message: impl Into<String>) -> CommandError {
    CommandError::new("MANAGED_RESOURCE_PREVIEW_FAILED", message, false)
}
