use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    io::Cursor,
    path::Path,
};

use domain::{
    is_canonical_hex_color, CanonicalAssetReference, CanonicalImageImportRecipe,
    CanonicalLineworkStroke, CanonicalMap, CanonicalMapPresentation, CanonicalMapStyle,
    CanonicalObjectGroup, CanonicalPoint, CanonicalRect, CanonicalTextureLibraryEntry,
    CanonicalVectorBoundary, CanonicalVisualLayer, CanonicalVisualLayerContent, CommandError,
    MapPresentationAssetTarget, MAX_NATIVE_AREA_COUNT, MAX_NATIVE_AREA_ID,
};
use image::{ImageFormat, ImageReader};
use serde::Serialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::{
    native_package::validate_archive_path,
    wc2_project::{
        encode_wc2_project_json, parse_wc2_map_presentation, read_regular_file,
        read_wc2_project_json, Wc2ProjectContract,
    },
};

const MAX_NAME_LENGTH: usize = 200;
const MAX_ID_LENGTH: usize = 100;
const MAX_OBJECT_GROUPS: usize = 256;
const MAX_VISUAL_LAYERS: usize = 128;
const MAX_TEXTURES: usize = 512;
const MAX_LINEWORK_STROKES: usize = 5_000;

const MAX_POINTS_PER_STROKE: usize = MAX_PRESENTATION_POINTS;
const MAX_PRESENTATION_POINTS: usize = 250_000;
const MAX_AREA_ID: u32 = MAX_NATIVE_AREA_ID;
const MAX_PRESENTATION_ASSET_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PRESENTATION_ASSET_DIMENSION: u32 = 16_384;
const MAX_PRESENTATION_ASSET_PIXELS: u64 = 100_000_000;
const IMAGE_MIME_TYPES: [&str; 7] = [
    "image/png",
    "image/apng",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/bmp",
    "image/avif",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2PresentationStateFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2PresentationAssetEvidence {
    pub relative_path: String,
    pub sha256: String,
    pub reference_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2PresentationAssetState {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub before_sha256: String,
    pub after_sha256: String,
}

pub fn validate_wc2_presentation_edit_support(
    root: &Path,
    contract: &Wc2ProjectContract,
    map: &CanonicalMap,
) -> Result<(), CommandError> {
    if contract.version() != 6 {
        return Err(lossy_edit_blocked(
            ".wc2map v1-v5 仅支持兼容预览；presentation writer 只接受完整 v6 工程",
        ));
    }
    if !contract
        .maps()
        .iter()
        .any(|entry| entry.map_id == map.map_id)
    {
        return Err(invalid_presentation(format!(
            "工程不包含地图 {}",
            map.map_id
        )));
    }
    let project = read_wc2_project_json(root)?;
    let current = parse_wc2_map_presentation(root, &project, map.map_id)?;
    if Some(current) != map.presentation {
        return Err(lossy_edit_blocked(
            "当前规范 presentation 已偏离 project.json，禁止基于过期投影写回",
        ));
    }
    let presentation = map
        .presentation
        .as_ref()
        .ok_or_else(|| lossy_edit_blocked("地图缺少可验证的 presentation 数据"))?;
    validate_map_presentation(map, presentation)
}

pub fn encode_wc2_presentation_state(
    root: &Path,
    contract: &Wc2ProjectContract,
    source_map: &CanonicalMap,
    replacement: &CanonicalMapPresentation,
) -> Result<Wc2PresentationStateFile, CommandError> {
    validate_wc2_presentation_edit_support(root, contract, source_map)?;
    validate_map_presentation(source_map, replacement)?;
    let before = source_map
        .presentation
        .as_ref()
        .ok_or_else(|| lossy_edit_blocked("地图缺少可验证的 presentation 数据"))?;
    if asset_inventory(before)? != asset_inventory(replacement)? {
        return Err(lossy_edit_blocked(
            "presentation 资产文件或 MIME 集合发生变化；请等待独立资产事务后再写回",
        ));
    }

    let mut project = read_wc2_project_json(root)?;
    let map = project
        .get_mut("maps")
        .and_then(Value::as_array_mut)
        .and_then(|maps| {
            maps.iter_mut().find(|map| {
                map.get("mapId").and_then(Value::as_u64) == Some(u64::from(source_map.map_id))
            })
        })
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid_presentation(format!("工程不包含地图 {}", source_map.map_id)))?;
    merge_presentation(root, map, before, replacement)?;

    let reparsed = parse_wc2_map_presentation(root, &project, source_map.map_id)?;
    if reparsed != *replacement {
        return Err(lossy_edit_blocked(
            "presentation 编码结果无法无损还原为目标规范模型",
        ));
    }
    Ok(Wc2PresentationStateFile {
        relative_path: "project.json".into(),
        bytes: encode_wc2_project_json(&project)?,
    })
}

pub fn inspect_wc2_presentation_asset(
    root: &Path,
    contract: &Wc2ProjectContract,
    source_map: &CanonicalMap,
    target: &MapPresentationAssetTarget,
) -> Result<Wc2PresentationAssetEvidence, CommandError> {
    validate_wc2_presentation_edit_support(root, contract, source_map)?;
    match target {
        MapPresentationAssetTarget::Texture { id }
        | MapPresentationAssetTarget::VisualLayer { id } => validate_id("资产选择器", id)?,
        _ => {}
    }
    let presentation = source_map
        .presentation
        .as_ref()
        .ok_or_else(|| lossy_edit_blocked("地图缺少可验证的 presentation 数据"))?;
    let asset = target.resolve(presentation).ok_or_else(|| {
        invalid_presentation("所选 presentation 资产引用不存在或不是图片图层")
            .field("target")
    })?;
    validate_asset("待替换素材", asset)?;
    let target_metadata = fs::symlink_metadata(root.join(Path::new(&asset.file))).map_err(|error| {
        invalid_presentation(format!("无法检查待替换素材：{error}"))
    })?;
    if is_link_like(&target_metadata) || !target_metadata.is_file() {
        return Err(invalid_presentation(
            "待替换 presentation 素材必须是非链接普通文件",
        ));
    }
    let bytes = read_regular_file(root, &asset.file, MAX_PRESENTATION_ASSET_BYTES)?;
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    if contract.entry_sha256(&asset.file) != Some(digest) {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "presentation 资产已在编辑器之外发生变化，请重新导入工程",
            false,
        )
        .field("target"));
    }
    let project = read_wc2_project_json(root)?;
    Ok(Wc2PresentationAssetEvidence {
        relative_path: asset.file.clone(),
        sha256: sha256_hex(&bytes),
        reference_count: project_asset_reference_count(&project, &asset.file),
    })
}

