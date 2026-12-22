
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
};

use domain::{CanonicalAnnotationAsset, CanonicalMap, CommandError, ValidationIssue};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder, Rgba, RgbaImage};
use quick_xml::{
    events::{BytesDecl, BytesEnd, BytesStart, Event},
    Writer,
};
use serde::Deserialize;

use crate::{
    canonical_map::{encode_native_area_state, encode_native_topology_state},
    native_map_metadata::validate_native_map_metadata_source,
    native_package::NativePackageMapManifestV3,
};
use super::geometry::SourceGeometry;
use super::inventory::MapMetadataIndex;
use super::support::{decode_utf8_xml, invalid, reject_unsafe_xml, write_new_file};

const DEFAULT_ANNOTATION_ASSET_ID: &str = "editor-map-marker";
const DEFAULT_ANNOTATION_ASSET_SIZE: u32 = 48;

#[derive(Debug, Deserialize)]
#[serde(rename = "maps", deny_unknown_fields)]
struct SourceMapList {
    #[serde(rename = "map", default)]
    maps: Vec<SourceMapListEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SourceMapListEntry {
    #[serde(rename = "@id")]
    pub(super) id: u32,
    #[serde(rename = "@name", default)]
    pub(super) name: Option<String>,
    #[serde(rename = "@width", default)]
    pub(super) width: Option<u32>,
    #[serde(rename = "@height", default)]
    pub(super) height: Option<u32>,
    #[serde(rename = "@areas", default)]
    pub(super) areas: Option<u32>,
    #[serde(rename = "@gridSize", alias = "@gridsize", alias = "@grid", default)]
    pub(super) grid_size: Option<u8>,
}

#[derive(Debug, Clone)]
pub(super) struct OutputMapListEntry {
    pub(super) id: u32,
    pub(super) name: String,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) areas: u32,
}

pub(super) fn load_source_map_list(root: &Path) -> Result<BTreeMap<u32, SourceMapListEntry>, CommandError> {
    let path = root.join("maplist.xml");
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let bytes =
        fs::read(&path).map_err(|error| invalid(format!("无法读取来源 maplist.xml：{error}")))?;
    let source = decode_utf8_xml(&bytes, "来源 maplist.xml")?;
    reject_unsafe_xml(source, "来源 maplist.xml")?;
    let parsed: SourceMapList = quick_xml::de::from_str(source)
        .map_err(|error| invalid(format!("来源 maplist.xml 无法解析：{error}")))?;
    let mut maps = BTreeMap::new();
    for entry in parsed.maps {
        let id = entry.id;
        if maps.insert(id, entry).is_some() {
            return Err(invalid(format!("来源 maplist.xml 重复声明地图 {id}")));
        }
    }
    Ok(maps)
}

pub fn encode_native_map_name_update(root: &Path, map_id: u32, name: &str) -> Result<Vec<u8>, CommandError> {
    load_source_map_list(root)?;
    let path = root.join("maplist.xml");
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => b"<maps/>".to_vec(),
        Err(error) => return Err(invalid(format!("无法读取地图清单：{error}"))),
    };
    let source = decode_utf8_xml(&bytes, "地图清单")?;
    reject_unsafe_xml(source, "地图清单")?;
    let mut reader = quick_xml::Reader::from_str(source);
    let mut writer = Writer::new(Vec::new());
    let mut updated = false;
    let mut depth = 0usize;
    loop {
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(&event, Event::Empty(_));
                let start = match event { Event::Start(start) | Event::Empty(start) => start, _ => unreachable!() };
                if depth == 0 && empty && start.name().as_ref() == b"maps" {
                    writer.write_event(Event::Start(start.to_owned())).map_err(|error| invalid(error.to_string()))?;
                    write_map_name_entry(&mut writer, map_id, name)?;
                    writer.write_event(Event::End(BytesEnd::new("maps"))).map_err(|error| invalid(error.to_string()))?;
                    updated = true;
                    continue;
                }
                let mut next = start.to_owned();
                if depth == 1 && start.name().as_ref() == b"map" {
                    let id = start.try_get_attribute("id").map_err(|error| invalid(error.to_string()))?
                        .ok_or_else(|| invalid("地图清单缺少编号"))?;
                    let id = id.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                        .map_err(|error| invalid(error.to_string()))?.parse::<u32>().map_err(|error| invalid(error.to_string()))?;
                    if id == map_id {
                        next = BytesStart::new("map");
                        for attribute in start.attributes() {
                            let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                            if attribute.key.as_ref() != b"name" { next.push_attribute(attribute.to_owned()); }
                        }
                        next.push_attribute(("name", name));
                        updated = true;
                    }
                }
                writer.write_event(if empty { Event::Empty(next) } else { Event::Start(next) }).map_err(|error| invalid(error.to_string()))?;
                if !empty { depth += 1; }
            },
            Event::End(end) => {
                if depth == 1 && !updated { write_map_name_entry(&mut writer, map_id, name)?; updated = true; }
                depth = depth.checked_sub(1).ok_or_else(|| invalid("地图清单层级无效"))?;
                writer.write_event(Event::End(end.into_owned())).map_err(|error| invalid(error.to_string()))?;
            },
            Event::Eof => break,
            event => writer.write_event(event.into_owned()).map_err(|error| invalid(error.to_string()))?,
        }
    }
    if !updated { return Err(invalid("地图清单缺少 maps 根节点")); }
    Ok(writer.into_inner())
}

