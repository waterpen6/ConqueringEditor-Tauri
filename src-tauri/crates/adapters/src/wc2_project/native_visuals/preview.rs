use super::*;
use domain::{MapVisualBackgroundTile, MapVisualManifest, MapVisualRetainedBackground};
use serde::Serialize;
use std::sync::Arc;

const GEOMETRY: &str = "WC2_NATIVE_VISUAL_GEOMETRY_MISMATCH";
const APPEARANCE: &str = "WC2_NATIVE_VISUAL_APPEARANCE_UNSUPPORTED";
const BAKED: &str = "WC2_NATIVE_VISUAL_BAKED_OBJECTS_CHANGED";
const LOWER: &str = "WC2_NATIVE_VISUAL_LOWER_CONTENT_UNSUPPORTED";
const ANNOTATION_OVERLAY: &str = "WC2_NATIVE_VISUAL_ANNOTATION_OVERLAY_UNSUPPORTED";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct FrozenFile {
    path: String,
    sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FrozenBackground {
    target_id: u32,
    width: u32,
    height: u32,
    grid_size: u8,
    wrap_x: Option<bool>,
    source_map_id: u32,
    raw_source: Value,
    source_raster: FrozenFile,
    files: BTreeMap<String, FrozenFile>,
    composition: Result<MapVisualRetainedBackground, &'static str>,
}


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wc2NativeVisualBackground(Arc<FrozenBackground>);

impl Wc2NativeVisualBackground {
    pub(in crate::wc2_project) fn same_source(&self, other: &Self) -> bool {
        self.0.raw_source == other.0.raw_source
            && self.0.source_raster == other.0.source_raster
            && self.0.files == other.0.files
    }

    pub(in crate::wc2_project) fn validate_target(
        &self,
        map: &CanonicalMap,
    ) -> Result<(), CommandError> {
        if map.map_id != self.0.target_id
            || map.width != self.0.width
            || map.height != self.0.height
            || map.grid_size != self.0.grid_size
            || map.wrap_x != self.0.wrap_x
        {
            return Err(rejected(GEOMETRY));
        }
        self.composition().map(|_| ())
    }

    fn composition(&self) -> Result<&MapVisualRetainedBackground, CommandError> {
        self.0.composition.as_ref().map_err(|code| rejected(code))
    }

    pub fn manifest(&self) -> Result<MapVisualManifest, CommandError> {
        let retained = self.composition()?.clone();
        let columns = self.0.width.div_ceil(500);
        let count = columns * self.0.height.div_ceil(500);
        let background_tiles = (0..count)
            .map(|index| {
                let x = index % columns * 500;
                let y = index / columns * 500;
                let hd = crate::background_texture::name(self.0.source_map_id, index + 1, 2);
                let asset_key = if self.0.files.contains_key(&hd) { hd }
                    else { crate::background_texture::name(self.0.source_map_id, index + 1, 1) };
                let density = crate::background_texture::density(&asset_key);
                MapVisualBackgroundTile {
                    asset_key,
                    x,
                    y,
                    width: 500.min(self.0.width - x),
                    height: 500.min(self.0.height - y),
                    texture_x: 6 * density,
                    texture_y: 6 * density,
                }
            })
            .collect();
        Ok(MapVisualManifest {
            display_bounds: None,
            texture_dimensions: Default::default(),
            map_id: self.0.target_id,
            width: self.0.width,
            height: self.0.height,
            overview: None,
            background_tiles,
            area_atlases: Vec::new(),
            retained_background: Some(retained),
        })
    }

    pub fn read_asset(&self, root: &Path, logical_name: &str) -> Result<Vec<u8>, CommandError> {
        self.composition()?;
        
        let prefix = format!("map{}_", self.0.source_map_id);
        let entry = self
            .0
            .files
            .get(logical_name)
            .filter(|_| logical_name.starts_with(&prefix) && logical_name.ends_with(".webp"))
            .ok_or_else(|| rejected("WC2_NATIVE_VISUAL_ASSET_UNKNOWN"))?;
        let bytes = read_regular_file(root, &entry.path, MAX_ENTRY_BYTES)?;
        if sha256(&bytes) != entry.sha256 {
            return Err(rejected("WC2_NATIVE_VISUAL_SOURCE_CHANGED"));
        }
        
        Ok(bytes)
    }
}

fn rejected(code: &str) -> CommandError {
    let message = match code {
        GEOMETRY => "当前地图几何或栅格与原生视觉来源不一致，不能合成来源背景",
        APPEARANCE => "当前外观与来源快照不一致或不可解释，不能合成来源背景",
        BAKED => "已烘焙对象发生修改、删除或隐藏，不能无损合成来源背景",
        LOWER => "新增下层内容不能插入已烘焙背景",
        ANNOTATION_OVERLAY => "当前视口尚不支持绘制未烘焙的新增图标，不能完整预览此来源背景",
        "WC2_NATIVE_VISUAL_SOURCE_CHANGED" => "原生视觉源文件与冻结 SHA-256 不一致",
        _ => "请求的资源不属于当前地图已验证的来源背景",
    };
    CommandError::new(code, message, false)
}

pub(in crate::wc2_project) fn freeze_native_visual_background(
    target_id: u32,
    map: &Map<String, Value>,
    value: &Value,
    hashes: &BTreeMap<String, [u8; 32]>,
) -> Result<Wc2NativeVisualBackground, CommandError> {
    
    let source: ArchivedNativeVisualSource = serde_json::from_value(value.clone())
        .map_err(|error| invalid_schema(format!("原生视觉源元数据无效：{error}")))?;
    let freeze_file = |relative: &str| -> Result<FrozenFile, CommandError> {
        let path = format!("maps/{target_id}/{relative}");
        let sha256 = hashes
            .get(&path)
            .copied()
            .ok_or_else(|| invalid_archive(format!("来源文件缺少冻结身份：{path}")))?;
        Ok(FrozenFile { path, sha256 })
    };
    let raster = freeze_file(&source.area_ids_file)?;
    let files = source
        .files
        .iter()
        .map(|file| Ok((file.name.clone(), freeze_file(&file.file)?)))
        .collect::<Result<BTreeMap<_, _>, CommandError>>()?;
    let mut digest = Sha256::new();
    digest.update(b"wc2-retained-background-v1\0");
    digest.update(
        serde_json::to_vec(&(value, &raster, &files))
            .map_err(|error| invalid_schema(format!("无法编码来源身份：{error}")))?,
    );
    let source_identity = format!("{:x}", digest.finalize());
    let width = required_u32(map.get("width"), "width")?;
    let height = required_u32(map.get("height"), "height")?;
    let composition = compatible(map, &source, hashes, &raster).map(|(labels, annotations)| {
        MapVisualRetainedBackground {
            source_identity,
            baked_label_ids: labels,
            baked_annotation_ids: annotations,
        }
    });
    Ok(Wc2NativeVisualBackground(Arc::new(FrozenBackground {
        target_id,
        width,
        height,
        grid_size: GRID_SIZE,
        wrap_x: map.get("wrapX").and_then(Value::as_bool),
        source_map_id: source.map_id,
        raw_source: value.clone(),
        source_raster: raster,
        files,
        composition,
    })))
}

fn compatible(
    map: &Map<String, Value>,
    source: &ArchivedNativeVisualSource,
    hashes: &BTreeMap<String, [u8; 32]>,
    raster: &FrozenFile,
) -> Result<(Vec<String>, Vec<String>), &'static str> {
    let current_raster = map
        .get("areaIdsFile")
        .and_then(Value::as_str)
        .and_then(|path| hashes.get(path));
    if map.get("width").and_then(Value::as_u64) != Some(u64::from(source.width))
        || map.get("height").and_then(Value::as_u64) != Some(u64::from(source.height))
        || map.get("gridSize").and_then(Value::as_u64) != Some(u64::from(source.grid_size))
        || map.get("wrapX").and_then(Value::as_bool) != Some(source.wrap_x)
        || current_raster != Some(&raster.sha256)
    {
        return Err(GEOMETRY);
    }
    let original: Value = serde_json::from_str(&source.appearance).map_err(|_| APPEARANCE)?;
    if appearance(map).ok_or(APPEARANCE)? != original {
        return Err(APPEARANCE);
    }
    let labels = compatible_objects(map, "labels", "labelGroups", &source.baked_labels)?;
    let annotations = compatible_objects(
        map,
        "annotations",
        "annotationGroups",
        &source.baked_annotations,
    )?;
    Ok((labels, annotations))
}


