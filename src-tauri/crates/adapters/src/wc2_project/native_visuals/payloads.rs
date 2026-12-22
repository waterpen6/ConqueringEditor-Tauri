use super::*;
use image::ImageDecoder;
use quick_xml::{events::Event, Reader};
use std::io::Cursor;

pub(in crate::wc2_project) fn validate_native_visual_payloads(
    project: &Value,
    mut read: impl FnMut(&str) -> Result<Vec<u8>, CommandError>,
) -> Result<(), CommandError> {
    let maps = project.get("maps").and_then(Value::as_array)
        .ok_or_else(|| invalid_schema("project.json maps 必须是数组"))?;
    
    for map in maps {
        let Some(value) = map.get("nativeVisuals") else { continue };
        let map_id = required_u32(map.get("mapId"), "mapId")?;
        let original = crate::native_visual_source::recovery_source(value)?;
        for value in std::iter::once(value).chain(original) {
        let source: ArchivedNativeVisualSource = serde_json::from_value(value.clone())
            .map_err(|error| invalid_schema(format!("原生视觉源元数据无效：{error}")))?;
        let prefix = format!("maps/{map_id}/");
        let marks_path = format!("{prefix}{}", source.area_ids_file);
        let marks = read(&marks_path)?;
        
        let expected = u64::from(source.width / u32::from(source.grid_size))
            * u64::from(source.height / u32::from(source.grid_size)) * 2;
        if marks.len() as u64 != expected
            || marks.chunks_exact(2).any(|cell| i16::from_le_bytes([cell[0], cell[1]]) < -1)
        {
            return Err(invalid_archive(format!(
                "原生视觉源栅格 {marks_path} 长度或取值无效，来源尺寸要求 {expected} 字节"
            )));
        }
        let names = source.files.iter().map(|file| file.name.as_str()).collect::<BTreeSet<_>>();
        for file in &source.files {
            let path = format!("{prefix}{}", file.file);
            let bytes = read(&path)?;
            if file.name.ends_with(".webp") {
                validate_source_webp(&path, &bytes, file.name.starts_with(&format!("map{}_", source.map_id)), crate::background_texture::density(&file.name))?;
            } else {
                validate_source_xml(&file.name, &bytes, &names)?;
            }
        }
        }
    }
    Ok(())
}

fn validate_source_webp(path: &str, bytes: &[u8], background: bool, density: u32) -> Result<(), CommandError> {
    validate_image_signature(path, "image/webp", bytes)?;
    
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    if u64::from(declared) + 8 != bytes.len() as u64 {
        return Err(invalid_archive(format!("原生视觉源 WebP {path} 容器长度无效")));
    }
    let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))
        .map_err(|error| invalid_archive(format!("原生视觉源 WebP {path} 无效：{error}")))?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > 8192 || height > 8192
        || (background && (width != 512 * density || height != 512 * density))
    {
        return Err(invalid_archive(format!("原生视觉源 WebP {path} 尺寸无效")));
    }
    
    
    let mut pixels = vec![0; decoder.total_bytes() as usize];
    decoder.read_image(&mut pixels)
        .map_err(|error| invalid_archive(format!("原生视觉源 WebP {path} 像素无法解码：{error}")))
}

fn validate_source_xml(name: &str, bytes: &[u8], names: &BTreeSet<&str>) -> Result<(), CommandError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|error| invalid_archive(format!("原生视觉源 XML {name} 不是 UTF-8：{error}")))?;
    let mut reader = Reader::from_str(source);
    let mut texture = false;
    let mut depth = 0usize;
    loop {
        let event = reader.read_event()
            .map_err(|error| invalid_archive(format!("原生视觉源 XML {name} 无效：{error}")))?;
        match &event {
            Event::DocType(_) => return Err(invalid_archive("原生视觉源 XML 不允许文档类型声明")),
            Event::Start(_) => depth += 1,
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or_else(|| invalid_archive("原生视觉源 XML 结束标签无效"))?;
            }
            Event::Eof => {
                if depth != 0 {
                    return Err(invalid_archive(format!("原生视觉源 XML {name} 标签未闭合")));
                }
                break;
            }
            _ => {}
        }
        if let Event::Empty(node) | Event::Start(node) = event {
            if node.name().as_ref() != b"Texture" { continue; }
            if texture {
                return Err(invalid_archive(format!("原生视觉源 XML {name} 重复声明纹理")));
            }
            texture = true;
            let mut texture_name = None;
            
            for attribute in node.attributes().with_checks(false) {
                let attribute = attribute
                    .map_err(|error| invalid_archive(format!("原生视觉源 XML {name} 属性无效：{error}")))?;
                if attribute.key.as_ref() == b"name" && texture_name.replace(attribute).is_some() {
                    return Err(invalid_archive(format!("原生视觉源 XML {name} 重复 name 属性")));
                }
            }
            let attribute = texture_name
                .ok_or_else(|| invalid_archive(format!("原生视觉源 XML {name} 缺少纹理名称")))?;
            let value = attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .map_err(|error| invalid_archive(format!("原生视觉源 XML {name} 纹理引用无效：{error}")))?;
            let expected = name.strip_suffix(".xml").map(|stem| format!("{stem}.webp"));
            if expected.as_deref() != Some(value.as_ref()) || !names.contains(value.as_ref()) {
                return Err(invalid_archive(format!("原生视觉源 XML {name} 纹理引用与来源文件清单不一致")));
            }
        }
    }
    if name.contains("_zone") && !texture {
        return Err(invalid_archive(format!("原生视觉源 XML {name} 缺少纹理声明")));
    }
    Ok(())
}
