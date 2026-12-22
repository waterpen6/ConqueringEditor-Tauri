use super::*;

pub(super) fn battle_presentation_mutation_identities(
    before: &CanonicalBattlePresentationProject,
    after: &CanonicalBattlePresentationProject,
) -> Vec<BattlePresentationIdentity> {
    before
        .battles
        .iter()
        .map(|battle| (battle.series.as_str(), battle.level))
        .chain(
            after
                .battles
                .iter()
                .map(|battle| (battle.series.as_str(), battle.level)),
        )
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|(series, level)| {
            before
                .battles
                .iter()
                .find(|battle| battle.series == *series && battle.level == *level)
                != after
                    .battles
                    .iter()
                    .find(|battle| battle.series == *series && battle.level == *level)
        })
        .map(|(series, level)| BattlePresentationIdentity::new(series, level))
        .collect()
}

pub(super) fn army_mutation_identities(
    before: &CanonicalArmyDefinitionCatalog,
    after: &CanonicalArmyDefinitionCatalog,
) -> Vec<ArmyDefinitionIdentity> {
    fn definitions(
        catalog: &CanonicalArmyDefinitionCatalog,
    ) -> BTreeMap<(String, String), &domain::CanonicalArmyDefinition> {
        catalog
            .groups
            .iter()
            .flat_map(|group| {
                group.definitions.iter().map(|definition| {
                    (
                        (group.country_id.clone(), definition.army_type.clone()),
                        definition,
                    )
                })
            })
            .collect()
    }

    let global_rules_changed = before.combat_rules != after.combat_rules;
    let before = definitions(before);
    let after = definitions(after);
    before
        .keys()
        .chain(after.keys())
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|identity| global_rules_changed || before.get(identity) != after.get(identity))
        .map(|(country_id, army_type)| ArmyDefinitionIdentity::new(country_id, army_type))
        .collect()
}

pub(super) fn card_mutation_identities(
    before: &CanonicalCardDefinitionCatalog,
    after: &CanonicalCardDefinitionCatalog,
) -> Vec<CardDefinitionIdentity> {
    fn definitions(
        catalog: &CanonicalCardDefinitionCatalog,
    ) -> BTreeMap<
        (String, String, String, String),
        (&domain::CanonicalCardDefinition, usize),
    > {
        catalog
            .groups
            .iter()
            .flat_map(|group| {
                group.definitions.iter().enumerate().map(|(position, definition)| {
                    (
                        (
                            group.country_id.clone(),
                            definition.id.clone(),
                            definition.related_army_id.clone(),
                            definition.name.clone(),
                        ),
                        (definition, position),
                    )
                })
            })
            .collect()
    }

    let before = definitions(before);
    let after = definitions(after);
    before
        .keys()
        .chain(after.keys())
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|identity| before.get(identity) != after.get(identity))
        .map(|(country_id, id, related_army_id, name)| {
            CardDefinitionIdentity::new(country_id, id, related_army_id, name)
        })
        .collect()
}

pub(super) fn card_definition_by_identity(
    catalog: &CanonicalCardDefinitionCatalog,
    identity: &CardDefinitionIdentity,
) -> Result<(String, domain::CanonicalCardDefinition), CommandError> {
    let mut matches = catalog.groups.iter().flat_map(|group| {
        group
            .definitions
            .iter()
            .filter(move |definition| definition.identity(&group.country_id) == *identity)
            .map(move |definition| (group.country_id.clone(), definition.clone()))
    });
    let found = matches.next().ok_or_else(|| {
        CommandError::new(
            "CARD_VISUAL_IDENTITY_STALE",
            "carddef.xml 中找不到请求所绑定的精确卡片身份",
            false,
        )
        .field("cardIdentity")
    })?;
    if matches.next().is_some() {
        return Err(CommandError::new(
            "CARD_VISUAL_IDENTITY_AMBIGUOUS",
            "carddef.xml 中存在重复卡片身份，拒绝猜测图片写入目标",
            false,
        )
        .field("cardIdentity"));
    }
    Ok(found)
}