pub fn encode_wc2_presentation_asset_state(
    root: &Path,
    contract: &Wc2ProjectContract,
    source_map: &CanonicalMap,
    target: &MapPresentationAssetTarget,
    source_path: &Path,
) -> Result<Option<Wc2PresentationAssetState>, CommandError> {
    let before = inspect_wc2_presentation_asset(root, contract, source_map, target)?;
    let presentation = source_map
        .presentation
        .as_ref()
        .ok_or_else(|| lossy_edit_blocked("地图缺少可验证的 presentation 数据"))?;
    let asset = target.resolve(presentation).ok_or_else(|| {
        invalid_presentation("所选 presentation 资产引用不存在或不是图片图层")
            .field("target")
    })?;
    let replacement = read_external_presentation_asset(source_path, &asset.mime_type)?;
    let after_sha256 = sha256_hex(&replacement);
    if before.sha256 == after_sha256 {
        return Ok(None);
    }
    if before.reference_count != 1 {
        return Err(CommandError::new(
            "WC2_PRESENTATION_ASSET_SHARED",
            format!(
                "目标文件 {} 被 {} 个工程资产位置引用，禁止以单一位置名义覆盖共享资产",
                before.relative_path, before.reference_count
            ),
            false,
        )
        .field("target"));
    }
    Ok(Some(Wc2PresentationAssetState {
        relative_path: before.relative_path,
        bytes: replacement,
        before_sha256: before.sha256,
        after_sha256,
    }))
}

