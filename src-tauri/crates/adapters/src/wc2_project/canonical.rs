use super::*;

pub(super) fn parse_canonical_map(
    root: &Path,
    map: &Map<String, Value>,
    descriptor: &Wc2ProjectMapDescriptor,
) -> Result<CanonicalMap, CommandError> {
    let area_nodes = map
        .get("areas")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_schema(format!("地图 {} areas 必须是对象", descriptor.map_id)))?;
    let mut areas = BTreeMap::new();
    for id in 0..descriptor.area_count {
        let node = area_nodes
            .get(&id.to_string())
            .and_then(Value::as_object)
            .ok_or_else(|| invalid_schema(format!("地图 {} 缺少地块 {id}", descriptor.map_id)))?;
        if node.get("movementCost").is_some_and(|value| !value.as_u64().is_some_and(|cost| (1..=99).contains(&cost))) {
            return Err(invalid_schema(format!("地图 {} 地块 {id} 的行动力消耗须为 1 到 99", descriptor.map_id)));
        }
        if node.get("unitCapacity").is_some_and(|value| !value.as_u64().is_some_and(|capacity| (1..=4).contains(&capacity))) {
            return Err(invalid_schema(format!("地图 {} 地块 {id} 的叠兵上限须为 1 到 4", descriptor.map_id)));
        }
        let area = parse_area(id, node)?;
        domain::parse_entry_costs(&domain::encode_entry_costs(&area.entry_costs), descriptor.area_count, id)?;
        areas.insert(id, area);
    }
    let adjacency = parse_adjacency(map.get("adjacency"), &areas)?;
    validate_adjacency(&adjacency)?;
    let bytes = read_regular_file(root, &descriptor.area_ids_file, map_entry_byte_limit(&descriptor.area_ids_file))?;
    let area_ids = validate_area_id_bytes(descriptor, &bytes, Some(&areas))?;
    let blocked_edges = parse_blocked_edges(map.get("blockedEdges"), &adjacency);
    let one_way_edges = parse_one_way_edges(map, &adjacency)?;
    let label_groups = parse_object_groups(map.get("labelGroups"));
    let annotation_groups = parse_object_groups(map.get("annotationGroups"));
    let label_group_ids = label_groups
        .iter()
        .map(|group| group.id.clone())
        .collect::<BTreeSet<_>>();
    let annotation_group_ids = annotation_groups
        .iter()
        .map(|group| group.id.clone())
        .collect::<BTreeSet<_>>();
    let labels = parse_labels(map.get("labels"), &label_group_ids)?;
    let annotation_assets = parse_annotation_assets(map.get("annotationAssets"))?;
    let asset_ids = annotation_assets
        .iter()
        .map(|asset| asset.id.as_str())
        .collect::<BTreeSet<_>>();
    let annotations = parse_annotations(map.get("annotations"), &annotation_group_ids, &asset_ids)?;
    let presentation = parse_map_presentation(root, map, label_groups, annotation_groups)?;
    Ok(CanonicalMap {
        map_id: descriptor.map_id,
        name: descriptor.name.clone(),
        width: descriptor.width,
        height: descriptor.height,
        grid_size: descriptor.grid_size,
        wrap_x: Some(map.get("wrapX").and_then(Value::as_bool) != Some(false)),
        area_ids,
        areas,
        adjacency,
        blocked_edges,
        one_way_edges,
        labels,
        annotations,
        annotation_assets,
        presentation: Some(presentation),
    })
}