fn appearance(map: &Map<String, Value>) -> Option<Value> {
    let mut style = map.get("style")?.as_object()?.clone();
    for key in [
        "selectedColor",
        "blockedColor",
        "labelColor",
        "labelStrokeColor",
        "objectBoundaryPlacement",
    ] {
        style.remove(key);
    }
    let layers = map.get("layers")?.as_object()?;
    let mut layer_state = Map::new();
    for key in ["terrain", "borders", "background"] {
        layer_state.insert(key.into(), Value::Bool(layers.get(key)?.as_bool()?));
    }
    let mut areas = Vec::new();
    for area in map.get("areas")?.as_object()?.values() {
        let area = area.as_object()?;
        let id = area.get("id")?.as_u64()?;
        let mut projected = Map::new();
        for key in [
            "id",
            "color",
            "usesGlobalColor",
            "bounds",
            "effects",
        ] {
            projected.insert(key.into(), area.get(key)?.clone());
        }
        let terrain = area.get("visualTerrain").filter(|value| !value.is_null())
            .or_else(|| area.get("terrain"))?;
        if !matches!(terrain.as_str(), Some("land" | "sea")) {
            return None;
        }
        projected.insert("terrain".into(), terrain.clone());
        areas.push((id, Value::Object(projected)));
    }
    areas.sort_by_key(|(id, _)| *id);
    let mut visual_layers = Vec::new();
    for layer in map.get("visualLayers")?.as_array()? {
        let mut layer = layer.as_object()?.clone();
        if layer.get("kind")?.as_str()? == "paint" && layer.get("strokes")?.as_array()?.is_empty() {
            continue;
        }
        layer.remove("id");
        layer.remove("name");
        visual_layers.push(Value::Object(layer));
    }
    
    let texture = |key| match map.get(key) {
        None | Some(Value::Null) => Some(Value::Null),
        Some(_) => None,
    };
    Some(serde_json::json!({"style":style,"layers":layer_state,
        "areas":areas.into_iter().map(|(_, area)| area).collect::<Vec<_>>(),
        "visualLayers":visual_layers,"areaTexture":texture("areaTexture")?,"oceanTexture":texture("oceanTexture")?}))
}