pub(super) fn card_visual_sprite_name(
    country_id: &str,
    definition: &domain::CanonicalCardDefinition,
) -> String {
    format!(
        "card_custom_{}_{}_{}.png",
        normalize_visual_resource_name(country_id),
        normalize_visual_resource_name(&definition.name),
        definition.id
    )
}

pub(super) fn card_visual_inner_sprite_name(sprite_name: &str) -> String {
    sprite_name
        .strip_suffix(".png")
        .map(|stem| format!("{stem}_inner.png"))
        .unwrap_or_else(|| format!("{sprite_name}_inner.png"))
}

pub(super) fn normalize_visual_resource_name(value: &str) -> String {
    let mut result = String::new();
    for unit in value.trim().to_lowercase().encode_utf16() {
        match unit {
            0x30..=0x39 | 0x61..=0x7a => {
                result.push(char::from_u32(u32::from(unit)).expect("ASCII UTF-16 单元有效"));
            }
            0x20 | 0x2d | 0x5f => {
                if !result.ends_with('_') {
                    result.push('_');
                }
            }
            _ => result.push_str(&format!("u{unit:x}")),
        }
    }
    let normalized = result.trim_matches('_');
    if normalized.is_empty() {
        "custom".into()
    } else {
        normalized.into()
    }
}

pub(super) fn card_visual_template_name(
    atlas: &adapters::CountryVisualAtlasContract,
    definition: &domain::CanonicalCardDefinition,
) -> Result<String, CommandError> {
    let theme = card_visual_theme(definition);
    let prepared = format!("card_template_{theme}.png");
    let mut candidates = vec![prepared];
    let current = if definition.image.is_empty() {
        definition.base_image.as_str()
    } else {
        definition.image.as_str()
    };
    if !current.is_empty() && !current.starts_with("card_custom_") {
        candidates.push(current.into());
    }
    let fallback_candidates: &[&str] = match theme {
            "navy" => &[
                "card_destroyer.png",
                "card_aircraftcarriers.png",
                "card_cruiser.png",
                "card_battleship.png",
            ],
            "airforce" => &[
                "card_airstrike.png",
                "card_bomber.png",
                "card_nuclearbomb.png",
                "card_airborneforce.png",
            ],
            "development" => &[
                "card_city.png",
                "card_landfort.png",
                "card_antiaircraft.png",
                "card_airport.png",
            ],
            "strategy" => &[
                "card_assaultart.png",
                "card_commander.png",
                "card_supplyline.png",
                "card_defendart.png",
            ],
            _ => &[
                "card_infantry.png",
                "card_armour.png",
                "card_artillery.png",
                "card_rocketlaunch.png",
            ],
        };
    candidates.extend(
        fallback_candidates
        .iter()
        .map(|candidate| (*candidate).to_owned()),
    );
    candidates
        .into_iter()
        .find(|candidate| atlas.sprites.contains_key(candidate))
        .ok_or_else(|| {
            CommandError::new(
                "CARD_VISUAL_TEMPLATE_UNAVAILABLE",
                format!("cardtex_hd Atlas 中没有可用于 {theme} 卡片的受信模板"),
                false,
            )
            .field("cardIdentity")
        })
}

pub(super) fn card_visual_theme(definition: &domain::CanonicalCardDefinition) -> &'static str {
    match definition.card_type.trim().to_ascii_lowercase().as_str() {
        "army" => "army",
        "navy" => "navy",
        "airforce" => "airforce",
        "development" => "development",
        "strategy" => "strategy",
        _ => {
            let related = definition.related_army_id.to_ascii_lowercase();
            if ["destroyer", "cruiser", "battleship", "carrier", "navy", "ship"]
                .iter()
                .any(|keyword| related.contains(keyword))
            {
                "navy"
            } else if ["air", "bomber", "fighter", "plane", "missile", "nuclear"]
                .iter()
                .any(|keyword| related.contains(keyword))
            {
                "airforce"
            } else {
                "army"
            }
        }
    }
}

