use std::collections::{BTreeMap, BTreeSet};
use adapters::{MapAreaMigration, ResourceBuildingMigration};
use domain::*;
use super::migration_placement::{destination, distance};

fn terrain_matches(map: &CanonicalMap, id: u32, terrain: ObjectiveTerrain) -> bool {
    terrain == ObjectiveTerrain::Any || (map.areas[&id].terrain == CanonicalTerrain::Sea) == (terrain == ObjectiveTerrain::Sea)
}

pub(super) fn building_placements(
    rules: &GameplayRules, configured: &ScenarioGameplayRules, old: &CanonicalScenario,
    current: &CanonicalScenario, enabled: Option<&ScenarioAreaEnableState>, map: &CanonicalMap,
    migration: &MapAreaMigration, construction_sources: &BTreeMap<(String, u32), u32>,
) -> Result<ResourceBuildingMigration, CommandError> {
    let mut result = ResourceBuildingMigration::new();
    let mut occupied: BTreeMap<u32, u32> = construction_sources.iter()
        .filter(|((file, _), _)| file == &configured.file).map(|((_, target), source)| (*target, *source)).collect();
    let mut groups = BTreeMap::<u32, Vec<&ResourceBuildingState>>::new();
    for building in &configured.buildings { groups.entry(building.area_id).or_default().push(building); }
    let mask = (0..map.area_count()).map(|id| enabled.is_none_or(|state| state.is_enabled(id) == Some(true))).collect::<Vec<_>>();
    let mut pending = Vec::new();
    let mut requirements = BTreeMap::new();
    for (&source, buildings) in &groups {
        let terrains = buildings.iter().map(|state| rules.buildings.iter().find(|definition| definition.id == state.building)
            .map(|definition| definition.terrain).ok_or_else(|| CommandError::internal("迁移建筑引用未定义的资源建筑")))
            .collect::<Result<Vec<_>, _>>()?;
        requirements.insert(source, terrains);
        let owner = old.areas.get(&source).map_or("", |area| area.country_id.as_str());
        let start = construction_sources.iter().find(|((file,_),id)| file == &configured.file && **id == source)
            .map(|((_,target),_)| *target).or_else(|| migration.primary.get(&source).copied())
            .ok_or_else(|| CommandError::internal("资源建筑缺少来源地块对应关系"))?;
        let fits = mask[start as usize] && requirements[&source].iter().all(|&terrain| terrain_matches(map, start, terrain))
            && current.areas.get(&start).map_or("", |area| area.country_id.as_str()) == owner
            && occupied.get(&start).is_none_or(|previous| *previous == source);
        if fits {
            occupied.insert(start, source);
            result.insert((configured.file.clone(), source), (Some(start), owner.into()));
        } else { pending.push((source, start, owner)); }
    }
    for (source, start, owner) in pending {
        let target = destination(map, start, current, &mask, owner, |id| mask[id as usize]
            && requirements[&source].iter().all(|&terrain| terrain_matches(map, id, terrain))
            && current.areas.get(&id).map_or("", |area| area.country_id.as_str()) == owner
            && occupied.get(&id).is_none_or(|previous| *previous == source));
        if let Some(target) = target { occupied.insert(target, source); }
        result.insert((configured.file.clone(), source), (target, owner.into()));
    }
    Ok(result)
}

fn allied(scenario: &CanonicalScenario, player: &CanonicalScenarioCountry, id: u32) -> bool {
    let owner = scenario.areas.get(&id).and_then(|area| scenario.countries.iter().find(|country| country.id == area.country_id));
    owner.is_some_and(|owner| owner.id == player.id
        || (owner.alliance == player.alliance && !["", "-1"].contains(&owner.alliance.as_str()))
        || scenario.diplomacy.as_ref().is_some_and(|d| d.enabled && d.relations.iter().any(|r|
            r.state == CanonicalDiplomacyRelationState::Alliance && ((r.from == owner.alliance && r.to == player.alliance)
                || (r.to == owner.alliance && r.from == player.alliance)))))
}

