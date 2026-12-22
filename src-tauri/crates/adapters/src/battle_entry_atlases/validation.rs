use super::*;

pub(super) fn validate_texture_path(path: &str, label: &str) -> Result<(), CommandError> {
    if path.is_empty() || path.len() > 200 || !path.is_ascii() {
        return Err(invalid(format!("{label} 的 Texture name 无效")));
    }
    let mut components = Path::new(path).components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return Err(invalid(format!(
            "{label} 的 Texture name 必须是 assets 根目录下的安全单文件名"
        )));
    }
    let extension = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if !extension.eq_ignore_ascii_case("png") && !extension.eq_ignore_ascii_case("webp") {
        return Err(invalid(format!("{label} 的纹理只允许 PNG 或 WebP")));
    }
    Ok(())
}

pub(super) fn validate_sprite_name(name: &str, label: &str) -> Result<(), CommandError> {
    if name.is_empty()
        || name.len() > 200
        || !name.is_ascii()
        || !name.ends_with(".png")
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
    {
        return Err(invalid(format!("{label} 包含无效精灵名")));
    }
    Ok(())
}

pub(super) fn validate_dimensions(
    width: u32,
    height: u32,
    max_dimension: u32,
    max_pixels: u64,
    label: &str,
) -> Result<(), CommandError> {
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| invalid(format!("{label} 像素数量溢出")))?;
    if width == 0
        || height == 0
        || width > max_dimension
        || height > max_dimension
        || pixels > max_pixels
    {
        return Err(invalid(format!("{label} 尺寸或像素数量超过安全上限")));
    }
    Ok(())
}

pub(super) fn attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    label: &str,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut result = BTreeMap::new();
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| invalid(format!("{label} 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid(format!("{label} 属性名不是 UTF-8")))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("{label} 属性 {key} 无法解码：{error}")))?
            .into_owned();
        if result.insert(key.clone(), value).is_some() {
            return Err(invalid(format!("{label} 属性 {key} 重复")));
        }
    }
    Ok(result)
}

pub(super) fn take_required_text(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<String, CommandError> {
    attributes
        .remove(key)
        .ok_or_else(|| invalid(format!("{label} 缺少 {key} 属性")))
}

pub(super) fn take_u32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<u32, CommandError> {
    attributes
        .remove(key)
        .ok_or_else(|| invalid(format!("{label} 缺少 {key} 属性")))?
        .parse::<u32>()
        .map_err(|_| invalid(format!("{label} 的 {key} 必须是 32 位非负整数")))
}

pub(super) fn take_nonzero_u32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    label: &str,
) -> Result<u32, CommandError> {
    let value = take_u32(attributes, key, label)?;
    if value == 0 {
        return Err(invalid(format!("{label} 的 {key} 必须大于零")));
    }
    Ok(value)
}

pub(super) fn take_optional_i32(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    default: i32,
    label: &str,
) -> Result<i32, CommandError> {
    attributes.remove(key).map_or(Ok(default), |value| {
        value
            .parse::<i32>()
            .map_err(|_| invalid(format!("{label} 的 {key} 必须是 32 位整数")))
    })
}

pub(super) fn read_external_file(path: &Path) -> Result<(PathBuf, Vec<u8>), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取待导入入口图片：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid("待导入入口图片必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err(invalid("待导入入口图片必须非空且不超过 40 MiB"));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| invalid(format!("无法规范化待导入入口图片：{error}")))?;
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid(format!("无法读取待导入入口图片：{error}")))?;
    Ok((canonical, bytes))
}

pub(super) fn read_optional_regular_file(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<Option<Vec<u8>>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if is_link_like(&metadata) || !metadata.is_file() {
                return Err(invalid(format!("{label} 必须是非符号链接普通文件")));
            }
            if metadata.len() == 0 || metadata.len() > max_bytes {
                return Err(invalid(format!("{label} 为空或超过安全上限")));
            }
            fs::read(path)
                .map(Some)
                .map_err(|error| invalid(format!("无法读取 {label}：{error}")))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(invalid(format!("无法检查 {label}：{error}"))),
    }
}

pub(super) fn read_required_regular_file(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, CommandError> {
    read_optional_regular_file(path, max_bytes, label)?
        .ok_or_else(|| working_copy_error(format!("受控工作副本缺少 {label}")))
}

pub(super) fn canonical_directory(path: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| invalid(format!("无法读取 WC2 assets 根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("WC2 assets 根必须是非符号链接目录"));
    }
    fs::canonicalize(path)
        .map_err(|error| invalid(format!("无法规范化 WC2 assets 根目录：{error}")))
}

pub(super) fn checked_total(current: u64, added: u64) -> Result<u64, CommandError> {
    let total = current
        .checked_add(added)
        .ok_or_else(|| invalid("战役入口 Atlas 资源总大小溢出"))?;
    if total > MAX_TOTAL_BYTES {
        return Err(invalid("战役入口 Atlas 资源总大小超过 160 MiB 安全上限"));
    }
    Ok(total)
}

pub(super) fn file_contract(relative_path: &str, bytes: &[u8]) -> BattleEntryAtlasFileContract {
    BattleEntryAtlasFileContract {
        relative_path: relative_path.into(),
        sha256: sha256_hex(bytes),
        byte_length: bytes.len() as u64,
    }
}

pub(super) fn image_format_name(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::WebP => "webp",
        ImageFormat::Jpeg => "jpeg",
        _ => "unsupported",
    }
}

pub(super) fn ascii_path_key(path: &str) -> String {
    path.to_ascii_lowercase()
}

#[cfg(unix)]
pub(super) fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
pub(super) fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_BATTLE_ENTRY_ATLASES", message, false)
}

pub(super) fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