fn read_external_presentation_asset(
    source_path: &Path,
    declared_mime: &str,
) -> Result<Vec<u8>, CommandError> {
    let expected_format = match declared_mime {
        "image/png" => ImageFormat::Png,
        "image/jpeg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::WebP,
        _ => {
            return Err(CommandError::new(
                "UNSUPPORTED_PRESENTATION_ASSET_MIME",
                format!(
                    "现阶段只允许原位替换 PNG、JPEG 或 WebP；目标声明为 {declared_mime}"
                ),
                false,
            )
            .field("target"));
        }
    };
    let metadata = fs::symlink_metadata(source_path).map_err(|error| {
        invalid_asset_source(format!("无法读取待导入图片：{error}"))
    })?;
    if is_link_like(&metadata) || !metadata.is_file() {
        return Err(invalid_asset_source(
            "待导入图片必须是非符号链接的普通文件",
        ));
    }
    if metadata.len() == 0 || metadata.len() > MAX_PRESENTATION_ASSET_BYTES {
        return Err(invalid_asset_source(
            "待导入图片必须非空且不超过 64 MiB",
        ));
    }
    let canonical = fs::canonicalize(source_path)
        .map_err(|error| invalid_asset_source(format!("无法解析待导入图片：{error}")))?;
    let verified_metadata = fs::symlink_metadata(source_path)
        .map_err(|error| invalid_asset_source(format!("无法复检待导入图片：{error}")))?;
    let verified_canonical = fs::canonicalize(source_path)
        .map_err(|error| invalid_asset_source(format!("无法复检待导入图片路径：{error}")))?;
    if is_link_like(&verified_metadata)
        || !verified_metadata.is_file()
        || verified_metadata.len() != metadata.len()
        || verified_canonical != canonical
    {
        return Err(invalid_asset_source("待导入图片在读取前发生变化"));
    }
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid_asset_source(format!("无法读取待导入图片：{error}")))?;
    let final_metadata = fs::symlink_metadata(source_path)
        .map_err(|error| invalid_asset_source(format!("无法完成待导入图片复检：{error}")))?;
    let final_canonical = fs::canonicalize(source_path)
        .map_err(|error| invalid_asset_source(format!("无法完成待导入图片路径复检：{error}")))?;
    if is_link_like(&final_metadata)
        || !final_metadata.is_file()
        || bytes.len() as u64 != final_metadata.len()
        || final_canonical != canonical
    {
        return Err(invalid_asset_source("待导入图片在读取过程中发生变化"));
    }
    let actual_format = image::guess_format(&bytes)
        .map_err(|error| invalid_asset_source(format!("无法识别待导入图片格式：{error}")))?;
    let extension = canonical
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| invalid_asset_source("待导入图片缺少受支持的扩展名"))?;
    let extension_matches = match actual_format {
        ImageFormat::Png => extension == "png",
        ImageFormat::Jpeg => matches!(extension.as_str(), "jpg" | "jpeg"),
        ImageFormat::WebP => extension == "webp",
        _ => false,
    };
    if actual_format != expected_format || !extension_matches {
        return Err(invalid_asset_source(format!(
            "待导入图片的扩展名、实际格式与目标 MIME {declared_mime} 不一致"
        )));
    }
    let (width, height) = ImageReader::with_format(Cursor::new(&bytes), actual_format)
        .into_dimensions()
        .map_err(|error| invalid_asset_source(format!("无法读取待导入图片尺寸：{error}")))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| invalid_asset_source("待导入图片像素数量溢出"))?;
    if width == 0
        || height == 0
        || width > MAX_PRESENTATION_ASSET_DIMENSION
        || height > MAX_PRESENTATION_ASSET_DIMENSION
        || pixels > MAX_PRESENTATION_ASSET_PIXELS
    {
        return Err(invalid_asset_source(
            "待导入图片尺寸或像素数量超过安全上限",
        ));
    }
    let decoded = image::load_from_memory_with_format(&bytes, actual_format)
        .map_err(|error| invalid_asset_source(format!("待导入图片无法完整解码：{error}")))?;
    if (decoded.width(), decoded.height()) != (width, height) {
        return Err(invalid_asset_source(
            "待导入图片解码尺寸与图片头不一致",
        ));
    }
    Ok(bytes)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut result = String::with_capacity(64);
    for byte in digest {
        write!(&mut result, "{byte:02x}").expect("写入 String 不会失败");
    }
    result
}

fn project_asset_reference_count(project: &Value, file: &str) -> usize {
    project
        .get("maps")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|map| {
            let root_count = [
                "background",
                "sourceMask",
                "sourceColorGrid",
                "areaTexture",
                "oceanTexture",
            ]
            .into_iter()
            .filter(|key| asset_value_file(map.get(*key)) == Some(file))
            .count();
            let list_count = ["textureLibrary", "annotationAssets"]
                .into_iter()
                .filter_map(|key| map.get(key).and_then(Value::as_array))
                .flatten()
                .filter(|asset| asset_value_file(Some(asset)) == Some(file))
                .count();
            let layer_count = map
                .get("visualLayers")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|layer| {
                    layer.get("kind").and_then(Value::as_str) == Some("image")
                        && asset_value_file(layer.get("asset")) == Some(file)
                })
                .count();
            root_count + list_count + layer_count
        })
        .sum()
}

fn asset_value_file(value: Option<&Value>) -> Option<&str> {
    value?
        .as_object()?
        .get("file")?
        .as_str()
}

fn invalid_asset_source(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_PRESENTATION_ASSET_SOURCE", message, false).field("sourcePath")
}

#[cfg(unix)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