fn compatible_objects(
    map: &Map<String, Value>,
    key: &str,
    group_key: &str,
    baked: &[Value],
) -> Result<Vec<String>, &'static str> {
    let objects = map.get(key).and_then(Value::as_array).ok_or(BAKED)?;
    let visible = map
        .get("layers")
        .and_then(|layers| layers.get(key))
        .and_then(Value::as_bool)
        .ok_or(BAKED)?;
    if !baked.is_empty() && !visible {
        return Err(BAKED);
    }
    let mut current = BTreeMap::new();
    for object in objects {
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && id.chars().count() <= 100)
            .ok_or(BAKED)?;
        if current.insert(id, object).is_some() {
            return Err(BAKED);
        }
    }
    let mut ids = Vec::new();
    for original in baked {
        let id = original.get("id").and_then(Value::as_str).ok_or(BAKED)?;
        if current.remove(id) != Some(original) {
            return Err(BAKED);
        }
        
        if let Some(group) = original.get("groupId").and_then(Value::as_str) {
            let groups = map.get(group_key).and_then(Value::as_array).ok_or(BAKED)?;
            let group = groups
                .iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(group))
                .ok_or(BAKED)?;
            if group
                .as_object()
                .ok_or(BAKED)?
                .keys()
                .any(|key| key != "id" && key != "name")
            {
                return Err(BAKED);
            }
        }
        ids.push(id.to_owned());
    }
    let global = map
        .get("style")
        .and_then(|style| style.get("objectBoundaryPlacement"))
        .and_then(Value::as_str);
    for object in current.into_values() {
        let shown = object
            .get("visible")
            .and_then(Value::as_bool)
            .ok_or(LOWER)?;
        let opacity = object
            .get("opacity")
            .and_then(Value::as_f64)
            .filter(|value| (0.0..=1.0).contains(value))
            .ok_or(LOWER)?;
        if !shown || opacity == 0.0 || !visible {
            continue;
        }
        let placement = match object.get("boundaryPlacement").and_then(Value::as_str) {
            Some("above") => Some("above"),
            Some("inherit") => global,
            _ => None,
        };
        if placement != Some("above") {
            return Err(LOWER);
        }
        
        if key == "annotations" {
            return Err(ANNOTATION_OVERLAY);
        }
    }
    ids.sort();
    Ok(ids)
}
