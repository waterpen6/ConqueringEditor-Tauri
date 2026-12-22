use super::*;

impl WorkspaceService {
    pub(super) fn restore_map_edit_version(
        &mut self,
        edit: &SemanticEdit,
        direction: EditDirection,
        next_revision: u64,
    ) -> Result<(), CommandError> {
        match &edit.target {
            SemanticEditTarget::Map {
                map_id,
                before_contract,
                after_contract,
                dirty_chunks,
                edit: map_edit,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    current_uses_after,
                    target_path,
                    target_contract,
                    target_uses_after,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        true,
                        &edit.before_working_copy_path,
                        before_contract,
                        false,
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        false,
                        &edit.after_working_copy_path,
                        after_contract,
                        true,
                    ),
                };
                let imported = self
                    .imported_packages
                    .get(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史记录对应的地图工作副本已失效"))?;
                if &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current_contract.as_ref()
                    || !imported.maps.get(map_id).is_some_and(|map| {
                        semantic_edit_state_matches(edit, map, current_uses_after)
                    })
                {
                    return Err(history_conflict("当前地图工作副本与语义历史记录不一致"));
                }
                let maps =
                    load_verified_project_artifact_working_copy(target_path, target_contract)?
                        .into_iter()
                        .map(|map| (map.map_id, map))
                        .collect::<BTreeMap<_, _>>();
                if !viewport_topologies_match(&imported.maps, &maps, edit.spatial_mutation()) {
                    return Err(history_conflict(
                        "历史版本意外改变了地图网格、标签或空间索引身份",
                    ));
                }
                if !maps
                    .get(map_id)
                    .is_some_and(|map| semantic_edit_state_matches(edit, map, target_uses_after))
                {
                    return Err(history_conflict("历史版本复检结果与语义反向差异不一致"));
                }
                let viewport_index = imported
                    .viewport_indexes
                    .get(map_id)
                    .ok_or_else(|| history_conflict("历史记录对应的视口空间索引已失效"))?;
                let viewport_update = match map_edit {
                    MapSemanticEditTarget::Resize { .. } => {
                        let target_map = maps
                            .get(map_id)
                            .ok_or_else(|| history_conflict("历史版本缺少目标地图"))?;
                        PreparedViewportUpdate::Rebuilt(ViewportIndex::build(
                            target_map,
                            next_revision,
                        )?)
                    }
                    MapSemanticEditTarget::RasterCells { changes, .. } => {
                        let changes = if target_uses_after {
                            changes.to_vec()
                        } else {
                            changes
                                .iter()
                                .map(|change| RasterCellChange {
                                    index: change.index,
                                    before: change.after,
                                    after: change.before,
                                })
                                .collect()
                        };
                        let target_map = maps
                            .get(map_id)
                            .ok_or_else(|| history_conflict("历史版本缺少目标地图"))?;
                        PreparedViewportUpdate::Raster(viewport_index.prepare_raster_update(
                            target_map,
                            &changes,
                            next_revision,
                        )?)
                    }
                    _ => PreparedViewportUpdate::Chunks(
                        viewport_index.prepare_chunk_version_update(dirty_chunks, next_revision)?,
                    ),
                };
                let imported = self
                    .imported_packages
                    .get_mut(&edit.import_id)
                    .ok_or_else(|| history_conflict("历史恢复时地图工作副本注册信息意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = target_contract.as_ref().clone();
                imported.maps = maps;
                match viewport_update {
                    PreparedViewportUpdate::Chunks(update) => {
                        imported
                            .viewport_indexes
                            .get_mut(map_id)
                            .expect("历史恢复前已验证的视口空间索引必须仍存在")
                            .commit_chunk_version_update(update);
                    }
                    PreparedViewportUpdate::Raster(update) => {
                        imported
                            .viewport_indexes
                            .get_mut(map_id)
                            .expect("历史恢复前已验证的视口空间索引必须仍存在")
                            .commit_raster_update(update)
                    }
                    PreparedViewportUpdate::Rebuilt(index) => {
                        imported.viewport_indexes.insert(*map_id, index);
                    }
                }
                Ok(())
            }
            _ => Err(CommandError::internal("历史恢复分派与语义编辑类型不一致")),
        }
    }
}
