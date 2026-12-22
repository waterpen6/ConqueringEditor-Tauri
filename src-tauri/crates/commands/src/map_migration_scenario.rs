use std::collections::{BTreeMap, BTreeSet};
use adapters::{MapAreaMigration, distribute_map_income, migration_area_at, migration_transform_point};
use domain::*;
use super::migration_placement::{claim, destination, city_priority};

fn conflict(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_MIGRATION_CONFLICT", message, false)
}

fn empty_area(id: u32, country_id: String) -> CanonicalScenarioArea {
    CanonicalScenarioArea { id, country_id,
        construction: CanonicalConstruction { kind: CanonicalConstructionKind::None, level: 0 },
        installation: CanonicalInstallation::None, armies: Vec::new() }
}

pub(super) struct ScenarioMigration {
    pub scenario: CanonicalScenario,
    pub enabled: Vec<bool>,
    pub building_targets: BTreeMap<u32, u32>,
}

pub(super) fn migrate_scenario(
    scenario: &CanonicalScenario,
    source_enabled: Option<&ScenarioAreaEnableState>,
    old: &CanonicalMap,
    new: &CanonicalMap,
    migration: &MapAreaMigration,
    _type_edits: &BTreeSet<u32>,
    rules: &[ConstructionRule],
    report: &mut MapMigrationReport,
) -> Result<ScenarioMigration, CommandError> {
    let scope = &scenario.file_name;
    let mut next = scenario.clone();
    next.stable_army_ids = true;
    if next.world_wrap && new.wrap_x == Some(false) {
        next.world_wrap = false;
        next.rule_inheritance.world_wrap = false;
        report.record(scope, Vec::new(), Vec::new(), "新地图没有水平循环，已关闭本剧本的循环规则并保留其它规则");
    }
    next.areas.clear();
    next.tax_rules.overrides.clear();
    let mut enabled = vec![false; new.area_count() as usize];
    let mut owners = BTreeMap::<u32, BTreeMap<String, (u64, u64)>>::new();
    let mut sources = BTreeMap::<u32, Vec<u32>>::new();
    let active = |source| source_enabled.map_or(true, |state| state.is_enabled(source).unwrap_or(false));
    for (&source, weights) in &migration.targets {
        let area = scenario.areas.get(&source);
        let owner = area.map_or("", |value| value.country_id.as_str());
        for (&target, &weight) in weights {
            let score = owners.entry(target).or_default().entry(owner.into()).or_default();
            score.0 += if active(source) { weight } else { 0 };
            score.1 += weight;
            enabled[target as usize] |= active(source);
            sources.entry(target).or_default().push(source);
        }
    }
    for (&target, choices) in &owners {
        let owner = choices.iter().max_by(|(a, sa), (b, sb)| sa.cmp(sb)
            .then((!a.is_empty()).cmp(&!b.is_empty())).then_with(|| b.cmp(a))).unwrap().0;
        let source_ids = &sources[&target];
        if source_ids.iter().any(|id| scenario.areas.contains_key(id)) {
            next.areas.insert(target, empty_area(target, owner.clone()));
        }
        if choices.len() > 1 || source_ids.iter().any(|id| active(*id) != enabled[target as usize]) {
            report.record(scope, source_ids.clone(), vec![target], format!(
                "合并归属按启用来源重叠面积、总重叠面积、国家编号排序确定为 {owner}；任一来源启用即启用，结果 {}；其它国家对象优先迁至同国区域", enabled[target as usize]));
        }
    }
    let mut building_targets = BTreeMap::new();
    let mut objects = scenario.areas.iter().collect::<Vec<_>>();
    objects.sort_by_key(|(id, area)| (std::cmp::Reverse(area.construction.level), **id));
    let mut pending_objects = Vec::new();
    for (&source, area) in objects {
        let old_area = old.areas.get(&source).ok_or_else(|| conflict(format!("{scope} 引用不存在的旧地块 {source}")))?;
        for construction in [true, false] {
            if if construction { area.construction.kind == CanonicalConstructionKind::None } else { area.installation == CanonicalInstallation::None } { continue; }
            let point = if construction { old_area.anchors.construction } else { old_area.anchors.installation };
            let target = object_target(point, source, new, migration)?;
            let fits = new.areas[&target].terrain != CanonicalTerrain::Sea && next.areas.get(&target).is_some_and(|value|
                value.country_id == area.country_id && if construction { value.construction.kind == CanonicalConstructionKind::None } else { value.installation == CanonicalInstallation::None });
            if fits {
                let value = claim(&mut next, &mut enabled, target, &area.country_id, active(source));
                if construction { value.construction = area.construction; building_targets.insert(source, target); }
                else { value.installation = area.installation; }
            } else { pending_objects.push((source, target, construction)); }
        }
    }
    for (source, start, construction) in pending_objects {
        let area = &scenario.areas[&source];
        let target = destination(new, start, &next, &enabled, &area.country_id, |id|
            new.areas[&id].terrain != CanonicalTerrain::Sea && next.areas.get(&id).is_none_or(|value|
                if construction { value.construction.kind == CanonicalConstructionKind::None } else { value.installation == CanonicalInstallation::None }));
        if let Some(target) = target {
            let value = claim(&mut next, &mut enabled, target, &area.country_id, active(source));
            if construction { value.construction = area.construction; building_targets.insert(source, target); }
            else { value.installation = area.installation; }
            report.record(scope, vec![source], vec![target], "建筑／设施原位置不再合法或被占用，已安置到同国或空白区域的最近合法位置");
        } else if construction {
            report.preserve(scope, source, "建筑", &area.country_id, &area.construction, "新地图没有可用的合法建筑槽")?;
        } else {
            report.preserve(scope, source, "设施", &area.country_id, &area.installation, "新地图没有可用的合法设施槽")?;
        }
    }
    
    let mut overflow = Vec::new();
    let mut identities = BTreeSet::new();
    let mut preserved_armies = BTreeSet::new();
    for (&source, area) in &scenario.areas {
        for army in &area.armies {
            if !identities.insert(army.instance_id.clone()) { return Err(conflict(format!("{scope} 驻军身份重复：{}", army.instance_id))); }
            let target = migration.primary.get(&source).copied().ok_or_else(|| conflict(format!("{scope} 驻军 {} 没有后继地块", army.instance_id)))?;
            let destination = next.areas.entry(target).or_insert_with(|| empty_area(target, area.country_id.clone()));
            if destination.country_id == area.country_id && new.areas[&target].terrain == old.areas[&source].terrain
                && destination.armies.len() < usize::from(new.areas[&target].unit_capacity) {
                destination.armies.push(army.clone());
                report.record(scope, vec![source], vec![target], format!("驻军 {} 保留兵种、等级、兵力及实例属性", army.instance_id));
            } else { overflow.push((source, target, area.country_id.clone(), army.clone())); }
        }
    }
    for (source, start, owner, army) in overflow {
        let target = destination(new, start, &next, &enabled, &owner, |id|
            new.areas[&id].terrain == old.areas[&source].terrain
                && next.areas.get(&id).map_or(0, |value| value.armies.len()) < usize::from(new.areas[&id].unit_capacity));
        if let Some(target) = target {
            report.record(scope, vec![source], vec![target], format!("归属、海陆或叠兵容量变化，驻军 {} 安置到最近合法区域", army.instance_id));
            claim(&mut next, &mut enabled, target, &owner, active(source)).armies.push(army);
        } else {
            preserved_armies.insert(army.instance_id.clone());
            report.preserve(scope, source, "驻军", &owner, &army, "新地图没有同海陆且容量允许的同国或空白地块")?;
        }
    }
    migrate_tax(scenario, old, new, migration, &mut next, report)?;
    for (&source, &target) in &building_targets {
        let old_bonus = building_income(scenario, old, source, rules);
        let new_bonus = building_income(&next, new, target, rules);
        report.migrated_buildings += 1;
        if old_bonus != new_bonus {
            report.record(scope, vec![source], vec![target], format!("保留建筑等级，按新城市类型重新计算附加收益：金钱 {} → {}，工业 {} → {}", old_bonus.0, new_bonus.0, old_bonus.1, new_bonus.1));
        }
    }
    let before_income = country_income(scenario, old, source_enabled.map(|state| state.enabled_areas.as_slice()), rules);
    let after_income = country_income(&next, new, Some(&enabled), rules);
    for country in before_income.keys().chain(after_income.keys()).collect::<BTreeSet<_>>() {
        let before = before_income.get(country).copied().unwrap_or_default();
        let after = after_income.get(country).copied().unwrap_or_default();
        if before != after {
            report.record(scope, Vec::new(), Vec::new(), format!("国家 {country} 税率与运行加成前回合收入：金钱 {} → {}，工业 {} → {}", before.0, after.0, before.1, after.1));
        }
    }
    let after_ids = next.areas.values().flat_map(|area| area.armies.iter().map(|army| army.instance_id.clone())).collect::<BTreeSet<_>>();
    let after_count: usize = next.areas.values().map(|area| area.armies.len()).sum();
    if identities != after_ids.union(&preserved_armies).cloned().collect() || after_count + preserved_armies.len() != identities.len() {
        return Err(conflict("驻军迁移数量或身份校验失败"));
    }
    report.migrated_armies += after_count;
    report.migrated_scenarios += 1;
    Ok(ScenarioMigration { scenario: next, enabled, building_targets })
}

