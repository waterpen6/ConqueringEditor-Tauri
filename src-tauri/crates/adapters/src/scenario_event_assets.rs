use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use crc32fast::Hasher as Crc32Hasher;
use domain::{CommandError, EventAssetKind, EventAssetSummary};
use image::{ImageFormat, ImageReader};
use sha2::{Digest, Sha256};

use crate::parse_event_popup_layout;

const EVENT_ASSET_DIRECTORIES: [&str; 3] = ["event_images", "event_media", "event_popup"];
const MAX_EVENT_ASSET_FILES: usize = 2_048;
const MAX_EVENT_ASSET_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const MAX_EVENT_IMAGE_BYTES: u64 = 12 * 1024 * 1024;
const MAX_EVENT_MEDIA_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_EVENT_MEDIA_AUDIO_BYTES: u64 = 40 * 1024 * 1024;
const MAX_EVENT_POPUP_LAYOUT_BYTES: u64 = 1024 * 1024;
const MAX_EVENT_ASSET_DEPTH: usize = 8;
const MAX_IMAGE_DIMENSION: u32 = 16_384;
const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_APNG_FRAMES: u32 = 512;

pub fn inspect_scenario_event_assets(root: &Path) -> Result<Vec<EventAssetSummary>, CommandError> {
    let mut paths = Vec::new();
    for directory in EVENT_ASSET_DIRECTORIES {
        let path = root.join(directory);
        if !path.exists() {
            continue;
        }
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| invalid(format!("无法读取事件资产目录 {directory}：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(invalid(format!(
                "事件资产路径 {directory} 必须是非符号链接目录"
            )));
        }
        collect_asset_paths(&path, directory, 1, &mut paths)?;
    }
    paths.sort();
    if paths.len() > MAX_EVENT_ASSET_FILES {
        return Err(invalid("事件资产文件数量超过 2048 个安全上限"));
    }

    let mut total_bytes = 0u64;
    let mut assets = Vec::with_capacity(paths.len());
    for relative_path in paths {
        let path = event_asset_path(root, &relative_path)?;
        let bytes = read_regular_file(&path, &relative_path)?;
        total_bytes = total_bytes
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| invalid("事件资产总大小溢出"))?;
        if total_bytes > MAX_EVENT_ASSET_TOTAL_BYTES {
            return Err(invalid("事件资产总大小超过 256 MiB 安全上限"));
        }
        assets.push(inspect_event_asset_bytes(&relative_path, &bytes)?);
    }
    Ok(assets)
}

pub fn read_verified_scenario_event_asset(
    root: &Path,
    expected: &EventAssetSummary,
) -> Result<Vec<u8>, CommandError> {
    let path = event_asset_path(root, &expected.relative_path)?;
    let bytes = read_regular_file(&path, &expected.relative_path)?;
    let actual = inspect_event_asset_bytes(&expected.relative_path, &bytes)?;
    if &actual != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("事件资产 {} 的身份或内容已改变", expected.relative_path),
            false,
        ));
    }
    Ok(bytes)
}

pub fn read_external_scenario_event_asset(
    source: &Path,
    target_relative_path: &str,
) -> Result<(EventAssetSummary, Vec<u8>), CommandError> {
    let normalized = normalize_event_asset_path(target_relative_path)?;
    let bytes = read_regular_file(source, &source.to_string_lossy())?;
    let summary = inspect_event_asset_bytes(&normalized, &bytes)?;
    Ok((summary, bytes))
}

pub fn event_asset_path(root: &Path, relative_path: &str) -> Result<PathBuf, CommandError> {
    let normalized = normalize_event_asset_path(relative_path)?;
    let mut path = root.to_path_buf();
    for segment in normalized.split('/') {
        path.push(segment);
    }
    Ok(path)
}

