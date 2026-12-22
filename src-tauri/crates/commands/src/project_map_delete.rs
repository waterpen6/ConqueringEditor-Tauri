use super::*;
#[path = "project_map_delete_state.rs"]
mod state;

struct DeletedMapSnapshot {
    import_id: String,
    package: ImportedPackage,
    previous_working_copy: PathBuf,
    writable: BTreeSet<String>,
    removed: BTreeSet<String>,
    verified_capabilities: Option<BTreeMap<u32, Vec<CapabilityEntry>>>,
}

impl WorkspaceService {
    pub(super) fn delete_project_map_files(
        &mut self,
        request: &CommandEnvelope<ManageProjectMapPayload>,
        root: &Path,
        assets: &Path,
        maps: &[NativePackageMapManifestV3],
        inventory: &MapReplacementInventory,
        removed_ids: &BTreeSet<u32>,
        verified_import: Option<&str>,
        remove_bindings: bool,
    ) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        let started = std::time::Instant::now();
        let payload = &request.payload;
        let mut removed_paths = inventory.map_files.iter()
            .filter(|path| managed_map_file_id(path).is_some_and(|id| removed_ids.contains(&id)))
            .cloned().collect::<BTreeSet<_>>();
        let (app, transactions) = deployment_recovery_roots(root)?;
        let mut exchange = prepare_file_batch_exchange(&app, &transactions, &request.operation_id)?;
        let prefix = Path::new("src/main/assets");
        let cleanup_view = remove_bindings.then(temporary_snapshot).transpose()?;
        let (cleanup, cleanup_writes) = if let Some(view) = &cleanup_view {
            cleanup::stage_map_cleanup_batch(root, assets, view.path(), inventory, removed_ids)?
        } else { (cleanup::MapCleanup::default(), BTreeMap::new()) };
        trace_delete_phase("cleanup-prepared", started);
        let remove_bindings = remove_bindings && (!cleanup.scenario_files.is_empty()
            || !cleanup_writes.is_empty() || cleanup.event_file_count > 0 || cleanup.related_file_count > 0);
        removed_paths.extend(cleanup.removals.iter().cloned());
        for (path, bytes) in &cleanup_writes {
            exchange.stage_file(&prefix.join(path), bytes)?;
        }
        exchange.stage_removals(&removed_paths.iter().map(|path| prefix.join(path)).collect::<Vec<_>>())?;
        let list = adapters::encode_native_map_list_update(
            assets, maps, removed_ids,
        )?;
        exchange.stage_file(&prefix.join(MAP_LIST_FILE), &list)?;
        let ids = maps.iter().map(|map| map.map_id).collect::<Vec<_>>();
        let (runtime, _) = select_runtime_map_id(assets, &ids)?;
        exchange.stage_file(&prefix.join(MAP_RUNTIME_SELECTION_FILE), format!("{runtime}\n").as_bytes())?;

        
        