pub fn read_native_map_names(root: &Path) -> Result<BTreeMap<u32, String>, CommandError> {
    Ok(load_source_map_list(root)?.into_iter().filter_map(|(id, entry)| entry.name.map(|name| (id, name))).collect())
}

fn write_map_name_entry(writer: &mut Writer<Vec<u8>>, map_id: u32, name: &str) -> Result<(), CommandError> {
    let mut entry = BytesStart::new("map");
    entry.push_attribute(("id", map_id.to_string().as_str()));
    entry.push_attribute(("name", name));
    writer.write_event(Event::Empty(entry)).map_err(|error| invalid(error.to_string()))
}

pub(super) fn validate_source_map_metadata(
    map_id: u32,
    geometry: &SourceGeometry,
    metadata: Option<&SourceMapListEntry>,
    warnings: &mut Vec<ValidationIssue>,
) -> Result<(), CommandError> {
    let Some(metadata) = metadata else {
        return Ok(());
    };
    for (actual, expected, label) in [
        (metadata.width, geometry.width, "width"),
        (metadata.height, geometry.height, "height"),
        (metadata.areas, geometry.area_count, "areas"),
    ] {
        if actual.is_some_and(|value| value != expected) {
            warnings.push(ValidationIssue::info(
                "NATIVE_SOURCE_MAP_LIST_NORMALIZED",
                format!("地图 {map_id} 的陈旧 {label} 声明已按已验证二进制资源更新为 {expected}"),
            ));
        }
    }
    if metadata
        .grid_size
        .is_some_and(|value| value != geometry.grid_size)
    {
        warnings.push(ValidationIssue::info(
            "NATIVE_SOURCE_MAP_LIST_NORMALIZED",
            format!("地图 {map_id} 的陈旧 gridSize 声明已按已验证二进制资源更新为 {}", geometry.grid_size),
        ));
    }
    if metadata
        .name
        .as_deref()
        .is_some_and(|name| name.chars().count() > 200)
    {
        return Err(invalid(format!("来源地图 {map_id} 名称超过 200 个字符")));
    }
    Ok(())
}

pub(super) fn copy_map_metadata(
    source_root: &Path,
    destination: &Path,
    map_id: u32,
    area_count: u32,
    sources: &MapMetadataIndex,
) -> Result<Option<String>, CommandError> {
    let Some(source_name) = sources.get(&map_id) else {
        return Ok(None);
    };
    let bytes = fs::read(source_root.join(source_name))
        .map_err(|error| invalid(format!("无法读取地图元数据 {source_name}：{error}")))?;
    validate_native_map_metadata_source(map_id, area_count, &bytes)?;
    let target_name = format!("mapmeta{map_id}.xml");
    write_new_file(&destination.join(&target_name), &bytes)?;
    Ok(Some(target_name))
}