fn area_type(scenario: &CanonicalScenario, map: &CanonicalMap, id: u32) -> CanonicalAreaType {
    if scenario.tax_rules.mode == CanonicalScenarioTaxMode::Independent {
        scenario.tax_rules.overrides.get(&id).and_then(|value| value.area_type).unwrap_or(map.areas[&id].area_type)
    } else { map.areas[&id].area_type }
}

fn construction_income(rules: &[ConstructionRule], id: &str, level: usize) -> i64 {
    if level == 0 { return 0; }
    rules.iter().find(|rule| rule.id == id).and_then(|rule| rule.levels.get(level - 1))
        .and_then(|level| level.income).map(i64::from).unwrap_or(level as i64 * 5)
}

fn native_income(kind: CanonicalAreaType, rules: &[ConstructionRule]) -> (i64, i64) {
    match kind {
        CanonicalAreaType::Capital => (construction_income(rules, "city", 3), construction_income(rules, "industry", 2)),
        CanonicalAreaType::LargeCity => (construction_income(rules, "city", 2), construction_income(rules, "industry", 1)),
        CanonicalAreaType::NormalCity => (construction_income(rules, "city", 1), 0),
        _ => (0, 0),
    }
}

fn building_income(scenario: &CanonicalScenario, map: &CanonicalMap, id: u32, rules: &[ConstructionRule]) -> (i64, i64) {
    let Some(area) = scenario.areas.get(&id) else { return (0, 0); };
    let base = native_income(area_type(scenario, map, id), rules);
    let level = usize::from(area.construction.level);
    match area.construction.kind {
        CanonicalConstructionKind::City => ((construction_income(rules, "city", level) - base.0).max(0), 0),
        CanonicalConstructionKind::Industry => (0, (construction_income(rules, "industry", level) - base.1).max(0)),
        _ => (0, 0),
    }
}