pub fn normalize_event_asset_path(value: &str) -> Result<String, CommandError> {
    if value.is_empty()
        || value != value.trim()
        || value.len() > 240
        || value.starts_with('/')
        || value.contains('\\')
        || value.contains(':')
        || value.contains("//")
    {
        return Err(invalid("事件资产路径不是安全的相对路径"));
    }
    let segments = value.split('/').collect::<Vec<_>>();
    if segments.len() < 2 || segments.len() > MAX_EVENT_ASSET_DEPTH + 1 {
        return Err(invalid("事件资产路径层级无效或超过 8 层上限"));
    }
    if !EVENT_ASSET_DIRECTORIES.contains(&segments[0]) {
        return Err(invalid(
            "事件资产必须位于 event_images/、event_media/ 或 event_popup/",
        ));
    }
    for segment in &segments {
        validate_path_segment(segment)?;
    }
    classify_event_asset(value)?;
    Ok(value.to_owned())
}

fn collect_asset_paths(
    directory: &Path,
    relative_directory: &str,
    depth: usize,
    paths: &mut Vec<String>,
) -> Result<(), CommandError> {
    if depth > MAX_EVENT_ASSET_DEPTH {
        return Err(invalid("事件资产目录深度超过 8 层安全上限"));
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| invalid(format!("无法读取事件资产目录：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid(format!("无法读取事件资产目录项：{error}")))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry
            .file_name()
            .to_str()
            .ok_or_else(|| invalid("事件资产文件名必须是有效 UTF-8"))?
            .to_owned();
        validate_path_segment(&name)?;
        let relative_path = format!("{relative_directory}/{name}");
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| invalid(format!("无法读取事件资产元数据：{error}")))?;
        if is_link_like(&metadata) {
            return Err(invalid(format!(
                "事件资产不能包含符号链接或重解析点：{relative_path}"
            )));
        }
        if metadata.is_dir() {
            collect_asset_paths(&entry.path(), &relative_path, depth + 1, paths)?;
        } else if metadata.is_file() {
            normalize_event_asset_path(&relative_path)?;
            paths.push(relative_path);
            if paths.len() > MAX_EVENT_ASSET_FILES {
                return Err(invalid("事件资产文件数量超过 2048 个安全上限"));
            }
        } else {
            return Err(invalid(format!(
                "事件资产包含不支持的文件类型：{relative_path}"
            )));
        }
    }
    Ok(())
}

fn inspect_event_asset_bytes(
    relative_path: &str,
    bytes: &[u8],
) -> Result<EventAssetSummary, CommandError> {
    let kind = classify_event_asset(relative_path)?;
    let maximum = match kind {
        EventAssetKind::EventImage => MAX_EVENT_IMAGE_BYTES,
        EventAssetKind::MediaImage | EventAssetKind::PopupImage => MAX_EVENT_MEDIA_IMAGE_BYTES,
        EventAssetKind::MediaAudio => MAX_EVENT_MEDIA_AUDIO_BYTES,
        EventAssetKind::PopupLayout => MAX_EVENT_POPUP_LAYOUT_BYTES,
    };
    if bytes.is_empty() || bytes.len() as u64 > maximum {
        return Err(invalid(format!(
            "事件资产 {relative_path} 为空或超过 {} MiB 上限",
            maximum / 1024 / 1024
        )));
    }

    let extension = extension_of(relative_path);
    let dimensions = match kind {
        EventAssetKind::EventImage | EventAssetKind::MediaImage | EventAssetKind::PopupImage => {
            Some(validate_image(bytes, extension, relative_path)?)
        }
        EventAssetKind::MediaAudio => {
            validate_audio(bytes, extension, relative_path)?;
            None
        }
        EventAssetKind::PopupLayout => {
            parse_event_popup_layout(bytes)?;
            None
        }
    };
    Ok(EventAssetSummary {
        relative_path: relative_path.into(),
        kind,
        size_bytes: bytes.len() as u64,
        sha256: sha256_hex(bytes),
        width: dimensions.map(|value| value.0),
        height: dimensions.map(|value| value.1),
    })
}

fn classify_event_asset(relative_path: &str) -> Result<EventAssetKind, CommandError> {
    let extension = extension_of(relative_path);
    if relative_path.starts_with("event_images/") && is_image_extension(extension) {
        return Ok(EventAssetKind::EventImage);
    }
    if relative_path.starts_with("event_media/") {
        if is_image_extension(extension) {
            return Ok(EventAssetKind::MediaImage);
        }
        if matches!(extension, "mp3" | "ogg" | "wav") {
            return Ok(EventAssetKind::MediaAudio);
        }
    }
    if relative_path == "event_popup/layout.json" {
        return Ok(EventAssetKind::PopupLayout);
    }
    if relative_path.starts_with("event_popup/") && is_image_extension(extension) {
        return Ok(EventAssetKind::PopupImage);
    }
    Err(invalid(format!(
        "事件资产类型或扩展名不受支持：{relative_path}"
    )))
}

fn validate_image(
    bytes: &[u8],
    extension: &str,
    relative_path: &str,
) -> Result<(u32, u32), CommandError> {
    let format = match extension {
        "png" => {
            validate_png_structure(bytes, relative_path)?;
            ImageFormat::Png
        }
        "jpg" | "jpeg" => {
            if bytes.len() < 4
                || !bytes.starts_with(&[0xff, 0xd8])
                || !bytes.windows(2).any(|marker| marker == [0xff, 0xd9])
            {
                return Err(invalid(format!("JPEG 文件结构无效：{relative_path}")));
            }
            ImageFormat::Jpeg
        }
        "webp" => {
            validate_webp_structure(bytes, relative_path)?;
            ImageFormat::WebP
        }
        _ => return Err(invalid(format!("图片扩展名不受支持：{relative_path}"))),
    };
    let dimensions = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|error| invalid(format!("无法读取图片尺寸 {relative_path}：{error}")))?;
    validate_image_dimensions(dimensions, relative_path)?;
    let decoded = ImageReader::with_format(Cursor::new(bytes), format)
        .decode()
        .map_err(|error| invalid(format!("图片像素无法完整解码 {relative_path}：{error}")))?;
    if decoded.width() != dimensions.0 || decoded.height() != dimensions.1 {
        return Err(invalid(format!(
            "图片头与解码像素尺寸不一致：{relative_path}"
        )));
    }
    Ok(dimensions)
}