pub(super) fn materialize_default_annotation_assets(
    destination: &Path,
    map_id: u32,
) -> Result<Vec<CanonicalAnnotationAsset>, CommandError> {
    let relative_path =
        format!("maps/{map_id}/assets/annotation-{DEFAULT_ANNOTATION_ASSET_ID}.png");
    let mut image = RgbaImage::new(DEFAULT_ANNOTATION_ASSET_SIZE, DEFAULT_ANNOTATION_ASSET_SIZE);
    for y in 24..44 {
        let half_width = ((44 - y) * 9) / 20;
        for x in (24 - half_width)..=(24 + half_width) {
            image.put_pixel(x, y, Rgba([91, 28, 35, 255]));
        }
    }
    for y in 4..34 {
        for x in 8..40 {
            let dx = i64::from(x) - 24;
            let dy = i64::from(y) - 19;
            let distance = dx * dx + dy * dy;
            if distance <= 15 * 15 {
                let color = if distance <= 10 * 10 {
                    Rgba([190, 63, 72, 255])
                } else {
                    Rgba([91, 28, 35, 255])
                };
                image.put_pixel(x, y, color);
            }
        }
    }
    for y in 15..23 {
        for x in 20..28 {
            let dx = i64::from(x) - 24;
            let dy = i64::from(y) - 19;
            if dx * dx + dy * dy <= 4 * 4 {
                image.put_pixel(x, y, Rgba([242, 205, 121, 255]));
            }
        }
    }

    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|error| invalid(format!("无法编码内置地图标记：{error}")))?;
    write_new_file(&destination.join(&relative_path), &bytes)?;
    Ok(vec![CanonicalAnnotationAsset {
        id: DEFAULT_ANNOTATION_ASSET_ID.into(),
        name: "地图标记".into(),
        mime_type: "image/png".into(),
        width: DEFAULT_ANNOTATION_ASSET_SIZE,
        height: DEFAULT_ANNOTATION_ASSET_SIZE,
        file: relative_path,
    }])
}

pub(super) fn write_generated_metadata(
    destination: &Path,
    map: &CanonicalMap,
    metadata_files: &[String],
    directed_adjacency: bool,
) -> Result<(), CommandError> {
    let first_area = map
        .areas
        .values()
        .next()
        .ok_or_else(|| invalid(format!("地图 {} 没有可生成元数据的地块", map.map_id)))?;
    let area_state = encode_native_area_state(map, first_area)?;
    let (adjacency_json, adjacency_binary) = if directed_adjacency {
        encode_directed_source_topology(map)?
    } else {
        let topology_state = encode_native_topology_state(map, &[])?;
        (
            topology_state.adjacency_json,
            topology_state.adjacency_binary,
        )
    };
    let expected_area = fs::read(destination.join(&area_state.area_binary_relative_path))
        .map_err(|error| invalid(format!("无法复核来源 area 文件：{error}")))?;
    if expected_area != area_state.area_binary {
        return Err(invalid(format!(
            "地图 {} 的来源 area 文件不能由规范运行时投影无损重建",
            map.map_id
        )));
    }
    let expected_adjacency = fs::read(destination.join(format!("adjion{}.bin", map.map_id)))
        .map_err(|error| invalid(format!("无法复核来源 adjion 文件：{error}")))?;
    if !adjacency_semantically_equal(&expected_adjacency, &adjacency_binary) {
        return Err(invalid(format!(
            "地图 {} 的来源 adjion 文件与规范邻接投影不一致",
            map.map_id
        )));
    }
    let mut annotation_assets = serde_json::to_vec_pretty(&map.annotation_assets)
        .map_err(|error| invalid(format!("无法编码地图图标素材元数据：{error}")))?;
    annotation_assets.push(b'\n');
    let payloads = [
        (metadata_files[0].as_str(), area_state.areas_json),
        (metadata_files[1].as_str(), adjacency_json),
        (metadata_files[2].as_str(), b"[]\n".to_vec()),
        (metadata_files[3].as_str(), b"[]\n".to_vec()),
        (metadata_files[4].as_str(), annotation_assets),
    ];
    for (relative, bytes) in payloads {
        let target = destination.join(relative);
        let parent = target
            .parent()
            .ok_or_else(|| invalid(format!("生成元数据缺少父目录：{relative}")))?;
        fs::create_dir_all(parent)
            .map_err(|error| invalid(format!("无法创建元数据目录：{error}")))?;
        write_new_file(&target, &bytes)?;
    }
    Ok(())
}