pub(super) fn semantic_edit_state_matches(edit: &SemanticEdit, map: &CanonicalMap, use_after: bool) -> bool {
    let SemanticEditTarget::Map { edit, .. } = &edit.target else {
        return false;
    };
    match edit {
        MapSemanticEditTarget::Area {
            area_id,
            before,
            after,
        } => {
            map.areas.get(area_id)
                == Some(if use_after {
                    after.as_ref()
                } else {
                    before.as_ref()
                })
        }
        MapSemanticEditTarget::AreaBatch { before, after } => {
            let expected = if use_after { after } else { before };
            expected
                .iter()
                .all(|(area_id, area)| map.areas.get(area_id) == Some(area))
        }
        MapSemanticEditTarget::Passage { edge, before, after } => {
            map.passage_state(*edge) == if use_after { *after } else { *before }
        }
        MapSemanticEditTarget::BlockedEdge {
            edge,
            before_blocked,
            after_blocked,
        } => {
            let expected = if use_after {
                *after_blocked
            } else {
                *before_blocked
            };
            map.blocked_edges.contains(edge) == expected
                && map
                    .adjacency
                    .get(&edge.left)
                    .is_some_and(|neighbors| neighbors.contains(&edge.right))
                && map
                    .adjacency
                    .get(&edge.right)
                    .is_some_and(|neighbors| neighbors.contains(&edge.left))
        }
        MapSemanticEditTarget::PhysicalEdge {
            edge,
            before_direction,
            after_direction,
            before_connected,
            after_connected,
            before_blocked,
            after_blocked,
        } => {
            let expected_connected = if use_after {
                *after_connected
            } else {
                *before_connected
            };
            let expected_blocked = if use_after {
                *after_blocked
            } else {
                *before_blocked
            };
            let left_connected = map
                .adjacency
                .get(&edge.left)
                .is_some_and(|neighbors| neighbors.contains(&edge.right));
            let right_connected = map
                .adjacency
                .get(&edge.right)
                .is_some_and(|neighbors| neighbors.contains(&edge.left));
            map.passage_state(*edge).direction == (if use_after { *after_direction } else { *before_direction })
                && left_connected == expected_connected
                && right_connected == expected_connected
                && map.blocked_edges.contains(edge) == expected_blocked
        }
        MapSemanticEditTarget::RasterCells {
            changes,
            before_areas,
            after_areas,
        } => {
            let expected_areas = if use_after { after_areas } else { before_areas };
            changes.iter().all(|change| {
                map.area_ids.get(change.index as usize)
                    == Some(if use_after {
                        &change.after
                    } else {
                        &change.before
                    })
            }) && expected_areas
                .iter()
                .all(|(area_id, area)| map.areas.get(area_id) == Some(area))
        }
        MapSemanticEditTarget::Resize { before, after } => {
            map == if use_after { after.as_ref() } else { before.as_ref() }
        }
        MapSemanticEditTarget::WrapX { before, after } => {
            map.wrap_x == Some(if use_after { *after } else { *before })
        }
        MapSemanticEditTarget::Presentation { before, after } => {
            map.presentation.as_ref()
                == Some(if use_after {
                    after.as_ref()
                } else {
                    before.as_ref()
                })
        }
        MapSemanticEditTarget::Annotations {
            before,
            after,
            before_assets,
            after_assets,
        } => {
            &map.annotations == if use_after { after } else { before }
                && &map.annotation_assets
                    == if use_after { after_assets } else { before_assets }
        }
        MapSemanticEditTarget::PresentationAsset {
            target,
            relative_path,
            ..
        } => map
            .presentation
            .as_ref()
            .and_then(|presentation| target.resolve(presentation))
            .is_some_and(|asset| asset.file == *relative_path),
    }
}

