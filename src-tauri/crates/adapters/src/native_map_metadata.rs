use std::collections::{BTreeMap, BTreeSet};

use domain::{CommandError, MAX_NATIVE_AREA_COUNT, MAX_NATIVE_MAP_ID};
use quick_xml::{
    events::{BytesStart, Event},
    Reader, Writer,
};

const MAX_MAP_METADATA_BYTES: usize = 4 * 1024 * 1024;
const MAX_MAP_METADATA_ELEMENTS: usize = 100_000;
const MAX_MAP_METADATA_DEPTH: usize = 64;

pub fn validate_native_map_metadata_source(
    map_id: u32,
    area_count: u32,
    bytes: &[u8],
) -> Result<(), CommandError> {
    inspect_native_map_metadata(map_id, area_count, bytes)
}
pub fn remap_native_map_metadata(
    bytes: &[u8],
    source_map_id: u32,
    target_map_id: u32,
    area_count: u32,
) -> Result<Vec<u8>, CommandError> {
    inspect_native_map_metadata(source_map_id, area_count, bytes)?;

    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("地图元数据必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new(Vec::with_capacity(source.len().saturating_add(32)));
    let target_map_id_text = target_map_id.to_string();
    let mut root_seen = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法读取地图元数据：{error}")))?;
        match event {
            Event::Start(start) if !root_seen && start.name().as_ref() == b"mapmeta" => {
                let rewritten = rewrite_root_map_id(&reader, &start, &target_map_id_text)?;
                writer
                    .write_event(Event::Start(rewritten))
                    .map_err(write_error)?;
                root_seen = true;
            }
            Event::Empty(start) if !root_seen && start.name().as_ref() == b"mapmeta" => {
                let rewritten = rewrite_root_map_id(&reader, &start, &target_map_id_text)?;
                writer
                    .write_event(Event::Empty(rewritten))
                    .map_err(write_error)?;
                root_seen = true;
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("地图元数据包含不允许的 XML 实体"));
            }
            Event::Eof => break,
            event => writer
                .write_event(event.into_owned())
                .map_err(write_error)?,
        }
    }
    if !root_seen {
        return Err(invalid("地图元数据缺少 mapmeta 根节点"));
    }
    let rewritten = writer.into_inner();
    inspect_native_map_metadata(target_map_id, area_count, &rewritten)?;
    Ok(rewritten)
}