fn encode_directed_source_topology(map: &CanonicalMap) -> Result<(Vec<u8>, Vec<u8>), CommandError> {
    if map.adjacency.len() != map.areas.len() {
        return Err(invalid(format!(
            "地图 {} 的有向邻接行数与地块数不一致",
            map.map_id
        )));
    }
    let mut rows = Vec::with_capacity(map.areas.len());
    for area_id in 0..map.areas.len() as u32 {
        let neighbors = map
            .adjacency
            .get(&area_id)
            .ok_or_else(|| invalid(format!("地图 {} 的有向邻接缺少地块 {area_id}", map.map_id)))?;
        rows.push(neighbors.clone());
    }
    let binary = crate::native_adjacency::encode_native_adjacency(&rows)?;
    let mut json = serde_json::to_vec_pretty(&serde_json::json!({
        "adjacency": map.adjacency,
        "blockedEdges": Vec::<String>::new(),
    }))
    .map_err(|error| invalid(format!("无法编码有向邻接元数据：{error}")))?;
    json.push(b'\n');
    Ok((json, binary))
}

fn adjacency_semantically_equal(left: &[u8], right: &[u8]) -> bool {
    crate::native_adjacency::adjacency_semantically_equal(left, right)
}

pub(super) fn encode_map_list(entries: &[OutputMapListEntry]) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 4);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(|error| invalid(format!("无法写入 maplist XML 声明：{error}")))?;
    writer
        .write_event(Event::Text(quick_xml::events::BytesText::new("\n")))
        .map_err(|error| invalid(format!("无法写入 maplist XML：{error}")))?;
    writer
        .write_event(Event::Start(BytesStart::new("maps")))
        .map_err(|error| invalid(format!("无法写入 maplist 根节点：{error}")))?;
    for entry in entries {
        let mut element = BytesStart::new("map");
        let id = entry.id.to_string();
        let width = entry.width.to_string();
        let height = entry.height.to_string();
        let areas = entry.areas.to_string();
        element.push_attribute(("id", id.as_str()));
        element.push_attribute(("name", entry.name.as_str()));
        element.push_attribute(("width", width.as_str()));
        element.push_attribute(("height", height.as_str()));
        element.push_attribute(("areas", areas.as_str()));
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| invalid(format!("无法写入 maplist 地图节点：{error}")))?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("maps")))
        .map_err(|error| invalid(format!("无法结束 maplist 根节点：{error}")))?;
    writer
        .get_mut()
        .write_all(b"\n")
        .map_err(|error| invalid(format!("无法结束 maplist XML：{error}")))?;
    Ok(writer.into_inner())
}

pub fn encode_native_map_list_for_manifests(
    maps: &[NativePackageMapManifestV3],
) -> Result<Vec<u8>, CommandError> {
    let entries = maps
        .iter()
        .map(|map| OutputMapListEntry {
            id: map.map_id,
            name: map.name.clone(),
            width: map.width,
            height: map.height,
            areas: map.area_count,
        })
        .collect::<Vec<_>>();
    encode_map_list(&entries)
}

