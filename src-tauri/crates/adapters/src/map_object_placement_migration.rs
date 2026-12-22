use std::collections::{BTreeMap, BTreeSet};
use domain::{CanonicalMap, CanonicalPoint, CommandError, MapMigrationReport, MapObjectTransform, MapRoundtrip};
use crate::{MapAreaMigration, map_object_scale::{GeneratedMapObjectScale, patch_map_object_placements}};

fn anchor(map: &CanonicalMap, id: u32, kind: &str) -> Option<CanonicalPoint> {
    let area = map.areas.get(&id)?;
    let kind = kind.split('@').next().unwrap_or(kind);
    Some(match kind { kind if kind.starts_with("resource-") => area.anchors.construction,
        "construction" | "flag" => area.anchors.construction,
        "installation" => area.anchors.installation, _ => area.anchors.army })
}

pub fn migrate_map_object_placements(generated: GeneratedMapObjectScale, old: &CanonicalMap, new: &CanonicalMap,
    migration: &MapAreaMigration, report: &mut MapMigrationReport) -> Result<GeneratedMapObjectScale, CommandError> {
    let prefix = format!("area:{}:", old.map_id);
    let mut patch = BTreeMap::new();
    let mut candidates = Vec::new();
    for (key, value) in &generated.project.placements {
        let Some(local) = key.strip_prefix(&prefix) else { continue; };
        let Some((source, kind)) = local.split_once(':') else { continue; };
        let source: u32 = source.parse().map_err(|_| CommandError::internal("微调地块标识无效"))?;
        patch.insert(key.clone(), None);
        let target = migration.primary.get(&source).copied();
        let weight = target.and_then(|target| migration.targets.get(&source).and_then(|row| row.get(&target))).copied().unwrap_or(0);
        candidates.push((std::cmp::Reverse(weight), source, kind.to_owned(), target, value.clone()));
    }
    candidates.sort_by_key(|(weight, source, kind, ..)| (*weight, *source, kind.clone()));
    let mut claimed = BTreeSet::new();
    for (_, source, kind, target, value) in candidates {
        let Some((target, before, after)) = target.and_then(|target| Some((target, anchor(old, source, &kind)?, anchor(new, target, &kind)?))) else {
            report.preserve("地图微调", source, &kind, "", &value, "来源地块已删除，微调原件保留")?; continue;
        };
        let key = format!("area:{}:{target}:{kind}", new.map_id);
        if !claimed.insert(key.clone()) {
            report.preserve("地图微调", source, &kind, "", &value, "合并后相同对象采用覆盖面积较大的来源，另一配置保留")?; continue;
        }
        let t = migration.transform;
        let x = (before.x + value.x) * t.scale_x + t.offset_x - after.x;
        let y = (before.y + value.y) * t.scale_y + t.offset_y - after.y;
        let migrated = MapObjectTransform { x, y, origin_x: value.origin_x.map(|v| v + x - value.x),
            origin_y: value.origin_y.map(|v| v + y - value.y), ..value.clone() };
        if source != target || migrated != value { report.record("地图微调", vec![source], vec![target], "微调位置随地图坐标和地块编号迁移，保留对象尺寸"); }
        patch.insert(key, Some(migrated));
    }
    patch_map_object_placements(generated, &patch)
}

pub fn import_map_object_placements(generated: GeneratedMapObjectScale, new: &CanonicalMap,
    trace: &MapRoundtrip, report: &mut MapMigrationReport) -> Result<GeneratedMapObjectScale, CommandError> {
    let Some(snapshot) = &trace.object_tuning else { return Ok(generated); };
    let mut patch = BTreeMap::new();
    let mut occupied = BTreeSet::new();
    for (key, value) in &snapshot.placements {
        if key.starts_with("type:") {
            if let Some(existing) = generated.project.placements.get(key) {
                if existing != value { report.preserve("地图微调", 0, key, "", value, "保留目标工程现有的同类型微调，导入配置另存于回执")?; }
            } else { patch.insert(key.clone(), Some(value.clone())); }
            continue;
        }
        let parts = key.split(':').collect::<Vec<_>>();
        let ["area", _, source, kind] = parts.as_slice() else { continue; };
        let source = source.parse::<u32>().map_err(|_| CommandError::internal("微调快照标识无效"))?;
        let target = trace.origins.iter().find(|(_, sources)| sources.contains(&source)).map(|(&target, _)| target);
        let Some((target, anchor)) = target.and_then(|id| anchor(new, id, kind).map(|point| (id, point))) else {
            report.preserve("地图微调", source, kind, "", value, "导入地块未保留此来源，微调配置已另存")?; continue;
        };
        let key = format!("area:{}:{target}:{kind}", new.map_id);
        let t = trace.transform;
        let x = value.x * t.scale_x + t.offset_x - anchor.x;
        let y = value.y * t.scale_y + t.offset_y - anchor.y;
        let imported = MapObjectTransform { x, y, origin_x: value.origin_x.map(|v| v + x - value.x),
            origin_y: value.origin_y.map(|v| v + y - value.y), ..value.clone() };
        if let Some(existing) = generated.project.placements.get(&key) {
            if existing != &imported { report.preserve("地图微调", source, kind, "", value, "目标已有微调配置，导入配置已保留")?; }
            continue;
        }
        if !occupied.insert(key.clone()) {
            report.preserve("地图微调", source, kind, "", value, "多个来源对应同一对象，另一配置已保留")?; continue;
        }
        patch.insert(key, Some(imported));
    }
    patch_map_object_placements(generated, &patch)
}
