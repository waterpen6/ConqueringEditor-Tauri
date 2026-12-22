use super::*;
use crate::MapAreaMigration;

pub fn encode_legacy_reference_migration(
    root: &Path, file_name: &str, migration: &MapAreaMigration, report: &mut domain::MapMigrationReport,
) -> Result<Vec<ScenarioXmlStateFile>, CommandError> {
    let tutorial = is_legacy_tutorial_script_file_name(file_name);
    let legacy = if tutorial { inspect_legacy_tutorial_script_xml(&root.join(file_name))?; None }
        else { Some(inspect_legacy_map_scenario_xml(&root.join(file_name))?) };
    let source = fs::read(root.join(file_name)).map_err(|error| invalid(error.to_string()))?;
    let mut reader = Reader::from_reader(source.as_slice());
    reader.config_mut().trim_text(false);
    let mut edits = Vec::new();
    let mut destinations = BTreeSet::new();
    loop {
        let begin = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| invalid(error.to_string()))?;
        let end = reader.buffer_position() as usize;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let element = match event { Event::Start(value) | Event::Empty(value) => value, _ => unreachable!() };
                let values = attributes(&reader, &element)?;
                let matched = if tutorial { matches!(element.name().as_ref(), b"cmd" | b"cdm")
                    && matches!(values.get("name").map(String::as_str), Some("moveto area" | "sel area")) }
                    else { element.name().as_ref() == b"area" };
                if !matched { continue; }
                let old = values.get("id").and_then(|id| id.parse::<u32>().ok()).ok_or_else(|| invalid("旧式地块引用 ID 无效"))?;
                let target = migration.primary.get(&old).ok_or_else(|| invalid(format!("{file_name} 引用了无后继地块 {old}")))?;
                if !tutorial && !destinations.insert(*target) {
                    let record_end = if empty { end } else {
                        reader.read_to_end(element.name()).map_err(|error| invalid(error.to_string()))?;
                        reader.buffer_position() as usize
                    };
                    report.preserve(file_name, old, "旧式地块记录", "", &String::from_utf8_lossy(&source[begin..record_end]).into_owned(),
                        &format!("多条旧式配置合并到地块 {target}，按来源文档顺序保留首项"))?;
                    edits.push((begin..record_end, Vec::new()));
                    continue;
                }
                if !tutorial && migration.targets[&old].len() > 1 {
                    report.record(file_name, vec![old], vec![*target], "旧式地块拆分，紧凑驻军记录仅迁往主要后继地块，不复制部队");
                }
                if old == *target { continue; }
                let mut next = element.to_owned();
                next.clear_attributes();
                for attribute in element.attributes().with_checks(true) {
                    let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                    if attribute.key.as_ref() != b"id" { next.push_attribute(attribute); }
                }
                next.push_attribute(("id", target.to_string().as_str()));
                let mut writer = Writer::new(Vec::new());
                writer.write_event(if empty { Event::Empty(next) } else { Event::Start(next) }).map_err(|error| invalid(error.to_string()))?;
                edits.push((begin..end, writer.into_inner()));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut bytes = source;
    for (range, replacement) in edits.into_iter().rev() { bytes.splice(range, replacement); }
    if !tutorial {
        let (_, _, references) = parse_legacy_map_scenario_references(&bytes)?;
        if references.iter().any(|id| *id >= migration.report.new_area_count) { return Err(invalid("旧式地图引用迁移回读越界")); }
    }
    let mut files = Vec::new();
    if let Some(state) = legacy.as_ref().and_then(|value| value.area_enable_state.as_ref()) {
        if state.area_count != migration.report.old_area_count { return Err(invalid("旧式剧本启用表与原地图不一致")); }
        let mut values = vec![None; migration.report.new_area_count as usize];
        for (source, targets) in &migration.targets {
            let enabled = state.enabled_areas[*source as usize];
            for target in targets.keys() {
                values[*target as usize] = Some(values[*target as usize].unwrap_or(false) || enabled);
            }
        }
        let hash = sha256_hex(format!("{file_name}:{}", migration.report.map_id).as_bytes());
        let name = format!("map-m-{}.bin", &hash[..16]);
        if legacy.as_ref().and_then(|value| value.areas_enable.as_deref()) != Some(name.as_str()) && root.join(&name).exists() {
            return Err(invalid("旧式剧本迁移启用表文件名已被占用"));
        }
        bytes = rewrite_scenario_root_attributes(&bytes, &[RootAttributeReplacement {
            name: "areasenable", value: &name, insert_if_missing: true, remove: false,
        }], "旧式剧本迁移启用表")?;
        let mut enabled = (values.len() as i32).to_le_bytes().to_vec();
        enabled.extend(values.into_iter().map(|value| u8::from(value.unwrap_or(false))));
        files.push(ScenarioXmlStateFile { relative_path: name, bytes: enabled });
    }
    files.push(ScenarioXmlStateFile { relative_path: file_name.into(), bytes });
    Ok(files)
}