pub fn validate_map_presentation(
    map: &CanonicalMap,
    presentation: &CanonicalMapPresentation,
) -> Result<(), CommandError> {
    validate_groups(
        "标签分组",
        &presentation.label_groups,
        map.labels
            .iter()
            .filter_map(|label| label.group_id.as_deref()),
    )?;
    validate_groups(
        "标注分组",
        &presentation.annotation_groups,
        map.annotations
            .iter()
            .filter_map(|annotation| annotation.group_id.as_deref()),
    )?;
    validate_style(&presentation.style)?;
    validate_image_import(presentation.image_import.as_ref())?;

    for (label, asset) in root_assets(presentation) {
        if let Some(asset) = asset {
            validate_asset(label, asset)?;
        }
    }
    if presentation.texture_library.len() > MAX_TEXTURES {
        return Err(invalid_presentation(format!(
            "纹理库最多允许 {MAX_TEXTURES} 项"
        )));
    }
    let mut texture_ids = BTreeSet::new();
    for entry in &presentation.texture_library {
        validate_id("纹理", &entry.id)?;
        if !texture_ids.insert(entry.id.as_str()) {
            return Err(invalid_presentation(format!("纹理 ID {} 重复", entry.id)));
        }
        validate_asset("纹理", &entry.asset)?;
    }

    if presentation.visual_layers.is_empty() || presentation.visual_layers.len() > MAX_VISUAL_LAYERS
    {
        return Err(invalid_presentation(format!(
            "视觉图层数量必须为 1..={MAX_VISUAL_LAYERS}"
        )));
    }
    let mut layer_ids = BTreeSet::new();
    let mut map_layers = 0usize;
    let mut point_count = 0usize;
    for layer in &presentation.visual_layers {
        validate_id("视觉图层", &layer.id)?;
        validate_name("视觉图层", &layer.name)?;
        if !layer_ids.insert(layer.id.as_str()) {
            return Err(invalid_presentation(format!(
                "视觉图层 ID {} 重复",
                layer.id
            )));
        }
        finite_range("视觉图层透明度", layer.opacity, 0.0, 1.0)?;
        match &layer.content {
            CanonicalVisualLayerContent::Map {
                vector_boundaries,
                vector_area_shapes,
            } => {
                map_layers += 1;
                let mut boundary_ids = BTreeSet::new();
                for boundary in vector_boundaries {
                    validate_boundary(map, boundary)?;
                    if !boundary_ids.insert(boundary.id.as_str()) {
                        return Err(invalid_presentation(format!(
                            "矢量边界 ID {} 重复",
                            boundary.id
                        )));
                    }
                    point_count = point_count.saturating_add(boundary.points.len());
                }
                for shape in vector_area_shapes {
                    if !map.areas.contains_key(&shape.area_id) {
                        return Err(invalid_presentation(format!(
                            "矢量地块形状引用了不存在的地块 {}",
                            shape.area_id
                        )));
                    }
                    if shape.loops.is_empty() {
                        return Err(invalid_presentation("矢量地块形状至少需要一个闭合环"));
                    }
                    for points in &shape.loops {
                        validate_points("矢量地块形状", points, 3, usize::MAX)?;
                        point_count = point_count.saturating_add(points.len());
                    }
                }
            }
            CanonicalVisualLayerContent::Image { asset } => {
                validate_asset("图片图层", asset)?;
            }
            CanonicalVisualLayerContent::Linework { strokes } => {
                validate_strokes(strokes, &mut point_count)?;
            }
        }
    }
    if map_layers != 1 {
        return Err(invalid_presentation("视觉图层必须且只能包含一个地图图层"));
    }
    if point_count > MAX_PRESENTATION_POINTS {
        return Err(invalid_presentation(format!(
            "presentation 总点数超过 {MAX_PRESENTATION_POINTS} 安全上限"
        )));
    }
    Ok(())
}

pub(crate) fn merge_presentation(
    root: &Path,
    target: &mut Map<String, Value>,
    before: &CanonicalMapPresentation,
    after: &CanonicalMapPresentation,
) -> Result<(), CommandError> {
    crate::wc2_project::geometry_storage::expand_changed_geometry(root, target, before, after)?;
    let before_projection = presentation_projection(before)?;
    let after_projection = presentation_projection(after)?;
    for key in [
        "layers",
        "style",
        "background",
        "sourceMask",
        "sourceColorGrid",
        "imageImport",
        "areaTexture",
        "oceanTexture",
    ] {
        merge_field_diff(
            target,
            key,
            before_projection.get(key),
            after_projection.get(key),
        )?;
    }
    for key in ["labelGroups", "annotationGroups", "textureLibrary"] {
        merge_id_array_field(
            target,
            key,
            before_projection.get(key),
            after_projection.get(key),
            false,
        )?;
    }
    merge_id_array_field(
        target,
        "visualLayers",
        before_projection.get("visualLayers"),
        after_projection.get("visualLayers"),
        true,
    )?;
    Ok(())
}

fn presentation_projection(
    presentation: &CanonicalMapPresentation,
) -> Result<Map<String, Value>, CommandError> {
    let mut result = Map::new();
    result.insert("labelGroups".into(), to_value(&presentation.label_groups)?);
    result.insert(
        "annotationGroups".into(),
        to_value(&presentation.annotation_groups)?,
    );
    result.insert("layers".into(), to_value(&presentation.layers)?);
    result.insert("style".into(), to_value(&presentation.style)?);
    result.insert(
        "visualLayers".into(),
        Value::Array(
            presentation
                .visual_layers
                .iter()
                .map(visual_layer_value)
                .collect::<Result<Vec<_>, _>>()?,
        ),
    );
    insert_optional_asset(&mut result, "background", presentation.background.as_ref())?;
    insert_optional_asset(&mut result, "sourceMask", presentation.source_mask.as_ref())?;
    insert_optional_asset(
        &mut result,
        "sourceColorGrid",
        presentation.source_color_grid.as_ref(),
    )?;
    result.insert("imageImport".into(), to_value(&presentation.image_import)?);
    insert_optional_asset(
        &mut result,
        "areaTexture",
        presentation.area_texture.as_ref(),
    )?;
    insert_optional_asset(
        &mut result,
        "oceanTexture",
        presentation.ocean_texture.as_ref(),
    )?;
    result.insert(
        "textureLibrary".into(),
        Value::Array(
            presentation
                .texture_library
                .iter()
                .map(texture_value)
                .collect::<Result<Vec<_>, _>>()?,
        ),
    );
    Ok(result)
}