fn inspect_native_map_metadata(
    map_id: u32,
    area_count: u32,
    bytes: &[u8],
) -> Result<(), CommandError> {
    if map_id > MAX_NATIVE_MAP_ID {
        return Err(invalid(format!(
            "地图元数据的地图 ID 必须位于 0..{MAX_NATIVE_MAP_ID}"
        )));
    }
    if area_count == 0 || area_count > MAX_NATIVE_AREA_COUNT {
        return Err(invalid(format!(
            "地图元数据的地块数量必须位于 1..{MAX_NATIVE_AREA_COUNT}"
        )));
    }
    if bytes.is_empty() || bytes.len() > MAX_MAP_METADATA_BYTES {
        return Err(invalid("地图元数据为空或超过 4 MiB 安全上限"));
    }
    let source = std::str::from_utf8(bytes)
        .map_err(|_| invalid("地图元数据必须使用 UTF-8 编码"))?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(invalid("地图元数据包含不允许的 XML 声明"));
    }

    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<Vec<u8>>::new();
    let mut element_count = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut landmarks_seen = false;
    let mut groups_seen = false;
    let mut landmark_keys = BTreeSet::new();
    let mut group_keys = BTreeSet::new();
    let mut current_group_area_ids = None::<BTreeSet<u32>>;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(format!("无法解析地图元数据：{error}")))?;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(&event, Event::Empty(_));
                let start = match event {
                    Event::Start(start) | Event::Empty(start) => start,
                    _ => return Err(invalid("地图元数据 XML 事件类型无效")),
                };
                let depth = stack.len();
                if root_closed || depth >= MAX_MAP_METADATA_DEPTH {
                    return Err(invalid("地图元数据包含多个根节点或嵌套过深"));
                }
                element_count = element_count.saturating_add(1);
                if element_count > MAX_MAP_METADATA_ELEMENTS {
                    return Err(invalid("地图元数据元素数量超过安全上限"));
                }
                let values = attributes(&reader, &start)?;
                match depth {
                    0 => {
                        if root_seen || start.name().as_ref() != b"mapmeta" {
                            return Err(invalid("地图元数据必须只有一个 mapmeta 根节点"));
                        }
                        validate_root_map_id(&values, map_id)?;
                        root_seen = true;
                    }
                    1 if start.name().as_ref() == b"landmarks" => {
                        validate_attribute_names(&values, &[], "landmarks")?;
                        if std::mem::replace(&mut landmarks_seen, true) {
                            return Err(invalid("地图元数据重复声明 landmarks"));
                        }
                    }
                    1 if start.name().as_ref() == b"groups" => {
                        validate_attribute_names(&values, &[], "groups")?;
                        if std::mem::replace(&mut groups_seen, true) {
                            return Err(invalid("地图元数据重复声明 groups"));
                        }
                    }
                    2 if stack.last().map(Vec::as_slice) == Some(b"landmarks")
                        && start.name().as_ref() == b"area" =>
                    {
                        validate_attribute_names(
                            &values,
                            &["id", "key", "name"],
                            "landmarks.area",
                        )?;
                        validate_optional_name(&values, "landmarks.area")?;
                        required_area_id(&values, area_count, "landmarks.area")?;
                        let key = required_key(&values, "landmarks.area")?;
                        if !landmark_keys.insert(key.clone()) {
                            return Err(invalid(format!(
                                "地图元数据重复声明地标键 {key:?}"
                            )));
                        }
                    }
                    2 if stack.last().map(Vec::as_slice) == Some(b"groups")
                        && start.name().as_ref() == b"group" =>
                    {
                        validate_attribute_names(&values, &["key", "name"], "groups.group")?;
                        validate_optional_name(&values, "groups.group")?;
                        let key = required_key(&values, "groups.group")?;
                        if !group_keys.insert(key.clone()) {
                            return Err(invalid(format!(
                                "地图元数据重复声明地块组键 {key:?}"
                            )));
                        }
                        if !empty {
                            current_group_area_ids = Some(BTreeSet::new());
                        }
                    }
                    3 if stack.last().map(Vec::as_slice) == Some(b"group")
                        && start.name().as_ref() == b"area" =>
                    {
                        validate_attribute_names(&values, &["id"], "groups.group.area")?;
                        let area_id =
                            required_area_id(&values, area_count, "groups.group.area")?;
                        let Some(area_ids) = current_group_area_ids.as_mut() else {
                            return Err(invalid("地图元数据的 group 状态不完整"));
                        };
                        if !area_ids.insert(area_id) {
                            return Err(invalid(format!(
                                "地图元数据的同一地块组重复引用地块 {area_id}"
                            )));
                        }
                    }
                    _ => return Err(invalid("地图元数据包含未建模元素或层级")),
                }
                if empty {
                    if depth == 0 {
                        root_closed = true;
                    }
                } else {
                    stack.push(start.name().as_ref().to_vec());
                }
            }
            Event::End(end) => {
                let Some(start_name) = stack.pop() else {
                    return Err(invalid("地图元数据包含多余的结束节点"));
                };
                if start_name.as_slice() != end.name().as_ref() {
                    return Err(invalid("地图元数据的结束节点不匹配"));
                }
                if start_name.as_slice() == b"group" {
                    current_group_area_ids = None;
                }
                if stack.is_empty() {
                    root_closed = true;
                }
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .map_err(|error| invalid(format!("无法解码地图元数据文本：{error}")))?;
                if !text.trim().is_empty() {
                    return Err(invalid("地图元数据包含未建模文本内容"));
                }
            }
            Event::CData(cdata) if !cdata.as_ref().is_empty() => {
                return Err(invalid("地图元数据包含未建模 CDATA"));
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("地图元数据包含不允许的 XML 实体"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() || !root_seen || !root_closed {
        return Err(invalid("地图元数据缺少完整的 mapmeta 根节点"));
    }
    Ok(())
}

fn validate_root_map_id(
    values: &BTreeMap<String, String>,
    map_id: u32,
) -> Result<(), CommandError> {
    validate_attribute_names(values, &["map", "name"], "mapmeta")?;
    validate_optional_name(values, "mapmeta")?;
    let value = values
        .get("map")
        .ok_or_else(|| invalid("地图元数据根节点缺少必需 map 属性"))?;
    let declared = value
        .parse::<u32>()
        .map_err(|_| invalid("地图元数据的 map 属性必须是非负整数"))?;
    if declared != map_id {
        return Err(invalid(format!(
            "地图元数据声明地图 #{declared}，但文件属于地图 #{map_id}"
        )));
    }
    Ok(())
}

fn validate_attribute_names(
    values: &BTreeMap<String, String>,
    allowed: &[&str],
    label: &str,
) -> Result<(), CommandError> {
    if let Some(name) = values.keys().find(|name| !allowed.contains(&name.as_str())) {
        return Err(invalid(format!(
            "地图元数据的 {label} 包含未建模属性 {name:?}"
        )));
    }
    Ok(())
}

fn required_area_id(
    values: &BTreeMap<String, String>,
    area_count: u32,
    label: &str,
) -> Result<u32, CommandError> {
    let value = values
        .get("id")
        .ok_or_else(|| invalid(format!("地图元数据的 {label} 缺少 id")))?;
    let area_id = value
        .parse::<u32>()
        .map_err(|_| invalid(format!("地图元数据的 {label}.id 必须是非负整数")))?;
    if area_id >= area_count {
        return Err(invalid(format!(
            "地图元数据的 {label} 引用地块 {area_id}，但地图只有 {area_count} 个地块"
        )));
    }
    Ok(area_id)
}

fn required_key(values: &BTreeMap<String, String>, label: &str) -> Result<String, CommandError> {
    let key = values
        .get("key")
        .map(String::as_str)
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| invalid(format!("地图元数据的 {label} 缺少非空 key")))?;
    if key.chars().count() > 128
        || key
            .chars()
            .any(|character| character.is_control() && !character.is_whitespace())
    {
        return Err(invalid(format!(
            "地图元数据的 {label}.key 包含控制字符或超过 128 个字符"
        )));
    }
    Ok(key.to_owned())
}