fn validate_image_dimensions(
    (width, height): (u32, u32),
    relative_path: &str,
) -> Result<(), CommandError> {
    let pixels = u64::from(width) * u64::from(height);
    if width == 0
        || height == 0
        || width > MAX_IMAGE_DIMENSION
        || height > MAX_IMAGE_DIMENSION
        || pixels > MAX_IMAGE_PIXELS
    {
        return Err(invalid(format!(
            "图片尺寸为空或超过 16384 边长/64M 像素上限：{relative_path}"
        )));
    }
    Ok(())
}

fn validate_png_structure(bytes: &[u8], relative_path: &str) -> Result<(), CommandError> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(invalid(format!("PNG 签名无效：{relative_path}")));
    }
    let mut offset = 8usize;
    let mut chunk_index = 0usize;
    let mut canvas = None;
    let mut seen_idat = false;
    let mut seen_iend = false;
    let mut animation_frames = None;
    let mut frame_controls = 0u32;
    let mut next_sequence = 0u32;
    let mut active_frame = false;
    while offset < bytes.len() {
        if bytes.len() - offset < 12 {
            return Err(invalid(format!("PNG 块头被截断：{relative_path}")));
        }
        let length = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let end = offset
            .checked_add(12)
            .and_then(|value| value.checked_add(length))
            .ok_or_else(|| invalid("PNG 块长度溢出"))?;
        if end > bytes.len() {
            return Err(invalid(format!("PNG 块长度越界：{relative_path}")));
        }
        let chunk_type = &bytes[offset + 4..offset + 8];
        let data = &bytes[offset + 8..offset + 8 + length];
        let expected_crc = u32::from_be_bytes(
            bytes[offset + 8 + length..end]
                .try_into()
                .expect("PNG CRC 固定 4 字节"),
        );
        let mut hasher = Crc32Hasher::new();
        hasher.update(chunk_type);
        hasher.update(data);
        if hasher.finalize() != expected_crc {
            return Err(invalid(format!("PNG 块 CRC 无效：{relative_path}")));
        }
        match chunk_type {
            b"IHDR" => {
                if chunk_index != 0 || length != 13 || canvas.is_some() {
                    return Err(invalid(format!("PNG IHDR 结构无效：{relative_path}")));
                }
                let width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                let height = u32::from_be_bytes(data[4..8].try_into().unwrap());
                validate_image_dimensions((width, height), relative_path)?;
                canvas = Some((width, height));
            }
            b"acTL" => {
                if canvas.is_none() || seen_idat || animation_frames.is_some() || length != 8 {
                    return Err(invalid(format!(
                        "APNG acTL 结构或顺序无效：{relative_path}"
                    )));
                }
                let frames = u32::from_be_bytes(data[0..4].try_into().unwrap());
                if frames == 0 || frames > MAX_APNG_FRAMES {
                    return Err(invalid(format!("APNG 帧数为空或超过 512：{relative_path}")));
                }
                animation_frames = Some(frames);
            }
            b"fcTL" => {
                let Some((canvas_width, canvas_height)) = canvas else {
                    return Err(invalid(format!(
                        "APNG fcTL 出现在 IHDR 前：{relative_path}"
                    )));
                };
                if animation_frames.is_none() || length != 26 {
                    return Err(invalid(format!("APNG fcTL 结构无效：{relative_path}")));
                }
                validate_apng_sequence(data, &mut next_sequence, relative_path)?;
                let width = u32::from_be_bytes(data[4..8].try_into().unwrap());
                let height = u32::from_be_bytes(data[8..12].try_into().unwrap());
                let x = u32::from_be_bytes(data[12..16].try_into().unwrap());
                let y = u32::from_be_bytes(data[16..20].try_into().unwrap());
                if width == 0
                    || height == 0
                    || x.checked_add(width)
                        .is_none_or(|right| right > canvas_width)
                    || y.checked_add(height)
                        .is_none_or(|bottom| bottom > canvas_height)
                    || data[24] > 2
                    || data[25] > 1
                {
                    return Err(invalid(format!(
                        "APNG 帧区域或混合参数无效：{relative_path}"
                    )));
                }
                frame_controls += 1;
                active_frame = true;
            }
            b"fdAT" => {
                if animation_frames.is_none() || !active_frame || length < 5 {
                    return Err(invalid(format!(
                        "APNG fdAT 结构或顺序无效：{relative_path}"
                    )));
                }
                validate_apng_sequence(data, &mut next_sequence, relative_path)?;
            }
            b"IDAT" => {
                if canvas.is_none() || length == 0 {
                    return Err(invalid(format!("PNG IDAT 结构无效：{relative_path}")));
                }
                seen_idat = true;
            }
            b"IEND" => {
                if length != 0 || !seen_idat || end != bytes.len() {
                    return Err(invalid(format!("PNG IEND 结构或位置无效：{relative_path}")));
                }
                seen_iend = true;
            }
            _ => {}
        }
        offset = end;
        chunk_index += 1;
        if seen_iend {
            break;
        }
    }
    if canvas.is_none() || !seen_iend {
        return Err(invalid(format!("PNG 缺少 IHDR 或 IEND：{relative_path}")));
    }
    if let Some(frames) = animation_frames {
        if frame_controls != frames || frame_controls == 0 {
            return Err(invalid(format!(
                "APNG acTL 帧数与 fcTL 数量不一致：{relative_path}"
            )));
        }
    } else if frame_controls != 0 || next_sequence != 0 {
        return Err(invalid(format!("PNG 含未声明的 APNG 块：{relative_path}")));
    }
    Ok(())
}

