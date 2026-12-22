use super::*;
use adapters::MapAreaMigration;

pub(super) fn migrate_events(
    binding: &CanonicalEventScenario,
    migration: &MapAreaMigration,
    report: &mut domain::MapMigrationReport,
) -> Result<CanonicalEventScenario, CommandError> {
    if let Some((id, detail)) = first_event_area_conflict(binding, migration.report.old_area_count) {
        return Err(CommandError::new("MAP_MIGRATION_CONFLICT", format!("事件 {id}：{detail}"), false));
    }
    let mut result = binding.clone();
    for event in &mut result.events {
        let id = event.id().to_owned();
        remap_fields(&mut event.trigger_attributes, migration, report, &id, false)?;
        for condition in &mut event.conditions {
            remap_fields(&mut condition.attributes, migration, report, &id, false)?;
        }
        for action in event.actions.iter_mut().chain(event.choices.iter_mut().flat_map(|choice| &mut choice.actions)) {
            let expand = matches!(action.attributes.get("type").map(String::as_str),
                Some("transferArea" | "areaMovementLock" | "areaProperty" | "randomSpawnArmy"));
            remap_fields(&mut action.attributes, migration, report, &id, expand)?;
        }
    }
    if let Some((id, detail)) = first_event_area_conflict(&result, migration.report.new_area_count) {
        return Err(CommandError::new("MAP_MIGRATION_CONFLICT", format!("迁移后事件 {id}：{detail}"), false));
    }
    Ok(result)
}

fn remap_fields(
    attributes: &mut BTreeMap<String, String>, migration: &MapAreaMigration,
    report: &mut domain::MapMigrationReport, event: &str, expand: bool,
) -> Result<(), CommandError> {
    for key in ["area", "areas", "targetArea", "originArea", "countryArea"] {
        let Some(value) = attributes.get(key).cloned().filter(|value| !value.trim().is_empty()) else { continue; };
        let mut before = Vec::new();
        let mut after = Vec::new();
        for token in value.split(|c: char| c == ',' || c == ';' || c.is_ascii_whitespace()).filter(|s| !s.is_empty()) {
            if token == "-1" { after.push(token.to_owned()); continue; }
            let source = token.parse::<u32>().map_err(|_| CommandError::new("MAP_MIGRATION_CONFLICT", format!("事件 {event} 的 {key} 含无法迁移的地块表达式 {token}"), false))?;
            before.push(source);
            if expand && key == "areas" {
                let targets = migration.targets.get(&source).filter(|values| !values.is_empty())
                    .ok_or_else(|| missing(event, source))?;
                after.extend(targets.keys().map(u32::to_string));
            } else {
                after.push(migration.primary.get(&source).ok_or_else(|| missing(event, source))?.to_string());
            }
        }
        
        if expand { let mut seen = BTreeSet::new(); after.retain(|id| seen.insert(id.clone())); }
        let next = after.join(",");
        if next != value {
            report.updated_references += 1;
            report.record(format!("事件 {event}"), before, after.iter().filter_map(|id| id.parse().ok()).collect(), format!("{key}：{value} → {next}"));
            attributes.insert(key.into(), next);
        }
    }
    Ok(())
}

fn missing(event: &str, source: u32) -> CommandError {
    CommandError::new("MAP_MIGRATION_CONFLICT", format!("事件 {event} 引用已删除且无后继的地块 {source}，原事件已保留"), false)
}
