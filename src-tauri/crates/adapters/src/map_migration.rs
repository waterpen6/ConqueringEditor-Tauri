use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};
use domain::{CanonicalMap, CanonicalPoint, CommandError, MapMigrationReport, MapRoundtrip, MapRoundtripArea, MapRoundtripTransform};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
pub struct MapAreaMigration {
    pub targets: BTreeMap<u32, BTreeMap<u32, u64>>,
    pub primary: BTreeMap<u32, u32>,
    pub transform: MapRoundtripTransform,
    pub report: MapMigrationReport,
}

pub fn map_geometry_sha256(map: &CanonicalMap) -> String {
    let mut hash = Sha256::new();
    hash.update(b"wc2-map-roundtrip-geometry-v1\0");
    for value in [map.width, map.height, u32::from(map.grid_size), map.area_count()] {
        hash.update(value.to_le_bytes());
    }
    for value in &map.area_ids { hash.update(value.to_le_bytes()); }
    format!("{:x}", hash.finalize())
}

pub fn create_map_roundtrip(map: &CanonicalMap) -> MapRoundtrip {
    MapRoundtrip {
        version: 1, map_id: map.map_id, geometry_sha256: map_geometry_sha256(map),
        areas: map.areas.iter().map(|(&id, area)| (id, MapRoundtripArea {
            tax: area.tax, industry: area.industry, area_type: area.area_type,
        })).collect(),
        origins: map.areas.keys().map(|&id| (id, vec![id])).collect(),
        edits: Some(BTreeMap::new()),
        resource_economy: None,
        object_tuning: None,
        transform: MapRoundtripTransform::default(),
    }
}

pub fn read_map_roundtrip(root: &Path, map: &CanonicalMap) -> Result<Option<MapRoundtrip>, CommandError> {
    let path = root.join(format!("maps/{}/roundtrip.json", map.map_id));
    let metadata = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(format!("无法读取地图来源关系：{error}"))),
        Ok(value) => value,
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 16 * 1024 * 1024 {
        return Err(invalid("地图来源关系文件类型或大小无效"));
    }
    let result: MapRoundtrip = serde_json::from_slice(&fs::read(path).map_err(|error| invalid(error.to_string()))?)
        .map_err(|error| invalid(format!("地图来源关系无效：{error}")))?;
    validate_map_roundtrip(&result, map)?;
    Ok(Some(result))
}

pub fn validate_map_roundtrip(value: &MapRoundtrip, map: &CanonicalMap) -> Result<(), CommandError> {
    if let Some(tuning) = &value.object_tuning {
        if tuning.version != 1 { return Err(invalid("未知地图微调快照版本")); }
        for (key, transform) in &tuning.placements { crate::map_object_scale::placements::validate(key, transform)?; }
    }
    let t = value.transform;
    if value.version != 1 || value.map_id != map.map_id || value.geometry_sha256.len() != 64
        || !value.geometry_sha256.bytes().all(|v| v.is_ascii_hexdigit())
        || value.areas.is_empty() || value.areas.len() > 32767
        || ![t.scale_x, t.scale_y, t.offset_x, t.offset_y].into_iter().all(f64::is_finite)
        || t.scale_x <= 0.0 || t.scale_y <= 0.0 {
        return Err(invalid("地图来源版本、身份、范围或坐标变换无效"));
    }
    for (&target, origins) in &value.origins {
        if !map.areas.contains_key(&target) || origins.len() > value.areas.len()
            || origins.iter().copied().collect::<BTreeSet<_>>().len() != origins.len()
            || origins.iter().any(|id| !value.areas.contains_key(id)) {
            return Err(invalid(format!("地块 {target} 的来源关系不完整或越界")));
        }
    }
    if let Some(edits) = &value.edits {
        for (target, fields) in edits {
            if !value.origins.contains_key(target) || fields.len() > 3
                || fields.iter().copied().collect::<BTreeSet<_>>().len() != fields.len() {
                return Err(invalid("地图收入修改记录无效"));
            }
        }
    }
    if let Some(economy) = &value.resource_economy {
        economy.definitions.validate()?;
        if !economy.definitions.maps.is_empty() || !economy.definitions.scenarios.is_empty() || !economy.definitions.card_costs.is_empty() { return Err(invalid("地图资源定义不能携带其它剧本或地图状态")); }
        let resources: BTreeSet<_> = economy.definitions.resources.iter().map(|r| r.id.as_str()).collect();
        for (rows, baseline) in [(&economy.baseline, true), (&economy.areas, false)] {
            if rows.len() > 32767 || rows.iter().map(|r| r.area_id).collect::<BTreeSet<_>>().len() != rows.len() { return Err(invalid("地图资源收益地块重复或超限")); }
            for row in rows {
                if (baseline && !value.areas.contains_key(&row.area_id)) || (!baseline && !map.areas.contains_key(&row.area_id)) || row.values.iter().map(|a| &a.resource).collect::<BTreeSet<_>>().len() != row.values.len() || row.values.iter().any(|a| a.amount > domain::MAX_RESOURCE_VALUE || !resources.contains(a.resource.as_str())) { return Err(invalid("地图资源收益越界或引用未定义资源")); }
            }
        }
        for (area, fields) in &economy.edits { if !map.areas.contains_key(area) || fields.iter().any(|r| !resources.contains(r.as_str())) || fields.iter().collect::<BTreeSet<_>>().len() != fields.len() { return Err(invalid("自定义资源编辑记录无效")); } }
        let expected = crate::gameplay_icon_names(&economy.definitions);
        if economy.icons.keys().cloned().collect::<BTreeSet<_>>() != expected || economy.icons.values().any(|bytes| bytes.len() > 2 * 1024 * 1024) { return Err(invalid("地图资源图标清单不完整或超限")); }
        if economy.icons.values().map(Vec::len).sum::<usize>() > 8 * 1024 * 1024 { return Err(invalid("地图资源图标合计超过游戏存档的 8 MiB 上限")); }
    }
    Ok(())
}