fn validate_apng_sequence(
    data: &[u8],
    next_sequence: &mut u32,
    relative_path: &str,
) -> Result<(), CommandError> {
    let sequence = u32::from_be_bytes(data[0..4].try_into().unwrap());
    if sequence != *next_sequence {
        return Err(invalid(format!("APNG 序列号不连续：{relative_path}")));
    }
    *next_sequence = next_sequence
        .checked_add(1)
        .ok_or_else(|| invalid("APNG 序列号溢出"))?;
    Ok(())
}

fn validate_webp_structure(bytes: &[u8], relative_path: &str) -> Result<(), CommandError> {
    if bytes.len() < 20 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err(invalid(format!("WebP RIFF 签名无效：{relative_path}")));
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize + 8;
    if declared != bytes.len() {
        return Err(invalid(format!("WebP RIFF 长度不一致：{relative_path}")));
    }
    let mut offset = 12usize;
    let mut image_chunk = false;
    while offset < bytes.len() {
        if bytes.len() - offset < 8 {
            return Err(invalid(format!("WebP 块头被截断：{relative_path}")));
        }
        let chunk = &bytes[offset..offset + 4];
        let length = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let padded = length
            .checked_add(length & 1)
            .ok_or_else(|| invalid("WebP 块长度溢出"))?;
        offset = offset
            .checked_add(8)
            .and_then(|value| value.checked_add(padded))
            .ok_or_else(|| invalid("WebP 块长度溢出"))?;
        if offset > bytes.len() {
            return Err(invalid(format!("WebP 块长度越界：{relative_path}")));
        }
        image_chunk |= matches!(chunk, b"VP8 " | b"VP8L" | b"VP8X");
    }
    if !image_chunk {
        return Err(invalid(format!("WebP 缺少图像块：{relative_path}")));
    }
    Ok(())
}

