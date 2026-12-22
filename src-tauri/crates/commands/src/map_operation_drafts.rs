use super::*;

#[derive(Default)]
pub(super) struct MapOperationDrafts {
    pub(super) scenarios: BTreeMap<String, ImportedScenario>,
    pub(super) events: BTreeMap<String, ImportedEventDocument>,
    pub(super) managed: ManagedResourceRegistry,
    pub(super) consumed_managed_ids: BTreeSet<String>,
}

impl WorkspaceService {
    pub(super) fn map_operation_draft_is_saved(&self, id: &str) -> bool {
        if let Some(event) = self.imported_event_documents.get(id) {
            return event.working_copy_path == event.saved_working_copy_path;
        }
        if let Some(scenario) = self.imported_scenarios.get(id) {
            return scenario.working_copy_path == scenario.saved_working_copy_path;
        }
        self.managed_resources
            .iter()
            .any(|(resource_id, resource)| {
                let state = resource.session_state();
                resource_id == id
                    && !resource.is_dirty()
                    && state.working_copy_path == state.saved_working_copy_path
            })
    }

    pub(super) fn preserve_map_operation_drafts(
        &self,
        assets: &Path,
        staged_assets: &Path,
    ) -> Result<MapOperationDrafts, CommandError> {
        self.preserve_map_file_operation_drafts(assets, staged_assets, None)
    }

    pub(super) fn preserve_map_file_operation_drafts(
        &self,
        assets: &Path,
        staged_assets: &Path,
        changed_paths: Option<&BTreeSet<String>>,
    ) -> Result<MapOperationDrafts, CommandError> {
        self.preserve_map_drafts_excluding(assets, staged_assets, changed_paths, &BTreeSet::new())
    }

    pub(super) fn preserve_map_migration_drafts(
        &self, assets: &Path, staged_assets: &Path, consumed: &BTreeSet<String>,
    ) -> Result<MapOperationDrafts, CommandError> {
        self.preserve_map_drafts_excluding(assets, staged_assets, None, consumed)
    }

    fn preserve_map_drafts_excluding(
        &self, assets: &Path, staged_assets: &Path,
        changed_paths: Option<&BTreeSet<String>>, consumed: &BTreeSet<String>,
    ) -> Result<MapOperationDrafts, CommandError> {
        let verify_source = |source: &Path| {
            let unchanged = changed_paths.is_some_and(|paths| {
                source.strip_prefix(assets).is_ok_and(|relative| {
                    !paths.contains(&relative.to_string_lossy().replace('\\', "/"))
                })
            });
            verify_unchanged_source(source, assets, if unchanged { assets } else { staged_assets })
        };
        let mut drafts = MapOperationDrafts {
            managed: self.managed_resources.saved_pending_snapshot()?,
            consumed_managed_ids: consumed.iter().filter(|id| self.managed_resources.contains(id)).cloned().collect(),
            ..MapOperationDrafts::default()
        };
        drafts.managed.exclude_deployed_snapshot_resources(consumed);
        for (id, event) in &self.imported_event_documents {
            if event.working_copy_path == event.deployed_working_copy_path {
                continue;
            }
            if !self.map_operation_draft_is_saved(id) {
                return Err(unsaved(id));
            }
            let verified = load_verified_scenario_events_xml_inspection(
                &event.working_copy_path,
                &event.contract,
            )?;
            if verified.document != event.document || verified.popup_layout != event.popup_layout {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件草稿与磁盘工作副本不一致",
                    false,
                ));
            }
            if consumed.contains(id) { continue; }
            verify_source(&event.source_path)?;
            drafts.events.insert(id.clone(), event.clone());
        }
        for (id, scenario) in &self.imported_scenarios {
            if scenario.working_copy_path == scenario.deployed_working_copy_path {
                continue;
            }
            if !self.map_operation_draft_is_saved(id) {
                return Err(unsaved(id));
            }
            let verified = load_verified_scenario_xml_inspection(
                &scenario.working_copy_path,
                &scenario.contract,
            )?;
            if verified.scenario != scenario.scenario {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "剧本草稿与磁盘工作副本不一致",
                    false,
                ));
            }
            if consumed.contains(id) { continue; }
            verify_source(&scenario.source_path)?;
            verify_source(&scenario.source_path.with_extension("bin"))?;
            drafts.scenarios.insert(id.clone(), scenario.clone());
        }
        for (_, resource) in drafts.managed.iter() {
            if resource.target_scope() != DeployTargetScope::Assets {
                continue;
            }
            for file in resource.state_files()? {
                verify_source(&assets.join(&file.relative_path))?;
            }
            for path in resource.deployment_removals()? {
                verify_source(&assets.join(path))?;
            }
        }
        
        if !drafts.scenarios.is_empty()
            || !drafts.events.is_empty()
            || drafts.managed.iter().next().is_some()
        {
            self.persist_project_session_checkpoint()?;
        }
        Ok(drafts)
    }
}

