use adapters::{MapAreaMigration, migration_transform_point};
use domain::*;

pub(super) fn distance(map: &CanonicalMap, left: CanonicalPoint, right: CanonicalPoint) -> f64 {
    let mut dx = (left.x - right.x).abs();
    if map.wrap_x == Some(true) {
        dx = dx.rem_euclid(f64::from(map.width));
        dx = dx.min(f64::from(map.width) - dx);
    }
    dx * dx + (left.y - right.y).powi(2)
}

pub(super) fn inherit_removed_areas(old: &CanonicalMap, new: &CanonicalMap, migration: &mut MapAreaMigration) {
    for (&source, targets) in &mut migration.targets {
        if !targets.is_empty() { continue; }
        let previous = &old.areas[&source];
        let point = migration_transform_point(previous.anchors.army, migration.transform);
        let target = new.areas.values().min_by(|left, right| {
            (left.terrain != previous.terrain).cmp(&(right.terrain != previous.terrain))
                .then_with(|| distance(new, point, left.anchors.army).total_cmp(&distance(new, point, right.anchors.army)))
                .then(left.id.cmp(&right.id))
        });
        if let Some(target) = target {
            targets.insert(target.id, 1);
            migration.primary.insert(source, target.id);
            migration.report.record("删除地块承接", vec![source], vec![target.id],
                "原地块已删除，按同海陆优先和最近位置选择关联配置承接地块");
        }
    }
}

pub(super) fn destination(
    map: &CanonicalMap, start: u32, scenario: &CanonicalScenario, enabled: &[bool], owner: &str,
    accepts: impl Fn(u32) -> bool,
) -> Option<u32> {
    let point = map.areas[&start].anchors.army;
    let available = |id: u32| scenario.areas.get(&id).is_none_or(|area|
        area.country_id == owner || (area.country_id.is_empty() && area.armies.is_empty()
            && area.construction.kind == CanonicalConstructionKind::None && area.installation == CanonicalInstallation::None));
    let priority = |id: u32| {
        let same_owner = scenario.areas.get(&id).is_some_and(|area| area.country_id == owner);
        let proximity = if id == start { 0 } else if map.adjacency.get(&start).is_some_and(|ids| ids.contains(&id)) { 1 } else { 2 };
        (!same_owner, !enabled[id as usize], proximity)
    };
    map.areas.keys().copied().filter(|&id| available(id) && accepts(id)).min_by(|&left, &right|
        priority(left).cmp(&priority(right))
            .then_with(|| distance(map, point, map.areas[&left].anchors.army).total_cmp(&distance(map, point, map.areas[&right].anchors.army)))
            .then(left.cmp(&right)))
}

pub(super) fn claim<'a>(scenario: &'a mut CanonicalScenario, enabled: &mut [bool],
    id: u32, owner: &str, active: bool) -> &'a mut CanonicalScenarioArea {
    enabled[id as usize] |= active;
    let area = scenario.areas.entry(id).or_insert_with(|| CanonicalScenarioArea {
        id, country_id: owner.into(), construction: CanonicalConstruction { kind: CanonicalConstructionKind::None, level: 0 },
        installation: CanonicalInstallation::None, armies: Vec::new(),
    });
    if area.country_id.is_empty() { area.country_id = owner.into(); }
    area
}

pub(super) fn city_priority(kind: CanonicalAreaType) -> u8 {
    match kind {
        CanonicalAreaType::Normal => 0, CanonicalAreaType::Port => 1,
        CanonicalAreaType::NormalCity => 2, CanonicalAreaType::LargeCity => 3, CanonicalAreaType::Capital => 4,
    }
}
