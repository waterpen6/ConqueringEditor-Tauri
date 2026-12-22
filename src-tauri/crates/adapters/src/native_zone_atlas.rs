use domain::CommandError;
use quick_xml::{
    events::{BytesStart, Event},
    Reader, Writer,
};

pub fn remap_native_zone_atlas(
    bytes: &[u8],
    source_texture: &str,
    target_texture: &str,
) -> Result<Vec<u8>, CommandError> {
    let source = std::str::from_utf8(bytes).map_err(|_| invalid("地块图集 XML 不是 UTF-8"))?;
    let mut reader = Reader::from_str(source.strip_prefix('\u{feff}').unwrap_or(source));
    let mut writer = Writer::new(Vec::with_capacity(bytes.len()));
    let mut texture_seen = false;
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
                let mut rewritten = start.to_owned();
                if start.name().as_ref() == b"Texture" {
                    if texture_seen {
                        return Err(invalid("地块图集重复声明 Texture"));
                    }
                    texture_seen = true;
                    rewritten = BytesStart::new("Texture");
                    let mut name_seen = false;
                    for attribute in start.attributes() {
                        let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                        if attribute.key.as_ref() == b"name" {
                            let value = attribute
                                .decoded_and_normalized_value(
                                    quick_xml::XmlVersion::Implicit1_0,
                                    reader.decoder(),
                                )
                                .map_err(|error| invalid(error.to_string()))?;
                            if value != source_texture {
                                return Err(invalid("地块图集未引用配对纹理"));
                            }
                            rewritten.push_attribute(("name", target_texture));
                            name_seen = true;
                        } else {
                            rewritten.push_attribute(attribute.to_owned());
                        }
                    }
                    if !name_seen {
                        return Err(invalid("地块图集 Texture 缺少 name 属性"));
                    }
                }
                if empty {
                    Event::Empty(rewritten)
                } else {
                    Event::Start(rewritten)
                }
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(invalid("地块图集包含不允许的 XML 实体"))
            }
            Event::Eof => break,
            event => event.into_owned(),
        };
        writer
            .write_event(event)
            .map_err(|error| invalid(error.to_string()))?;
    }
    if !texture_seen {
        return Err(invalid("地块图集缺少 Texture 声明"));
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
    fn only_texture_reference_is_remapped() {
        let xml = br#"<!-- m1_zone1_1.webp --><Texture name="m1_zone1_1.webp"/><Images><Image name="m1_zone1_1.webp"/></Images>"#;
        let result = String::from_utf8(
            remap_native_zone_atlas(xml, "m1_zone1_1.webp", "m2_zone1_1.webp").unwrap(),
        )
        .unwrap();
        assert!(result.contains("<Texture name=\"m2_zone1_1.webp\"/>"));
        assert!(result.contains("<Image name=\"m1_zone1_1.webp\"/>"));
        assert!(result.contains("<!-- m1_zone1_1.webp -->"));
    }

    #[test]
    fn comments_do_not_certify_texture_references() {
        let xml = br#"<!-- m1_zone1_1.webp --><Texture name="unrelated.webp"/><Images/>"#;
        assert!(remap_native_zone_atlas(xml, "m1_zone1_1.webp", "m2_zone1_1.webp").is_err());
    }
}
