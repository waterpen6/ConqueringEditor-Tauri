use std::collections::BTreeMap;

use domain::CommandError;
use quick_xml::{events::{BytesStart, Event}, Reader, Writer};

type Attributes = Vec<(Vec<u8>, Vec<u8>)>;

fn invalid(error: impl std::fmt::Display) -> CommandError {
    CommandError::new("INVALID_AREA_TAX_EXTENSION", format!("无法保留地块经济 XML 扩展：{error}"), false)
}

fn is_core_attribute(key: &[u8]) -> bool {
    matches!(key, b"id" | b"type" | b"tax" | b"industry" | b"movementCost" | b"unitCapacity" | b"entryCosts" | b"attackBonus" | b"defenseBonus" | b"visualTerrain")
}

fn attributes(element: &BytesStart<'_>) -> Result<Attributes, CommandError> {
    element.attributes().map(|attribute| {
        let attribute = attribute.map_err(invalid)?;
        Ok((attribute.key.as_ref().to_vec(), attribute.value.into_owned()))
    }).collect()
}

fn area_id(attributes: &Attributes) -> Result<u32, CommandError> {
    let value = attributes.iter().find(|(key, _)| key == b"id")
        .ok_or_else(|| invalid("area 缺少 id"))?;
    std::str::from_utf8(&value.1).map_err(invalid)?.parse().map_err(invalid)
}

pub(crate) fn normalize_source_area_type(value: &str) -> (&'static str, bool) {
    let normalized = value.trim().to_ascii_lowercase();
    let canonical = match normalized.as_str() {
        "capital" => "capital",
        "port" => "port",
        "large city" => "large city",
        "normal city" | "noemal city" => "normal city",
        _ => "normal",
    };
    (canonical, value != canonical)
}

pub fn restore_native_area_type_tokens(source: &[u8], tokens: &BTreeMap<u32, String>) -> Result<Vec<u8>, CommandError> {
    if tokens.is_empty() { return Ok(source.to_vec()); }
    if tokens.values().any(|value| value.is_empty() || value.chars().count() > 128 || value.chars().any(char::is_control)) {
        return Err(invalid("来源地块类型令牌无效"));
    }
    let mut reader = Reader::from_reader(source);
    let mut writer = Writer::new(Vec::new());
    let mut restored = std::collections::BTreeSet::new();
    loop {
        let event = reader.read_event().map_err(invalid)?;
        if matches!(event, Event::Eof) { break; }
        let empty = matches!(event, Event::Empty(_));
        let event = match event {
            Event::Start(element) | Event::Empty(element) if element.name().as_ref() == b"area" => {
                let attrs = attributes(&element)?;
                let id = area_id(&attrs)?;
                if let Some(token) = tokens.get(&id) {
                    if !restored.insert(id) { return Err(invalid("重复的地块类型编号")); }
                    let current = attrs.iter().find(|(key, _)| key == b"type").ok_or_else(|| invalid("地块缺少类型"))?;
                    let current = quick_xml::escape::unescape(std::str::from_utf8(&current.1).map_err(invalid)?).map_err(invalid)?;
                    if current != normalize_source_area_type(token).0 {
                        return Err(invalid(format!("地块 {id} 的类型与来源令牌不一致")));
                    }
                    let mut updated = element.into_owned();
                    updated.clear_attributes();
                    for (key, value) in attrs {
                        if key == b"type" {
                            let escaped = quick_xml::escape::escape(token);
                            updated.push_attribute((key.as_slice(), escaped.as_bytes()));
                        } else { updated.push_attribute((key.as_slice(), value.as_slice())); }
                    }
                    if empty { Event::Empty(updated) } else { Event::Start(updated) }
                } else if empty { Event::Empty(element) } else { Event::Start(element) }
            }
            Event::DocType(_) => return Err(invalid("不支持 XML DTD")),
            other => other,
        };
        writer.write_event(event).map_err(invalid)?;
    }
    if restored.len() != tokens.len() { return Err(invalid("来源地块类型引用不存在的地块")); }
    Ok(writer.into_inner())
}



pub(crate) fn core_projection(source: &str) -> Result<String, CommandError> {
    let mut reader = Reader::from_str(source);
    let mut writer = Writer::new(Vec::new());
    loop {
        let event = reader.read_event().map_err(invalid)?;
        if matches!(event, Event::Eof) { break; }
        let empty = matches!(event, Event::Empty(_));
        let event = match event {
            Event::Start(element) | Event::Empty(element)
                if matches!(element.name().as_ref(), b"areas" | b"area") => {
                let mut filtered = element.to_owned();
                filtered.clear_attributes();
                for (key, value) in attributes(&element)? {
                    if element.name().as_ref() == b"area" && is_core_attribute(&key) {
                        filtered.push_attribute((key.as_slice(), value.as_slice()));
                    }
                }
                if empty { Event::Empty(filtered) } else { Event::Start(filtered) }
            }
            other => other,
        };
        writer.write_event(event).map_err(invalid)?;
    }
    String::from_utf8(writer.into_inner()).map_err(invalid)
}

