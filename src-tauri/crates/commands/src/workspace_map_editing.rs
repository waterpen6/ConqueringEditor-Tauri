use super::*;

const MAX_RESIZED_MAP_WIDTH: u32 = i32::MAX as u32;
const MAX_RESIZED_MAP_HEIGHT: u32 = i32::MAX as u32;

impl WorkspaceService {
    pub(super) fn update_area(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        area_id: u32,
        patch: AreaPropertyPatch,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_area_patch(&patch)?;

        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        if !imported.contract.supports_area_edit(map_id) {
            return Err(CommandError::new(
                "LOSSY_EDIT_BLOCKED",
                "该旧版地图缺少完整编辑元数据；名称、颜色、标签与标注等展示值无法证明原始语义，禁止写回",
                false,
            )
            .field("mapId"));
        }
        if imported.contract.is_native() {
            validate_native_spatial_patch(&patch)?;
        }
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
        })?;
        let before = map.areas.get(&area_id).cloned().ok_or_else(|| {
            CommandError::new("UNKNOWN_AREA", "所选地图不包含目标地块", false).field("areaId")
        })?;
        let mut after = before.clone();
        let type_selection = if patch.area_type.is_some() {
            adapters::encode_project_area_type_selection(&imported.working_copy_path, &imported.contract, map_id, &[area_id])?
        } else { None };
        if let Some(entry) = &patch.entry_cost {
            if entry.from_area_id == area_id || !map.adjacency.get(&entry.from_area_id).is_some_and(|row| row.contains(&area_id))
                || entry.cost.is_some_and(|cost| !(1..=99).contains(&cost)) {
                return Err(CommandError::new("INVALID_COMMAND", "方向费用仅可设置相邻地块，范围为 1 到 99", false).field("patch.entryCost"));
            }
            let root = self.root.as_ref().ok_or_else(|| CommandError::internal("当前工程丢失"))?;
            if entry.cost.is_some() && !project_supports_area_movement_costs(root, true)? {
                return Err(CommandError::new("AREA_MOVEMENT_COST_RUNTIME_REQUIRED", "当前游戏工程尚不支持方向行动力费用，请更新游戏逻辑并保留当前数据", false));
            }
            match entry.cost { Some(cost) => { after.entry_costs.insert(entry.from_area_id, cost); }, None => { after.entry_costs.remove(&entry.from_area_id); } }
        }
        if let Some(name) = patch.name {
            after.name = name;
        }
        if let Some(color) = patch.color {
            after.color = color;
        }
        if let Some(uses_global_color) = patch.uses_global_color {
            after.uses_global_color = uses_global_color;
        }
        if let Some(terrain) = patch.terrain {
            if after.terrain != terrain && after.visual_terrain.is_none() {
                after.visual_terrain = Some(after.terrain);
            }
            after.terrain = terrain;
        }
        if let Some(area_type) = patch.area_type {
            after.area_type = area_type;
        }
        if let Some(tax) = patch.tax {
            after.tax = tax;
        }
        if let Some(industry) = patch.industry {
            after.industry = industry;
        }
        if let Some(bounds) = patch.bounds {
            after.bounds = bounds;
        }
        if let Some(anchors) = patch.anchors {
            after.anchors = anchors;
        }
        if after == before && type_selection.is_none() {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let mut encoded = encode_project_area_state(
            &imported.working_copy_path,
            &imported.contract,
            map,
            &after,
        )?;
        encoded.extend(type_selection.map(|(file, _)| file));
        let viewport_index = imported
            .viewport_indexes
            .get(&map_id)
            .ok_or_else(|| CommandError::internal("目标地图的视口空间索引意外丢失"))?;
        let dirty_chunks = viewport_index.dirty_chunks_for_area(area_id)?;
        let version_update =
            viewport_index.prepare_chunk_version_update(&dirty_chunks, next_revision)?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::PreserveRaster,
            |maps| {
                if maps.get(&map_id).and_then(|map| map.areas.get(&area_id)) == Some(&after) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "派生工作副本复检结果与地块编辑不一致",
                        false,
                    ))
                }
            },
        )?;

        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: dirty_chunks.clone(),
                edit: MapSemanticEditTarget::Area {
                    area_id,
                    before: Box::new(before),
                    after: Box::new(after),
                },
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_packages
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("编辑提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        imported
            .viewport_indexes
            .get_mut(&map_id)
            .expect("提交前已验证的视口空间索引必须仍存在")
            .commit_chunk_version_update(version_update);
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(&next, edit.affected_entities(), dirty_chunks,
                ChangeSetUpdates { map_topology_updates: self.map_topology_update_for_edit(&edit, true)?, ..ChangeSetUpdates::default() }),
            warnings: Vec::new(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_area_edge_blocked(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        left_area_id: u32,
        right_area_id: u32,
        blocked: bool,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let source = topology_edit_source(
            &self.imported_packages,
            &import_id,
            map_id,
            left_area_id,
            right_area_id,
        )?;
        if !source.connected {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                format!(
                    "地块 {} 与 {} 不是已验证的物理邻接，不能修改通行状态",
                    source.edge.left, source.edge.right
                ),
                false,
            )
            .field("rightAreaId"));
        }
        let before_blocked = source.map.blocked_edges.binary_search(&source.edge).is_ok();
        if before_blocked == blocked {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }
        let mut next_blocked = source
            .map
            .blocked_edges
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if blocked {
            next_blocked.insert(source.edge);
        } else {
            next_blocked.remove(&source.edge);
        }
        let next_blocked = next_blocked.into_iter().collect::<Vec<_>>();
        let adjacency = source.map.adjacency.clone();
        let edit = MapSemanticEditTarget::BlockedEdge {
            edge: source.edge,
            before_blocked,
            after_blocked: blocked,
        };
        self.apply_topology_edit(
            operation_id,
            current,
            import_id,
            map_id,
            adjacency,
            next_blocked,
            edit,
            "邻接阻断",
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_area_physical_edge(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        left_area_id: u32,
        right_area_id: u32,
        connected: bool,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let source = topology_edit_source(
            &self.imported_packages,
            &import_id,
            map_id,
            left_area_id,
            right_area_id,
        )?;
        if source.connected == connected {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let mut adjacency = source.map.adjacency.clone();
        for (area_id, neighbor) in [
            (source.edge.left, source.edge.right),
            (source.edge.right, source.edge.left),
        ] {
            let neighbors = adjacency
                .get_mut(&area_id)
                .ok_or_else(|| CommandError::internal("规范拓扑缺少目标地块邻接列表"))?;
            if connected {
                neighbors.push(neighbor);
                neighbors.sort_unstable();
                neighbors.dedup();
            } else {
                neighbors.retain(|candidate| *candidate != neighbor);
            }
        }

        let before_blocked = source.map.blocked_edges.binary_search(&source.edge).is_ok();
        let mut next_blocked = source
            .map
            .blocked_edges
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if !connected {
            next_blocked.remove(&source.edge);
        }
        let next_blocked = next_blocked.into_iter().collect::<Vec<_>>();
        let after_blocked = next_blocked.binary_search(&source.edge).is_ok();
        let before_direction = source.map.passage_state(source.edge).direction;
        let edit = MapSemanticEditTarget::PhysicalEdge {
            edge: source.edge,
            before_direction,
            after_direction: if connected { before_direction } else { None },
            before_connected: source.connected,
            after_connected: connected,
            before_blocked,
            after_blocked,
        };
        self.apply_topology_edit(
            operation_id,
            current,
            import_id,
            map_id,
            adjacency,
            next_blocked,
            edit,
            "物理邻接",
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_topology_edit(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        adjacency: BTreeMap<u32, Vec<u32>>,
        blocked_edges: Vec<CanonicalBlockedEdge>,
        map_edit: MapSemanticEditTarget,
        edit_label: &'static str,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let imported = self
            .imported_packages
            .get(&import_id)
            .ok_or_else(|| CommandError::internal("拓扑提交前工作副本注册信息意外丢失"))?;
        let map = imported
            .maps
            .get(&map_id)
            .ok_or_else(|| CommandError::internal("拓扑提交前目标地图意外丢失"))?;
        let mut target = map.clone();
        if let MapSemanticEditTarget::Passage { edge, after, .. } = &map_edit {
            target.set_passage_state(*edge, *after);
        }
        if let MapSemanticEditTarget::PhysicalEdge { edge, after_blocked, after_direction, .. } = &map_edit {
            target.set_passage_state(*edge, domain::CanonicalPassageState { blocked: *after_blocked, direction: *after_direction });
        }
        let movement_rules = target.movement_rules();
        let one_way_edges = target.one_way_edges;
        let next_revision = increment_revision(current.revision)?;
        let encoded = encode_project_topology_state(
            &imported.working_copy_path,
            &imported.contract,
            map,
            &adjacency,
            &blocked_edges,
            &one_way_edges,
        )?;
        let viewport_index = imported
            .viewport_indexes
            .get(&map_id)
            .ok_or_else(|| CommandError::internal("目标地图的视口空间索引意外丢失"))?;
        let edge = map_edit
            .topology_edge()
            .ok_or_else(|| CommandError::internal("拓扑提交缺少边差异"))?;
        let dirty_chunks = dirty_chunks_for_areas(viewport_index, &[edge.left, edge.right])?;
        let version_update =
            viewport_index.prepare_chunk_version_update(&dirty_chunks, next_revision)?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::PreserveRaster,
            |maps| {
                if project_matches_topology_edit(
                    &imported.maps,
                    maps,
                    map_id,
                    &adjacency,
                    &blocked_edges,
                    &one_way_edges,
                ) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        format!("派生工作副本复检结果与{edit_label}编辑不一致"),
                        false,
                    ))
                }
            },
        )?;

        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: dirty_chunks.clone(),
                edit: map_edit,
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_packages
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("拓扑提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        imported
            .viewport_indexes
            .get_mut(&map_id)
            .expect("提交前已验证的视口空间索引必须仍存在")
            .commit_chunk_version_update(version_update);
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                dirty_chunks,
                ChangeSetUpdates {
                    map_topology_updates: vec![MapTopologyUpdate {
                        movement_rules,
                        import_id,
                        map_id,
                        adjacency,
                        blocked_edges,
                        one_way_edges,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: Vec::new(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn reassign_area_cells(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        target_area_id: u32,
        runs: Vec<RasterCellRun>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
        })?;
        imported
            .contract
            .validate_raster_edit_support(&imported.working_copy_path, map)
            .map_err(|error| error.field("mapId"))?;
        if !map.areas.contains_key(&target_area_id) {
            return Err(
                CommandError::new("UNKNOWN_AREA", "所选地图不包含目标地块", false)
                    .field("targetAreaId"),
            );
        }
        let target_area_id_i16 = i16::try_from(target_area_id).map_err(|_| {
            CommandError::new(
                "LOSSY_EDIT_BLOCKED",
                "目标地块 ID 超出栅格 i16 表达范围",
                false,
            )
            .field("targetAreaId")
        })?;
        let cell_indices = normalize_raster_runs(&runs, map.area_ids.len())?;
        let mut changes = Vec::with_capacity(cell_indices.len());
        let mut removed_by_area = BTreeMap::<u32, u32>::new();
        let mut affected_area_ids = BTreeSet::from([target_area_id]);
        for index in cell_indices {
            let before = map.area_ids[index as usize];
            if before == target_area_id_i16 {
                continue;
            }
            if before < 0 {
                return Err(CommandError::new(
                    "LOSSY_EDIT_BLOCKED",
                    "保守栅格工具不能把空单元改归地块",
                    false,
                )
                .field("runs"));
            }
            let source_area_id = before as u32;
            *removed_by_area.entry(source_area_id).or_default() += 1;
            affected_area_ids.insert(source_area_id);
            changes.push(RasterCellChange {
                index,
                before,
                after: target_area_id_i16,
            });
        }
        if changes.is_empty() {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let viewport_index = imported
            .viewport_indexes
            .get(&map_id)
            .ok_or_else(|| CommandError::internal("目标地图的视口空间索引意外丢失"))?;
        for (&area_id, &removed) in &removed_by_area {
            if removed >= viewport_index.area_cell_count(area_id)? {
                return Err(CommandError::new(
                    "LOSSY_EDIT_BLOCKED",
                    format!("栅格编辑会刷掉地块 {area_id} 的全部单元"),
                    false,
                )
                .field("runs"));
            }
        }

        let before_areas = affected_area_ids
            .iter()
            .map(|area_id| (*area_id, map.areas[area_id].clone()))
            .collect::<BTreeMap<_, _>>();
        let mut next_map = map.clone();
        for change in &changes {
            next_map.area_ids[change.index as usize] = change.after;
        }
        validate_and_recompute_affected_raster_geometry(&mut next_map, &affected_area_ids)?;
        let after_areas = affected_area_ids
            .iter()
            .map(|area_id| (*area_id, next_map.areas[area_id].clone()))
            .collect::<BTreeMap<_, _>>();

        let next_revision = increment_revision(current.revision)?;
        let affected_area_ids = affected_area_ids.into_iter().collect::<Vec<_>>();
        let encoded = encode_project_raster_state(
            &imported.working_copy_path,
            &imported.contract,
            map,
            &next_map,
            &affected_area_ids,
        )?;
        let raster_update =
            viewport_index.prepare_raster_update(&next_map, &changes, next_revision)?;
        let dirty_chunks = viewport_index.dirty_chunks_for_cell_indices(
            &changes
                .iter()
                .map(|change| change.index)
                .collect::<Vec<_>>(),
        )?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::Raster { map_id },
            |maps| {
                if project_matches_raster_edit(&imported.maps, maps, map_id, &next_map) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "派生工作副本复检结果与栅格编辑不一致",
                        false,
                    ))
                }
            },
        )?;

        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: dirty_chunks.clone(),
                edit: MapSemanticEditTarget::RasterCells {
                    changes: changes.into_boxed_slice(),
                    before_areas,
                    after_areas,
                },
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_packages
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("栅格提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        imported
            .viewport_indexes
            .get_mut(&map_id)
            .expect("提交前已验证的视口空间索引必须仍存在")
            .commit_raster_update(raster_update);
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set(&next, edit.affected_entities(), dirty_chunks),
            warnings: vec![ValidationIssue::info(
                "RASTER_TOPOLOGY_PRESERVED",
                "地块栅格与包围盒已更新；物理邻接保持独立，请使用拓扑工具明确调整通行关系",
            )],
        })
    }

    pub(super) fn resize_map(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        width: u32,
        height: u32,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let before = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false)
                .field("mapId")
        })?;
        imported
            .contract
            .validate_map_resize_support(&imported.working_copy_path, before)
            .map_err(|error| error.field("mapId"))?;
        if before.width == width && before.height == height {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let after = resize_canonical_map(before, width, height)?;
        let next_revision = increment_revision(current.revision)?;
        let encoded = encode_project_map_resize_state(
            &imported.working_copy_path,
            &imported.contract,
            before,
            &after,
        )?;
        let next_viewport_index = ViewportIndex::build(&after, next_revision)?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let before_snapshot = before.clone();
        let expected_map = after.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::Resize { map_id },
            |maps| {
                if project_matches_raster_edit(&imported.maps, maps, map_id, &expected_map) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "重新生成后的地图尺寸与结构化复检结果不一致",
                        false,
                    ))
                }
            },
        )?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: Vec::new(),
                edit: MapSemanticEditTarget::Resize {
                    before: Box::new(before_snapshot),
                    after: Box::new(after),
                },
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        {
            let imported = self
                .imported_packages
                .get_mut(&import_id)
                .ok_or_else(|| CommandError::internal("地图尺寸提交时工作副本注册信息意外丢失"))?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.maps = maps;
            imported.viewport_indexes.insert(map_id, next_viewport_index);
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    map_resize_updates: vec![self.map_resize_update(&import_id, map_id)?],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "MAP_DIMENSIONS_REGENERATED",
                "地图网格、地块范围、对象锚点、标签、图标与矢量几何已按新尺寸同步重新生成",
            )],
        })
    }

    pub(super) fn map_resize_update(
        &self,
        import_id: &str,
        map_id: u32,
    ) -> Result<MapResizeUpdate, CommandError> {
        let imported = self.imported_packages.get(import_id).ok_or_else(|| {
            CommandError::internal("地图尺寸更新对应的工作副本注册信息意外丢失")
        })?;
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::internal("地图尺寸更新对应的目标地图意外丢失")
        })?;
        let report = project_artifact_capability_report(
            &imported.working_copy_path,
            &imported.contract,
            &imported.maps,
        );
        Ok(MapResizeUpdate {
            import_id: import_id.into(),
            map: ImportedMapSummary {
                movement_rules: map.movement_rules(),
                map_id: map.map_id,
                name: map.name.clone(),
                width: map.width,
                height: map.height,
                grid_size: map.grid_size,
                area_count: map.area_count(),
                adjacency: map.adjacency.clone(),
                blocked_edges: map.blocked_edges.clone(),
                one_way_edges: map.one_way_edges.clone(),
                wrap_x: map.wrap_x,
                presentation: map.presentation.clone(),
                annotations: map.annotations.clone(),
                annotation_assets: map.annotation_assets.clone(),
                capabilities: report
                    .capabilities_by_map
                    .get(&map_id)
                    .cloned()
                    .unwrap_or_default(),
            },
        })
    }

    pub(super) fn set_map_wrap_x(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        wrap_x: bool,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
        })?;
        let before = map.wrap_x.ok_or_else(|| {
            CommandError::new(
                "MAP_WRAP_X_UNSUPPORTED",
                "当前来源协议没有声明地图 wrapX，禁止把未知值解释为 false 或 true",
                false,
            )
            .field("wrapX")
        })?;
        if before == wrap_x {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let mut expected_map = map.clone();
        expected_map.wrap_x = Some(wrap_x);
        let next_revision = increment_revision(current.revision)?;
        let encoded = encode_project_map_wrap_x_state(
            &imported.working_copy_path,
            &imported.contract,
            map,
            wrap_x,
        )?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::MapWrapX { map_id },
            |maps| {
                if project_matches_single_map_edit(&imported.maps, maps, map_id, &expected_map) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "派生工作副本复检结果与地图 wrapX 编辑不一致",
                        false,
                    ))
                }
            },
        )?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: Vec::new(),
                edit: MapSemanticEditTarget::WrapX {
                    before,
                    after: wrap_x,
                },
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_packages
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("wrapX 提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    map_wrap_x_updates: edit.map_wrap_x_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "WC2_MAP_WRAP_X_STORED",
                "地图横向循环已按 .wc2map v1-v8 兼容语义写入受控工作副本",
            )],
        })
    }

    pub(super) fn replace_map_presentation(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        presentation: CanonicalMapPresentation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
        })?;
        imported
            .contract
            .validate_presentation_edit_support(&imported.working_copy_path, map)
            .map_err(|error| error.field("mapId"))?;
        let before = map
            .presentation
            .as_ref()
            .ok_or_else(|| {
                CommandError::new(
                    "LOSSY_EDIT_BLOCKED",
                    "地图缺少可验证的 presentation 数据",
                    false,
                )
                .field("presentation")
            })?
            .clone();
        if before == presentation {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let mut expected_map = map.clone();
        expected_map.presentation = Some(presentation.clone());
        let next_revision = increment_revision(current.revision)?;
        let encoded = encode_project_presentation_state(
            &imported.working_copy_path,
            &imported.contract,
            map,
            &presentation,
        )?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::PreserveRaster,
            |maps| {
                if project_matches_single_map_edit(&imported.maps, maps, map_id, &expected_map) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "派生工作副本复检结果与 presentation 编辑不一致",
                        false,
                    ))
                }
            },
        )?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: Vec::new(),
                edit: MapSemanticEditTarget::Presentation {
                    before: Box::new(before),
                    after: Box::new(presentation),
                },
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_packages
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("presentation 提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    map_presentation_updates: edit.map_presentation_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "WC2_PRESENTATION_STORED",
                ".wc2map v6 presentation 已按保留扩展字段的结构化事务写入工作副本",
            )],
        })
    }

    pub(super) fn replace_map_annotations(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        annotations: Vec<CanonicalAnnotation>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
        })?;
        imported
            .contract
            .validate_annotation_edit_support(map)
            .map_err(|error| error.field("mapId"))?;
        let before = map.annotations.clone();
        let annotation_assets = map.annotation_assets.clone();
        if before == annotations {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let encoded = encode_project_annotation_state(&imported.contract, map, &annotations)?;
        let mut expected_map = map.clone();
        expected_map.annotations = annotations.clone();
        let next_revision = increment_revision(current.revision)?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::PreserveRaster,
            |maps| {
                if project_matches_single_map_edit(&imported.maps, maps, map_id, &expected_map) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "派生工作副本复检结果与地图标注编辑不一致",
                        false,
                    ))
                }
            },
        )?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: Vec::new(),
                edit: MapSemanticEditTarget::Annotations {
                    before,
                    after: annotations,
                    before_assets: annotation_assets.clone(),
                    after_assets: annotation_assets,
                },
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_packages
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("地图标注提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    map_annotation_updates: edit.map_annotation_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "MAP_ANNOTATIONS_STORED",
                "地图标注已写入 native-v3 受控工作副本",
            )],
        })
    }

    pub(super) fn put_map_annotation_asset(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        source_path: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let source_path = source_path.trim();
        if source_path.is_empty() || source_path.len() > 32_768 || source_path.contains('\0') {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "图标素材源路径必须为 1 到 32768 字节且不能包含 NUL",
                false,
            )
            .field("sourcePath"));
        }
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
        })?;
        imported
            .contract
            .validate_annotation_edit_support(map)
            .map_err(|error| error.field("mapId"))?;
        let state = encode_project_annotation_asset_state(
            &imported.working_copy_path,
            &imported.contract,
            map,
            Path::new(source_path),
        )?;
        let before_assets = map.annotation_assets.clone();
        if before_assets == state.annotation_assets {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }
        let annotations = map.annotations.clone();
        let mut expected_map = map.clone();
        expected_map.annotation_assets = state.annotation_assets.clone();
        let next_revision = increment_revision(current.revision)?;
        let source_working_copy_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let imported_asset_name = state.asset.name.clone();
        let after_assets = state.annotation_assets;
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            state.files,
            SpatialMutation::PreserveRaster,
            |maps| {
                if project_matches_single_map_edit(&imported.maps, maps, map_id, &expected_map) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "派生工作副本复检结果与地图图标素材导入不一致",
                        false,
                    ))
                }
            },
        )?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(before_contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: Vec::new(),
                edit: MapSemanticEditTarget::Annotations {
                    before: annotations.clone(),
                    after: annotations,
                    before_assets,
                    after_assets,
                },
            },
            before_working_copy_path: source_working_copy_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_packages
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("图标素材提交时工作副本注册信息意外丢失"))?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    map_annotation_updates: edit.map_annotation_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "MAP_ANNOTATION_ASSET_IMPORTED",
                format!("地图图标素材“{imported_asset_name}”已写入受控工作副本和游戏部署清单"),
            )],
        })
    }

    pub(super) fn replace_map_presentation_asset(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        map_id: u32,
        target: MapPresentationAssetTarget,
        source_path: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let source_path = source_path.trim();
        if source_path.is_empty() || source_path.len() > 32_768 || source_path.contains('\0') {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "素材源路径必须为 1 到 32768 字节且不能包含 NUL",
                false,
            )
            .field("sourcePath"));
        }
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "编辑工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let map = imported.maps.get(&map_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_MAP", "编辑工作副本不包含所选地图", false).field("mapId")
        })?;
        imported
            .contract
            .validate_presentation_edit_support(&imported.working_copy_path, map)
            .map_err(|error| error.field("mapId"))?;
        let encoded = encode_project_presentation_asset_state(
            &imported.working_copy_path,
            &imported.contract,
            map,
            &target,
            Path::new(source_path),
        )?;
        let Some(encoded) = encoded else {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        };
        let relative_path = encoded.file.relative_path.clone();
        let next_revision = increment_revision(current.revision)?;
        let source_working_copy_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let before_sha256 = encoded.before_sha256;
        let after_sha256 = encoded.after_sha256;
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            vec![encoded.file],
            SpatialMutation::PreserveRaster,
            |maps| {
                if maps == &imported.maps {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "presentation 资产替换意外改变了规范地图投影",
                        false,
                    ))
                }
            },
        )?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: Vec::new(),
                edit: MapSemanticEditTarget::PresentationAsset {
                    target,
                    relative_path,
                    before_sha256,
                    after_sha256,
                },
            },
            before_working_copy_path: source_working_copy_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self.imported_packages.get_mut(&import_id).ok_or_else(|| {
            CommandError::internal("presentation 资产提交时工作副本注册信息意外丢失")
        })?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set(&next, edit.affected_entities(), Vec::new()),
            warnings: vec![ValidationIssue::info(
                "WC2_PRESENTATION_ASSET_STORED",
                ".wc2map v6 presentation 既有资产已通过同路径、同 MIME 的受控事务写入工作副本",
            )],
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn replace_scenario_area_objects(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        area_id: u32,
        state: ScenarioAreaObjectState,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if scenario_id.is_empty() || scenario_id.len() > 160 {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "场景 ID 必须为 1 到 160 个字符",
                false,
            )
            .field("scenarioId"));
        }
        let imported = self.imported_scenarios.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                .field("importId")
        })?;
        if imported.scenario.id != scenario_id {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO",
                "场景 ID 与导入工作副本不一致",
                false,
            )
            .field("scenarioId"));
        }
        let before = imported
            .scenario
            .areas
            .get(&area_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_SCENARIO_AREA",
                    format!("场景 {scenario_id} 不包含地块 {area_id}"),
                    false,
                )
                .field("areaId")
            })?;
        let selection = state.resource_building.clone().or_else(|| (state.construction != before.construction)
            .then(|| domain::ScenarioResourceBuildingSelection { building: String::new(), level: 0 }));
        if state.resource_building.as_ref().is_some_and(|b| !b.building.is_empty()) && state.construction.kind != domain::CanonicalConstructionKind::None {
            return Err(CommandError::new("INVALID_GAMEPLAY_RULES", "每个地块只能选择一种建筑", false));
        }
        let retained_armies = state.armies.iter().map(|army| army.instance_id.clone()).collect::<Vec<_>>();
        let after = materialize_scenario_area_state(&before, state, imported.scenario.stable_army_ids)?;
        self.validate_scenario_area_armies_for_runtime(&imported.scenario, &after)?;
        let gameplay = selection.as_ref().map(|selection| self.prepare_building_selection(&import_id, area_id, selection)).transpose()?.flatten();
        let target_mapping = before.armies.iter().map(|army| {
            let next = retained_armies.iter().position(|id| id.as_deref() == Some(&army.instance_id)).and_then(|index| after.armies.get(index)).map(|army| army.instance_id.clone());
            (army.instance_id.clone(), next)
        }).collect();
        let gameplay = self.prepare_army_target_change(&imported.scenario.file_name, &target_mapping, gameplay)?;
        self.commit_scenario_area_edit_with_gameplay(
            operation_id,
            current,
            import_id,
            scenario_id,
            before,
            after,
            ValidationIssue::info(
                "SCENARIO_EXTENSIONS_PRESERVED",
                "建筑、设施和驻军已更新；所属国家、未知 XML 扩展及其他场景列表保持不变",
            ),
            gameplay,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_scenario_area_country(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        area_id: u32,
        country_id: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        let imported = self.imported_scenarios.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                .field("importId")
        })?;
        if imported.scenario.id != scenario_id {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO",
                "场景 ID 与导入工作副本不一致",
                false,
            )
            .field("scenarioId"));
        }
        if !country_id.is_empty()
            && !imported
                .scenario
                .countries
                .iter()
                .any(|country| country.id == country_id)
        {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO_COUNTRY",
                format!("场景中不存在国家 {country_id}"),
                false,
            )
            .field("countryId"));
        }
        let before = imported
            .scenario
            .areas
            .get(&area_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_SCENARIO_AREA",
                    format!("场景 {scenario_id} 不包含地块 {area_id}"),
                    false,
                )
                .field("areaId")
            })?;
        let mut after = before.clone();
        after.country_id = country_id;
        self.validate_scenario_area_armies_for_runtime(&imported.scenario, &after)?;
        self.commit_scenario_area_edit(
            operation_id,
            current,
            import_id,
            scenario_id,
            before,
            after,
            ValidationIssue::info(
                "SCENARIO_AREA_COUNTRY_UPDATED",
                "地块所属国家已更新；建筑、设施、驻军、未知 XML 扩展及其他场景列表保持不变",
            ),
        )
    }

    pub(super) fn scenario_map_for_army_capacity(
        &self,
        scenario: &CanonicalScenario,
    ) -> Result<Option<&CanonicalMap>, CommandError> {
        let candidates = self.imported_packages.values()
            .filter(|package| package.contract.is_native() && package.maps.contains_key(&scenario.map_id))
            .collect::<Vec<_>>();
        let project_map = candidates.iter().copied().find(|package| self.root.as_ref().is_some_and(|root|
            package.source_path == *root || package.source_path == root.join("app/src/main/assets")));
        let package = project_map.or_else(|| (candidates.len() == 1).then(|| candidates[0]));
        if package.is_none() && candidates.len() > 1 {
            return Err(CommandError::new("AMBIGUOUS_SCENARIO_MAP", "存在多个同编号地图，无法确认驻军上限，请先确认剧本地图绑定", false));
        }
        Ok(package.and_then(|package| package.maps.get(&scenario.map_id)))
    }

    pub(super) fn validate_scenario_area_armies_for_runtime(
        &self,
        scenario: &CanonicalScenario,
        area: &CanonicalScenarioArea,
    ) -> Result<(), CommandError> {
        self.validate_scenario_areas_armies_for_runtime(scenario, std::iter::once(area))
    }

    pub(super) fn validate_scenario_areas_armies_for_runtime<'a>(
        &self,
        scenario: &CanonicalScenario,
        areas: impl IntoIterator<Item = &'a CanonicalScenarioArea>,
    ) -> Result<(), CommandError> {
        let mut catalog = None;
        let mut capacity_map = None;
        for area in areas {
            let previous_count = scenario.areas.get(&area.id).map_or(0, |previous| previous.armies.len());
            if area.armies.len() > previous_count {
                let map = match capacity_map {
                    Some(map) => map,
                    None => {
                        let map = self.scenario_map_for_army_capacity(scenario)?;
                        capacity_map = Some(map);
                        map
                    }
                };
                let capacity = map
                    .and_then(|map| map.areas.get(&area.id)).map_or(4, |area| area.unit_capacity) as usize;
                if area.armies.len() > capacity {
                    return Err(CommandError::new("AREA_UNIT_CAPACITY_EXCEEDED",
                        format!("地块 {} 的叠兵上限为 {capacity} 个单位，请选择其他地块", area.id), false).field("state.armies"));
                }
            }
            if area.armies.is_empty() {
                continue;
            }
            let country = scenario.countries.iter()
                .find(|country| country.id == area.country_id)
                .ok_or_else(|| CommandError::new("SCENARIO_ARMY_COUNTRY_UNRESOLVED",
                    format!("地块 {} 含有驻军，但没有可解析的所属国家", area.id), false).field("countryId"))?;
            if catalog.is_none() {
                let definitions = self.managed_resources
                    .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| CommandError::new("SCENARIO_ARMY_DEFINITIONS_UNAVAILABLE",
                        "无法复检驻军兵种：工程没有完整的 armydef.xml 受控工作副本", false))?;
                catalog = Some(inspect_army_definition_catalog(definitions)?);
            }
            let catalog = catalog.as_ref().expect("兵种目录已完成本次事务校验");
            let country_key = if country.name.is_empty() { "others" } else { country.name.as_str() };
            for (index, army) in area.armies.iter().enumerate() {
                adapters::validate_scenario_army_morale(army.morale, catalog.runtime_profile.as_deref())
                    .map_err(|error| error.field(format!("state.armies[{index}].morale")))?;
                if !army_definition_resolves_for_runtime(catalog, country_key, &army.unit_type) {
                    return Err(CommandError::new("SCENARIO_ARMY_DEFINITION_UNRESOLVED",
                        format!("地块 {} 的兵种 {} 无法在国家资源组 {} 或 others 中解析", area.id, army.unit_type, country_key),
                        false).field(format!("state.armies[{index}].unitType")));
                }
            }
        }
        Ok(())
    }

}