fn validate_optional_name(
    values: &BTreeMap<String, String>,
    label: &str,
) -> Result<(), CommandError> {
    let Some(name) = values.get("name") else {
        return Ok(());
    };
    if name.trim().is_empty()
        || name.chars().count() > 256
        || name
            .chars()
            .any(|character| character.is_control() && !character.is_whitespace())
    {
        return Err(invalid(format!(
            "地图元数据的 {label}.name 为空、包含控制字符或超过 256 个字符"
        )));
    }
    Ok(())
}

fn rewrite_root_map_id(
    reader: &Reader<&[u8]>,
    start: &BytesStart<'_>,
    target_map_id: &str,
) -> Result<BytesStart<'static>, CommandError> {
    let mut rewritten = BytesStart::new("mapmeta");
    let mut map_seen = false;
    for attribute in start.attributes().with_checks(true) {
        let attribute = attribute
            .map_err(|error| invalid(format!("地图元数据根属性无效：{error}")))?;
        if attribute.key.as_ref() == b"map" {
            if map_seen {
                return Err(invalid("地图元数据包含重复的 map 属性"));
            }
            rewritten.push_attribute(("map", target_map_id));
            map_seen = true;
        } else {
            let _ = attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .map_err(|error| invalid(format!("无法解析地图元数据根属性：{error}")))?;
            rewritten.push_attribute(attribute.to_owned());
        }
    }
    if !map_seen {
        rewritten.push_attribute(("map", target_map_id));
    }
    Ok(rewritten.into_owned())
}

fn attributes(
    reader: &Reader<&[u8]>,
    start: &BytesStart<'_>,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut values = BTreeMap::new();
    for attribute in start.attributes().with_checks(true) {
        let attribute =
            attribute.map_err(|error| invalid(format!("地图元数据 XML 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("地图元数据 XML 属性名必须使用 UTF-8"))?
            .to_owned();
        if name.len() > 128 {
            return Err(invalid("地图元数据 XML 属性名超过 128 字节"));
        }
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("无法解析地图元数据属性 {name}：{error}")))?
            .into_owned();
        if value.len() > 4096 || value.contains('\0') {
            return Err(invalid(format!("地图元数据属性 {name} 超出安全限制")));
        }
        if values.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("地图元数据属性重复：{name}")));
        }
    }
    Ok(values)
}

fn write_error(error: std::io::Error) -> CommandError {
    invalid(format!("无法重写地图元数据：{error}"))
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_MAP_METADATA", message, false)
}