pub(crate) fn preserve(source: &[u8], generated: &[u8]) -> Result<Vec<u8>, CommandError> {
    let mut reader = Reader::from_reader(source);
    let mut root = Attributes::new();
    let mut areas = BTreeMap::new();
    let mut depth = 0usize;
    loop {
        let event = reader.read_event().map_err(invalid)?;
        match &event {
            Event::Start(element) | Event::Empty(element) => {
                if depth == 0 && element.name().as_ref() == b"areas" {
                    root = attributes(element)?;
                } else if depth == 1 && element.name().as_ref() == b"area" {
                    let mut attributes = attributes(element)?;
                    let id = area_id(&attributes)?;
                    attributes.retain(|(key, _)| !is_core_attribute(key) || key == b"visualTerrain");
                    if areas.insert(id, attributes).is_some() { return Err(invalid("重复的地块 ID")); }
                }
                if matches!(event, Event::Start(_)) { depth += 1; }
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::DocType(_) => return Err(invalid("不支持 XML DTD")),
            Event::Eof => break,
            _ => {}
        }
    }
    let mut reader = Reader::from_reader(generated);
    let mut writer = Writer::new(Vec::new());
    loop {
        let event = reader.read_event().map_err(invalid)?;
        if matches!(event, Event::Eof) { break; }
        let empty = matches!(event, Event::Empty(_));
        let event = match event {
            Event::Start(element) | Event::Empty(element) => {
                let extensions = match element.name().as_ref() {
                    b"areas" => Some(&root),
                    b"area" => areas.get(&area_id(&attributes(&element)?)?),
                    _ => None,
                };
                let mut merged = element.into_owned();
                if let Some(extensions) = extensions {
                    let generated_keys = attributes(&merged)?.into_iter().map(|(key, _)| key).collect::<Vec<_>>();
                    for (key, value) in extensions {
                        if !generated_keys.contains(key) { merged.push_attribute((key.as_slice(), value.as_slice())); }
                    }
                }
                if empty { Event::Empty(merged) } else { Event::Start(merged) }
            }
            other => other,
        };
        writer.write_event(event).map_err(invalid)?;
    }
    Ok(writer.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_type_tokens_restore_without_changing_other_values_and_reject_stale_metadata() {
        let source = br#"<areas custom="keep"><area id="0" type="normal" tax="13" industry="2" mod="yes"/><area id="1" type="capital" tax="7" industry="0"/></areas>"#;
        let tokens = BTreeMap::from([(0, "ml".into())]);
        let restored = restore_native_area_type_tokens(source, &tokens).unwrap();
        assert_eq!(String::from_utf8(restored).unwrap(), std::str::from_utf8(source).unwrap().replacen("type=\"normal\"", "type=\"ml\"", 1));
        assert!(restore_native_area_type_tokens(source, &BTreeMap::from([(1, "ml".into())])).is_err());
        assert!(restore_native_area_type_tokens(source, &BTreeMap::from([(2, "ml".into())])).is_err());
        assert!(restore_native_area_type_tokens(source, &BTreeMap::from([(0, "bad\nvalue".into())])).is_err());
        let escaped = restore_native_area_type_tokens(source, &BTreeMap::from([(0, "custom & special".into())])).unwrap();
        assert!(String::from_utf8(escaped).unwrap().contains("custom &amp; special"));
    }

    #[test]
    fn extension_attributes_survive_core_edits_without_reviving_removed_areas() {
        let source = br#"<areas revision="custom"><area id="0" name="A &amp; B" custom="keep" tax="3"/><area id="1" name="removed"/></areas>"#;
        let generated = br#"<areas><area id="0" tax="8"/><area id="2" tax="0"/></areas>"#;
        let result = String::from_utf8(preserve(source, generated).unwrap()).unwrap();
        assert!(result.contains("revision=\"custom\""));
        assert!(result.contains("name=\"A &amp; B\""));
        assert!(result.contains("custom=\"keep\""));
        assert!(result.contains("tax=\"8\""));
        assert!(!result.contains("removed"));
        assert_eq!(core_projection(&result).unwrap(), std::str::from_utf8(generated).unwrap());
    }

    #[test]
    fn duplicate_attributes_are_not_hidden_by_projection() {
        assert!(core_projection(r#"<areas><area id="0" name="a" name="b"/></areas>"#).is_err());
        assert!(core_projection(r#"<areas><area id="0" tax="1" tax="2"/></areas>"#).is_err());
        assert!(core_projection("<areas><unexpected/></areas>").unwrap().contains("unexpected"));
    }
}