fn resize_canonical_map(
    source: &CanonicalMap,
    width: u32,
    height: u32,
) -> Result<CanonicalMap, CommandError> {
    let grid_size = u32::from(source.grid_size);
    if width < grid_size
        || height < grid_size
        || width > MAX_RESIZED_MAP_WIDTH
        || height > MAX_RESIZED_MAP_HEIGHT
        || !width.is_multiple_of(grid_size)
        || !height.is_multiple_of(grid_size)
    {
        return Err(CommandError::new(
            "INVALID_MAP_DIMENSIONS",
            format!(
                "地图宽高必须是 {grid_size} 的倍数，且不超过 {MAX_RESIZED_MAP_WIDTH} × {MAX_RESIZED_MAP_HEIGHT}"
            ),
            false,
        )
        .field("width"));
    }
    let scale_x = f64::from(width) / f64::from(source.width);
    let scale_y = f64::from(height) / f64::from(source.height);
    let mut target = source.clone();
    target.width = width;
    target.height = height;
    target.area_ids = resample_area_ids(source, width, height)?;
    for area in target.areas.values_mut() {
        for anchor in [&mut area.anchors.army, &mut area.anchors.construction,
            &mut area.anchors.installation] {
            scale_point(anchor, scale_x, scale_y);
            
            anchor.x = anchor.x.round();
            anchor.y = anchor.y.round();
        }
    }
    for label in &mut target.labels {
        scale_point(&mut label.position, scale_x, scale_y);
    }
    for annotation in &mut target.annotations {
        scale_point(&mut annotation.position, scale_x, scale_y);
    }
    if let Some(presentation) = &mut target.presentation {
        for layer in &mut presentation.visual_layers {
            match &mut layer.content {
                CanonicalVisualLayerContent::Map {
                    vector_boundaries,
                    vector_area_shapes,
                } => {
                    for boundary in vector_boundaries {
                        for point in &mut boundary.points {
                            scale_point(point, scale_x, scale_y);
                        }
                        scale_rect(&mut boundary.bounds, scale_x, scale_y);
                    }
                    for shape in vector_area_shapes {
                        for points in &mut shape.loops {
                            for point in points {
                                scale_point(point, scale_x, scale_y);
                            }
                        }
                    }
                }
                CanonicalVisualLayerContent::Linework { strokes } => {
                    for stroke in strokes {
                        for point in &mut stroke.points {
                            scale_point(point, scale_x, scale_y);
                        }
                        scale_rect(&mut stroke.bounds, scale_x, scale_y);
                    }
                }
                CanonicalVisualLayerContent::Image { .. } => {}
            }
        }
    }

    let affected_area_ids = target.areas.keys().copied().collect::<BTreeSet<_>>();
    crate::map_resize_geometry::validate_and_recompute(source, &mut target, &affected_area_ids).map_err(
        |error| {
            CommandError::new(
                "MAP_RESIZE_TOPOLOGY_INVALID",
                format!("目标尺寸会使地块丢失或断开，请增大地图尺寸后重试：{}", error.message),
                false,
            )
            .field("width")
        },
    )?;
    Ok(target)
}

