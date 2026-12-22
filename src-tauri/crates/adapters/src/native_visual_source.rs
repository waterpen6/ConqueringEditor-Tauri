use std::{collections::BTreeSet, io::Cursor};

use domain::CommandError;
use serde::Deserialize;

use crate::native_package::{
    validate_runtime_files, NativePackageMapManifestV3, MAX_ENTRY_BYTES, MAX_MAP_ID,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeVisualSource {
    version: u8,
    #[serde(default, rename = "editable")]
    _editable: bool,
    map_id: u32,
    width: u32,
    height: u32,
    grid_size: u8,
    wrap_x: bool,
    appearance: String,
    baked_labels: Vec<serde_json::Value>,
    baked_annotations: Vec<serde_json::Value>,
    area_ids_file: String,
    files: Vec<NativeVisualFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeVisualFile {
    name: String,
    file: String,
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_VISUAL_SOURCE", message, false)
}

pub(crate) fn recovery_source(value: &serde_json::Value) -> Result<Option<&serde_json::Value>, CommandError> {
    for key in ["rendererVersion", "artworkRepairVersion"] {
        if value.get(key).is_some_and(|v| v.as_u64().is_none_or(|n| n == 0)) {
            return Err(invalid("视觉源渲染或修复版本无效"));
        }
    }
    let valid_hash = |value: &serde_json::Value| value.as_str().is_some_and(|hash|
        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    if let Some(assets) = value.get("appearanceAssetHashes") {
        if assets.as_object().is_none_or(|hashes| hashes.values().any(|hash| !valid_hash(hash))) {
            return Err(invalid("视觉源素材内容摘要无效"));
        }
    }
    let Some(recovery) = value.get("recovery") else { return Ok(None) };
    let hashes = recovery.get("files").and_then(serde_json::Value::as_object)
        .ok_or_else(|| invalid("视觉源恢复校验清单无效"))?;
    if recovery.get("version").and_then(serde_json::Value::as_u64) != Some(1)
        || recovery.get("appearance").and_then(serde_json::Value::as_str).is_none()
        || !recovery.get("gridSha256").is_some_and(valid_hash)
        || !recovery.get("sourceSha256").is_some_and(valid_hash)
        || hashes.values().any(|hash| !valid_hash(hash)) {
        return Err(invalid("视觉源恢复版本或摘要无效"));
    }
    let files = value.get("files").and_then(serde_json::Value::as_array)
        .ok_or_else(|| invalid("视觉源文件清单无效"))?;
    if hashes.len() != files.len() || files.iter().any(|file|
        file.get("name").and_then(serde_json::Value::as_str).is_none_or(|name| !hashes.contains_key(name))) {
        return Err(invalid("视觉源恢复摘要与文件清单不一致"));
    }
    let original = recovery.get("source").filter(|source| source.is_object())
        .ok_or_else(|| invalid("视觉源恢复原件缺失"))?;
    if original.get("recovery").is_some() { return Err(invalid("视觉源恢复只允许保留一代原件")); }
    Ok(Some(original))
}

pub(crate) fn validate_native_visual_source(
    map: &NativePackageMapManifestV3,
    read: impl Fn(&str) -> Result<Vec<u8>, CommandError>,
) -> Result<(), CommandError> {
    let prefix = format!("maps/{}/", map.map_id);
    let metadata_path = format!("{prefix}native-visuals.json");
    let asset_prefix = format!("{prefix}native-source/");
    let declared = map
        .files
        .editor_assets
        .iter()
        .filter(|file| file.starts_with(&asset_prefix))
        .cloned()
        .collect::<BTreeSet<_>>();
    if !map.files.metadata.contains(&metadata_path) {
        return if declared.is_empty() {
            Ok(())
        } else {
            Err(invalid("视觉源素材缺少对应元数据"))
        };
    }
    let value: serde_json::Value = serde_json::from_slice(&read(&metadata_path)?)
        .map_err(|error| invalid(format!("视觉源元数据无效：{error}")))?;
    let mut expected = validate_source(map, &value, "native-source", &read)?;
    if let Some(original) = recovery_source(&value)? {
        expected.extend(validate_source(map, original, "native-source/recovery", &read)?);
    }
    if expected != declared { return Err(invalid("视觉源素材与声明清单不一致")); }
    Ok(())
}

fn validate_source(map: &NativePackageMapManifestV3, value: &serde_json::Value, source_prefix: &str,
    read: &impl Fn(&str) -> Result<Vec<u8>, CommandError>) -> Result<BTreeSet<String>, CommandError> {
    recovery_source(value)?;
    let prefix = format!("maps/{}/", map.map_id);
    let source: NativeVisualSource = serde_json::from_value(value.clone())
        .map_err(|error| invalid(format!("视觉源元数据无效：{error}")))?;
    if source.version != 1
        || source.map_id == 0
        || source.map_id > MAX_MAP_ID
        || source.grid_size != 8
        || source.width < 8
        || source.width > i32::MAX as u32
        || source.height < 8
        || source.height > i32::MAX as u32
        || !source.width.is_multiple_of(8)
        || !source.height.is_multiple_of(8)
        || source.files.is_empty()
        || source.files.len() > crate::native_package::MAX_ENTRY_COUNT
        || source.area_ids_file != format!("{source_prefix}/area-ids.bin")
    {
        return Err(invalid("视觉源版本、尺寸或文件数量无效"));
    }
    let appearance: serde_json::Value = serde_json::from_str(&source.appearance)
        .map_err(|error| invalid(format!("视觉源样式快照无效：{error}")))?;
    if !appearance.is_object() {
        return Err(invalid("视觉源样式快照必须为对象"));
    }
    for objects in [&source.baked_labels, &source.baked_annotations] {
        if objects.len() > 100_000 {
            return Err(invalid("视觉源烘焙对象数量过多"));
        }
        let mut ids = BTreeSet::new();
        for object in objects {
            let id = object
                .get("id")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| invalid("视觉源烘焙对象缺少标识"))?;
            if id.is_empty() || !ids.insert(id) {
                return Err(invalid("视觉源烘焙对象标识无效或重复"));
            }
        }
    }
    let marks_path = format!("{prefix}{}", source.area_ids_file);
    let mut expected = BTreeSet::from([marks_path.clone()]);
    let mut names = BTreeSet::new();
    for (index, file) in source.files.iter().enumerate() {
        if file.file != format!("{source_prefix}/{index}.bin") || !names.insert(file.name.clone()) {
            return Err(invalid("视觉源文件路径无效或名称重复"));
        }
        expected.insert(format!("{prefix}{}", file.file));
    }
    let mut runtime = map.clone();
    runtime.map_id = source.map_id;
    runtime.width = source.width;
    runtime.height = source.height;
    runtime.grid_size = source.grid_size;
    runtime.files.runtime = source.files.iter().map(|file| file.name.clone()).collect();
    if let Some(compatibility) = runtime.compatibility.as_mut() {
        compatibility.wrap_x = Some(source.wrap_x);
    }
    validate_runtime_files(&runtime)?;
    let marks = read(&marks_path)?;
    if marks.len() as u64 != u64::from(source.width / 8) * u64::from(source.height / 8) * 2
        || marks
            .chunks_exact(2)
            .any(|cell| i16::from_le_bytes([cell[0], cell[1]]) < -1)
    {
        return Err(invalid("视觉源地块栅格长度或取值无效"));
    }
    for file in source.files {
        let bytes = read(&format!("{prefix}{}", file.file))?;
        if bytes.len() as u64 > MAX_ENTRY_BYTES {
            return Err(invalid("视觉源文件超过大小上限"));
        }
        if file.name.ends_with(".webp") {
            let (width, height) =
                image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::WebP)
                    .into_dimensions()
                    .map_err(|error| invalid(format!("视觉源贴图无效：{error}")))?;
            let background = file.name.starts_with(&format!("map{}_", source.map_id));
            let size = 512 * crate::background_texture::density(&file.name);
            if width == 0
                || height == 0
                || width > 8192
                || height > 8192
                || (background && (width != size || height != size))
            {
                return Err(invalid("视觉源贴图尺寸无效"));
            }
        } else if file.name.ends_with(".xml") {
            validate_xml(&file.name, &bytes)?;
        } else {
            return Err(invalid("视觉源包含不支持的文件类型"));
        }
    }
    Ok(expected)
}

fn validate_xml(name: &str, bytes: &[u8]) -> Result<(), CommandError> {
    use quick_xml::{events::Event, Reader};
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("视觉源图集不是 UTF-8"))?;
    let mut reader = Reader::from_str(source);
    let mut texture = false;
    loop {
        match reader.read_event() {
            Ok(Event::DocType(_)) => return Err(invalid("视觉源 XML 不允许文档类型声明")),
            Ok(Event::Empty(node) | Event::Start(node)) if node.name().as_ref() == b"Texture" => {
                if texture {
                    return Err(invalid("视觉源图集重复声明纹理"));
                }
                texture = true;
                let value = node
                    .try_get_attribute("name")
                    .map_err(|error| invalid(error.to_string()))?
                    .ok_or_else(|| invalid("视觉源图集缺少纹理名称"))?;
                let value = value
                    .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                    .map_err(|error| invalid(error.to_string()))?;
                if value != name.replace(".xml", ".webp") {
                    return Err(invalid("视觉源图集纹理引用与文件清单不一致"));
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(invalid(format!("视觉源 XML 无效：{error}"))),
            _ => {}
        }
    }
    if name.starts_with('m') && name.contains("_zone") && !texture {
        return Err(invalid("视觉源图集没有纹理声明"));
    }
    Ok(())
}