pub(super) fn parse_area(id: u32, node: &Map<String, Value>) -> Result<CanonicalArea, CommandError> {
    let bonus = |key: &str| -> Result<Option<i16>, CommandError> {
        node.get(key).filter(|value| !value.is_null()).map(|value| value.as_i64().filter(|value| (-99..=99).contains(value))
            .map(|value| value as i16).ok_or_else(|| invalid_schema(format!("地块 {id} 的 {key} 须为 -99 到 99 的整数")))).transpose()
    };
    let color = node
        .get("color")
        .and_then(Value::as_str)
        .filter(|color| is_canonical_hex_color(color))
        .unwrap_or(AREA_COLORS[id as usize % AREA_COLORS.len()])
        .to_owned();
    let uses_global_color = node
        .get("usesGlobalColor")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| AREA_COLORS.contains(&color.as_str()) || color == "#cdbd9e");
    let bounds = node.get("bounds").and_then(Value::as_object);
    let anchors = node.get("anchors").and_then(Value::as_object);
    Ok(CanonicalArea {
        attack_bonus: bonus("attackBonus")?,
        defense_bonus: bonus("defenseBonus")?,
        entry_costs: node.get("entryCosts").map(|value| serde_json::from_value(value.clone()))
            .transpose().map_err(|error| invalid_schema(format!("地块 {id} 方向行动力费用无效：{error}")))?.unwrap_or_default(),
        id,
        name: compatible_string(node.get("name"), &format!("地块 {id}"), MAX_NAME_LENGTH),
        color,
        uses_global_color,
        movement_cost: node.get("movementCost").and_then(Value::as_u64).filter(|cost| (1..=99).contains(cost)).unwrap_or(1) as u16,
        unit_capacity: node.get("unitCapacity").and_then(Value::as_u64).unwrap_or(4) as u8,
        visual_terrain: node.get("visualTerrain").and_then(|value| match value.as_str() {
            Some("land") => Some(CanonicalTerrain::Land),
            Some("sea") => Some(CanonicalTerrain::Sea),
            _ => None,
        }),
        terrain: if node.get("terrain").and_then(Value::as_str) == Some("sea") {
            CanonicalTerrain::Sea
        } else {
            CanonicalTerrain::Land
        },
        area_type: parse_area_type(node.get("type")),
        tax: compatible_signed_integer(node.get("tax"), 0, -9_999, 9_999),
        industry: compatible_signed_integer(node.get("industry"), 0, -9_999, 9_999),
        bounds: CanonicalRect {
            x: compatible_f64(bounds.and_then(|value| value.get("x")), 0.0),
            y: compatible_f64(bounds.and_then(|value| value.get("y")), 0.0),
            width: compatible_f64(
                bounds.and_then(|value| value.get("width")),
                f64::from(GRID_SIZE),
            ),
            height: compatible_f64(
                bounds.and_then(|value| value.get("height")),
                f64::from(GRID_SIZE),
            ),
        },
        anchors: CanonicalAreaAnchors {
            army: parse_point(
                anchors.and_then(|value| value.get("army")),
                CanonicalPoint { x: 0.0, y: 0.0 },
            ),
            construction: parse_point(
                anchors.and_then(|value| value.get("construction")),
                CanonicalPoint { x: 18.0, y: 0.0 },
            ),
            installation: parse_point(
                anchors.and_then(|value| value.get("installation")),
                CanonicalPoint { x: -18.0, y: 0.0 },
            ),
        },
        tags: node
            .get("tags")
            .and_then(Value::as_array)
            .map(|tags| {
                tags.iter()
                    .filter_map(Value::as_str)
                    .take(32)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
        effects: parse_effects(node.get("effects")),
    })
}

pub(super) fn parse_effects(value: Option<&Value>) -> CanonicalAreaEffects {
    let node = value.and_then(Value::as_object);
    CanonicalAreaEffects {
        opacity: bounded(node.and_then(|item| item.get("opacity")), 1.0, 0.0, 1.0),
        contrast: bounded(node.and_then(|item| item.get("contrast")), 1.0, 0.25, 3.0),
        exposure: bounded(node.and_then(|item| item.get("exposure")), 0.0, -3.0, 3.0),
        gaussian_blur: bounded(
            node.and_then(|item| item.get("gaussianBlur")),
            0.0,
            0.0,
            24.0,
        ),
        sharpen: bounded(node.and_then(|item| item.get("sharpen")), 0.0, 0.0, 2.0),
        noise: bounded(node.and_then(|item| item.get("noise")), 0.0, 0.0, 1.0),
        dust_and_scratches: bounded(
            node.and_then(|item| item.get("dustAndScratches")),
            0.0,
            0.0,
            1.0,
        ),
        emboss: bounded(node.and_then(|item| item.get("emboss")), 0.0, 0.0, 1.0),
        pointillize: bounded(node.and_then(|item| item.get("pointillize")), 0.0, 0.0, 1.0),
        high_pass: bounded(node.and_then(|item| item.get("highPass")), 0.0, 0.0, 1.0),
        stylize: bounded(node.and_then(|item| item.get("stylize")), 0.0, 0.0, 1.0),
        extrude: bounded(node.and_then(|item| item.get("extrude")), 0.0, 0.0, 1.0),
        wave: bounded(node.and_then(|item| item.get("wave")), 0.0, 0.0, 1.0),
        ripple: bounded(node.and_then(|item| item.get("ripple")), 0.0, 0.0, 1.0),
        squeeze: bounded(node.and_then(|item| item.get("squeeze")), 0.0, -1.0, 1.0),
        distort: bounded(node.and_then(|item| item.get("distort")), 0.0, 0.0, 1.0),
        stretch: bounded(node.and_then(|item| item.get("stretch")), 0.0, -1.0, 1.0),
    }
}

pub(super) fn parse_adjacency(
    value: Option<&Value>,
    areas: &BTreeMap<u32, CanonicalArea>,
) -> Result<BTreeMap<u32, Vec<u32>>, CommandError> {
    let node = value
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_schema("adjacency 必须是对象"))?;
    let mut result = BTreeMap::new();
    for &area_id in areas.keys() {
        let raw = node
            .get(&area_id.to_string())
            .and_then(Value::as_array)
            .ok_or_else(|| invalid_schema(format!("adjacency 缺少地块 {area_id}")))?;
        let mut unique = BTreeSet::new();
        let mut neighbors = Vec::new();
        for value in raw {
            let Some(neighbor) = value.as_u64().and_then(|value| u32::try_from(value).ok()) else {
                continue;
            };
            if unique.insert(neighbor) {
                neighbors.push(neighbor);
            }
        }
        if neighbors
            .iter()
            .any(|neighbor| !areas.contains_key(neighbor))
        {
            return Err(invalid_schema(format!(
                "地块 {area_id} 的邻接引用了不存在的地块"
            )));
        }
        result.insert(area_id, neighbors);
    }
    Ok(result)
}