fn validate_audio(bytes: &[u8], extension: &str, relative_path: &str) -> Result<(), CommandError> {
    match extension {
        "wav" => validate_wav(bytes, relative_path),
        "ogg" => validate_ogg(bytes, relative_path),
        "mp3" => validate_mp3(bytes, relative_path),
        _ => Err(invalid(format!("音频扩展名不受支持：{relative_path}"))),
    }
}

fn validate_wav(bytes: &[u8], relative_path: &str) -> Result<(), CommandError> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(invalid(format!("WAV RIFF 签名无效：{relative_path}")));
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize + 8;
    if declared != bytes.len() {
        return Err(invalid(format!("WAV RIFF 长度不一致：{relative_path}")));
    }
    let mut offset = 12usize;
    let mut valid_format = false;
    let mut data_bytes = 0usize;
    while offset < bytes.len() {
        if bytes.len() - offset < 8 {
            return Err(invalid(format!("WAV 块头被截断：{relative_path}")));
        }
        let chunk = &bytes[offset..offset + 4];
        let length = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let data_start = offset + 8;
        let data_end = data_start
            .checked_add(length)
            .ok_or_else(|| invalid("WAV 块长度溢出"))?;
        if data_end > bytes.len() {
            return Err(invalid(format!("WAV 块长度越界：{relative_path}")));
        }
        if chunk == b"fmt " {
            if length < 16 {
                return Err(invalid(format!("WAV fmt 块过短：{relative_path}")));
            }
            let data = &bytes[data_start..data_end];
            let format = u16::from_le_bytes(data[0..2].try_into().unwrap());
            let channels = u16::from_le_bytes(data[2..4].try_into().unwrap());
            let sample_rate = u32::from_le_bytes(data[4..8].try_into().unwrap());
            let bits = u16::from_le_bytes(data[14..16].try_into().unwrap());
            valid_format = matches!(format, 1 | 3 | 0xfffe)
                && (1..=8).contains(&channels)
                && (8_000..=384_000).contains(&sample_rate)
                && (8..=64).contains(&bits);
        } else if chunk == b"data" {
            data_bytes = data_bytes.saturating_add(length);
        }
        offset = data_end + (length & 1);
        if offset > bytes.len() {
            return Err(invalid(format!("WAV 对齐字节越界：{relative_path}")));
        }
    }
    if !valid_format || data_bytes == 0 {
        return Err(invalid(format!(
            "WAV 缺少有效 fmt 或音频数据：{relative_path}"
        )));
    }
    Ok(())
}