fn visual_layer_value(layer: &CanonicalVisualLayer) -> Result<Value, CommandError> {
    let mut value = Map::new();
    value.insert("id".into(), Value::String(layer.id.clone()));
    value.insert("name".into(), Value::String(layer.name.clone()));
    value.insert("visible".into(), Value::Bool(layer.visible));
    value.insert("opacity".into(), Value::from(layer.opacity));
    match &layer.content {
        CanonicalVisualLayerContent::Map {
            vector_boundaries,
            vector_area_shapes,
        } => {
            value.insert("kind".into(), Value::String("map".into()));
            value.insert("vectorBoundaries".into(), to_value(vector_boundaries)?);
            value.insert("vectorAreaShapes".into(), to_value(vector_area_shapes)?);
        }
        CanonicalVisualLayerContent::Image { asset } => {
            value.insert("kind".into(), Value::String("image".into()));
            value.insert("asset".into(), to_value(asset)?);
        }
        CanonicalVisualLayerContent::Linework { strokes } => {
            value.insert("kind".into(), Value::String("linework".into()));
            value.insert("strokes".into(), to_value(strokes)?);
        }
    }
    Ok(Value::Object(value))
}

fn texture_value(entry: &CanonicalTextureLibraryEntry) -> Result<Value, CommandError> {
    let mut value = to_value(&entry.asset)?
        .as_object()
        .cloned()
        .ok_or_else(|| invalid_presentation("纹理资产无法编码为对象"))?;
    value.insert("id".into(), Value::String(entry.id.clone()));
    value.insert("kind".into(), to_value(&entry.kind)?);
    value.insert("enabled".into(), Value::Bool(entry.enabled));
    Ok(Value::Object(value))
}

fn insert_optional_asset(
    target: &mut Map<String, Value>,
    key: &str,
    asset: Option<&CanonicalAssetReference>,
) -> Result<(), CommandError> {
    target.insert(key.into(), to_value(&asset)?);
    Ok(())
}

fn merge_field_diff(
    target: &mut Map<String, Value>,
    key: &str,
    before: Option<&Value>,
    after: Option<&Value>,
) -> Result<(), CommandError> {
    if before == after {
        return Ok(());
    }
    match after {
        None | Some(Value::Null) => {
            target.remove(key);
        }
        Some(after) => match (target.get_mut(key), before) {
            (Some(Value::Object(raw)), Some(Value::Object(before))) if after.is_object() => {
                merge_object_diff(
                    raw,
                    before,
                    after
                        .as_object()
                        .ok_or_else(|| invalid_presentation("目标字段必须是对象"))?,
                )?;
            }
            _ => {
                target.insert(key.into(), after.clone());
            }
        },
    }
    Ok(())
}

fn merge_object_diff(
    raw: &mut Map<String, Value>,
    before: &Map<String, Value>,
    after: &Map<String, Value>,
) -> Result<(), CommandError> {
    let keys = before
        .keys()
        .chain(after.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    for key in keys {
        let before_value = before.get(&key);
        let after_value = after.get(&key);
        if before_value == after_value {
            continue;
        }
        match after_value {
            None | Some(Value::Null) => {
                raw.remove(&key);
            }
            Some(Value::Object(after_object)) => match (raw.get_mut(&key), before_value) {
                (Some(Value::Object(raw_object)), Some(Value::Object(before_object))) => {
                    merge_object_diff(raw_object, before_object, after_object)?;
                }
                _ => {
                    raw.insert(key, Value::Object(after_object.clone()));
                }
            },
            Some(value) => {
                raw.insert(key, value.clone());
            }
        }
    }
    Ok(())
}

fn merge_id_array_field(
    target: &mut Map<String, Value>,
    key: &str,
    before: Option<&Value>,
    after: Option<&Value>,
    visual_layers: bool,
) -> Result<(), CommandError> {
    if before == after {
        return Ok(());
    }
    let before = value_array(before, key)?;
    let after = value_array(after, key)?;
    let raw = target
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| lossy_edit_blocked(format!("{key} 缺少可按 ID 合并的原始数组")))?;
    let before_by_id = index_by_id(before, key)?;
    let raw_by_id = index_by_id(raw, key)?;
    if before_by_id.keys().collect::<Vec<_>>() != raw_by_id.keys().collect::<Vec<_>>() {
        return Err(lossy_edit_blocked(format!(
            "{key} 的原始 ID 集合与规范投影不一致，禁止覆盖兼容数据"
        )));
    }
    let mut merged = Vec::with_capacity(after.len());
    for after_value in after {
        let after_object = after_value
            .as_object()
            .ok_or_else(|| invalid_presentation(format!("{key} 项必须是对象")))?;
        let id = value_id(after_object, key)?;
        if let (Some(before_value), Some(raw_value)) = (before_by_id.get(id), raw_by_id.get(id)) {
            let before_object = before_value
                .as_object()
                .ok_or_else(|| invalid_presentation(format!("{key} 项必须是对象")))?;
            let mut raw_object = raw_value
                .as_object()
                .cloned()
                .ok_or_else(|| lossy_edit_blocked(format!("{key} 原始项必须是对象")))?;
            if visual_layers {
                ensure_visual_layer_merge_safe(&raw_object, before_object, after_object)?;
            }
            merge_object_diff(&mut raw_object, before_object, after_object)?;
            merged.push(Value::Object(raw_object));
        } else {
            merged.push(after_value.clone());
        }
    }
    target.insert(key.into(), Value::Array(merged));
    Ok(())
}