pub(super) fn topology_edit_source<'a>(
    imported_packages: &'a BTreeMap<String, ImportedPackage>,
    import_id: &str,
    map_id: u32,
    left_area_id: u32,
    right_area_id: u32,
) -> Result<TopologyEditSource<'a>, CommandError> {
    validate_import_id(import_id)?;
    if left_area_id == right_area_id {
        return Err(
            CommandError::new("INVALID_COMMAND", "拓扑编辑必须选择两个不同地块", false)
                .field("rightAreaId"),
        );
    }
    let edge = CanonicalBlockedEdge {
        left: left_area_id.min(right_area_id),
        right: left_area_id.max(right_area_id),
    };
    let imported = imported_packages.get(import_id).ok_or_else(|| {
        CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false).field("importId")
    })?;
    if !imported.contract.supports_topology_edit(map_id) {
        return Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            "该地图的邻接或阻断边依赖兼容规范化，禁止把预览结果写回",
            false,
        )
        .field("mapId"));
    }
    let map = imported.maps.get(&map_id).ok_or_else(|| {
        CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
    })?;
    for (area_id, field) in [(left_area_id, "leftAreaId"), (right_area_id, "rightAreaId")] {
        if !map.areas.contains_key(&area_id) {
            return Err(CommandError::new(
                "UNKNOWN_AREA",
                format!("所选地图不包含地块 {area_id}"),
                false,
            )
            .field(field));
        }
        if !map.adjacency.contains_key(&area_id) {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("规范拓扑缺少地块 {area_id} 的邻接列表"),
                false,
            ));
        }
    }
    let left_connected = map.adjacency[&edge.left].contains(&edge.right);
    let right_connected = map.adjacency[&edge.right].contains(&edge.left);
    if left_connected != right_connected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("地块 {} 与 {} 的物理邻接不对称", edge.left, edge.right),
            false,
        ));
    }
    Ok(TopologyEditSource {
        map,
        edge,
        connected: left_connected,
    })
}

pub(super) fn dirty_chunks_for_areas(
    viewport_index: &ViewportIndex,
    area_ids: &[u32],
) -> Result<Vec<DirtyChunk>, CommandError> {
    let mut coordinates = BTreeSet::new();
    for &area_id in area_ids {
        for chunk in viewport_index.dirty_chunks_for_area(area_id)? {
            coordinates.insert((chunk.map_id, chunk.chunk_x, chunk.chunk_y));
        }
    }
    Ok(coordinates
        .into_iter()
        .map(|(map_id, chunk_x, chunk_y)| DirtyChunk {
            map_id,
            chunk_x,
            chunk_y,
        })
        .collect())
}

pub(super) fn project_matches_topology_edit(
    current: &BTreeMap<u32, CanonicalMap>,
    candidate: &BTreeMap<u32, CanonicalMap>,
    edited_map_id: u32,
    expected_adjacency: &BTreeMap<u32, Vec<u32>>,
    expected_blocked_edges: &[CanonicalBlockedEdge],
    expected_one_way_edges: &[domain::CanonicalDirectedEdge],
) -> bool {
    current.len() == candidate.len()
        && current.iter().all(|(map_id, current_map)| {
            let Some(candidate_map) = candidate.get(map_id) else {
                return false;
            };
            if *map_id != edited_map_id {
                return current_map == candidate_map;
            }
            current_map.map_id == candidate_map.map_id
                && current_map.name == candidate_map.name
                && current_map.width == candidate_map.width
                && current_map.height == candidate_map.height
                && current_map.grid_size == candidate_map.grid_size
                && current_map.wrap_x == candidate_map.wrap_x
                && current_map.area_ids == candidate_map.area_ids
                && current_map.areas == candidate_map.areas
                && &candidate_map.adjacency == expected_adjacency
                && candidate_map.blocked_edges == expected_blocked_edges
                && candidate_map.one_way_edges == expected_one_way_edges
                && current_map.labels == candidate_map.labels
                && current_map.annotations == candidate_map.annotations
                && current_map.annotation_assets == candidate_map.annotation_assets
                && current_map.presentation == candidate_map.presentation
        })
}

pub(super) fn project_matches_raster_edit(
    current: &BTreeMap<u32, CanonicalMap>,
    candidate: &BTreeMap<u32, CanonicalMap>,
    edited_map_id: u32,
    expected_map: &CanonicalMap,
) -> bool {
    current.len() == candidate.len()
        && current.iter().all(|(map_id, current_map)| {
            candidate.get(map_id).is_some_and(|candidate_map| {
                if *map_id == edited_map_id {
                    candidate_map == expected_map
                } else {
                    candidate_map == current_map
                }
            })
        })
}

