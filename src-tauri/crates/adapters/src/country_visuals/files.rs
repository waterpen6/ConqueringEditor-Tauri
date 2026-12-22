use super::*;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

type VerifiedTexture = ([u8; 32], ImageFormat, (u32, u32));
static VERIFIED_TEXTURES: OnceLock<Mutex<VecDeque<VerifiedTexture>>> = OnceLock::new();

pub(super) fn inspect_texture(
    bytes: &[u8],
    file_name: &str,
    expected_format: ImageFormat,
    decode_pixels: bool,
) -> Result<(u32, u32), CommandError> {
    if bytes.len() as u64 > MAX_TEXTURE_BYTES {
        return Err(visual_error(format!("{file_name} 超过 64 MiB 安全上限")));
    }
    
    
    let digest = decode_pixels.then(|| <[u8; 32]>::from(Sha256::digest(bytes)));
    let cache = VERIFIED_TEXTURES.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Some(digest) = digest {
        let mut verified = cache.lock().map_err(|_| visual_error("纹理校验缓存锁失效"))?;
        if let Some(index) = verified.iter().position(|entry| entry.0 == digest && entry.1 == expected_format) {
            let entry = verified.remove(index).unwrap();
            let dimensions = entry.2;
            verified.push_back(entry);
            return Ok(dimensions);
        }
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| visual_error(format!("无法识别纹理 {file_name}：{error}")))?;
    if reader.format() != Some(expected_format) {
        return Err(visual_error(format!(
            "纹理 {file_name} 的真实格式与扩展名不一致"
        )));
    }
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| visual_error(format!("无法读取纹理 {file_name} 尺寸：{error}")))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| visual_error(format!("纹理 {file_name} 像素数量溢出")))?;
    if width == 0
        || height == 0
        || width > MAX_TEXTURE_DIMENSION
        || height > MAX_TEXTURE_DIMENSION
        || pixels > MAX_TEXTURE_PIXELS
    {
        return Err(visual_error(format!(
            "纹理 {file_name} 尺寸 {width}x{height} 超出安全上限"
        )));
    }
    if decode_pixels {
        let decoded = ImageReader::with_format(Cursor::new(bytes), expected_format)
            .decode()
            .map_err(|error| visual_error(format!("纹理 {file_name} 无法完整解码：{error}")))?;
        if decoded.width() != width || decoded.height() != height {
            return Err(visual_error(format!(
                "纹理 {file_name} 的图片头尺寸与解码像素尺寸不一致"
            )));
        }
    }
    if let Some(digest) = digest {
        let mut verified = cache.lock().map_err(|_| visual_error("纹理校验缓存锁失效"))?;
        if verified.len() >= 512 { verified.pop_front(); }
        verified.push_back((digest, expected_format, (width, height)));
    }
    Ok((width, height))
}

pub(super) fn validate_sprite_geometry<'a>(
    file_name: &str,
    sprites: impl Iterator<Item = &'a AtlasSpriteContract>,
    texture_width: u32,
    texture_height: u32,
) -> Result<Vec<String>, CommandError> {
    let sprites = sprites.collect::<Vec<_>>();
    let mut unique = BTreeMap::new();
    let mut out_of_bounds = BTreeSet::new();
    for sprite in sprites {
        if sprite.width == 0 || sprite.height == 0 {
            continue;
        }
        let Some(right) = sprite.x.checked_add(sprite.width) else {
            out_of_bounds.insert(sprite.name.clone());
            continue;
        };
        let Some(bottom) = sprite.y.checked_add(sprite.height) else {
            out_of_bounds.insert(sprite.name.clone());
            continue;
        };
        if right > texture_width || bottom > texture_height {
            out_of_bounds.insert(sprite.name.clone());
            continue;
        }
        unique
            .entry((sprite.x, sprite.y, sprite.width, sprite.height))
            .or_insert(sprite);
    }

    let unique = unique.into_values().collect::<Vec<_>>();
    let mut active_by_y = BTreeMap::<u32, usize>::new();
    let mut endings = BinaryHeap::<Reverse<(u32, usize)>>::new();
    let mut partial_overlap = None;
    for (index, sprite) in unique.iter().enumerate() {
        while endings
            .peek()
            .is_some_and(|Reverse((right, _))| *right <= sprite.x)
        {
            let Reverse((_, expired_index)) = endings.pop().expect("已确认存在结束事件");
            active_by_y.remove(&unique[expired_index].y);
        }
        let bottom = sprite.y + sprite.height;
        if let Some((_, other_index)) = active_by_y.range(..bottom).next_back() {
            let other = unique[*other_index];
            if other.y + other.height > sprite.y {
                partial_overlap = Some((other.name.clone(), sprite.name.clone()));
                break;
            }
        }
        let previous = active_by_y.insert(sprite.y, index);
        debug_assert!(previous.is_none());
        endings.push(Reverse((sprite.x + sprite.width, index)));
    }
    let mut warnings = Vec::new();
    if !out_of_bounds.is_empty() {
        let names = out_of_bounds.iter().take(8).cloned().collect::<Vec<_>>().join("、");
        let remaining = out_of_bounds.len().saturating_sub(8);
        let suffix = if remaining > 0 {
            format!("等（另有 {remaining} 项）")
        } else {
            String::new()
        };
        warnings.push(format!(
            "{file_name} 包含 {} 个越出 {texture_width}x{texture_height} 纹理边界的 Image：{names}{suffix}；原版运行时接受其资源身份，编辑器已保留并禁止不安全的像素读取",
            out_of_bounds.len()
        ));
    }
    if let Some((left, right)) = partial_overlap {
        warnings.push(format!(
            "{file_name} 的 {left} 与 {right} 存在部分像素重叠；原版运行时允许共享像素，编辑器将禁止覆盖式原位编辑"
        ));
    }
    Ok(warnings)
}

