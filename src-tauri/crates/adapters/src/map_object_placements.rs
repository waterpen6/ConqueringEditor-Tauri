use std::collections::BTreeMap;
use domain::{CommandError, MapObjectTransform};
use quick_xml::{events::{BytesEnd, BytesStart, Event}, Reader, Writer};
use super::{GeneratedMapObjectScale, invalid, parse_project};

fn attributes(node: &BytesStart<'_>) -> Result<BTreeMap<String, String>, CommandError> {
    node.attributes().map(|attribute| {
        let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
        let key = std::str::from_utf8(attribute.key.as_ref()).map_err(|error| invalid(error.to_string()))?.to_owned();
        let value = attribute.normalized_value(quick_xml::XmlVersion::Implicit1_0).map_err(|error| invalid(error.to_string()))?.into_owned();
        Ok((key, value))
    }).collect()
}

pub(crate) fn validate(key: &str, value: &MapObjectTransform) -> Result<(), CommandError> {
    let parts: Vec<_> = key.split(':').collect();
    let suffix = parts.last().copied().unwrap_or("");
    let (category, sprite) = suffix.split_once('@').map_or((suffix, None), |(kind, sprite)| (kind, Some(sprite)));
    let category_valid = (matches!(category, "base" | "model" | "health" | "construction" | "installation" | "flag")
        || category.strip_prefix("resource-").is_some_and(|id| !id.is_empty() && id.len() <= 128 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')))
        && sprite.is_none_or(|sprite| matches!(category, "model" | "health" | "construction" | "installation") && !sprite.is_empty()
            && sprite.len() <= 240 && !sprite.contains(['/', '\\', '\0', '@']) && sprite.ends_with(".png"));
    let identity_valid = match parts.as_slice() {
        ["area", map, area, _] => map.parse::<u32>().is_ok_and(|id| id > 0)
            && area.parse::<u32>().is_ok_and(|id| id <= domain::MAX_NATIVE_AREA_ID),
        ["type", sprite, _] => !sprite.is_empty() && sprite.len() <= 240
            && !sprite.contains(['/', '\\', '\0']) && sprite.ends_with(".png"),
        _ => false,
    };
    if !category_valid || !identity_valid { return Err(invalid(format!("微调对象标识无效：{key}"))); }
    if let Some(type_key) = &value.type_key {
        if !type_key.starts_with("type:") || type_key.split(':').last() != Some(category) {
            return Err(invalid("微调类型引用不匹配"));
        }
        validate(type_key, &MapObjectTransform { type_key: None, ..value.clone() })?;
    }
    if ![value.x, value.y, value.scale_x, value.scale_y].iter().all(|value| value.is_finite())
        || value.origin_x.into_iter().chain(value.origin_y).any(|v| !v.is_finite() || v.abs() > 10_000_000.0)
        || value.origin_x.is_some() != value.origin_y.is_some()
        || value.x.abs() > 10_000_000.0 || value.y.abs() > 10_000_000.0
        || !(0.01..=100.0).contains(&value.scale_x) || !(0.01..=100.0).contains(&value.scale_y) {
        return Err(invalid("微调坐标必须为有限数值，尺寸倍率必须位于 0.01 到 100"));
    }
    Ok(())
}

pub(super) fn read_placements(bytes: &[u8]) -> Result<BTreeMap<String, MapObjectTransform>, CommandError> {
    let mut reader = Reader::from_reader(bytes);
    let mut depth = 0;
    let mut result = BTreeMap::new();
    loop {
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        match &event {
            Event::Start(node) | Event::Empty(node) if depth == 1 && node.name().as_ref() == b"placement" => {
                let attrs = attributes(node)?;
                if !attrs.get("key").is_some_and(|key| key.starts_with("area:") || key.starts_with("type:")) {
                    if matches!(event, Event::Start(_)) { depth += 1; }
                    continue;
                }
                if attrs.get("version").map(String::as_str) != Some("1") {
                    return Err(invalid("此微调配置版本尚不支持，原文件已保留"));
                }
                let key = attrs.get("key").ok_or_else(|| invalid("微调配置缺少对象标识"))?;
                let number = |name| attrs.get(name).and_then(|text| text.parse::<f64>().ok())
                    .ok_or_else(|| invalid(format!("微调配置缺少有效 {name}")));
                let value = MapObjectTransform { type_key: attrs.get("typeKey").cloned(),
                    origin_x: attrs.contains_key("originX").then(|| number("originX")).transpose()?,
                    origin_y: attrs.contains_key("originY").then(|| number("originY")).transpose()?, x: number("x")?, y: number("y")?,
                    scale_x: number("scaleX")?, scale_y: number("scaleY")? };
                validate(key, &value)?;
                if result.insert(key.clone(), value).is_some() { return Err(invalid("微调配置存在重复对象")); }
            }
            Event::Eof => break,
            _ => {}
        }
        match event { Event::Start(_) => depth += 1, Event::End(_) => depth -= 1, _ => {} }
    }
    Ok(result)
}

fn element(key: &str, value: &MapObjectTransform, original: Option<&BytesStart<'_>>) -> Result<BytesStart<'static>, CommandError> {
    let mut attrs = original.map(attributes).transpose()?.unwrap_or_default();
    if let Some(type_key) = &value.type_key { attrs.insert("typeKey".into(), type_key.clone()); }
    else { attrs.remove("typeKey"); }
    for (name, value) in [("originX", value.origin_x), ("originY", value.origin_y)] {
        if let Some(value) = value { attrs.insert(name.into(), value.to_string()); }
        else { attrs.remove(name); }
    }
    for (name, text) in [("key", key.to_owned()), ("version", "1".into()),
        ("x", value.x.to_string()), ("y", value.y.to_string()),
        ("scaleX", value.scale_x.to_string()), ("scaleY", value.scale_y.to_string())] {
        attrs.insert(name.into(), text);
    }
    let mut node = BytesStart::new("placement");
    for (name, value) in &attrs { node.push_attribute((name.as_str(), value.as_str())); }
    Ok(node.into_owned())
}

pub fn patch_map_object_placements(mut generated: GeneratedMapObjectScale,
    patch: &BTreeMap<String, Option<MapObjectTransform>>) -> Result<GeneratedMapObjectScale, CommandError> {
    let mut expected = generated.project.placements.clone();
    for (key, value) in patch {
        if let Some(value) = value { validate(key, value)?; expected.insert(key.clone(), value.clone()); }
        else { expected.remove(key); }
    }
    if expected == generated.project.placements { return Ok(generated); }
    let mut pending = patch.clone();
    let mut reader = Reader::from_reader(generated.bytes.as_slice());
    let mut writer = Writer::new(Vec::new());
    let mut depth = 0;
    let mut skip_depth = None;
    loop {
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        if matches!(event, Event::Eof) { break; }
        let old_depth = depth;
        match &event { Event::Start(_) => depth += 1, Event::End(_) => depth -= 1, _ => {} }
        if let Some(target) = skip_depth {
            if depth == target && matches!(event, Event::End(_)) { skip_depth = None; }
            continue;
        }
        let event = match event {
            Event::Empty(node) if old_depth == 0 => {
                writer.write_event(Event::Start(node)).map_err(|error| invalid(error.to_string()))?;
                for (key, value) in &pending { if let Some(value) = value {
                    writer.write_event(Event::Empty(element(key, value, None)?)).map_err(|error| invalid(error.to_string()))?;
                }}
                pending.clear();
                Event::End(BytesEnd::new("mapObjectScale"))
            }
            Event::Start(ref node) | Event::Empty(ref node) if old_depth == 1 && node.name().as_ref() == b"placement" => {
                let key = attributes(node)?.remove("key");
                match key.as_deref().and_then(|key| pending.remove(key)) {
                    Some(Some(value)) => if matches!(event, Event::Start(_)) { Event::Start(element(key.as_deref().unwrap(), &value, Some(node))?) }
                        else { Event::Empty(element(key.as_deref().unwrap(), &value, Some(node))?) },
                    Some(None) => { if matches!(event, Event::Start(_)) { skip_depth = Some(old_depth); } continue; }
                    None => event,
                }
            }
            Event::End(node) if depth == 0 => {
                for (key, value) in &pending { if let Some(value) = value {
                    writer.write_event(Event::Empty(element(key, value, None)?)).map_err(|error| invalid(error.to_string()))?;
                }}
                pending.clear();
                Event::End(node)
            }
            event => event,
        };
        writer.write_event(event).map_err(|error| invalid(error.to_string()))?;
    }
    generated.bytes = writer.into_inner();
    if generated.bytes.len() as u64 > super::MAX_MAP_OBJECT_SCALE_BYTES { return Err(invalid("微调配置超过文件大小限制")); }
    generated.project = parse_project(&generated.bytes)?;
    if generated.project.placements != expected { return Err(invalid("微调配置写入后独立回读不一致")); }
    Ok(generated)
}