pub(super) fn project_matches_single_map_edit(
    current: &BTreeMap<u32, CanonicalMap>,
    candidate: &BTreeMap<u32, CanonicalMap>,
    edited_map_id: u32,
    expected_map: &CanonicalMap,
) -> bool {
    current.len() == candidate.len()
        && current.iter().all(|(map_id, current_map)| {
            let Some(candidate_map) = candidate.get(map_id) else {
                return false;
            };
            if *map_id == edited_map_id {
                candidate_map == expected_map
            } else {
                candidate_map == current_map
            }
        })
}

pub(super) fn scenario_area_snapshots_match(
    scenario: &CanonicalScenario,
    expected: &BTreeMap<u32, Option<CanonicalScenarioArea>>,
) -> bool {
    expected
        .iter()
        .all(|(area_id, area)| scenario.areas.get(area_id) == area.as_ref())
}

pub(super) fn history_conflict(message: impl Into<String>) -> CommandError {
    CommandError::new("HISTORY_STATE_CONFLICT", message, false)
}

pub(super) fn viewport_topologies_match(
    current: &BTreeMap<u32, CanonicalMap>,
    candidate: &BTreeMap<u32, CanonicalMap>,
    spatial_mutation: SpatialMutation,
) -> bool {
    current.len() == candidate.len()
        && current.iter().all(|(map_id, current_map)| {
            candidate.get(map_id).is_some_and(|candidate_map| {
                let resizing = matches!(
                    spatial_mutation,
                    SpatialMutation::Resize {
                        map_id: edited_map_id
                    } if edited_map_id == *map_id
                );
                current_map.map_id == candidate_map.map_id
                    && (resizing || current_map.width == candidate_map.width)
                    && (resizing || current_map.height == candidate_map.height)
                    && current_map.grid_size == candidate_map.grid_size
                    && (current_map.wrap_x == candidate_map.wrap_x
                        || matches!(
                            spatial_mutation,
                            SpatialMutation::MapWrapX {
                                map_id: edited_map_id
                            } if edited_map_id == *map_id
                        ))
                    && (current_map.area_ids == candidate_map.area_ids
                        || matches!(
                            spatial_mutation,
                            SpatialMutation::Raster {
                                map_id: edited_map_id
                            } if edited_map_id == *map_id
                        ) || resizing)
                    && (resizing || current_map.labels == candidate_map.labels)
                    && current_map.areas.keys().eq(candidate_map.areas.keys())
            })
        })
}

pub(super) fn normalize_raster_runs(
    runs: &[RasterCellRun],
    cell_count: usize,
) -> Result<Vec<u32>, CommandError> {
    if runs.is_empty() {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "栅格编辑至少需要一个连续单元区间",
            false,
        )
        .field("runs"));
    }
    if runs.len() > MAX_RASTER_RUNS {
        return Err(CommandError::new(
            "COMMAND_LIMIT_EXCEEDED",
            format!("单次栅格编辑最多接受 {MAX_RASTER_RUNS} 个区间"),
            false,
        )
        .field("runs"));
    }
    let mut previous_end = None;
    let mut total = 0usize;
    let mut indices = Vec::new();
    for run in runs {
        if run.length == 0 {
            return Err(
                CommandError::new("INVALID_COMMAND", "栅格区间长度必须大于 0", false).field("runs"),
            );
        }
        let end = run.start.checked_add(run.length).ok_or_else(|| {
            CommandError::new("INVALID_COMMAND", "栅格区间末端溢出 u32", false).field("runs")
        })?;
        if previous_end.is_some_and(|previous| run.start <= previous) {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "栅格区间必须严格递增、互不重叠，并合并相邻区间",
                false,
            )
            .field("runs"));
        }
        if end as usize > cell_count {
            return Err(
                CommandError::new("INVALID_COMMAND", "栅格区间超出地图单元范围", false)
                    .field("runs"),
            );
        }
        total = total.checked_add(run.length as usize).ok_or_else(|| {
            CommandError::new("COMMAND_LIMIT_EXCEEDED", "栅格单元数量计算溢出", false).field("runs")
        })?;
        if total > MAX_RASTER_CELLS {
            return Err(CommandError::new(
                "COMMAND_LIMIT_EXCEEDED",
                format!("单次栅格编辑最多接受 {MAX_RASTER_CELLS} 个单元"),
                false,
            )
            .field("runs"));
        }
        indices.extend(run.start..end);
        previous_end = Some(end);
    }
    Ok(indices)
}