pub fn encode_native_map_list_update(
    root: &Path,
    maps: &[NativePackageMapManifestV3],
    changed_ids: &BTreeSet<u32>,
) -> Result<Vec<u8>, CommandError> {
    let path = root.join("maplist.xml");
    if !path.exists() { return encode_native_map_list_for_manifests(maps); }
    load_source_map_list(root)?;
    let bytes = fs::read(&path).map_err(|error| invalid(format!("无法读取地图清单：{error}")))?;
    let source = decode_utf8_xml(&bytes, "地图清单")?;
    let prefix = bytes.len() - source.len();
    let mut reader = quick_xml::Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut edits = Vec::new();
    let mut seen = BTreeSet::new();
    let mut depth = 0usize;
    let mut removal = None;
    loop {
        let begin = prefix + reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| invalid(format!("无法更新地图清单：{error}")))?;
        let end = prefix + reader.buffer_position() as usize;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let start = match event { Event::Start(start) | Event::Empty(start) => start, _ => unreachable!() };
                if depth == 0 && empty {
                    if start.name().as_ref() != b"maps" { return Err(invalid("地图清单根节点无效")); }
                    let mut writer = Writer::new(Vec::new());
                    writer.write_event(Event::Start(start.to_owned())).map_err(|error| invalid(error.to_string()))?;
                    for map in maps.iter().filter(|map| changed_ids.contains(&map.map_id)) {
                        writer.write_event(Event::Empty(map_list_element(None, map)?)).map_err(|error| invalid(error.to_string()))?;
                    }
                    writer.write_event(Event::End(BytesEnd::new("maps"))).map_err(|error| invalid(error.to_string()))?;
                    edits.push((begin..end, writer.into_inner()));
                } else if depth == 1 && start.name().as_ref() == b"map" {
                    let id = start.try_get_attribute("id").map_err(|error| invalid(error.to_string()))?
                        .ok_or_else(|| invalid("地图清单条目缺少 ID"))?;
                    let id = id.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder()).map_err(|error| invalid(error.to_string()))?
                        .parse::<u32>().map_err(|_| invalid("地图清单 ID 无效"))?;
                    seen.insert(id);
                    if changed_ids.contains(&id) {
                        if let Some(map) = maps.iter().find(|map| map.map_id == id) {
                            let next = map_list_element(Some(&start), map)?;
                            let mut writer = Writer::new(Vec::new());
                            writer.write_event(if empty { Event::Empty(next) } else { Event::Start(next) })
                                .map_err(|error| invalid(error.to_string()))?;
                            edits.push((begin..end, writer.into_inner()));
                        } else if empty {
                            edits.push((begin..end, Vec::new()));
                        } else {
                            removal = Some(begin);
                        }
                    }
                }
                if !empty { depth += 1; }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or_else(|| invalid("地图清单标签不平衡"))?;
                if depth == 1 {
                    if let Some(begin) = removal.take() { edits.push((begin..end, Vec::new())); }
                } else if depth == 0 {
                    let mut writer = Writer::new(Vec::new());
                    for map in maps.iter().filter(|map| changed_ids.contains(&map.map_id) && !seen.contains(&map.map_id)) {
                        writer.write_event(Event::Empty(map_list_element(None, map)?)).map_err(|error| invalid(error.to_string()))?;
                    }
                    if !writer.get_ref().is_empty() { edits.push((begin..begin, writer.into_inner())); }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut output = bytes;
    for (range, replacement) in edits.into_iter().rev() { output.splice(range, replacement); }
    let parsed: SourceMapList = quick_xml::de::from_str(decode_utf8_xml(&output, "更新后的地图清单")?)
        .map_err(|error| invalid(format!("地图清单更新结果无效：{error}")))?;
    for id in changed_ids {
        match (maps.iter().find(|map| map.map_id == *id), parsed.maps.iter().find(|map| map.id == *id)) {
            (Some(expected), Some(actual)) if actual.name.as_deref() == Some(expected.name.as_str())
                && actual.width == Some(expected.width) && actual.height == Some(expected.height)
                && actual.areas == Some(expected.area_count) => {},
            (None, None) => {},
            _ => return Err(invalid("地图清单定点更新与目标地图不一致")),
        }
    }
    Ok(output)
}

fn map_list_element(
    previous: Option<&BytesStart<'_>>,
    map: &NativePackageMapManifestV3,
) -> Result<BytesStart<'static>, CommandError> {
    let mut element = BytesStart::new("map");
    if let Some(previous) = previous {
        for attribute in previous.attributes().with_checks(true) {
            let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
            if matches!(attribute.key.as_ref(), b"id" | b"name" | b"width" | b"height" | b"areas") { continue; }
            if matches!(attribute.key.as_ref(), b"gridSize" | b"gridsize" | b"grid") {
                let name = std::str::from_utf8(attribute.key.as_ref()).map_err(|error| invalid(error.to_string()))?;
                element.push_attribute((name, map.grid_size.to_string().as_str()));
            } else { element.push_attribute(attribute); }
        }
    }
    for (key, value) in [("id", map.map_id.to_string()), ("name", map.name.clone()),
        ("width", map.width.to_string()), ("height", map.height.to_string()), ("areas", map.area_count.to_string())] {
        element.push_attribute((key, value.as_str()));
    }
    Ok(element)
}
