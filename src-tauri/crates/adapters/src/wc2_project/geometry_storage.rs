use super::*;

const CHUNK_POINTS: usize = 1024 * 1024;
const POINT_BYTES: usize = 16;

pub(super) struct GeometryStorage {
    files: Vec<String>,
    point_count: usize,
}

impl GeometryStorage {
    pub(super) fn parse(map: &Map<String, Value>) -> Result<Self, CommandError> {
        let Some(value) = map.get("geometryStorage") else {
            return Ok(Self { files: Vec::new(), point_count: 0 });
        };
        let value = object(value, "geometryStorage")?;
        let point_count = value.get("pointCount").and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0
                && (*n as u64) <= MAX_TOTAL_UNCOMPRESSED_BYTES / POINT_BYTES as u64)
            .ok_or_else(|| invalid_schema("地图坐标存储长度无效"))?;
        if value.keys().any(|key| !["version", "encoding", "pointCount", "files"].contains(&key.as_str()))
            || value.get("version").and_then(Value::as_u64) != Some(1)
            || value.get("encoding").and_then(Value::as_str) != Some("float64-le") {
            return Err(invalid_schema("地图坐标存储版本或编码无效"));
        }
        let files = value.get("files").and_then(Value::as_array)
            .ok_or_else(|| invalid_schema("地图坐标文件清单无效"))?;
        if files.len() != point_count.div_ceil(CHUNK_POINTS) {
            return Err(invalid_schema("地图坐标分块数量无效"));
        }
        let map_id = required_u32(map.get("mapId"), "mapId")?;
        let files = files.iter().enumerate().map(|(index, file)| {
            let expected = format!("maps/{map_id}/geometry/points-{index}.f64");
            if file.as_str() != Some(expected.as_str()) {
                return Err(invalid_schema("地图坐标分块路径无效"));
            }
            Ok(expected)
        }).collect::<Result<Vec<_>, _>>()?;
        Ok(Self { files, point_count })
    }

    fn range(&self, value: &Value) -> Result<(usize, usize), CommandError> {
        let value = object(value, "地图坐标引用")?;
        let offset = value.get("offset").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok());
        let count = value.get("count").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok());
        match (offset, count) {
            (Some(offset), Some(count)) if !self.files.is_empty()
                && value.len() == 2 && offset.checked_add(count).is_some_and(|end| end <= self.point_count) => Ok((offset, count)),
            _ => Err(invalid_schema("地图坐标引用越界或缺少存储描述")),
        }
    }

    fn validate_chunk(&self, index: usize, bytes: &[u8]) -> Result<(), CommandError> {
        let expected = (self.point_count - index * CHUNK_POINTS).min(CHUNK_POINTS) * POINT_BYTES;
        if bytes.len() != expected || bytes.chunks_exact(8)
            .any(|n| !f64::from_le_bytes(n.try_into().unwrap()).is_finite()) {
            return Err(invalid_schema("地图坐标分块长度不一致或包含非有限数值"));
        }
        Ok(())
    }
}

fn point_values(map: &Map<String, Value>) -> Vec<&Value> {
    let mut result = Vec::new();
    for layer in map.get("visualLayers").and_then(Value::as_array).into_iter().flatten() {
        match layer.get("kind").and_then(Value::as_str) {
            Some("map") => {
                for boundary in layer.get("vectorBoundaries").and_then(Value::as_array).into_iter().flatten() {
                    if let Some(points) = boundary.get("points") { result.push(points); }
                }
                for shape in layer.get("vectorAreaShapes").and_then(Value::as_array).into_iter().flatten() {
                    result.extend(shape.get("loops").and_then(Value::as_array).into_iter().flatten());
                }
            }
            Some("linework" | "paint") => {
                for stroke in layer.get("strokes").and_then(Value::as_array).into_iter().flatten() {
                    if let Some(points) = stroke.get("points") { result.push(points); }
                }
            }
            _ => {}
        }
    }
    result
}