fn ensure_visual_layer_merge_safe(
    raw: &Map<String, Value>,
    before: &Map<String, Value>,
    after: &Map<String, Value>,
) -> Result<(), CommandError> {
    if before.get("kind") != after.get("kind") {
        return Err(lossy_edit_blocked(
            "现阶段禁止原位改变视觉图层类型；请新建目标类型图层后删除旧图层",
        ));
    }
    for key in ["vectorBoundaries", "vectorAreaShapes", "strokes"] {
        if before.get(key) != after.get(key) && raw.get(key) != before.get(key) {
            return Err(lossy_edit_blocked(format!(
                "视觉图层 {key} 含有无法证明可保留的扩展数据，禁止覆盖"
            ))
            .localized("map-visuals.geometry.error.extensions")
            .message_param("field", key));
        }
    }
    Ok(())
}

fn value_array<'a>(value: Option<&'a Value>, key: &str) -> Result<&'a [Value], CommandError> {
    value
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| invalid_presentation(format!("{key} 必须是数组")))
}

fn index_by_id<'a>(
    values: &'a [Value],
    label: &str,
) -> Result<BTreeMap<&'a str, &'a Value>, CommandError> {
    let mut result = BTreeMap::new();
    for value in values {
        let node = value
            .as_object()
            .ok_or_else(|| invalid_presentation(format!("{label} 项必须是对象")))?;
        let id = value_id(node, label)?;
        if result.insert(id, value).is_some() {
            return Err(invalid_presentation(format!("{label} ID {id} 重复")));
        }
    }
    Ok(result)
}

fn value_id<'a>(node: &'a Map<String, Value>, label: &str) -> Result<&'a str, CommandError> {
    node.get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| invalid_presentation(format!("{label} 项缺少稳定 ID")))
}

fn validate_groups<'a>(
    label: &str,
    groups: &[CanonicalObjectGroup],
    references: impl Iterator<Item = &'a str>,
) -> Result<(), CommandError> {
    if groups.len() > MAX_OBJECT_GROUPS {
        return Err(invalid_presentation(format!(
            "{label}最多允许 {MAX_OBJECT_GROUPS} 项"
        )));
    }
    let mut ids = BTreeSet::new();
    for group in groups {
        validate_id(label, &group.id)?;
        validate_name(label, &group.name)?;
        if !ids.insert(group.id.as_str()) {
            return Err(invalid_presentation(format!(
                "{label} ID {} 重复",
                group.id
            )));
        }
    }
    for reference in references {
        if !ids.contains(reference) {
            return Err(invalid_presentation(format!(
                "{label}缺少仍被对象引用的 ID {reference}"
            )));
        }
    }
    Ok(())
}

