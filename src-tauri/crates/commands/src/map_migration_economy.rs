use std::collections::BTreeMap;
use adapters::{MapAreaMigration, distribute_map_income};
use domain::*;
use super::migration_placement::city_priority;

pub(super) fn migrate_map_economy(
    old: &CanonicalMap, new: &mut CanonicalMap, migration: &MapAreaMigration,
    trace: Option<&MapRoundtrip>, report: &mut MapMigrationReport,
) -> Result<bool, CommandError> {
    let mut incoming = BTreeMap::<u32, Vec<u32>>::new();
    let mut tax = BTreeMap::<u32, i64>::new();
    let mut industry = BTreeMap::<u32, i64>::new();
    let mut base_tax = BTreeMap::<u32, i64>::new();
    let mut base_industry = BTreeMap::<u32, i64>::new();
    let mut types = BTreeMap::<u32, CanonicalAreaType>::new();
    for (&source, weights) in &migration.targets {
        let area = &old.areas[&source];
        if weights.is_empty() && (area.tax != 0 || area.industry != 0 || area.area_type != CanonicalAreaType::Normal) {
            return Err(conflict(format!("地块 {source} 已删除但仍有收益或城市类型，需要指定收益承接地块")));
        }
        let baseline = trace.and_then(|value| value.areas.get(&source));
        for (destination, value) in distribute_map_income(area.tax, weights) { *tax.entry(destination).or_default() += i64::from(value); }
        for (destination, value) in distribute_map_income(area.industry, weights) { *industry.entry(destination).or_default() += i64::from(value); }
        for (destination, value) in distribute_map_income(baseline.map_or(area.tax, |v| v.tax), weights) { *base_tax.entry(destination).or_default() += i64::from(value); }
        for (destination, value) in distribute_map_income(baseline.map_or(area.industry, |v| v.industry), weights) { *base_industry.entry(destination).or_default() += i64::from(value); }
        for &target in weights.keys() { incoming.entry(target).or_default().push(source); }
        if area.area_type != CanonicalAreaType::Normal {
            let target = adapters::migration_area_at(new, adapters::migration_transform_point(area.anchors.construction, migration.transform))
                .filter(|target| weights.contains_key(target)).or_else(|| migration.primary.get(&source).copied());
            if let Some(target) = target {
                if trace.and_then(|value| value.edits.as_ref()).and_then(|edits| edits.get(&target))
                    .is_some_and(|fields| fields.contains(&MapEconomyField::Type)) { continue; }
                if let Some(previous) = types.get(&target).copied() {
                    let chosen = if city_priority(area.area_type) > city_priority(previous) { area.area_type } else { previous };
                    types.insert(target, chosen);
                    report.record("地图城市类型", vec![source], vec![target], format!(
                        "{} 与 {} 合并，自动保留 {}；附加收益按所选类型计算，原配置保留于备份",
                        previous.as_native_str(), area.area_type.as_native_str(), chosen.as_native_str()));
                } else {
                    types.insert(target, area.area_type);
                }
            }
        }
    }
    let mut changed = false;
    for (&target, sources) in &incoming {
        let area = new.areas.get_mut(&target).ok_or_else(|| conflict("收益迁移目标不存在"))?;
        let original = (area.tax, area.industry, area.area_type);
        for (kind, value, calculated, baseline) in [
            ("金钱", &mut area.tax, tax[&target], base_tax[&target]),
            ("工业", &mut area.industry, industry[&target], base_industry[&target]),
        ] {
            let resembles_source = sources.iter().any(|source| {
                let base = trace.and_then(|v| v.areas.get(source));
                i64::from(if kind == "金钱" { base.map_or(old.areas[source].tax, |v| v.tax) }
                    else { base.map_or(old.areas[source].industry, |v| v.industry) }) == i64::from(*value)
            });
            let field = if kind == "金钱" { MapEconomyField::Tax } else { MapEconomyField::Industry };
            let incoming_changed = trace.and_then(|value| value.edits.as_ref()).map_or_else(
                || trace.is_some() && i64::from(*value) != baseline && !resembles_source,
                |edits| edits.get(&target).is_some_and(|fields| fields.contains(&field)));
            if incoming_changed && trace.is_some() && calculated != baseline && i64::from(*value) != calculated {
                return Err(conflict(format!("地块 {target} 的{kind}收益在两个编辑器中都发生修改：当前迁移值 {calculated}，导回值 {}", *value)));
            }
            let mut desired = if incoming_changed { i64::from(*value) } else { calculated };
            if !(-9999..=9999).contains(&desired) || (kind == "工业" && desired < 0 && calculated >= 0) {
                let limited = desired.clamp(if kind == "工业" && calculated >= 0 { 0 } else { -9999 }, 9999);
                report.record("地图收益", sources.clone(), vec![target], format!("合并后的{kind}收益 {desired} 超出格式范围，自动设置为 {limited}，原值保留于迁移记录和备份"));
                desired = limited;
            }
            *value = desired as i32;
        }
        let desired_type = types.get(&target).copied().unwrap_or(CanonicalAreaType::Normal);
        let resembles_source = sources.iter().any(|source| {
            trace.and_then(|v| v.areas.get(source)).map_or(old.areas[source].area_type, |v| v.area_type) == area.area_type
        });
        let type_edited = trace.and_then(|value| value.edits.as_ref()).map(|edits|
            edits.get(&target).is_some_and(|fields| fields.contains(&MapEconomyField::Type)));
        if trace.is_none() || type_edited == Some(false) || (type_edited.is_none() && resembles_source) { area.area_type = desired_type; }
        let value_changed = original != (area.tax, area.industry, area.area_type);
        if value_changed {
            changed = true;
        }
        if value_changed || sources.len() > 1 || sources.iter().any(|source| *source != target || migration.targets[source].len() > 1) {
            report.record("地图收益", sources.clone(), vec![target], format!(
                "自动继承：金钱 {}、工业 {}；导回配置：金钱 {}、工业 {}；最终：金钱 {}、工业 {}；地块类型 {} → {}",
                tax[&target], industry[&target], original.0, original.1, area.tax, area.industry,
                original.2.as_native_str(), area.area_type.as_native_str()));
        }
    }
    Ok(changed)
}

fn conflict(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_MIGRATION_CONFLICT", message, false)
}