pub(super) fn collect_files(map: &Map<String, Value>, entries: &BTreeSet<String>) -> Result<Vec<String>, CommandError> {
    let storage = GeometryStorage::parse(map)?;
    let mut ranges = point_values(map).into_iter().filter(|value| !value.is_array())
        .map(|value| storage.range(value)).collect::<Result<Vec<_>, _>>()?;
    ranges.sort_unstable();
    let mut end = 0;
    for (offset, count) in ranges {
        if count == 0 { continue; }
        if offset < end { return Err(invalid_schema("地图坐标引用重叠")); }
        end = offset + count;
    }
    for file in &storage.files { require_entry(entries, file)?; }
    Ok(storage.files)
}

pub(super) fn validate_payloads(project: &Value, mut read: impl FnMut(&str) -> Result<Vec<u8>, CommandError>) -> Result<(), CommandError> {
    for map in project.get("maps").and_then(Value::as_array).into_iter().flatten() {
        let storage = GeometryStorage::parse(object(map, "map")?)?;
        for (index, file) in storage.files.iter().enumerate() {
            storage.validate_chunk(index, &read(file)?)?;
        }
    }
    Ok(())
}

pub(super) struct GeometryReader<'a> {
    root: &'a Path,
    storage: GeometryStorage,
    cache: Option<(usize, Vec<u8>)>,
}

impl<'a> GeometryReader<'a> {
    pub(super) fn new(root: &'a Path, map: &Map<String, Value>) -> Result<Self, CommandError> {
        Ok(Self { root, storage: GeometryStorage::parse(map)?, cache: None })
    }

    pub(super) fn points(&mut self, value: Option<&Value>, minimum: usize) -> Result<Vec<CanonicalPoint>, CommandError> {
        let Some(value) = value else { return Ok(Vec::new()); };
        if value.is_array() { return Ok(parse_vector_points(Some(value), minimum)); }
        let (offset, count) = self.storage.range(value)?;
        if count < minimum { return Err(invalid_schema("地图坐标点数不足")); }
        let mut result = Vec::with_capacity(count);
        for index in offset..offset + count {
            let chunk = index / CHUNK_POINTS;
            if self.cache.as_ref().is_none_or(|(cached, _)| *cached != chunk) {
                let bytes = read_regular_file(self.root, &self.storage.files[chunk], (CHUNK_POINTS * POINT_BYTES) as u64)?;
                self.storage.validate_chunk(chunk, &bytes)?;
                self.cache = Some((chunk, bytes));
            }
            let bytes = &self.cache.as_ref().unwrap().1;
            let local = (index % CHUNK_POINTS) * POINT_BYTES;
            result.push(CanonicalPoint {
                x: f64::from_le_bytes(bytes[local..local + 8].try_into().unwrap()),
                y: f64::from_le_bytes(bytes[local + 8..local + 16].try_into().unwrap()),
            });
        }
        Ok(result)
    }
}



pub(crate) fn expand_changed_geometry(root: &Path, map: &mut Map<String, Value>, before: &CanonicalMapPresentation,
    after: &CanonicalMapPresentation) -> Result<(), CommandError> {
    let mut reader = GeometryReader::new(root, map)?;
    let Some(layers) = map.get_mut("visualLayers").and_then(Value::as_array_mut) else { return Ok(()); };
    for layer in layers {
        let id = layer.get("id").and_then(Value::as_str);
        let old = before.visual_layers.iter().find(|layer| Some(layer.id.as_str()) == id);
        let new = after.visual_layers.iter().find(|layer| Some(layer.id.as_str()) == id);
        if !matches!((old, new), (Some(old), Some(new)) if old.content != new.content) { continue; }
        for key in ["vectorBoundaries", "vectorAreaShapes", "strokes"] {
            for item in layer.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
                if key == "vectorAreaShapes" {
                    for points in item.get_mut("loops").and_then(Value::as_array_mut).into_iter().flatten() {
                        if !points.is_array() { *points = serde_json::to_value(reader.points(Some(points), 3)?)
                            .map_err(|error| invalid_schema(error.to_string()))?; }
                    }
                } else if let Some(points) = item.get_mut("points") {
                    if !points.is_array() { *points = serde_json::to_value(reader.points(Some(points), 2)?)
                        .map_err(|error| invalid_schema(error.to_string()))?; }
                }
            }
        }
    }
    Ok(())
}
