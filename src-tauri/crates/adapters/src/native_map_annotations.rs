use domain::{CommandError, MAX_NATIVE_MAP_ID};
use quick_xml::{
    events::{BytesStart, Event},
    Reader, Writer,
};

pub fn remap_native_map_annotations(
    bytes: &[u8],
    source_map_id: u32,
    target_map_id: u32,
) -> Result<Vec<u8>, CommandError> {
    if bytes.len() as u64 > crate::native_package::MAX_ENTRY_BYTES
        || source_map_id > MAX_NATIVE_MAP_ID
        || target_map_id > MAX_NATIVE_MAP_ID
    {
        return Err(invalid("地图标注清单过大或地图编号无效"));
    }
    let source =
        std::str::from_utf8(bytes).map_err(|_| invalid("地图标注清单必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_str(source.strip_prefix('\u{feff}').unwrap_or(source));
    let mut writer = Writer::new(Vec::with_capacity(bytes.len()));
    let source_prefix = format!("mapicon-m{source_map_id}-");
    let target_prefix = format!("mapicon-m{target_map_id}-");
    let mut root_seen = false;
    let mut depth = 0usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| invalid(error.to_string()))?;
        let event = match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(&event, Event::Empty(_));
                let start = match event {
                    Event::Start(start) | Event::Empty(start) => start,
                    _ => unreachable!(),
                };
                if depth == 0 {
                    if root_seen || start.name().as_ref() != b"mapAnnotations" {
                        return Err(invalid("地图标注清单必须只有一个 mapAnnotations 根节点"));
                    }
                    root_seen = true;
                }
                let mut rewritten = start.to_owned();
                if depth == 1 && start.name().as_ref() == b"asset" {
                    let name = std::str::from_utf8(start.name().as_ref())
                        .map_err(|error| invalid(error.to_string()))?
                        .to_owned();
                    rewritten = BytesStart::new(name);
                    let mut file_seen = false;
                    for attribute in start.attributes() {
                        let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                        let key = std::str::from_utf8(attribute.key.as_ref())
                            .map_err(|error| invalid(error.to_string()))?;
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|error| invalid(error.to_string()))?;
                        if key == "file" {
                            let suffix = value
                                .strip_prefix(&source_prefix)
                                .filter(|suffix| {
                                    !suffix.is_empty() && !suffix.contains(['/', '\\'])
                                })
                                .ok_or_else(|| invalid("地图标注图标引用不属于来源地图"))?;
                            rewritten
                                .push_attribute((key, format!("{target_prefix}{suffix}").as_str()));
                            file_seen = true;
                        } else {
                            rewritten.push_attribute((key, value.as_ref()));
                        }
                    }
                    if !file_seen {
                        return Err(invalid("地图标注资源缺少 file 属性"));
                    }
                }
                if empty {
                    Event::Empty(rewritten)
                } else {
                    depth += 1;
                    Event::Start(rewritten)
                }
            }
            Event::End(end) => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("地图标注清单层级无效"))?;
                Event::End(end.into_owned())
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("地图标注清单包含不允许的 XML 实体"))
            }
            Event::Eof => break,
            event => event.into_owned(),
        };
        writer
            .write_event(event)
            .map_err(|error| invalid(error.to_string()))?;
    }
    if !root_seen || depth != 0 {
        return Err(invalid("地图标注清单根节点缺失或未闭合"));
    }
    Ok(writer.into_inner())
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE", message, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_imports_get_independent_icon_references() {
        let source = br#"<mapAnnotations version="1"><asset id="marker" file="mapicon-m1-editor-map-marker.png"/><annotation assetId="marker"/></mapAnnotations>"#;
        for target in [2, 3] {
            let output =
                String::from_utf8(remap_native_map_annotations(source, 1, target).unwrap())
                    .unwrap();
            assert!(output.contains(&format!("file=\"mapicon-m{target}-editor-map-marker.png\"")));
            assert!(!output.contains("mapicon-m1-"));
            assert!(output.contains("assetId=\"marker\""));
        }
    }

    #[test]
    fn rewrites_only_file_attributes_and_preserves_expanded_elements() {
        let source = br#"<mapAnnotations version="1"><asset id="mapicon-m1-label" file="mapicon-m1-a&amp;b.png"></asset></mapAnnotations>"#;
        let output =
            String::from_utf8(remap_native_map_annotations(source, 1, 2).unwrap()).unwrap();
        assert!(output.contains("id=\"mapicon-m1-label\""));
        assert!(output.contains("file=\"mapicon-m2-a&amp;b.png\""));
        assert!(output.contains("</asset>"));
    }

    #[test]
    fn rejects_foreign_map_references() {
        let source = br#"<mapAnnotations><asset file="mapicon-m10-marker.png"/></mapAnnotations>"#;
        assert!(remap_native_map_annotations(source, 1, 2).is_err());
    }
}