pub(super) fn validate_and_recompute_affected_raster_geometry(
    map: &mut CanonicalMap,
    affected_area_ids: &BTreeSet<u32>,
) -> Result<(), CommandError> {
    if let Some(wrap_x) = map.wrap_x {
        validate_affected_raster_connectivity(map, affected_area_ids, wrap_x)?;
        return recompute_affected_raster_bounds(map, affected_area_ids, wrap_x);
    }

    let mut without_wrap = map.clone();
    let without_wrap_result =
        validate_affected_raster_connectivity(&without_wrap, affected_area_ids, false).and_then(
            |()| recompute_affected_raster_bounds(&mut without_wrap, affected_area_ids, false),
        );
    let mut with_wrap = map.clone();
    let with_wrap_result =
        validate_affected_raster_connectivity(&with_wrap, affected_area_ids, true).and_then(|()| {
            recompute_affected_raster_bounds(&mut with_wrap, affected_area_ids, true)
        });

    match (without_wrap_result, with_wrap_result) {
        (Ok(()), Ok(())) => {
            let geometry_matches = affected_area_ids.iter().all(|area_id| {
                without_wrap.areas.get(area_id).map(|area| area.bounds)
                    == with_wrap.areas.get(area_id).map(|area| area.bounds)
            });
            if !geometry_matches {
                return Err(ambiguous_raster_wrap());
            }
            for area_id in affected_area_ids {
                let bounds = without_wrap
                    .areas
                    .get(area_id)
                    .ok_or_else(|| CommandError::internal("栅格范围引用了不存在的规范地块"))?
                    .bounds;
                map.areas
                    .get_mut(area_id)
                    .ok_or_else(|| CommandError::internal("栅格范围引用了不存在的规范地块"))?
                    .bounds = bounds;
            }
            Ok(())
        }
        (Err(error), Err(_)) => Err(error),
        _ => Err(ambiguous_raster_wrap()),
    }
}

pub(super) fn ambiguous_raster_wrap() -> CommandError {
    CommandError::new(
        "RASTER_WRAP_X_AMBIGUOUS",
        "地图未声明 wrapX；本次栅格编辑在水平循环与不循环解释下的连通性或边界不同",
        false,
    )
    .field("runs")
}

pub(super) fn validate_affected_raster_connectivity(
    map: &CanonicalMap,
    affected_area_ids: &BTreeSet<u32>,
    wrap_x: bool,
) -> Result<(), CommandError> {
    let grid_width = (map.width / u32::from(map.grid_size)) as usize;
    let grid_height = (map.height / u32::from(map.grid_size)) as usize;
    let mut visited = vec![false; map.area_ids.len()];
    let mut seen_components = BTreeSet::new();
    let mut stack = Vec::new();
    for start in 0..map.area_ids.len() {
        let area_id = map.area_ids[start];
        if area_id < 0 || !affected_area_ids.contains(&(area_id as u32)) || visited[start] {
            continue;
        }
        if !seen_components.insert(area_id as u32) {
            return Err(CommandError::new(
                "LOSSY_EDIT_BLOCKED",
                format!("栅格编辑会把地块 {area_id} 分裂为多个不连通区域"),
                false,
            )
            .field("runs"));
        }
        visited[start] = true;
        stack.push(start);
        while let Some(index) = stack.pop() {
            let x = index % grid_width;
            let y = index / grid_width;
            if y > 0 {
                visit_raster_neighbor(map, area_id, index - grid_width, &mut visited, &mut stack);
            }
            if y + 1 < grid_height {
                visit_raster_neighbor(map, area_id, index + grid_width, &mut visited, &mut stack);
            }
            if x > 0 {
                visit_raster_neighbor(map, area_id, index - 1, &mut visited, &mut stack);
            } else if wrap_x && grid_width > 1 {
                visit_raster_neighbor(
                    map,
                    area_id,
                    index + grid_width - 1,
                    &mut visited,
                    &mut stack,
                );
            }
            if x + 1 < grid_width {
                visit_raster_neighbor(map, area_id, index + 1, &mut visited, &mut stack);
            } else if wrap_x && grid_width > 1 {
                visit_raster_neighbor(
                    map,
                    area_id,
                    index + 1 - grid_width,
                    &mut visited,
                    &mut stack,
                );
            }
        }
    }
    if seen_components.len() != affected_area_ids.len() {
        return Err(CommandError::new(
            "LOSSY_EDIT_BLOCKED",
            "栅格编辑会让至少一个受影响地块失去全部单元",
            false,
        )
        .field("runs"));
    }
    Ok(())
}