pub(super) fn validate_adjacency(adjacency: &BTreeMap<u32, Vec<u32>>) -> Result<(), CommandError> {
    for (&area_id, neighbors) in adjacency {
        for neighbor in neighbors {
            if !adjacency
                .get(neighbor)
                .is_some_and(|reverse| reverse.contains(&area_id))
            {
                return Err(invalid_schema(format!(
                    "地块 {area_id} 与 {neighbor} 的邻接不对称"
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn parse_blocked_edges(
    value: Option<&Value>,
    adjacency: &BTreeMap<u32, Vec<u32>>,
) -> Vec<CanonicalBlockedEdge> {
    let Some(entries) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut result = BTreeSet::new();
    for entry in entries.iter().take(200_000).filter_map(Value::as_str) {
        let Some((left, right)) = entry.split_once(':') else {
            continue;
        };
        let (Ok(left), Ok(right)) = (left.parse::<u32>(), right.parse::<u32>()) else {
            continue;
        };
        let edge = CanonicalBlockedEdge {
            left: left.min(right),
            right: left.max(right),
        };
        if edge.left != edge.right
            && adjacency
                .get(&edge.left)
                .is_some_and(|neighbors| neighbors.contains(&edge.right))
        {
            result.insert(edge);
        }
    }
    result.into_iter().collect()
}

pub(super) fn exact_topology_metadata(
    map: &Map<String, Value>,
    area_ids: &[u32],
) -> Option<ExactTopologyMetadata> {
    let adjacency_node = map.get("adjacency")?.as_object()?;
    let area_set = area_ids.iter().copied().collect::<BTreeSet<_>>();
    if adjacency_node.len() != area_set.len()
        || adjacency_node.keys().any(|key| {
            key.parse::<u32>()
                .ok()
                .is_none_or(|id| key != &id.to_string() || !area_set.contains(&id))
        })
    {
        return None;
    }

    let mut adjacency = BTreeMap::new();
    for &area_id in area_ids {
        let raw = adjacency_node.get(&area_id.to_string())?.as_array()?;
        let mut unique = BTreeSet::new();
        let mut neighbors = Vec::with_capacity(raw.len());
        for value in raw {
            let neighbor = value.as_u64().and_then(|value| u32::try_from(value).ok())?;
            if neighbor == area_id || !area_set.contains(&neighbor) || !unique.insert(neighbor) {
                return None;
            }
            neighbors.push(neighbor);
        }
        adjacency.insert(area_id, neighbors);
    }
    if adjacency.iter().any(|(&area_id, neighbors)| {
        neighbors.iter().any(|neighbor| {
            !adjacency
                .get(neighbor)
                .is_some_and(|reverse| reverse.contains(&area_id))
        })
    }) {
        return None;
    }

    let raw_blocked = map.get("blockedEdges")?.as_array()?;
    if raw_blocked.len() > MAX_BLOCKED_EDGES {
        return None;
    }
    let mut blocked = BTreeSet::new();
    for value in raw_blocked {
        let text = value.as_str()?;
        let (left, right) = text.split_once(':')?;
        let left = left.parse::<u32>().ok()?;
        let right = right.parse::<u32>().ok()?;
        if left >= right
            || text != format!("{left}:{right}")
            || !adjacency
                .get(&left)
                .is_some_and(|neighbors| neighbors.contains(&right))
            || !blocked.insert(CanonicalBlockedEdge { left, right })
        {
            return None;
        }
    }
    Some((adjacency, blocked.into_iter().collect()))
}

pub(super) fn validate_blocked_edges_for_adjacency(
    map_id: u32,
    adjacency: &BTreeMap<u32, Vec<u32>>,
    blocked_edges: &[CanonicalBlockedEdge],
) -> Result<Vec<CanonicalBlockedEdge>, CommandError> {
    let mut blocked = BTreeSet::new();
    for &edge in blocked_edges {
        if edge.left >= edge.right
            || !adjacency
                .get(&edge.left)
                .is_some_and(|neighbors| neighbors.contains(&edge.right))
        {
            return Err(invalid_schema(format!(
                "地图 {map_id} 的阻断边 {}:{} 不是规范物理邻接",
                edge.left, edge.right
            )));
        }
        if !blocked.insert(edge) {
            return Err(invalid_schema(format!(
                "地图 {map_id} 重复声明阻断边 {}:{}",
                edge.left, edge.right
            )));
        }
    }
    Ok(blocked.into_iter().collect())
}

pub(super) fn validate_topology_state_for_write(
    map_id: u32,
    area_ids: &[u32],
    adjacency: &BTreeMap<u32, Vec<u32>>,
    blocked_edges: &[CanonicalBlockedEdge],
) -> Result<Vec<CanonicalBlockedEdge>, CommandError> {
    let area_set = area_ids.iter().copied().collect::<BTreeSet<_>>();
    if adjacency.len() != area_set.len()
        || adjacency.keys().any(|area_id| !area_set.contains(area_id))
    {
        return Err(invalid_schema(format!(
            "地图 {map_id} 的物理邻接键集合与地块集合不一致"
        )));
    }
    for (&area_id, neighbors) in adjacency {
        let mut unique = BTreeSet::new();
        for &neighbor in neighbors {
            if neighbor == area_id
                || !area_set.contains(&neighbor)
                || !unique.insert(neighbor)
                || !adjacency
                    .get(&neighbor)
                    .is_some_and(|reverse| reverse.contains(&area_id))
            {
                return Err(invalid_schema(format!(
                    "地图 {map_id} 地块 {area_id} 的物理邻接包含自环、越界、重复或不对称关系"
                )));
            }
        }
    }
    validate_blocked_edges_for_adjacency(map_id, adjacency, blocked_edges)
}

pub(super) fn parse_one_way_edges(map: &Map<String, Value>, adjacency: &BTreeMap<u32, Vec<u32>>) -> Result<Vec<domain::CanonicalDirectedEdge>, CommandError> {
    let mut edges: Vec<domain::CanonicalDirectedEdge> = match map.get("oneWayEdges") {
        Some(value) => serde_json::from_value(value.clone()).map_err(|error| invalid_schema(format!("oneWayEdges 无法解析：{error}")))?,
        None => Vec::new(),
    };
    domain::validate_one_way_edges(adjacency, &edges)?;
    edges.sort_unstable();
    Ok(edges)
}
