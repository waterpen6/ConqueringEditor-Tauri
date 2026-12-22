use super::*;

pub(super) fn rebuild_map_edit(
    common: &CommonDescriptor,
    descriptor: &Value,
    before_resource: &ProjectSessionResource,
    after_resource: &ProjectSessionResource,
    before_path: &Path,
    after_path: &Path,
) -> Result<SemanticEditTarget, CommandError> {
    let descriptor: MapDescriptor =
        serde_json::from_value(descriptor.clone()).map_err(|_| invalid_history())?;
    if descriptor.schema_version != 1
        || descriptor.kind != common.kind
        || descriptor.import_id != common.import_id
    {
        return Err(invalid_history());
    }
    let has_asset_evidence = descriptor.target.is_some()
        || descriptor.relative_path.is_some()
        || descriptor.before_sha256.is_some()
        || descriptor.after_sha256.is_some();
    if common.kind != "map-presentation-asset" && has_asset_evidence {
        return Err(invalid_history());
    }
    let has_wrap_x_evidence =
        descriptor.before_wrap_x.is_some() || descriptor.after_wrap_x.is_some();
    if common.kind != "map-wrap-x" && has_wrap_x_evidence {
        return Err(invalid_history());
    }
    let (before_contract, before_maps) =
        inspect_project_artifact_working_copy(before_path, &before_resource.format)?;
    let (after_contract, after_maps) =
        inspect_project_artifact_working_copy(after_path, &after_resource.format)?;
    if !before_contract.same_project_identity(&after_contract) {
        return Err(invalid_history());
    }
    let all_maps_unchanged = before_maps == after_maps;
    let before = map_by_id(&before_maps, descriptor.map_id)?;
    let after = map_by_id(&after_maps, descriptor.map_id)?;
    let baseline_index = ViewportIndex::build(&before, 1)?;
    let (dirty_chunks, edit) = match common.kind.as_str() {
        "map-area" => {
            if descriptor.left_area_id.is_some()
                || descriptor.right_area_id.is_some()
                || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
            {
                return Err(invalid_history());
            }
            let area_id = descriptor.area_id.ok_or_else(invalid_history)?;
            let before_area = before
                .areas
                .get(&area_id)
                .cloned()
                .ok_or_else(invalid_history)?;
            let after_area = after
                .areas
                .get(&area_id)
                .cloned()
                .ok_or_else(invalid_history)?;
            if before_area == after_area {
                return Err(invalid_history());
            }
            (
                baseline_index.dirty_chunks_for_area(area_id)?,
                MapSemanticEditTarget::Area {
                    area_id,
                    before: Box::new(before_area),
                    after: Box::new(after_area),
                },
            )
        }
        "map-area-economy-batch" | "map-area-terrain-batch" | "map-area-movement-cost-batch" | "map-area-unit-capacity-batch" | "map-area-combat-bonus-batch" => {
            if descriptor.area_id.is_some()
                || descriptor.left_area_id.is_some()
                || descriptor.right_area_id.is_some()
                || descriptor.changed_cell_count.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
                || descriptor.affected_area_ids.is_empty()
                || descriptor.affected_area_ids.len() > MAX_NATIVE_AREA_COUNT as usize
                || descriptor
                    .affected_area_ids
                    .windows(2)
                    .any(|pair| pair[0] >= pair[1])
            {
                return Err(invalid_history());
            }
            let area_ids = descriptor
                .affected_area_ids
                .iter()
                .copied()
                .collect::<BTreeSet<_>>();
            let before_areas = selected_areas(&before.areas, &area_ids)?;
            let after_areas = selected_areas(&after.areas, &area_ids)?;
            let mut expected_after = before.clone();
            for area_id in &descriptor.affected_area_ids {
                let before_area = before_areas.get(area_id).ok_or_else(invalid_history)?;
                let after_area = after_areas.get(area_id).ok_or_else(invalid_history)?;
                let mut expected_area = before_area.clone();
                if descriptor.kind == "map-area-terrain-batch" {
                    if before_area.visual_terrain.is_none() && after_area.visual_terrain.is_some() {
                        expected_area.visual_terrain = Some(before_area.terrain);
                    }
                    expected_area.terrain = after_area.terrain;
                } else if descriptor.kind == "map-area-movement-cost-batch" {
                    expected_area.movement_cost = after_area.movement_cost;
                } else if descriptor.kind == "map-area-unit-capacity-batch" {
                    expected_area.unit_capacity = after_area.unit_capacity;
                } else if descriptor.kind == "map-area-combat-bonus-batch" {
                    expected_area.attack_bonus = after_area.attack_bonus;
                    expected_area.defense_bonus = after_area.defense_bonus;
                } else {
                    expected_area.area_type = after_area.area_type;
                    expected_area.tax = after_area.tax;
                    expected_area.industry = after_area.industry;
                }
                if before_area == after_area || &expected_area != after_area {
                    return Err(invalid_history());
                }
                expected_after.areas.insert(*area_id, after_area.clone());
            }
            if expected_after != after {
                return Err(invalid_history());
            }
            (
                crate::dirty_chunks_for_areas(&baseline_index, &descriptor.affected_area_ids)?,
                MapSemanticEditTarget::AreaBatch {
                    before: before_areas,
                    after: after_areas,
                },
            )
        }
        "map-passage" => {
            if descriptor.area_id.is_some() || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some() || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some() || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
            { return Err(invalid_history()); }
            let edge = CanonicalBlockedEdge {
                left: descriptor.left_area_id.ok_or_else(invalid_history)?,
                right: descriptor.right_area_id.ok_or_else(invalid_history)?,
            };
            if edge.left >= edge.right || symmetric_edge_state(&before, edge) != Some(true)
                || symmetric_edge_state(&after, edge) != Some(true)
            { return Err(invalid_history()); }
            let before_state = before.passage_state(edge);
            let after_state = after.passage_state(edge);
            let mut expected_after = before.clone();
            expected_after.set_passage_state(edge, after_state);
            if before_state == after_state || expected_after != after { return Err(invalid_history()); }
            (crate::dirty_chunks_for_areas(&baseline_index, &[edge.left, edge.right])?,
                MapSemanticEditTarget::Passage { edge, before: before_state, after: after_state })
        }
        "map-blocked-edge" => {
            if descriptor.area_id.is_some()
                || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
            {
                return Err(invalid_history());
            }
            let edge = CanonicalBlockedEdge {
                left: descriptor.left_area_id.ok_or_else(invalid_history)?,
                right: descriptor.right_area_id.ok_or_else(invalid_history)?,
            };
            if edge.left >= edge.right
                || symmetric_edge_state(&before, edge) != Some(true)
                || symmetric_edge_state(&after, edge) != Some(true)
            {
                return Err(invalid_history());
            }
            let before_blocked = before.blocked_edges.contains(&edge);
            let after_blocked = after.blocked_edges.contains(&edge);
            if before_blocked == after_blocked {
                return Err(invalid_history());
            }
            let mut expected_after = before.clone();
            set_blocked_edge_state(&mut expected_after.blocked_edges, edge, after_blocked);
            if expected_after != after {
                return Err(invalid_history());
            }
            (
                crate::dirty_chunks_for_areas(&baseline_index, &[edge.left, edge.right])?,
                MapSemanticEditTarget::BlockedEdge {
                    edge,
                    before_blocked,
                    after_blocked,
                },
            )
        }
        "map-physical-edge" => {
            if descriptor.area_id.is_some()
                || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some()
            {
                return Err(invalid_history());
            }
            let edge = CanonicalBlockedEdge {
                left: descriptor.left_area_id.ok_or_else(invalid_history)?,
                right: descriptor.right_area_id.ok_or_else(invalid_history)?,
            };
            let before_connected = descriptor.before_connected.ok_or_else(invalid_history)?;
            let after_connected = descriptor.after_connected.ok_or_else(invalid_history)?;
            let before_blocked = descriptor.before_blocked.ok_or_else(invalid_history)?;
            let after_blocked = descriptor.after_blocked.ok_or_else(invalid_history)?;
            if edge.left >= edge.right
                || before_connected == after_connected
                || (!before_connected && before_blocked)
                || (!after_connected && after_blocked)
                || symmetric_edge_state(&before, edge) != Some(before_connected)
                || symmetric_edge_state(&after, edge) != Some(after_connected)
                || before.blocked_edges.contains(&edge) != before_blocked
                || after.blocked_edges.contains(&edge) != after_blocked
            {
                return Err(invalid_history());
            }
            let mut expected_after = before.clone();
            set_physical_edge_state(&mut expected_after.adjacency, edge, after_connected)?;
            expected_after.set_passage_state(edge, after.passage_state(edge));
            if expected_after != after {
                return Err(invalid_history());
            }
            (
                crate::dirty_chunks_for_areas(&baseline_index, &[edge.left, edge.right])?,
                MapSemanticEditTarget::PhysicalEdge {
                    edge,
                    before_direction: before.passage_state(edge).direction,
                    after_direction: after.passage_state(edge).direction,
                    before_connected,
                    after_connected,
                    before_blocked,
                    after_blocked,
                },
            )
        }
        "map-raster-cells" => {
            if descriptor.area_id.is_some()
                || descriptor.left_area_id.is_some()
                || descriptor.right_area_id.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
            {
                return Err(invalid_history());
            }
            if before.area_ids.len() != after.area_ids.len() {
                return Err(invalid_history());
            }
            let changes = before
                .area_ids
                .iter()
                .zip(&after.area_ids)
                .enumerate()
                .filter(|(_, (left, right))| left != right)
                .map(|(index, (&before, &after))| {
                    Ok(RasterCellChange {
                        index: u32::try_from(index).map_err(|_| invalid_history())?,
                        before,
                        after,
                    })
                })
                .collect::<Result<Vec<_>, CommandError>>()?;
            if changes.is_empty()
                || changes.len() > crate::MAX_RASTER_CELLS
                || descriptor.changed_cell_count != Some(changes.len())
            {
                return Err(invalid_history());
            }
            let actual_area_ids = changes
                .iter()
                .flat_map(|change| [change.before, change.after])
                .filter(|area_id| *area_id >= 0)
                .map(|area_id| area_id as u32)
                .collect::<BTreeSet<_>>();
            if actual_area_ids.iter().copied().collect::<Vec<_>>() != descriptor.affected_area_ids {
                return Err(invalid_history());
            }
            let before_areas = selected_areas(&before.areas, &actual_area_ids)?;
            let after_areas = selected_areas(&after.areas, &actual_area_ids)?;
            let indices = changes
                .iter()
                .map(|change| change.index)
                .collect::<Vec<_>>();
            (
                baseline_index.dirty_chunks_for_cell_indices(&indices)?,
                MapSemanticEditTarget::RasterCells {
                    changes: changes.into_boxed_slice(),
                    before_areas,
                    after_areas,
                },
            )
        }
        "map-wrap-x" => {
            if descriptor.area_id.is_some()
                || descriptor.left_area_id.is_some()
                || descriptor.right_area_id.is_some()
                || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
                || !descriptor.dirty_chunks.is_empty()
            {
                return Err(invalid_history());
            }
            let before_wrap_x = descriptor.before_wrap_x.ok_or_else(invalid_history)?;
            let after_wrap_x = descriptor.after_wrap_x.ok_or_else(invalid_history)?;
            if before_wrap_x == after_wrap_x
                || before.wrap_x != Some(before_wrap_x)
                || after.wrap_x != Some(after_wrap_x)
            {
                return Err(invalid_history());
            }
            let mut expected_after = before.clone();
            expected_after.wrap_x = Some(after_wrap_x);
            if expected_after != after {
                return Err(invalid_history());
            }
            (
                Vec::new(),
                MapSemanticEditTarget::WrapX {
                    before: before_wrap_x,
                    after: after_wrap_x,
                },
            )
        }
        "map-presentation" => {
            if descriptor.area_id.is_some()
                || descriptor.left_area_id.is_some()
                || descriptor.right_area_id.is_some()
                || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
                || !descriptor.dirty_chunks.is_empty()
            {
                return Err(invalid_history());
            }
            let before_presentation = before
                .presentation
                .as_ref()
                .cloned()
                .ok_or_else(invalid_history)?;
            let after_presentation = after
                .presentation
                .as_ref()
                .cloned()
                .ok_or_else(invalid_history)?;
            if before_presentation == after_presentation {
                return Err(invalid_history());
            }
            let mut expected_after = before.clone();
            expected_after.presentation = Some(after_presentation.clone());
            if expected_after != after {
                return Err(invalid_history());
            }
            (
                Vec::new(),
                MapSemanticEditTarget::Presentation {
                    before: Box::new(before_presentation),
                    after: Box::new(after_presentation),
                },
            )
        }
        "map-annotations" => {
            if descriptor.area_id.is_some()
                || descriptor.left_area_id.is_some()
                || descriptor.right_area_id.is_some()
                || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
                || !descriptor.dirty_chunks.is_empty()
            {
                return Err(invalid_history());
            }
            if before.annotations == after.annotations
                && before.annotation_assets == after.annotation_assets
            {
                return Err(invalid_history());
            }
            let mut expected_after = before.clone();
            expected_after.annotations = after.annotations.clone();
            expected_after.annotation_assets = after.annotation_assets.clone();
            if expected_after != after {
                return Err(invalid_history());
            }
            (
                Vec::new(),
                MapSemanticEditTarget::Annotations {
                    before: before.annotations.clone(),
                    after: after.annotations.clone(),
                    before_assets: before.annotation_assets.clone(),
                    after_assets: after.annotation_assets.clone(),
                },
            )
        }
        "map-presentation-asset" => {
            if descriptor.area_id.is_some()
                || descriptor.left_area_id.is_some()
                || descriptor.right_area_id.is_some()
                || !descriptor.affected_area_ids.is_empty()
                || descriptor.changed_cell_count.is_some()
                || descriptor.before_connected.is_some()
                || descriptor.after_connected.is_some()
                || descriptor.before_blocked.is_some()
                || descriptor.after_blocked.is_some()
                || !descriptor.dirty_chunks.is_empty()
                || !all_maps_unchanged
            {
                return Err(invalid_history());
            }
            let target = descriptor.target.clone().ok_or_else(invalid_history)?;
            let relative_path = descriptor
                .relative_path
                .as_deref()
                .filter(|path| !path.is_empty())
                .ok_or_else(invalid_history)?;
            let before_sha256 = descriptor
                .before_sha256
                .as_deref()
                .filter(|digest| valid_sha256(digest))
                .ok_or_else(invalid_history)?;
            let after_sha256 = descriptor
                .after_sha256
                .as_deref()
                .filter(|digest| valid_sha256(digest))
                .ok_or_else(invalid_history)?;
            if before_sha256 == after_sha256 {
                return Err(invalid_history());
            }
            let before_evidence = inspect_project_presentation_asset(
                before_path,
                &before_contract,
                &before,
                &target,
            )
            .map_err(|_| invalid_history())?;
            let after_evidence = inspect_project_presentation_asset(
                after_path,
                &after_contract,
                &after,
                &target,
            )
            .map_err(|_| invalid_history())?;
            if before_evidence.relative_path != relative_path
                || after_evidence.relative_path != relative_path
                || before_evidence.sha256 != before_sha256
                || after_evidence.sha256 != after_sha256
                || before_evidence.reference_count != 1
                || after_evidence.reference_count != 1
                || project_artifact_changed_files(&before_contract, &after_contract)
                    != Some(BTreeSet::from([relative_path.to_owned()]))
            {
                return Err(invalid_history());
            }
            (
                Vec::new(),
                MapSemanticEditTarget::PresentationAsset {
                    target,
                    relative_path: relative_path.to_owned(),
                    before_sha256: before_sha256.to_owned(),
                    after_sha256: after_sha256.to_owned(),
                },
            )
        }
        _ => return Err(invalid_history()),
    };
    if dirty_chunks != descriptor.dirty_chunks {
        return Err(invalid_history());
    }
    Ok(SemanticEditTarget::Map {
        map_id: descriptor.map_id,
        before_contract: Box::new(before_contract),
        after_contract: Box::new(after_contract),
        dirty_chunks,
        edit,
    })
}