pub(super) fn visit_raster_neighbor(
    map: &CanonicalMap,
    area_id: i16,
    index: usize,
    visited: &mut [bool],
    stack: &mut Vec<usize>,
) {
    if !visited[index] && map.area_ids[index] == area_id {
        visited[index] = true;
        stack.push(index);
    }
}

#[derive(Debug)]
pub(super) struct RasterExtent {
    pub(super) min_y: u32,
    pub(super) max_y: u32,
    pub(super) columns: BTreeSet<u32>,
}

pub(super) fn recompute_affected_raster_bounds(
    map: &mut CanonicalMap,
    affected_area_ids: &BTreeSet<u32>,
    wrap_x: bool,
) -> Result<(), CommandError> {
    let grid_width = map.width / u32::from(map.grid_size);
    let mut extents = BTreeMap::<u32, RasterExtent>::new();
    for (index, &area_id) in map.area_ids.iter().enumerate() {
        if area_id < 0 || !affected_area_ids.contains(&(area_id as u32)) {
            continue;
        }
        let x = index as u32 % grid_width;
        let y = index as u32 / grid_width;
        let extent = extents
            .entry(area_id as u32)
            .or_insert_with(|| RasterExtent {
                min_y: y,
                max_y: y,
                columns: BTreeSet::new(),
            });
        extent.min_y = extent.min_y.min(y);
        extent.max_y = extent.max_y.max(y);
        extent.columns.insert(x);
    }

    let grid_size = u32::from(map.grid_size);
    for area_id in affected_area_ids {
        let extent = extents.get(area_id).ok_or_else(|| {
            CommandError::new(
                "LOSSY_EDIT_BLOCKED",
                format!("栅格编辑会让地块 {area_id} 失去全部单元"),
                false,
            )
            .field("runs")
        })?;
        let (start_x, width_cells) = if wrap_x {
            wrapped_column_span(&extent.columns, grid_width)
        } else {
            let start = *extent.columns.first().expect("非空栅格范围必须包含列");
            let end = *extent.columns.last().expect("非空栅格范围必须包含列");
            (start, end - start + 1)
        };
        let area = map
            .areas
            .get_mut(area_id)
            .ok_or_else(|| CommandError::internal("栅格范围引用了不存在的规范地块"))?;
        area.bounds = CanonicalRect {
            x: f64::from(start_x * grid_size),
            y: f64::from(extent.min_y * grid_size),
            width: f64::from(width_cells * grid_size),
            height: f64::from((extent.max_y - extent.min_y + 1) * grid_size),
        };
    }
    Ok(())
}

pub(super) fn wrapped_column_span(columns: &BTreeSet<u32>, column_count: u32) -> (u32, u32) {
    let ordered = columns.iter().copied().collect::<Vec<_>>();
    let mut largest_gap = 0;
    let mut start = ordered[0];
    for index in 0..ordered.len() {
        let current = ordered[index];
        let next = ordered[(index + 1) % ordered.len()];
        let gap = (next + column_count - current - 1) % column_count;
        if gap > largest_gap {
            largest_gap = gap;
            start = next;
        }
    }
    (start, column_count - largest_gap)
}