        let staged_assets = exchange.staging_root().join(prefix);
        let actual_names = adapters::read_native_map_names(&staged_assets)?;
        let expected_names = if assets.join(MAP_LIST_FILE).is_file() {
            adapters::read_native_map_names(assets)?.into_iter()
                .filter(|(id, _)| !removed_ids.contains(id)).collect::<BTreeMap<_, _>>()
        } else {
            maps.iter().map(|map| (map.map_id, map.name.clone())).collect::<BTreeMap<_, _>>()
        };
        if actual_names != expected_names || !ids.contains(&runtime) {
            return Err(CommandError::internal("地图删除暂存索引与保留地图不一致"));
        }
        let mut changed_paths = removed_paths.clone();
        changed_paths.extend([MAP_LIST_FILE.to_owned(), MAP_RUNTIME_SELECTION_FILE.to_owned()]);
        changed_paths.extend(cleanup_writes.keys().cloned());
        let preserved = self.preserve_map_file_operation_drafts(assets, &staged_assets, Some(&changed_paths))?;
        trace_delete_phase("files-staged", started);
        let snapshot = verified_import.map(|id| self.prepare_deleted_map_snapshot(id, removed_ids, &list,
            &format!("{}-maps", request.operation_id))).transpose()?.flatten();
        trace_delete_phase("snapshot-derived", started);
        if snapshot.is_none() {
            if assets_fingerprint(assets)? != payload.fingerprint {
                return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "工程资源在删除前发生变化，请刷新后重试", true));
            }
            trace_delete_phase("source-rechecked", started);
            let committed = exchange.commit()?;
            trace_delete_phase("files-committed", started);
            let mut result = self.finish_map_management(request, root, maps, committed.backup_path,
                2 + cleanup_writes.len(), cleanup.map_file_count, preserved)?;
            result.value.removed_scenario_file_count = cleanup.scenario_file_count;
            result.value.removed_event_file_count = cleanup.event_file_count;
            result.value.removed_related_file_count = cleanup.related_file_count;
            trace_delete_phase("session-reloaded", started);
            return Ok(result);
        }
        std::thread::scope(|scope| {
        let history_job = if let Some(snapshot) = snapshot.as_ref().filter(|_| !remove_bindings) {
            let id = &snapshot.import_id;
            let package = &snapshot.package;
            let working = self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
            let mut resources = self.project_session_resources(&working)?;
            let resource = resources.iter_mut().find(|resource| resource.resource_id == *id)
                .ok_or_else(|| CommandError::internal("地图历史缺少原工作副本"))?;
            let locator = working_copy_locator(&working, &package.working_copy_path)?;
            resource.current_version = locator.clone();
            resource.saved_version = locator.clone();
            resource.deployed_version = Some(locator);
            Some(scope.spawn(move || storage::prehash_semantic_history_resources(&working, &resources)))
        } else { None };
        let checkpoint_job = if !self.project_summary()?.dirty {
            if let Some(snapshot) = &snapshot {
                let working = self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
                let source = snapshot.package.working_copy_path.clone();
                let previous = snapshot.previous_working_copy.clone();
                let writable = snapshot.writable.clone();
                let removed = snapshot.removed.clone();
                Some(scope.spawn(move || storage::prepare_derived_portable_checkpoint_object(
                    root, &working, &previous, &source, &writable, &removed,
                )))
            } else { None }
        } else { None };
        
        
        if assets_fingerprint(assets)? != payload.fingerprint {
            return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "工程资源在删除前发生变化，请刷新后重试", true));
        }
        let committed = exchange.commit()?;
        trace_delete_phase("files-committed", started);
        if let Some(snapshot) = snapshot {
            let id = snapshot.import_id;
            let mut package = snapshot.package;
            let mut warnings = Vec::new();
            let adopted = (|| {
                let entries = storage::read_committed_file_batch_changes(&app, &transactions, &request.operation_id)?;
                let changes = entries.into_iter().map(|entry| {
                    let path = entry.path.strip_prefix("src/main/assets/")
                        .ok_or_else(|| CommandError::internal("地图删除事务包含其它目录"))?.to_owned();
                    Ok((path, (entry.previous, entry.next)))
                }).collect::<Result<adapters::NativeSourceFileChanges, CommandError>>()?;
                package.migration_report = Some(adapters::native_source_report_after_replacement(
                    &package.source_path, package.migration_report.as_ref().unwrap(), &changes)?
                    .ok_or_else(|| CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "地图删除后来源资源与事务回执不一致", true))?);
                package.migration_report.as_mut().unwrap().generated_files = package.contract.native_contract().unwrap().maps()
                    .iter().flat_map(|map| map.files.metadata.iter().chain(&map.files.editor_assets).cloned()).collect();
                trace_delete_phase("source-report-verified", started);
                let prepared = checkpoint_job.map(|job| job.join()
                    .map_err(|_| CommandError::internal("地图检查点准备线程异常退出"))?).transpose()?;
                let history = history_job.map(|job| job.join()
                    .map_err(|_| CommandError::internal("地图历史校验线程异常退出"))?).transpose()?;
                trace_delete_phase("checkpoint-prepared", started);
                let changes = if remove_bindings {
                    Some(self.refresh_deleted_map_bindings(&request.operation_id, root, assets, &changed_paths, &cleanup.scenario_files)?)
                } else { None };
                trace_delete_phase("bindings-refreshed", started);
                let mut update = self.adopt_project_map_snapshot(&request.operation_id, &id, package, maps, &[],
                    prepared.as_ref(), history.as_ref(), snapshot.verified_capabilities.as_ref())?;
                if let Some((mut changes, binding_warnings)) = changes {
                    warnings.extend(binding_warnings);
                    changes.revision = update.summary.revision;
                    changes.dirty = update.summary.dirty;
                    changes.dirty_import_ids = update.summary.dirty_import_ids.clone();
                    changes.pending_deployment_import_ids = update.summary.pending_deployment_import_ids.clone();
                    changes.can_undo = update.summary.can_undo;
                    changes.can_redo = update.summary.can_redo;
                    update.change_set = Some(changes);
                }
                Ok::<_, CommandError>(update)
            })();
            let (metadata_update, reload_error, revision) = match adopted {
                Ok(update) => { let revision = update.summary.revision; (Some(update), None, revision) },
                Err(error) => {
                    self.clear_project_session();
                    (None, Some(DeploymentRecoveryReloadError { code: error.code, message: error.message, retryable: error.retryable }), 0)
                }
            };
            eprintln!("[map-delete] completed {}ms", started.elapsed().as_millis());
            return Ok(CommandResult {
                operation_id: request.operation_id.clone(), revision, warnings,
                value: ProjectMapReplacementResult {
                    metadata_update, import_id: String::new(), root_path: native_path_string(root),
                    backup_path: native_path_string(&committed.backup_path), map_ids: ids,
                    replaced_file_count: 2 + cleanup_writes.len(),
                    removed_map_file_count: removed_paths.len() - cleanup.scenario_file_count - cleanup.event_file_count - cleanup.related_file_count,
                    removed_scenario_file_count: cleanup.scenario_file_count,
                    removed_event_file_count: cleanup.event_file_count, removed_related_file_count: cleanup.related_file_count,
                    reloaded_project: None, reload_error,
                },
            });
        }
        self.finish_map_management(request, root, maps, committed.backup_path, 2, removed_paths.len(), preserved)
        })
    }

    fn prepare_deleted_map_snapshot(&self, import_id: &str, removed_ids: &BTreeSet<u32>, list: &[u8], operation_id: &str)
        -> Result<Option<DeletedMapSnapshot>, CommandError> {
        let previous = self.imported_packages.get(import_id).ok_or_else(|| CommandError::internal("原地图工作副本缺失"))?;
        let Some(mut manifest) = previous.contract.native_contract().and_then(|contract| contract.v3_manifest()).cloned()
            else { return Ok(None); };
        let Some(identity) = &previous.verified_working_copy_identity else { return Ok(None); };
        if identity.path != previous.working_copy_path
            || storage::directory_tree_sha256(&identity.path, "待保留的地图工作副本", "WORKING_COPY_VERIFICATION_FAILED")? != identity.sha256 {
            return Err(CommandError::new("WORKING_COPY_VERIFICATION_FAILED", "地图工作副本内容已变化，不能复用原几何数据", false));
        }
        let files = |map: &NativePackageMapManifestV3| map.files.native.iter().chain(&map.files.runtime)
            .chain(&map.files.metadata).chain(&map.files.editor_assets).chain(map.files.source.iter()).cloned().collect::<BTreeSet<_>>();
        let old_files = manifest.maps.iter().filter(|map| removed_ids.contains(&map.map_id)).flat_map(files).collect::<BTreeSet<_>>();
        manifest.maps.retain(|map| !removed_ids.contains(&map.map_id));
        manifest.map_ids = manifest.maps.iter().map(|map| map.map_id).collect();
        let retained_files = manifest.maps.iter().flat_map(files).collect::<BTreeSet<_>>();
        let removed_files = old_files.difference(&retained_files).cloned().collect();
        let working = self.working_copy_root.as_ref().ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
        let locator = working_copy_locator(working, &previous.working_copy_path)?;
        let verified_capabilities = self.managed_resource_checkpoint_cache.as_ref()
            .and_then(|cache| cache.project_artifact_capabilities.get(import_id))
            .filter(|cached| cached.current_version == locator && cached.working_copy_sha256 == identity.sha256)
            .map(|cached| cached.capabilities_by_map.clone());
        let writable = BTreeSet::from(["manifest.json".into(), MAP_LIST_FILE.into()]);
        let transaction = storage::prepare_derived_working_copy_with_removals(&previous.working_copy_path,
            &working.join("imports"), operation_id, &writable, &removed_files)?;
        fs::write(transaction.staging_root().join("manifest.json"), serde_json::to_vec(&manifest)
            .map_err(|error| CommandError::internal(error.to_string()))?).map_err(|error| CommandError::internal(error.to_string()))?;
        fs::write(transaction.staging_root().join(MAP_LIST_FILE), list).map_err(|error| CommandError::internal(error.to_string()))?;
        let (contract, _) = adapters::load_verified_native_package_selected_maps(transaction.staging_root(), &manifest, &BTreeSet::new())?;
        let mut package = previous.clone();
        package.contract = ProjectArtifactContract::Native(contract);
        package.maps.retain(|id, _| !removed_ids.contains(id));
        package.viewport_indexes.retain(|id, _| !removed_ids.contains(id));
        package.working_copy_path = transaction.commit()?;
        package.saved_working_copy_path = package.working_copy_path.clone();
        package.deployed_working_copy_path = package.working_copy_path.clone();
        package.verified_working_copy_identity = None;
        Ok(Some(DeletedMapSnapshot {
            import_id: import_id.to_owned(), package,
            previous_working_copy: previous.working_copy_path.clone(), writable, removed: removed_files,
            verified_capabilities,
        }))
    }
}