pub(super) fn reconcile_objectives(configured: &mut ScenarioGameplayRules, scenario: &CanonicalScenario,
    enabled: Option<&ScenarioAreaEnableState>, map: &CanonicalMap, report: &mut MapMigrationReport) -> Result<(), CommandError> {
    let active = |id| enabled.is_none_or(|state| state.is_enabled(id) == Some(true));
    let players = scenario.countries.iter().filter(|country| country.ai == "0").collect::<Vec<_>>();
    let player = if players.len() == 1 { Some(players[0]) } else { None };
    let live_armies = scenario.areas.values().filter(|area| active(area.id)).flat_map(|area|
        area.armies.iter().map(|army| army.instance_id.as_str())).collect::<BTreeSet<_>>();
    for group in [&mut configured.victory, &mut configured.great_victory].into_iter().flatten() {
        for condition in &mut group.conditions {
            let before = condition.clone();
            if condition.kind == ObjectiveKind::DefeatArmy {
                let ids = condition.target_army_ids().filter(|id| live_armies.contains(*id)).map(str::to_owned).collect::<Vec<_>>();
                if ids.len() != condition.target_army_ids().count() {
                    condition.army = ids.first().cloned().unwrap_or_default();
                    condition.army_ids = ids;
                    if condition.army_ids.is_empty() { condition.kind = ObjectiveKind::EliminateEnemies; }
                }
            } else if matches!(condition.kind, ObjectiveKind::OccupyAreas | ObjectiveKind::HoldAreas) {
                let candidates = |kind, terrain| map.areas.keys().copied().filter(|&id| active(id)
                    && terrain_matches(map, id, terrain) && (kind != ObjectiveKind::HoldAreas || player.is_none_or(|player| allied(scenario, player, id))))
                    .collect::<Vec<_>>();
                let mut allowed = candidates(condition.kind, condition.terrain);
                if allowed.is_empty() && condition.kind == ObjectiveKind::HoldAreas {
                    condition.kind = ObjectiveKind::OccupyAreas;
                    allowed = candidates(condition.kind, condition.terrain);
                }
                if allowed.is_empty() {
                    condition.terrain = ObjectiveTerrain::Any;
                    allowed = candidates(condition.kind, condition.terrain);
                }
                if allowed.is_empty() {
                    condition.kind = ObjectiveKind::EliminateEnemies;
                    condition.area_ids.clear();
                } else if condition.scope == ObjectiveAreaScope::Specified {
                    condition.area_ids = condition.area_ids.iter().map(|id| {
                        if allowed.contains(id) { *id } else {
                            let point = map.areas[id].anchors.army;
                            *allowed.iter().min_by(|&&a, &&b| distance(map, point, map.areas[&a].anchors.army)
                                .total_cmp(&distance(map, point, map.areas[&b].anchors.army)).then(a.cmp(&b))).unwrap()
                        }
                    }).collect::<BTreeSet<_>>().into_iter().collect();
                } else {
                    let dynamic = map.areas.keys().copied().filter(|&id| active(id) && terrain_matches(map, id, condition.terrain)
                        && (condition.scope != ObjectiveAreaScope::Initial || player.is_none_or(|p|
                            scenario.areas.get(&id).is_some_and(|area| area.country_id == p.id)))).collect::<Vec<_>>();
                    if dynamic.is_empty() || dynamic.iter().any(|id| !allowed.contains(id)) {
                        condition.scope = ObjectiveAreaScope::Specified;
                        condition.area_ids = allowed;
                    }
                }
            }
            if *condition != before {
                report.preserve(&configured.file, before.area_ids.first().copied().unwrap_or(0), "胜利条件", "", &before,
                    "地图或目标部队变化，已自动改为新地图上可满足的目标；原条件另存")?;
                report.record(&configured.file, before.area_ids, condition.area_ids.clone(), format!("条件 {} 自动调整为 {:?}，范围 {:?}，海陆 {:?}", condition.id, condition.kind, condition.scope, condition.terrain));
                report.updated_references += 1;
            }
        }
    }
    Ok(())
}