pub(super) fn sprite_geometry_within_texture(
    sprite: &AtlasSpriteContract,
    texture_width: u32,
    texture_height: u32,
) -> bool {
    sprite.width > 0
        && sprite.height > 0
        && sprite
            .x
            .checked_add(sprite.width)
            .is_some_and(|right| right <= texture_width)
        && sprite
            .y
            .checked_add(sprite.height)
            .is_some_and(|bottom| bottom <= texture_height)
}

pub(super) fn sprite_rectangles_overlap(
    left: &AtlasSpriteContract,
    right: &AtlasSpriteContract,
) -> bool {
    let Some(left_right) = left.x.checked_add(left.width) else {
        return true;
    };
    let Some(left_bottom) = left.y.checked_add(left.height) else {
        return true;
    };
    let Some(right_right) = right.x.checked_add(right.width) else {
        return true;
    };
    let Some(right_bottom) = right.y.checked_add(right.height) else {
        return true;
    };
    left.width > 0
        && left.height > 0
        && right.width > 0
        && right.height > 0
        && left.x < right_right
        && left_right > right.x
        && left.y < right_bottom
        && left_bottom > right.y
}

pub(super) fn validate_animation_binary(bytes: &[u8], file_name: &str) -> Result<(), CommandError> {
    if bytes.len() < 8 || &bytes[..4] != b"BILE" {
        return Err(visual_error(format!(
            "动画二进制 {file_name} 缺少已验证的 BILE 文件头"
        )));
    }
    Ok(())
}

pub(super) fn canonical_visual_root(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        visual_error(format!(
            "无法读取国家视觉资产根目录 {}：{error}",
            path.display()
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(visual_error("国家视觉资产根目录必须是非符号链接目录"));
    }
    fs::canonicalize(path).map_err(|error| {
        visual_error(format!(
            "无法规范化国家视觉资产根目录 {}：{error}",
            path.display()
        ))
    })
}

pub(super) fn read_visual_file(
    root: &Path,
    relative_path: &str,
    max_bytes: u64,
    kind: &str,
) -> Result<Vec<u8>, CommandError> {
    validate_flat_file_name(relative_path, relative_path, "fileName")?;
    let path = root.join(relative_path);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| visual_error(format!("无法读取 {kind} {relative_path}：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(visual_error(format!(
            "{kind} 必须是非符号链接普通文件：{relative_path}"
        )));
    }
    if metadata.len() > max_bytes {
        return Err(visual_error(format!(
            "{kind} {relative_path} 超过 {max_bytes} 字节安全上限"
        )));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| visual_error(format!("无法规范化 {kind} {relative_path}：{error}")))?;
    if canonical.parent() != Some(root) {
        return Err(visual_error(format!(
            "{kind} 越出国家视觉资产根目录：{relative_path}"
        )));
    }
    fs::read(canonical)
        .map_err(|error| visual_error(format!("无法读取 {kind} {relative_path}：{error}")))
}

pub(super) fn insert_file_contract(
    files: &mut BTreeMap<String, CountryVisualFileContract>,
    file_name: &str,
    bytes: &[u8],
) -> Result<(), CommandError> {
    let contract = CountryVisualFileContract {
        file_name: file_name.to_owned(),
        sha256: sha256_hex(bytes),
        byte_len: bytes.len() as u64,
    };
    if files.insert(file_name.to_owned(), contract).is_some() {
        return Err(visual_error(format!(
            "国家视觉合约包含重复文件 {file_name}"
        )));
    }
    Ok(())
}

pub(super) fn add_total_bytes(total: &mut u64, bytes: usize, file_name: &str) -> Result<(), CommandError> {
    *total = total
        .checked_add(bytes as u64)
        .ok_or_else(|| visual_error("国家视觉资源总体积溢出"))?;
    if *total > MAX_TOTAL_BYTES {
        return Err(visual_error(format!(
            "加入 {file_name} 后国家视觉资源总体积超过 512 MiB 安全上限"
        )));
    }
    Ok(())
}

pub(super) fn file_limit(file_name: &str) -> u64 {
    match Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some("xml") => MAX_DESCRIPTOR_BYTES,
        Some("bin") => MAX_ANIMATION_BYTES,
        _ => MAX_TEXTURE_BYTES,
    }
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:X}", hasher.finalize())
}

pub(super) fn visual_error(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_COUNTRY_VISUAL_RESOURCE", message, false)
}
