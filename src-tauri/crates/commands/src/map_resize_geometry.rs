use super::*;

pub(super) fn validate_and_recompute(
    source: &CanonicalMap,
    target: &mut CanonicalMap,
    areas: &BTreeSet<u32>,
) -> Result<(), CommandError> {
    if let Some(wrap) = source.wrap_x {
        preserve_components(source, target, wrap)?;
        return recompute_affected_raster_bounds(target, areas, wrap);
    }
    
    preserve_components(source, target, false)?;
    preserve_components(source, target, true)?;
    recompute_affected_raster_bounds(target, areas, false)?;
    let mut wrapped = target.clone();
    recompute_affected_raster_bounds(&mut wrapped, areas, true)?;
    if areas
        .iter()
        .any(|id| target.areas[id].bounds != wrapped.areas[id].bounds)
    {
        return Err(ambiguous_raster_wrap());
    }
    Ok(())
}

fn preserve_components(
    source: &CanonicalMap,
    target: &CanonicalMap,
    wrap: bool,
) -> Result<(), CommandError> {
    let mut labels = vec![0u32; source.area_ids.len()];
    let mut count = 0u32;
    let mut stack = Vec::new();
    let mut source_edges = BTreeSet::new();
    let mut target_edges = BTreeSet::new();
    let sw = (source.width / u32::from(source.grid_size)) as usize;
    let sh = (source.height / u32::from(source.grid_size)) as usize;
    for start in 0..labels.len() {
        if source.area_ids[start] < 0 || labels[start] != 0 {
            continue;
        }
        count += 1;
        labels[start] = count;
        stack.push(start);
        while let Some(index) = stack.pop() {
            neighbors(index, sw, sh, wrap, |next| {
                let neighbor = source.area_ids[next];
                let owner = source.area_ids[start];
                if neighbor >= 0 && neighbor != owner {
                    source_edges.insert((owner.min(neighbor), owner.max(neighbor)));
                }
                if labels[next] == 0 && source.area_ids[next] == source.area_ids[start] {
                    labels[next] = count;
                    stack.push(next);
                }
            });
        }
    }
    let tw = (target.width / u32::from(target.grid_size)) as usize;
    let th = (target.height / u32::from(target.grid_size)) as usize;
    let source_label = |index: usize| {
        let x = ((index % tw * 2 + 1) as u64 * sw as u64 / (tw * 2) as u64) as usize;
        let y = ((index / tw * 2 + 1) as u64 * sh as u64 / (th * 2) as u64) as usize;
        labels[y * sw + x]
    };
    let mut visited = vec![false; target.area_ids.len()];
    let mut retained = BTreeSet::new();
    for start in 0..visited.len() {
        if target.area_ids[start] < 0 || visited[start] {
            continue;
        }
        let original = source_label(start);
        if original == 0 || !retained.insert(original) {
            return Err(invalid(target.area_ids[start], "连接断开"));
        }
        visited[start] = true;
        stack.push(start);
        while let Some(index) = stack.pop() {
            if source_label(index) != original {
                return Err(invalid(target.area_ids[start], "独立区域合并"));
            }
            neighbors(index, tw, th, wrap, |next| {
                let neighbor = target.area_ids[next];
                let owner = target.area_ids[start];
                if neighbor >= 0 && neighbor != owner {
                    target_edges.insert((owner.min(neighbor), owner.max(neighbor)));
                }
                if !visited[next] && target.area_ids[next] == target.area_ids[start] {
                    visited[next] = true;
                    stack.push(next);
                }
            });
        }
    }
    if retained.len() != count as usize {
        return Err(CommandError::new(
            "MAP_RESIZE_TOPOLOGY_INVALID",
            "目标尺寸会丢失地块或岛屿，请增大目标尺寸",
            false,
        ));
    }
    if source_edges != target_edges {
        return Err(CommandError::new("MAP_RESIZE_TOPOLOGY_INVALID",
            "目标尺寸会改变地块接触关系，请增大目标尺寸", false));
    }
    Ok(())
}

fn neighbors(index: usize, width: usize, height: usize, wrap: bool, mut visit: impl FnMut(usize)) {
    let x = index % width;
    let y = index / width;
    if y > 0 {
        visit(index - width);
    }
    if y + 1 < height {
        visit(index + width);
    }
    if x > 0 {
        visit(index - 1);
    } else if wrap && width > 1 {
        visit(index + width - 1);
    }
    if x + 1 < width {
        visit(index + 1);
    } else if wrap && width > 1 {
        visit(index + 1 - width);
    }
}

fn invalid(area: i16, reason: &str) -> CommandError {
    CommandError::new(
        "MAP_RESIZE_TOPOLOGY_INVALID",
        format!("目标尺寸会使地块 {area} 的{reason}"),
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raster(width: u32, ids: &[i16]) -> CanonicalMap {
        CanonicalMap {
            map_id: 1,
            name: "resize".into(),
            width: width * 8,
            height: ids.len() as u32 / width * 8,
            grid_size: 8,
            wrap_x: Some(false),
            area_ids: ids.to_vec(),
            areas: BTreeMap::new(),
            adjacency: BTreeMap::new(),
            blocked_edges: Vec::new(),
            one_way_edges: Vec::new(),
            labels: Vec::new(),
            annotations: Vec::new(),
            annotation_assets: Vec::new(),
            presentation: None,
        }
    }

    #[test]
    fn enlargement_preserves_existing_islands() {
        let source = raster(3, &[0, 1, 0]);
        let target = raster(6, &[0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0]);
        assert!(preserve_components(&source, &target, false).is_ok());
        assert!(preserve_components(&source, &target, true).is_ok());
    }

    #[test]
    fn shrink_rejects_a_disappearing_island_even_when_area_id_survives() {
        let source = raster(4, &[0, 1, 0, 0, 0, 1, 0, 0]);
        let target = raster(2, &[1, 0]);
        assert!(preserve_components(&source, &target, false).is_err());
    }

    #[test]
    fn shrink_rejects_a_disappearing_area() {
        let source = raster(4, &[0, 0, 1, 0, 0, 0, 1, 0]);
        let target = raster(2, &[0, 0]);
        assert!(preserve_components(&source, &target, false).is_err());
    }

    #[test]
    fn shrink_preserves_two_rectangular_areas() {
        let source = raster(4, &[0, 0, 1, 1, 0, 0, 1, 1]);
        let target = raster(2, &[0, 1]);
        assert!(preserve_components(&source, &target, false).is_ok());
    }
}