fn country_income(scenario: &CanonicalScenario, map: &CanonicalMap, enabled: Option<&[bool]>, rules: &[ConstructionRule]) -> BTreeMap<String, (i64, i64)> {
    let mut result = BTreeMap::<String, (i64, i64)>::new();
    for (&id, area) in &scenario.areas {
        if area.country_id.is_empty() || enabled.is_some_and(|values| values.get(id as usize) != Some(&true)) { continue; }
        let Some(base) = map.areas.get(&id) else { continue; };
        let override_value = (scenario.tax_rules.mode == CanonicalScenarioTaxMode::Independent)
            .then(|| scenario.tax_rules.overrides.get(&id)).flatten();
        let native = native_income(area_type(scenario, map, id), rules);
        let building = building_income(scenario, map, id, rules);
        let total = result.entry(area.country_id.clone()).or_default();
        total.0 += i64::from(override_value.and_then(|value| value.tax).unwrap_or(base.tax)) + native.0 + building.0;
        total.1 += i64::from(override_value.and_then(|value| value.industry).unwrap_or(base.industry)) + native.1 + building.1;
    }
    result
}

pub(super) fn object_target(point: CanonicalPoint, source: u32, new: &CanonicalMap, migration: &MapAreaMigration) -> Result<u32, CommandError> {
    migration_area_at(new, migration_transform_point(point, migration.transform))
        .filter(|target| migration.targets[&source].contains_key(target))
        .or_else(|| migration.primary.get(&source).copied())
        .ok_or_else(|| conflict(format!("地块 {source} 的建筑或设施没有后继地块")))
}