fn resample_area_ids(
    source: &CanonicalMap,
    width: u32,
    height: u32,
) -> Result<Vec<i16>, CommandError> {
    let grid_size = u32::from(source.grid_size);
    let source_width = source.width / grid_size;
    let source_height = source.height / grid_size;
    let target_width = width / grid_size;
    let target_height = height / grid_size;
    let source_cells = usize::try_from(source_width)
        .ok()
        .and_then(|width| {
            usize::try_from(source_height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| CommandError::internal("来源地图网格数量溢出"))?;
    if source.area_ids.len() != source_cells {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "来源地图网格数量与实际尺寸不一致",
            false,
        ));
    }
    let target_cells = usize::try_from(target_width)
        .ok()
        .and_then(|width| {
            usize::try_from(target_height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| CommandError::new(
            "COMMAND_LIMIT_EXCEEDED",
            "目标地图网格数量溢出",
            false,
        ))?;
    if target_cells as u64 > (i32::MAX as u64 - 8) / 2 {
        return Err(CommandError::new(
            "COMMAND_LIMIT_EXCEEDED", "目标地图网格数据超过运行端文件格式容量，请减小宽度或高度", false,
        ).field("width"));
    }
    let mut area_ids = Vec::new();
    area_ids.try_reserve_exact(target_cells).map_err(|_| CommandError::new(
        "COMMAND_LIMIT_EXCEEDED", "无法分配目标地图网格，原地图保持不变", true,
    ))?;
    for y in 0..target_height {
        let source_y = ((u64::from(y) * 2 + 1) * u64::from(source_height)
            / (u64::from(target_height) * 2))
            .min(u64::from(source_height - 1)) as u32;
        for x in 0..target_width {
            let source_x = ((u64::from(x) * 2 + 1) * u64::from(source_width)
                / (u64::from(target_width) * 2))
                .min(u64::from(source_width - 1)) as u32;
            let source_index = usize::try_from(source_y * source_width + source_x)
                .map_err(|_| CommandError::internal("来源地图网格索引溢出"))?;
            area_ids.push(source.area_ids[source_index]);
        }
    }
    Ok(area_ids)
}

fn scale_point(point: &mut CanonicalPoint, scale_x: f64, scale_y: f64) {
    point.x *= scale_x;
    point.y *= scale_y;
}

fn scale_rect(rect: &mut CanonicalRect, scale_x: f64, scale_y: f64) {
    rect.x *= scale_x;
    rect.y *= scale_y;
    rect.width *= scale_x;
    rect.height *= scale_y;
}
