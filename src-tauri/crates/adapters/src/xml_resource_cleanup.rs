use std::collections::BTreeSet;
use domain::CommandError;
use quick_xml::{events::Event, Reader};



pub fn remove_xml_resource_entries(
    source: &[u8], root_name: &str, child_name: &str, attribute: &str,
    values: &BTreeSet<String>,
) -> Result<Vec<u8>, CommandError> {
    let invalid = |message: String| CommandError::new("RESOURCE_CLEANUP_XML_INVALID", message, false);
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::new();
    let mut root_seen = false;
    let mut removal_start = None;
    let mut ranges = Vec::new();
    loop {
        let begin = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        let end = reader.buffer_position() as usize;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let start = match event { Event::Start(start) | Event::Empty(start) => start, _ => unreachable!() };
                let name = start.name().as_ref().to_vec();
                if stack.is_empty() {
                    if root_seen || name != root_name.as_bytes() { return Err(invalid("资源 XML 根节点不一致".into())); }
                    root_seen = true;
                }
                if stack.len() >= 64 { return Err(invalid("资源 XML 嵌套过深".into())); }
                if stack.len() == 1 && name == child_name.as_bytes() {
                    for item in start.attributes().with_checks(true) {
                        let item = item.map_err(|error| invalid(error.to_string()))?;
                        if item.key.as_ref() == attribute.as_bytes() {
                            let value = item.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                                .map_err(|error| invalid(error.to_string()))?;
                            if values.contains(value.as_ref()) {
                                if empty { ranges.push(begin..end); } else { removal_start = Some(begin); }
                            }
                        }
                    }
                }
                if !empty { stack.push(name); }
            }
            Event::End(end_tag) => {
                if stack.pop().as_deref() != Some(end_tag.name().as_ref()) {
                    return Err(invalid("资源 XML 结束节点不一致".into()));
                }
                if stack.len() == 1 {
                    if let Some(begin) = removal_start.take() { ranges.push(begin..end); }
                }
            }
            Event::DocType(_) => return Err(invalid("资源 XML 禁止 DTD".into())),
            Event::Eof => break,
            _ => {}
        }
    }
    if !root_seen || !stack.is_empty() { return Err(invalid("资源 XML 结构不完整".into())); }
    let mut bytes = source.to_vec();
    for range in ranges.into_iter().rev() { bytes.drain(range); }
    Ok(bytes)
}