fn unsaved(id: &str) -> CommandError {
    CommandError::new(
        "MAP_OPERATION_UNSAVED_DRAFT",
        format!("工作副本 {id} 尚未保存，不能重载工程"),
        true,
    )
}

fn verify_unchanged_source(
    source: &Path,
    assets: &Path,
    staged_assets: &Path,
) -> Result<(), CommandError> {
    let Ok(relative) = source.strip_prefix(assets) else {
        return Ok(());
    };
    if read_optional_file(source)? != read_optional_file(&staged_assets.join(relative))? {
        return Err(CommandError::new(
            "MAP_OPERATION_DRAFT_CONFLICT",
            format!("本次地图操作会改写 {}，而该资源仍有待应用草稿。请先处理这份直接关联的草稿，其他未完成配置不受影响。", relative.display()),
            false,
        ));
    }
    Ok(())
}

fn read_optional_file(path: &Path) -> Result<Option<Vec<u8>>, CommandError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            fs::read(path).map(Some).map_err(|error| {
                CommandError::internal(format!("无法复检资源 {}：{error}", path.display()))
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(_) => Err(CommandError::new(
            "MAP_OPERATION_SOURCE_UNSAFE",
            format!("资源路径不是普通文件：{}", path.display()),
            false,
        )),
        Err(error) => Err(CommandError::internal(format!(
            "无法复检资源 {}：{error}",
            path.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_map_changes_do_not_require_complete_event_content() {
        let original = tempfile::tempdir().unwrap();
        let staged = tempfile::tempdir().unwrap();
        let event = b"<event><notice enabled=\"1\" title=\"Draft\"/></event>";
        fs::write(original.path().join("scenario_events.xml"), event).unwrap();
        fs::write(staged.path().join("scenario_events.xml"), event).unwrap();
        fs::write(original.path().join("map.ini"), b"1").unwrap();
        fs::write(staged.path().join("map.ini"), b"2").unwrap();
        verify_unchanged_source(
            &original.path().join("scenario_events.xml"),
            original.path(),
            staged.path(),
        )
        .unwrap();
    }

    #[test]
    fn editing_or_removing_the_same_source_is_a_real_conflict() {
        let original = tempfile::tempdir().unwrap();
        let staged = tempfile::tempdir().unwrap();
        let source = original.path().join("scenario_events.xml");
        fs::write(&source, b"original").unwrap();
        let removed = verify_unchanged_source(&source, original.path(), staged.path()).unwrap_err();
        assert_eq!(removed.code, "MAP_OPERATION_DRAFT_CONFLICT");
        fs::write(staged.path().join("scenario_events.xml"), b"changed").unwrap();
        let changed = verify_unchanged_source(&source, original.path(), staged.path()).unwrap_err();
        assert_eq!(changed.code, "MAP_OPERATION_DRAFT_CONFLICT");
    }

    #[test]
    fn new_event_without_a_runtime_source_can_remain_a_draft() {
        let original = tempfile::tempdir().unwrap();
        let staged = tempfile::tempdir().unwrap();
        verify_unchanged_source(
            &original.path().join("scenario_events.xml"),
            original.path(),
            staged.path(),
        )
        .unwrap();
    }

    #[test]
    fn empty_preservation_does_not_require_a_new_checkpoint() {
        let original = tempfile::tempdir().unwrap();
        let staged = tempfile::tempdir().unwrap();
        let drafts = WorkspaceService::default()
            .preserve_map_operation_drafts(original.path(), staged.path())
            .unwrap();
        assert!(drafts.events.is_empty());
        assert!(drafts.scenarios.is_empty());
        assert!(drafts.managed.iter().next().is_none());
    }
}