fn validate_ogg(bytes: &[u8], relative_path: &str) -> Result<(), CommandError> {
    let mut offset = 0usize;
    let mut sequences = BTreeMap::<u32, u32>::new();
    let mut ended = BTreeMap::<u32, bool>::new();
    let mut pages = 0usize;
    while offset < bytes.len() {
        if bytes.len() - offset < 27 || &bytes[offset..offset + 4] != b"OggS" {
            return Err(invalid(format!("Ogg 页签名或长度无效：{relative_path}")));
        }
        if bytes[offset + 4] != 0 {
            return Err(invalid(format!("Ogg 页版本不受支持：{relative_path}")));
        }
        let page_segments = bytes[offset + 26] as usize;
        let header_end = offset + 27 + page_segments;
        if header_end > bytes.len() {
            return Err(invalid(format!(
                "Ogg segment table 被截断：{relative_path}"
            )));
        }
        let body_length = bytes[offset + 27..header_end]
            .iter()
            .map(|value| *value as usize)
            .sum::<usize>();
        let page_end = header_end
            .checked_add(body_length)
            .ok_or_else(|| invalid("Ogg 页长度溢出"))?;
        if page_end > bytes.len() {
            return Err(invalid(format!("Ogg 页内容被截断：{relative_path}")));
        }
        let serial = u32::from_le_bytes(bytes[offset + 14..offset + 18].try_into().unwrap());
        let sequence = u32::from_le_bytes(bytes[offset + 18..offset + 22].try_into().unwrap());
        let header_type = bytes[offset + 5];
        let expected_sequence = sequences.entry(serial).or_insert(0);
        if sequence != *expected_sequence || (sequence == 0) != (header_type & 0x02 != 0) {
            return Err(invalid(format!(
                "Ogg 页序列或 BOS 标记无效：{relative_path}"
            )));
        }
        *expected_sequence = expected_sequence
            .checked_add(1)
            .ok_or_else(|| invalid("Ogg 页序列溢出"))?;
        if sequence == 0 {
            let body = &bytes[header_end..page_end];
            if !(body.starts_with(b"\x01vorbis") || body.starts_with(b"OpusHead")) {
                return Err(invalid(format!(
                    "Ogg 不是 Vorbis 或 Opus 音频：{relative_path}"
                )));
            }
        }
        let stored_crc = u32::from_le_bytes(bytes[offset + 22..offset + 26].try_into().unwrap());
        let mut page = bytes[offset..page_end].to_vec();
        page[22..26].fill(0);
        if ogg_crc(&page) != stored_crc {
            return Err(invalid(format!("Ogg 页 CRC 无效：{relative_path}")));
        }
        if header_type & 0x04 != 0 {
            ended.insert(serial, true);
        }
        pages += 1;
        offset = page_end;
    }
    if pages == 0
        || sequences
            .keys()
            .any(|serial| !ended.get(serial).copied().unwrap_or(false))
    {
        return Err(invalid(format!("Ogg 缺少完整页或 EOS：{relative_path}")));
    }
    Ok(())
}

fn ogg_crc(bytes: &[u8]) -> u32 {
    let mut crc = 0u32;
    for byte in bytes {
        crc ^= u32::from(*byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn validate_mp3(bytes: &[u8], relative_path: &str) -> Result<(), CommandError> {
    crate::inspect_mp3(bytes, relative_path)
        .map(|_| ())
        .map_err(|error| invalid(error.message))
}

fn read_regular_file(path: &Path, label: &str) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取事件资产 {label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid(format!("事件资产必须是普通文件：{label}")));
    }
    if metadata.len() > MAX_EVENT_MEDIA_AUDIO_BYTES {
        return Err(invalid(format!("事件资产超过 40 MiB 绝对上限：{label}")));
    }
    fs::read(path).map_err(|error| invalid(format!("无法读取事件资产 {label}：{error}")))
}

fn validate_path_segment(segment: &str) -> Result<(), CommandError> {
    if segment.is_empty()
        || matches!(segment, "." | "..")
        || segment.len() > 120
        || segment.ends_with(['.', ' '])
        || segment
            .chars()
            .any(|character| character.is_control() || "<>:\"\\|?*".contains(character))
        || is_windows_reserved_name(segment)
    {
        return Err(invalid(format!("事件资产路径段无效：{segment}")));
    }
    Ok(())
}

fn is_windows_reserved_name(segment: &str) -> bool {
    let base = segment
        .split_once('.')
        .map_or(segment, |(base, _)| base)
        .to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || base
            .strip_prefix("COM")
            .or_else(|| base.strip_prefix("LPT"))
            .is_some_and(|suffix| suffix.len() == 1 && matches!(suffix.as_bytes()[0], b'1'..=b'9'))
}

fn extension_of(path: &str) -> &str {
    path.rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or("")
}

fn is_image_extension(extension: &str) -> bool {
    matches!(extension, "png" | "jpg" | "jpeg" | "webp")
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_EVENT_ASSET", message, false)
}