fn validate_style(style: &CanonicalMapStyle) -> Result<(), CommandError> {
    for (label, value) in [
        ("海洋颜色", style.ocean_color.as_str()),
        ("陆地颜色", style.land_color.as_str()),
        ("边界颜色", style.border_color.as_str()),
        ("海区边界颜色", style.sea_border_color.as_str()),
        ("海岸颜色", style.coast_color.as_str()),
        ("海岸发光颜色", style.coast_glow_color.as_str()),
        ("海岸阴影颜色", style.coast_shadow_color.as_str()),
        ("陆地纹理染色", style.land_texture_tint.as_str()),
        ("海洋纹理染色", style.ocean_texture_tint.as_str()),
        ("选中颜色", style.selected_color.as_str()),
        ("阻断颜色", style.blocked_color.as_str()),
        ("标签颜色", style.label_color.as_str()),
        ("标签描边颜色", style.label_stroke_color.as_str()),
    ] {
        if value.len() != 7 || !is_canonical_hex_color(value) {
            return Err(invalid_presentation(format!("{label}必须是 #RRGGBB 颜色")));
        }
    }
    for (label, value, minimum, maximum) in [
        ("边界宽度", style.border_width, 0.1, 20.0),
        ("内部虚线长度", style.internal_dash_length, 1.0, 40.0),
        ("内部虚线间隔", style.internal_dash_gap, 1.0, 40.0),
        ("海区边界宽度", style.sea_border_width, 0.1, 20.0),
        ("海区虚线长度", style.sea_internal_dash_length, 1.0, 40.0),
        ("海区虚线间隔", style.sea_internal_dash_gap, 1.0, 40.0),
        ("海岸宽度", style.coast_width, 0.1, 40.0),
        ("海岸发光宽度", style.coast_glow_width, 0.0, 80.0),
        ("海岸发光透明度", style.coast_glow_opacity, 0.0, 1.0),
        ("海岸阴影宽度", style.coast_shadow_width, 0.0, 80.0),
        ("海岸阴影透明度", style.coast_shadow_opacity, 0.0, 1.0),
        ("陆地纹理透明度", style.land_texture_opacity, 0.0, 1.0),
        ("陆地纹理缩放", style.land_texture_scale, 0.1, 4.0),
        (
            "陆地纹理染色强度",
            style.land_texture_tint_strength,
            0.0,
            1.0,
        ),
        ("海洋纹理透明度", style.ocean_texture_opacity, 0.0, 1.0),
        ("海洋纹理缩放", style.ocean_texture_scale, 0.1, 4.0),
        (
            "海洋纹理染色强度",
            style.ocean_texture_tint_strength,
            0.0,
            1.0,
        ),
    ] {
        finite_range(label, value, minimum, maximum)?;
    }
    Ok(())
}

fn validate_image_import(recipe: Option<&CanonicalImageImportRecipe>) -> Result<(), CommandError> {
    let Some(recipe) = recipe else {
        return Ok(());
    };
    if recipe.terrain_color_mode.as_deref().is_some_and(|mode| !matches!(mode, "auto" | "light-land" | "dark-land")) {
        return Err(invalid_presentation("图片海陆配色选项无效"));
    }
    if recipe.strict_min_region_pixels.is_some_and(|pixels| pixels > 64) {
        return Err(invalid_presentation("极小地块阈值必须是 0..=64 的整数"));
    }
    if !(2..=64).contains(&recipe.cluster_count) {
        return Err(invalid_presentation("图像导入聚类数量必须为 2..=64"));
    }
    if !(1..=1_000).contains(&recipe.min_component_cells) {
        return Err(invalid_presentation("最小连通单元必须为 1..=1000"));
    }
    finite_range("颜色容差", recipe.color_tolerance, 0.0, 100.0)?;
    if recipe.transparent_threshold > 255 {
        return Err(invalid_presentation("透明阈值必须为 0..=255"));
    }
    if recipe
        .target_area_count
        .is_some_and(|value| !(1..=MAX_NATIVE_AREA_COUNT).contains(&value))
    {
        return Err(invalid_presentation(format!(
            "目标地块数必须为 1..={MAX_NATIVE_AREA_COUNT}"
        )));
    }
    if let Some(value) = recipe.land_area_count_ratio {
        finite_range("陆地地块比例", value, 1.0, 99.0)?;
    }
    Ok(())
}

fn validate_boundary(
    map: &CanonicalMap,
    boundary: &CanonicalVectorBoundary,
) -> Result<(), CommandError> {
    validate_id("矢量边界", &boundary.id)?;
    for (label, area_id) in [("areaA", boundary.area_a), ("areaB", boundary.area_b)] {
        if !(-1..=MAX_AREA_ID as i32).contains(&area_id)
            || (area_id >= 0 && !map.areas.contains_key(&(area_id as u32)))
        {
            return Err(invalid_presentation(format!(
                "矢量边界 {label} 引用了不存在的地块 {area_id}"
            )));
        }
    }
    validate_points("矢量边界", &boundary.points, 2, usize::MAX)?;
    validate_exact_bounds("矢量边界", &boundary.points, boundary.bounds)
}

fn validate_strokes(
    strokes: &[CanonicalLineworkStroke],
    point_count: &mut usize,
) -> Result<(), CommandError> {
    if strokes.len() > MAX_LINEWORK_STROKES {
        return Err(invalid_presentation(format!(
            "单个标绘图层最多允许 {MAX_LINEWORK_STROKES} 条线"
        )));
    }
    let mut ids = BTreeSet::new();
    for stroke in strokes {
        validate_id("标绘线", &stroke.id)?;
        if !ids.insert(stroke.id.as_str()) {
            return Err(invalid_presentation(format!(
                "标绘线 ID {} 重复",
                stroke.id
            )));
        }
        validate_points("标绘线", &stroke.points, 2, MAX_POINTS_PER_STROKE)?;
        validate_exact_bounds("标绘线", &stroke.points, stroke.bounds)?;
        *point_count = point_count.saturating_add(stroke.points.len());
    }
    Ok(())
}

