use std::collections::{BTreeMap, BTreeSet};
use domain::{CommandError, MapMigrationChange};
use quick_xml::{Reader, Writer, events::{Event, BytesStart}};

pub fn migrate_battlelist_map_targets(
    source: &[u8], bindings: &BTreeMap<String, u32>, migrations: &BTreeMap<u32, crate::MapAreaMigration>,
) -> Result<(Vec<u8>, BTreeMap<u32, Vec<MapMigrationChange>>), CommandError> {
    if source.len() > 16 * 1024 * 1024 { return Err(invalid("战役清单超过可迁移大小")); }
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);
    let mut edits = Vec::new();
    let mut changes = BTreeMap::<u32, Vec<MapMigrationChange>>::new();
    let mut depth = 0usize;
    let mut seen = BTreeSet::new();
    let mut root_seen = false;
    loop {
        let begin = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        let end = reader.buffer_position() as usize;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let element = match event { Event::Start(value) | Event::Empty(value) => value, _ => unreachable!() };
                if depth == 0 {
                    if root_seen || element.name().as_ref() != b"battlelist" { return Err(invalid("战役清单根节点无效")); }
                    root_seen = true;
                }
                if depth == 1 && element.name().as_ref() == b"battle" {
                    let values = element.attributes().with_checks(true).map(|attribute| {
                        let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                        let name = String::from_utf8(attribute.key.as_ref().to_vec()).map_err(|error| invalid(error.to_string()))?;
                        let value = attribute.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                            .map_err(|error| invalid(error.to_string()))?.into_owned();
                        Ok((name, value))
                    }).collect::<Result<BTreeMap<_, _>, CommandError>>()?;
                    if let Some((name, map_id)) = values.get("name").and_then(|name| bindings.get(name).map(|map_id| (name, map_id))) {
                        let mapping = &migrations.get(map_id).ok_or_else(|| invalid("胜利条件缺少地块迁移关系"))?.primary;
                        if !seen.insert(name.clone()) { return Err(invalid(format!("战役 {name} 重复，无法唯一迁移胜利条件"))); }
                        let mut targets = BTreeMap::new();
                        for (kind, target) in [("victorycondition", "victorytarget"), ("greatvictorycondition", "greatvictorytarget")] {
                            if values.get(kind).map(String::as_str) != Some("occupyArea") { continue; }
                            let source_id = values.get(target).and_then(|value| value.parse::<u32>().ok())
                                .ok_or_else(|| invalid(format!("战役 {name} 的 {target} 地块编号无效")))?;
                            let target_id = *mapping.get(&source_id).ok_or_else(|| invalid(format!("战役 {name} 的胜利目标地块 {source_id} 已删除且没有后继")))?;
                            if target_id != source_id {
                                targets.insert(target, target_id.to_string());
                                changes.entry(*map_id).or_default().push(MapMigrationChange {
                                    scope: format!("战役 {name} 胜利条件"), source_area_ids: vec![source_id], target_area_ids: vec![target_id],
                                    detail: format!("{target}：{source_id} → {target_id}"),
                                });
                            }
                        }
                        if !targets.is_empty() {
                            let mut next = BytesStart::new("battle");
                            for attribute in element.attributes().with_checks(true) {
                                let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                                if !targets.keys().any(|name| name.as_bytes() == attribute.key.as_ref()) { next.push_attribute(attribute); }
                            }
                            for (name, value) in targets { next.push_attribute((name, value.as_str())); }
                            let mut writer = Writer::new(Vec::new());
                            writer.write_event(if empty { Event::Empty(next) } else { Event::Start(next) }).map_err(|error| invalid(error.to_string()))?;
                            edits.push((begin..end, writer.into_inner()));
                        }
                    }
                }
                if !empty { depth += 1; }
            }
            Event::End(_) => { depth = depth.checked_sub(1).ok_or_else(|| invalid("战役清单标签不平衡"))?; },
            Event::DocType(_) | Event::GeneralRef(_) => return Err(invalid("战役清单含未支持的实体声明")),
            Event::Eof => break,
            _ => {}
        }
    }
    if !root_seen || depth != 0 { return Err(invalid("战役清单不完整")); }
    let mut bytes = source.to_vec();
    for (range, replacement) in edits.into_iter().rev() { bytes.splice(range, replacement); }
    Ok((bytes, changes))
}

fn invalid(message: impl Into<String>) -> CommandError { CommandError::new("MAP_MIGRATION_CONFLICT", message, false) }