pub fn plan_map_area_migration(old: &CanonicalMap, new: &CanonicalMap, trace: Option<&MapRoundtrip>) -> Result<MapAreaMigration, CommandError> {
    if let Some(trace) = trace {
        validate_map_roundtrip(trace, new)?;
        if trace.geometry_sha256 != map_geometry_sha256(old)
            || trace.areas.keys().ne(old.areas.keys()) {
            return Err(invalid("导回地图的来源版本与当前工程几何不同，已保留双方数据；请从当前地图继续编辑或重新确认对应关系"));
        }
    } else if old.width != new.width || old.height != new.height || old.grid_size != new.grid_size {
        return Err(invalid("旧地图包没有坐标变换记录，尺寸变化无法唯一对应；请从当前地图重新导出后调整尺寸"));
    }
    let transform = trace.map_or_else(MapRoundtripTransform::default, |value| value.transform);
    let mut targets: BTreeMap<u32, BTreeMap<u32, u64>> = old.areas.keys().map(|&id| (id, BTreeMap::new())).collect();
    let mut sizes = BTreeMap::<u32, u64>::new();
    let mut old_sizes = vec![0u64; old.area_count() as usize];
    for &id in &old.area_ids { if id >= 0 { old_sizes[id as usize] += 1; } }
    let new_width = (new.width / u32::from(new.grid_size)) as usize;
    for (index, &target) in new.area_ids.iter().enumerate() {
        if target < 0 { continue; }
        let target = target as u32;
        *sizes.entry(target).or_default() += 1;
        let point = CanonicalPoint {
            x: ((index % new_width) as f64 + 0.5) * f64::from(new.grid_size),
            y: ((index / new_width) as f64 + 0.5) * f64::from(new.grid_size),
        };
        let source = area_at(old, CanonicalPoint {
            x: (point.x - transform.offset_x) / transform.scale_x,
            y: (point.y - transform.offset_y) / transform.scale_y,
        });
        if let Some(source) = source.filter(|id| trace.is_none_or(|value|
            value.origins.get(&target).is_some_and(|origins| origins.contains(id)))) {
            *targets.get_mut(&source).ok_or_else(|| invalid("来源栅格引用未知地块"))?.entry(target).or_default() += 1;
        }
    }
    let unchanged_shapes = targets.iter().filter_map(|(&source, values)| {
        if values.len() != 1 { return None; }
        let (&target, &count) = values.iter().next()?;
        (count == old_sizes[source as usize] && sizes.get(&target) == Some(&count)
            && old.width == new.width && old.height == new.height).then_some((source, target))
    }).collect::<BTreeSet<_>>();
    if let Some(trace) = trace {
        for (&target, origins) in &trace.origins {
            for source in origins {
                targets.get_mut(source).ok_or_else(|| invalid("来源地块不存在"))?
                    .entry(target).or_insert_with(|| sizes.get(&target).copied().unwrap_or(1));
            }
        }
    }
    if trace.is_none() && map_geometry_sha256(old) == map_geometry_sha256(new) {
        for (&id, values) in &mut targets {
            if values.is_empty() { values.insert(id, 1); }
        }
    }
    let mut primary = BTreeMap::new();
    let mut incoming = BTreeMap::<u32, Vec<u32>>::new();
    let mut report = MapMigrationReport { map_id: new.map_id, old_area_count: old.area_count(),
        new_area_count: new.area_count(), ..Default::default() };
    for (&source, values) in &targets {
        let ids = values.keys().copied().collect::<Vec<_>>();
        for target in &ids { incoming.entry(*target).or_default().push(source); }
        if ids.is_empty() {
            report.removed += 1;
            report.record("地图", vec![source], ids, "原地块已删除，没有可确认的后继地块");
            continue;
        }
        let anchor = transform_point(old.areas[&source].anchors.army, transform);
        let best = area_at(new, anchor).filter(|id| values.contains_key(id))
            .unwrap_or_else(|| *values.iter().max_by_key(|(id, count)| (**count, std::cmp::Reverse(**id))).unwrap().0);
        primary.insert(source, best);
        if ids.len() > 1 { report.split += 1; report.record("地图", vec![source], ids, "地块拆分，按来源关系分配收益，部队和建筑仅迁移一次"); }
        else if best != source { report.renumbered += 1; report.record("地图", vec![source], ids, "地块编号变化，更新关联引用"); }
        else { report.retained += 1; }
        if values.len() == 1 {
            let previous = &old.areas[&source];
            let next = &new.areas[&best];
            let unmapped_unchanged = old_sizes[source as usize] == 0 && sizes.get(&best).copied().unwrap_or(0) == 0;
            if (!unmapped_unchanged && !unchanged_shapes.contains(&(source, best))) || previous.bounds != next.bounds || previous.anchors != next.anchors {
                report.record("地图几何", vec![source], vec![best], "地块边界、尺寸或锚点发生变化，已重新定位关联对象");
            }
            if previous.terrain != next.terrain || previous.movement_cost != next.movement_cost || previous.unit_capacity != next.unit_capacity {
                let label = |terrain| if terrain == domain::CanonicalTerrain::Sea { "海洋" } else { "陆地" };
                report.record("地块通行", vec![source], vec![best], format!("海陆 {} → {}；进入行动力 {} → {}；叠兵上限 {} → {}",
                    label(previous.terrain), label(next.terrain), previous.movement_cost, next.movement_cost, previous.unit_capacity, next.unit_capacity));
            }
            if previous.entry_costs != next.entry_costs {
                report.record("方向费用", vec![source], vec![best], format!("方向费用的来源编号或数值已更新：{} 项 → {} 项", previous.entry_costs.len(), next.entry_costs.len()));
            }
        }
    }
    for &target in new.areas.keys() {
        match incoming.get(&target) {
            None => { report.added += 1; report.record("地图", Vec::new(), vec![target], "新增地块，保留导入地图属性"); },
            Some(sources) if sources.len() > 1 => { report.merged += 1; report.record("地图", sources.clone(), vec![target], "多个地块合并，核对归属、建筑和驻军容量"); },
            _ => {}
        }
    }
    Ok(MapAreaMigration { targets, primary, transform, report })
}

