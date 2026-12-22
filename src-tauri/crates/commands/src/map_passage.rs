use super::*;

impl WorkspaceService {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_area_link(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        from_area_id: u32,
        to_area_id: u32,
        mode: Option<domain::AreaPassageMode>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let source = topology_edit_source(&self.imported_packages, &import_id, map_id, from_area_id, to_area_id)?;
        let before = source.map.passage_state(source.edge);
        let connected = mode.is_some();
        let after = domain::CanonicalPassageState {
            blocked: mode == Some(domain::AreaPassageMode::Blocked),
            direction: match mode {
                Some(domain::AreaPassageMode::Outbound) => Some(domain::CanonicalDirectedEdge { from: from_area_id, to: to_area_id }),
                Some(domain::AreaPassageMode::Inbound) => Some(domain::CanonicalDirectedEdge { from: to_area_id, to: from_area_id }),
                _ => None,
            },
        };
        if source.connected == connected && before == after {
            return Ok(CommandResult { operation_id, revision: current.revision, value: change_set(&current, Vec::new(), Vec::new()), warnings: Vec::new() });
        }
        let mut adjacency = source.map.adjacency.clone();
        for (from, to) in [(from_area_id, to_area_id), (to_area_id, from_area_id)] {
            let row = adjacency.get_mut(&from).expect("topology_edit_source checked both rows");
            row.retain(|neighbor| *neighbor != to);
            if connected { row.push(to); row.sort_unstable(); }
        }
        let mut blocked_edges = source.map.blocked_edges.clone();
        blocked_edges.retain(|edge| *edge != source.edge);
        if after.blocked { blocked_edges.push(source.edge); blocked_edges.sort_unstable(); }
        let edit = MapSemanticEditTarget::PhysicalEdge {
            edge: source.edge,
            before_connected: source.connected,
            after_connected: connected,
            before_blocked: before.blocked,
            after_blocked: after.blocked,
            before_direction: before.direction,
            after_direction: after.direction,
        };
        self.apply_topology_edit(operation_id, current, import_id, map_id, adjacency, blocked_edges, edit, "地块链接")
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_area_passage(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        from_area_id: u32,
        to_area_id: u32,
        mode: domain::AreaPassageMode,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let source = topology_edit_source(&self.imported_packages, &import_id, map_id, from_area_id, to_area_id)?;
        if !source.connected {
            return Err(CommandError::new("INVALID_COMMAND", "只能设置物理相邻地块的通行方向", false).field("toAreaId"));
        }
        let before = source.map.passage_state(source.edge);
        let after = domain::CanonicalPassageState {
            blocked: mode == domain::AreaPassageMode::Blocked,
            direction: match mode {
                domain::AreaPassageMode::Outbound => Some(domain::CanonicalDirectedEdge { from: from_area_id, to: to_area_id }),
                domain::AreaPassageMode::Inbound => Some(domain::CanonicalDirectedEdge { from: to_area_id, to: from_area_id }),
                _ => None,
            },
        };
        if before == after {
            return Ok(CommandResult { operation_id, revision: current.revision, value: change_set(&current, Vec::new(), Vec::new()), warnings: Vec::new() });
        }
        let edge = source.edge;
        let mut next = source.map.clone();
        next.set_passage_state(edge, after);
        self.apply_topology_edit(operation_id, current, import_id, map_id, next.adjacency, next.blocked_edges,
            MapSemanticEditTarget::Passage { edge, before, after }, "通行方向")
    }
}