fn validate_points(
    label: &str,
    points: &[CanonicalPoint],
    minimum: usize,
    maximum: usize,
) -> Result<(), CommandError> {
    if points.len() < minimum || points.len() > maximum {
        return Err(invalid_presentation(format!(
            "{label}点数必须为 {minimum}..={maximum}"
        )));
    }
    if points
        .iter()
        .any(|point| !point.x.is_finite() || !point.y.is_finite())
    {
        return Err(invalid_presentation(format!("{label}包含非有限坐标")));
    }
    Ok(())
}

fn validate_exact_bounds(
    label: &str,
    points: &[CanonicalPoint],
    bounds: CanonicalRect,
) -> Result<(), CommandError> {
    if bounds != vector_bounds(points) {
        return Err(invalid_presentation(format!(
            "{label}包围盒必须与点集精确一致"
        )));
    }
    Ok(())
}

fn vector_bounds(points: &[CanonicalPoint]) -> CanonicalRect {
    let first = points[0];
    let (mut minimum_x, mut minimum_y, mut maximum_x, mut maximum_y) =
        (first.x, first.y, first.x, first.y);
    for point in &points[1..] {
        minimum_x = minimum_x.min(point.x);
        minimum_y = minimum_y.min(point.y);
        maximum_x = maximum_x.max(point.x);
        maximum_y = maximum_y.max(point.y);
    }
    CanonicalRect {
        x: minimum_x,
        y: minimum_y,
        width: maximum_x - minimum_x,
        height: maximum_y - minimum_y,
    }
}

fn asset_inventory(
    presentation: &CanonicalMapPresentation,
) -> Result<BTreeSet<(String, String)>, CommandError> {
    let mut result = BTreeSet::new();
    for (label, asset) in root_assets(presentation) {
        if let Some(asset) = asset {
            validate_asset(label, asset)?;
            result.insert((asset.file.clone(), asset.mime_type.clone()));
        }
    }
    for entry in &presentation.texture_library {
        validate_asset("纹理", &entry.asset)?;
        result.insert((entry.asset.file.clone(), entry.asset.mime_type.clone()));
    }
    for layer in &presentation.visual_layers {
        if let CanonicalVisualLayerContent::Image { asset } = &layer.content {
            validate_asset("图片图层", asset)?;
            result.insert((asset.file.clone(), asset.mime_type.clone()));
        }
    }
    Ok(result)
}

fn root_assets(
    presentation: &CanonicalMapPresentation,
) -> [(&'static str, Option<&CanonicalAssetReference>); 5] {
    [
        ("背景", presentation.background.as_ref()),
        ("源遮罩", presentation.source_mask.as_ref()),
        ("源颜色网格", presentation.source_color_grid.as_ref()),
        ("地块纹理", presentation.area_texture.as_ref()),
        ("海洋纹理", presentation.ocean_texture.as_ref()),
    ]
}

fn validate_asset(label: &str, asset: &CanonicalAssetReference) -> Result<(), CommandError> {
    validate_name(label, &asset.name)?;
    validate_archive_path(&asset.file)?;
    if asset.texture_sampling.as_deref().is_some_and(|value| value != "stretch" && value != "source" && value != "features") {
        return Err(invalid_presentation(format!("{label}使用了不支持的纹理采样方式")));
    }
    if !IMAGE_MIME_TYPES.contains(&asset.mime_type.as_str()) {
        return Err(invalid_presentation(format!(
            "{label}使用了不支持的 MIME {}",
            asset.mime_type
        )));
    }
    Ok(())
}

fn validate_id(label: &str, value: &str) -> Result<(), CommandError> {
    if value.trim().is_empty() || value.chars().count() > MAX_ID_LENGTH {
        return Err(invalid_presentation(format!(
            "{label} ID 必须为 1..={MAX_ID_LENGTH} 个字符"
        )));
    }
    Ok(())
}

fn validate_name(label: &str, value: &str) -> Result<(), CommandError> {
    if value.trim().is_empty() || value.chars().count() > MAX_NAME_LENGTH {
        return Err(invalid_presentation(format!(
            "{label}名称必须为 1..={MAX_NAME_LENGTH} 个字符"
        )));
    }
    Ok(())
}

fn finite_range(label: &str, value: f64, minimum: f64, maximum: f64) -> Result<(), CommandError> {
    if !value.is_finite() || value < minimum || value > maximum {
        return Err(invalid_presentation(format!(
            "{label}必须位于 {minimum}..={maximum}"
        )));
    }
    Ok(())
}

fn to_value(value: &impl Serialize) -> Result<Value, CommandError> {
    serde_json::to_value(value)
        .map_err(|error| invalid_presentation(format!("presentation 无法编码：{error}")))
}

fn invalid_presentation(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MAP_PRESENTATION", message, false)
}

fn lossy_edit_blocked(message: impl Into<String>) -> CommandError {
    CommandError::new("LOSSY_EDIT_BLOCKED", message, false)
}