pub fn area_at(map: &CanonicalMap, point: CanonicalPoint) -> Option<u32> {
    let x = if map.wrap_x == Some(true) { point.x.rem_euclid(f64::from(map.width)) } else { point.x };
    if !x.is_finite() || !point.y.is_finite() || x < 0.0 || point.y < 0.0
        || x >= f64::from(map.width) || point.y >= f64::from(map.height) { return None; }
    let width = (map.width / u32::from(map.grid_size)) as usize;
    let index = (point.y / f64::from(map.grid_size)) as usize * width + (x / f64::from(map.grid_size)) as usize;
    map.area_ids.get(index).copied().filter(|id| *id >= 0).map(|id| id as u32)
}

pub fn transform_point(point: CanonicalPoint, transform: MapRoundtripTransform) -> CanonicalPoint {
    CanonicalPoint { x: point.x * transform.scale_x + transform.offset_x,
        y: point.y * transform.scale_y + transform.offset_y }
}

pub fn distribute_map_income(value: i32, weights: &BTreeMap<u32, u64>) -> BTreeMap<u32, i32> {
    let total: u128 = weights.values().map(|v| u128::from(*v)).sum();
    if total == 0 { return BTreeMap::new(); }
    let amount = i64::from(value).unsigned_abs() as u128;
    let mut result = BTreeMap::new();
    let mut remainders = Vec::new();
    let mut allocated = 0u128;
    for (&id, &weight) in weights {
        let numerator = amount * u128::from(weight);
        let part = numerator / total;
        allocated += part;
        result.insert(id, part as i64);
        remainders.push((std::cmp::Reverse(numerator % total), id));
    }
    remainders.sort();
    for (_, id) in remainders.into_iter().take((amount - allocated) as usize) {
        *result.get_mut(&id).unwrap() += 1;
    }
    result.into_iter().map(|(id, part)| (id, (part * i64::from(value.signum())) as i32)).collect()
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_MIGRATION_CONFLICT", message, false)
}