fn migrate_tax(scenario: &CanonicalScenario, old: &CanonicalMap, new: &CanonicalMap, migration: &MapAreaMigration, next: &mut CanonicalScenario, report: &mut MapMigrationReport) -> Result<(), CommandError> {
    let mut totals = BTreeMap::<u32, (i64, i64, bool, bool)>::new();
    for (&source, weights) in &migration.targets {
        let previous = &old.areas[&source];
        let value = scenario.tax_rules.overrides.get(&source);
        let taxes = distribute_map_income(value.and_then(|v| v.tax).unwrap_or(previous.tax), weights);
        let industries = distribute_map_income(value.and_then(|v| v.industry).unwrap_or(previous.industry), weights);
        for &target in weights.keys() {
            let total = totals.entry(target).or_default();
            total.0 += i64::from(taxes[&target]); total.1 += i64::from(industries[&target]);
            total.2 |= value.is_some_and(|v| v.tax.is_some()); total.3 |= value.is_some_and(|v| v.industry.is_some());
            if let Some(value) = value {
                let entry = next.tax_rules.overrides.entry(target).or_insert_with(|| CanonicalScenarioTaxOverride {
                    area_type: None, tax: None, industry: None, source_attributes: BTreeMap::new(),
                });
                if let Some(kind) = value.area_type {
                    let type_target = object_target(previous.anchors.construction, source, new, migration)?;
                    let kind = if type_target == target { kind } else { CanonicalAreaType::Normal };
                    if let Some(previous) = entry.area_type.filter(|previous| *previous != kind && kind != CanonicalAreaType::Normal) {
                        report.record(&scenario.file_name, vec![source], vec![target], format!("剧本城市类型 {} 与 {} 合并，按首都、大城市、城市、港口优先顺序选择", previous.as_native_str(), kind.as_native_str()));
                    }
                    if entry.area_type.is_none_or(|previous| city_priority(kind) > city_priority(previous)) { entry.area_type = Some(kind); }
                }
                for (key, attribute) in &value.source_attributes {
                    if entry.source_attributes.get(key).is_some_and(|old| old != attribute) {
                        report.preserve(&scenario.file_name, source, "税收扩展", "", value,
                            &format!("地块 {target} 的扩展属性 {key} 合并冲突，按来源编号保留首项"))?;
                        continue;
                    }
                    entry.source_attributes.insert(key.clone(), attribute.clone());
                }
            }
        }
    }
    for (target, (tax, industry, has_tax, has_industry)) in totals {
        if !has_tax && !has_industry { continue; }
        if (has_tax && !(-9999..=9999).contains(&tax)) || (has_industry && !(0..=9999).contains(&industry)) {
            report.record(&scenario.file_name, Vec::new(), vec![target], format!("合并收益超出格式范围，金钱 {tax}、工业 {industry} 按允许范围截取；原配置保留于备份"));
        }
        let entry = next.tax_rules.overrides.entry(target).or_insert_with(|| CanonicalScenarioTaxOverride {
            area_type: None, tax: None, industry: None, source_attributes: BTreeMap::new(),
        });
        entry.tax = has_tax.then_some(tax.clamp(-9999, 9999) as i32);
        entry.industry = has_industry.then_some(industry.clamp(0, 9999) as i32);
    }
    Ok(())
}