pub(super) fn symmetric_edge_state(map: &domain::CanonicalMap, edge: CanonicalBlockedEdge) -> Option<bool> {
    let left = map.adjacency.get(&edge.left)?.contains(&edge.right);
    let right = map.adjacency.get(&edge.right)?.contains(&edge.left);
    (left == right).then_some(left)
}

pub(super) fn set_physical_edge_state(
    adjacency: &mut BTreeMap<u32, Vec<u32>>,
    edge: CanonicalBlockedEdge,
    connected: bool,
) -> Result<(), CommandError> {
    for (area_id, neighbor) in [(edge.left, edge.right), (edge.right, edge.left)] {
        let neighbors = adjacency.get_mut(&area_id).ok_or_else(invalid_history)?;
        if connected {
            if !neighbors.contains(&neighbor) {
                neighbors.push(neighbor);
                neighbors.sort_unstable();
            }
        } else {
            neighbors.retain(|candidate| *candidate != neighbor);
        }
    }
    Ok(())
}

pub(super) fn set_blocked_edge_state(
    blocked_edges: &mut Vec<CanonicalBlockedEdge>,
    edge: CanonicalBlockedEdge,
    blocked: bool,
) {
    if blocked {
        if !blocked_edges.contains(&edge) {
            blocked_edges.push(edge);
            blocked_edges.sort_unstable();
        }
    } else {
        blocked_edges.retain(|candidate| *candidate != edge);
    }
}
