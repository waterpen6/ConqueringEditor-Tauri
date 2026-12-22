use super::*;
use sha2::{Digest, Sha256};

impl WorkspaceService {
    pub(super) fn append_project_map_files(
        &mut self,
        request: &CommandEnvelope<ManageProjectMapPayload>,
        root: &Path,
        assets: &Path,
        maps: &[NativePackageMapManifestV3],
        source: &ImportedPackage,
        additions: &[(NativePackageMapManifestV3, u32)],
        source_fingerprint: &str,
        verified_import: Option<&str>,
    ) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
        let list = adapters::encode_native_map_list_update(assets, maps,
            &additions.iter().map(|(_, id)| *id).collect())?;
        let (app, transactions) = deployment_recovery_roots(root)?;
        let mut exchange = prepare_file_batch_exchange(&app, &transactions, &request.operation_id)?;
        let prefix = Path::new("src/main/assets");
        let mut snapshot = self.appended_map_snapshot_task(root, assets, source, additions, &list, &request.operation_id, verified_import)?;
        let ready = if let Some(task) = snapshot.as_mut().filter(|task| !task.renumbered.is_empty()) {
            let (sender, receiver) = std::sync::mpsc::channel();
            task.staged_source = Some((exchange.staging_root().join(prefix), receiver));
            Some(sender)
        } else { None };
        let merged_job = scope.spawn(move || snapshot.map(AppendedMapSnapshotTask::run).transpose());
        let mut changed = BTreeSet::new();
        let mut written_sha256 = BTreeMap::new();
        let mut written = 0;
        for (map, target_id) in additions {
            let mut deployed_files = Vec::new();
            let mut batch = Vec::new();
            let mut batch_bytes = 0;
            for mapping in deploy_file_mappings(map, *target_id)? {
                if assets.join(&mapping.target_path).try_exists().map_err(|e| CommandError::internal(e.to_string()))? {
                    return Err(CommandError::new("MAP_RESOURCE_CONFLICT",
                        format!("追加地图资源 {} 已存在", mapping.target_path), false));
                }
                let relative = prefix.join(&mapping.target_path);
                exchange.expect_target_sha256(&relative, None)?;
                let bytes = read_map_deployment_file(&source.working_copy_path, map, *target_id, &mapping)?;
                written_sha256.insert(mapping.target_path.clone(), format!("{:x}", Sha256::digest(&bytes)));
                batch_bytes += bytes.len();
                batch.push((relative, bytes));
                if batch.len() >= 256 || batch_bytes >= 16 * 1024 * 1024 {
                    exchange.stage_files(&batch)?;
                    batch.clear();
                    batch_bytes = 0;
                }
                changed.insert(mapping.target_path.clone());
                deployed_files.push(mapping.target_path);
                written += 1;
            }
            exchange.stage_files(&batch)?;
            
            
            adapters::validate_native_map_files(&exchange.staging_root().join(prefix),
                *target_id, map, &deployed_files, &source.working_copy_path)?;
        }
        if let Some(sender) = ready {
            
            let _ = sender.send(());
        }
        let list_path = prefix.join(MAP_LIST_FILE);
        trace_append("staged-and-verified", started);
        let previous_list = match fs::read(assets.join(MAP_LIST_FILE)) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(CommandError::internal(format!("无法复检地图列表：{error}"))),
        };
        let previous_hash = previous_list.as_ref().map(|bytes| format!("{:x}", Sha256::digest(bytes)));
        exchange.expect_target_sha256(&list_path, previous_hash.as_deref())?;
        exchange.stage_file(&list_path, &list)?;
        written_sha256.insert(MAP_LIST_FILE.into(), format!("{:x}", Sha256::digest(&list)));
        changed.insert(MAP_LIST_FILE.into());
        written += 1;
        let staged_assets = exchange.staging_root().join(prefix);
        let names = adapters::read_native_map_names(&staged_assets)?;
        let mut expected = if previous_list.is_some() { adapters::read_native_map_names(assets)? }
            else { maps.iter().map(|map| (map.map_id, map.name.clone())).collect::<BTreeMap<_, _>>() };
        for (_, id) in additions {
            let map = maps.iter().find(|map| map.map_id == *id).ok_or_else(|| CommandError::internal("追加地图索引缺失"))?;
            expected.insert(*id, map.name.clone());
        }
        if names != expected {
            return Err(CommandError::internal("追加地图暂存索引与请求不一致"));
        }
        let preserved = self.preserve_map_file_operation_drafts(assets, &staged_assets, Some(&changed))?;
        let merged = merged_job.join().map_err(|_| CommandError::internal("地图工作副本准备线程异常退出"))??;
        trace_append(if merged.is_some() { "merged" } else { "merge-unavailable" }, started);
        let retired_import_ids = request.payload.import_id.iter().filter(|id| {
            merged.as_ref().is_some_and(|(current_id, _)| current_id != *id)
                && source.source_path != root && source.source_path != assets
                && source.maps.keys().all(|map_id| additions.iter().any(|(map, _)| map.map_id == *map_id))
        }).cloned().collect::<Vec<_>>();
        let history_job = if let Some((id, package)) = &merged {
            let working = self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
            let mut resources = self.project_session_resources(&working)?;
            resources.retain(|resource| !retired_import_ids.contains(&resource.resource_id));
            let resource = resources.iter_mut().find(|resource| resource.resource_id == *id)
                .ok_or_else(|| CommandError::internal("地图历史缺少原工作副本"))?;
            let locator = working_copy_locator(&working, &package.working_copy_path)?;
            resource.current_version = locator.clone();
            resource.saved_version = locator.clone();
            resource.deployed_version = Some(locator);
            
            
            Some(scope.spawn(move || storage::prehash_semantic_history_resources(&working, &resources)))
        } else { None };
        
        
        let checkpoint_job = if !self.project_summary()?.dirty {
            merged.as_ref().map(|(_, package)| {
                let source = package.working_copy_path.clone();
                scope.spawn(move || storage::prepare_portable_checkpoint_object(root, &source))
            })
        } else { None };
        let source_check = scope.spawn(|| assets_fingerprint(&source.working_copy_path));
        let target_check = assets_fingerprint(assets);
        let verified_source = source_check.join().map_err(|_| CommandError::internal("来源地图复检线程异常退出"))??;
        if target_check? != request.payload.fingerprint || verified_source != source_fingerprint {
            return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED",
                "工程或来源地图在暂存期间发生变化，请刷新后重试", true));
        }
        
        
        let committed = exchange.commit()?;
        trace_append("committed", started);
        if let Some((id, package)) = merged {
            let prepared = checkpoint_job.map(|job| job.join()
                .map_err(|_| CommandError::internal("地图检查点准备线程异常退出"))?)
                .transpose();
            let history = history_job.map(|job| job.join()
                .map_err(|_| CommandError::internal("地图历史校验线程异常退出"))?)
                .transpose();
            let adopted = prepared.and_then(|prepared| history.and_then(|history| self.adopt_appended_map_snapshot(&request.operation_id, &id, package,
                previous_list.as_deref(), &written_sha256, maps, &retired_import_ids, prepared.as_ref(), history.as_ref())));
            let (metadata_update, reload_error, revision) = match adopted {
                Ok(update) => { let revision = update.summary.revision; (Some(update), None, revision) },
                Err(error) => {
                    self.clear_project_session();
                    (None, Some(DeploymentRecoveryReloadError { code: error.code, message: error.message, retryable: error.retryable }), 0)
                }
            };
            trace_append("adopted", started);
            return Ok(CommandResult {
                operation_id: request.operation_id.clone(), revision, warnings: Vec::new(),
                value: ProjectMapReplacementResult {
                    metadata_update, import_id: request.payload.import_id.clone().unwrap_or_default(),
                    root_path: native_path_string(root), backup_path: native_path_string(&committed.backup_path),
                    map_ids: maps.iter().map(|map| map.map_id).collect(), replaced_file_count: written,
                    removed_map_file_count: 0, removed_scenario_file_count: 0, removed_event_file_count: 0,
                    removed_related_file_count: 0, reloaded_project: None, reload_error,
                }
            });
        }
        trace_append("snapshot-verified", started);
        let result = self.finish_map_management(request, root, maps, committed.backup_path, written, 0, preserved);
        trace_append("reloaded", started);
        result
        })
    }

    pub(super) fn prepare_appended_map_snapshot(
        &self, root: &Path, assets: &Path, source: &ImportedPackage,
        additions: &[(NativePackageMapManifestV3, u32)], list: &[u8], operation_id: &str,
    ) -> Result<Option<(String, ImportedPackage)>, CommandError> {
        self.appended_map_snapshot_task(root, assets, source, additions, list, operation_id, None)?
            .map(AppendedMapSnapshotTask::run).transpose()
    }

    fn appended_map_snapshot_task(
        &self, root: &Path, assets: &Path, source: &ImportedPackage,
        additions: &[(NativePackageMapManifestV3, u32)], list: &[u8], operation_id: &str,
        verified_import: Option<&str>,
    ) -> Result<Option<AppendedMapSnapshotTask>, CommandError> {
        if additions.iter().any(|(map, _)| source.contract.native_map(map.map_id) != Some(map)) {
            return Ok(None);
        }
        let Some((previous_id, previous)) = self.imported_packages.iter().find(|(id, package)|
            verified_import.is_none_or(|verified| id.as_str() == verified)
            &&
            (package.source_path == root || package.source_path == assets)
            && package.working_copy_path == package.deployed_working_copy_path
            && package.migration_report.as_ref().is_some_and(adapters::native_source_report_supports_fast_restore))
        else { return Ok(None); };
        let Some(mut manifest) = previous.contract.native_contract().and_then(|c| c.v3_manifest()).cloned()
            else { return Ok(None); };
        let Some(source_manifest) = source.contract.native_contract().and_then(|c| c.v3_manifest())
            else { return Ok(None); };
        let mut files = BTreeSet::new();
        let mut renumbered = Vec::new();
        let mut writable = BTreeSet::new();
        for (map, target_id) in additions {
            if manifest.map_ids.contains(target_id) { return Ok(None); }
            let mut target = adapters::remap_editor_map_descriptor(map, *target_id);
            let remap = |name: &String| remap_deploy_file_name(name, map.map_id, *target_id)
                .ok_or_else(|| CommandError::internal("地图工作副本资源编号无法映射"));
            target.files.native = map.files.native.iter().map(remap).collect::<Result<_, _>>()?;
            target.files.runtime = map.files.runtime.iter().map(remap).collect::<Result<_, _>>()?;
            let target_files = target.files.native.iter().chain(&target.files.runtime).chain(&target.files.metadata)
                .chain(&target.files.editor_assets).chain(target.files.source.iter()).cloned().collect::<BTreeSet<_>>();
            writable.extend(target_files.iter().cloned());
            if map.map_id == *target_id { files.extend(target_files); }
            else { renumbered.push(target.clone()); }
            manifest.maps.push(target);
        }
        files.remove(MAP_LIST_FILE);
        writable.extend(["manifest.json".into(), MAP_LIST_FILE.into()]);
        let working_root = self.working_copy_root.as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
        manifest.maps.sort_by_key(|map| map.map_id);
        manifest.map_ids = manifest.maps.iter().map(|map| map.map_id).collect();
        manifest.version = manifest.version.max(source_manifest.version);
        Ok(Some(AppendedMapSnapshotTask {
            previous_id: previous_id.clone(), previous_source: previous.source_path.clone(),
            previous_working: previous.working_copy_path.clone(), report: previous.migration_report.clone().unwrap(),
            source_working: source.working_copy_path.clone(), working_root: working_root.clone(),
            id: format!("{operation_id}-maps"), manifest, files, writable, list: list.to_vec(),
            revision: increment_revision(self.project_summary()?.revision)?,
            verify_previous: verified_import.is_none(),
            renumbered, staged_source: None,
        }))
    }

    fn adopt_appended_map_snapshot(
        &mut self, operation_id: &str, id: &str, mut package: ImportedPackage,
        previous_list: Option<&[u8]>, written_sha256: &BTreeMap<String, String>,
        maps: &[NativePackageMapManifestV3],
        retired_import_ids: &[String],
        prepared: Option<&storage::PreparedPortableCheckpointObject>,
        history: Option<&storage::VerifiedSemanticHistoryHashes>,
    ) -> Result<domain::ProjectMapMetadataUpdate, CommandError> {
        package.migration_report = Some(adapters::native_source_report_after_append(
            &package.source_path, package.migration_report.as_ref().unwrap(), previous_list, written_sha256)?);
        self.adopt_project_map_snapshot(operation_id, id, package, maps, retired_import_ids, prepared, history, None)
    }

    pub(super) fn adopt_project_map_snapshot(
        &mut self, operation_id: &str, id: &str, mut package: ImportedPackage,
        maps: &[NativePackageMapManifestV3], retired_import_ids: &[String],
        prepared: Option<&storage::PreparedPortableCheckpointObject>,
        history: Option<&storage::VerifiedSemanticHistoryHashes>,
        verified_capabilities: Option<&BTreeMap<u32, Vec<CapabilityEntry>>>,
    ) -> Result<domain::ProjectMapMetadataUpdate, CommandError> {
        let started = std::time::Instant::now();
        let root = self.root.clone().ok_or_else(|| CommandError::internal("工程会话缺失"))?;
        package.native_source_cache_verified = true;
        let revision = increment_revision(self.project_summary()?.revision)?;
        let report = project_artifact_capability_report_reusing_supported(&package.working_copy_path,
            &package.contract, &package.maps, verified_capabilities);
        let artifact = crate::session_restore::package_preview_with_report(id, &package, &report);
        self.imported_packages.insert(id.into(), package);
        
        
        for source_id in retired_import_ids {
            self.imported_packages.remove(source_id);
        }
        self.history = History::default();
        self.deploy_plans.clear();
        self.pending_batch_adoptions.clear();
        let current = self.summary.as_mut().ok_or_else(|| CommandError::internal("工程摘要缺失"))?;
        current.revision = revision;
        current.map_count = maps.len();
        if !maps.iter().any(|map| map.map_id == current.active_map_id) {
            current.active_map_id = maps.first().ok_or_else(|| CommandError::internal("地图事务不能移除全部地图"))?.map_id;
        }
        current.area_count = maps.iter().find(|map| map.map_id == current.active_map_id)
            .ok_or_else(|| CommandError::internal("当前地图不在保留清单中"))?.area_count;
        self.summary = Some(self.next_summary(self.project_summary()?, revision));
        self.session_id = Some(format!("{operation_id}-adopt"));
        trace_append("adopt-source-verified", started);
        let checkpoint = self.prepare_project_session_checkpoint()?;
        trace_append("adopt-checkpoint-prepared", started);
        let map_locator = checkpoint.resources.iter().find(|resource| resource.resource_id == id)
            .ok_or_else(|| CommandError::internal("地图检查点缺少新工作副本"))?.current_version.clone();
        let working = self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
        let portable = !self.project_summary()?.dirty;
        let hashes = std::thread::scope(|scope| {
            let checkpoint_job = scope.spawn(|| {
                storage::write_project_session_checkpoint(&working, &checkpoint)?;
                let result = if portable { storage::persist_portable_project_checkpoint_hashes_prepared(&root, &working, &checkpoint, prepared) }
                    else { Ok(BTreeMap::new()) };
                trace_append("adopt-portable-finished", started);
                result
            });
            let history = self.initialize_semantic_history(self.session_id.clone().as_deref().unwrap(), history);
            trace_append("adopt-history-finished", started);
            let persisted = checkpoint_job.join().map_err(|_| CommandError::internal("地图检查点写入线程异常退出"))?;
            history?;
            persisted
        })?;
        if let Some(sha256) = hashes.get(&map_locator) {
            let package = self.imported_packages.get_mut(id).ok_or_else(|| CommandError::internal("新地图工作副本缺失"))?;
            package.verified_working_copy_identity = Some(VerifiedWorkingCopyIdentity {
                path: package.working_copy_path.clone(), sha256: sha256.clone(),
            });
        }
        trace_append("adopt-checkpoint-persisted", started);
        let summary = self.project_summary()?;
        let (fingerprint, resource_state) = std::thread::scope(|scope| {
            let state_job = scope.spawn(|| inspect_project_map_resource_state(&root));
            let fingerprint = assets_fingerprint(&root.join("app/src/main/assets"));
            let resource_state = state_job.join().map_err(|_| CommandError::internal("工程资源状态读取线程异常退出"))?;
            Ok::<_, CommandError>((fingerprint?, resource_state?))
        })?;
        Ok(domain::ProjectMapMetadataUpdate {
            change_set: None,
            artifact: Some(artifact), map_id: summary.active_map_id, name: None, summary,
            retired_import_ids: retired_import_ids.to_vec(),
            fingerprint, resource_state,
        })
    }
}

struct AppendedMapSnapshotTask {
    previous_id: String,
    previous_source: PathBuf,
    previous_working: PathBuf,
    report: domain::ArtifactMigrationReport,
    source_working: PathBuf,
    working_root: PathBuf,
    id: String,
    manifest: adapters::NativePackageManifestV3,
    files: BTreeSet<String>,
    writable: BTreeSet<String>,
    list: Vec<u8>,
    revision: u64,
    verify_previous: bool,
    renumbered: Vec<NativePackageMapManifestV3>,
    staged_source: Option<(PathBuf, std::sync::mpsc::Receiver<()>)>,
}

impl AppendedMapSnapshotTask {
    fn run(mut self) -> Result<(String, ImportedPackage), CommandError> {
        let started = std::time::Instant::now();
        if self.verify_previous && !adapters::native_source_matches_migration_report(&self.previous_source, &self.report)? {
            return Err(CommandError::new("MAP_MANAGEMENT_SOURCE_CHANGED", "原有地图资源已变化", true));
        }
        let transaction = storage::prepare_derived_working_copy_with_changes(
            &self.previous_working, &self.working_root.join("imports"), &self.id, &self.writable)?;
        trace_append("snapshot-derived", started);
        let files = self.files.iter().collect::<Vec<_>>();
        copy_snapshot_files(&self.source_working, transaction.staging_root(), &files)?;
        if !self.renumbered.is_empty() {
            let (source, ready) = self.staged_source.take().ok_or_else(|| CommandError::internal("重编号地图缺少已验证暂存来源"))?;
            ready.recv().map_err(|_| CommandError::internal("重编号地图暂存未完成"))?;
            for runtime in &self.renumbered {
                let files = runtime.files.native.iter().chain(&runtime.files.runtime).collect::<Vec<_>>();
                copy_snapshot_files(&source, transaction.staging_root(), &files)?;
                let restored = adapters::restore_editor_map_sidecar(&source, transaction.staging_root(), runtime,
                    &format!("adjion{}.bin", runtime.map_id))?.ok_or_else(|| CommandError::internal("重编号地图缺少编辑元数据"))?;
                *self.manifest.maps.iter_mut().find(|map| map.map_id == runtime.map_id)
                    .ok_or_else(|| CommandError::internal("重编号地图清单缺失"))? = restored;
            }
        }
        fs::write(transaction.staging_root().join("manifest.json"),
            serde_json::to_vec(&self.manifest).map_err(|e| CommandError::internal(e.to_string()))?)
            .map_err(|e| CommandError::internal(e.to_string()))?;
        fs::write(transaction.staging_root().join(MAP_LIST_FILE), self.list)
            .map_err(|e| CommandError::internal(e.to_string()))?;
        trace_append("snapshot-resources-ready", started);
        let (contract, maps) = inspect_project_artifact_working_copy(transaction.staging_root(), &format!("native-v{}", self.manifest.version))?;
        trace_append("snapshot-inspected", started);
        let maps = maps.into_iter().map(|map| (map.map_id, map)).collect::<BTreeMap<_, _>>();
        let viewport_indexes = maps.iter().map(|(&id, map)| Ok((id, ViewportIndex::build(map, self.revision)?)))
            .collect::<Result<_, CommandError>>()?;
        let working_copy_path = transaction.commit()?;
        trace_append("snapshot-committed", started);
        Ok((self.previous_id, ImportedPackage {
            source_path: self.previous_source, source_artifact_sha256: None,
            saved_working_copy_path: working_copy_path.clone(), deployed_working_copy_path: working_copy_path.clone(),
            working_copy_path, verified_working_copy_identity: None, native_source_cache_verified: false,
            contract, maps, viewport_indexes, migration_report: Some(self.report),
        }))
    }
}

fn copy_snapshot_files(source: &Path, destination: &Path, files: &[&String]) -> Result<(), CommandError> {
    let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1).min(8).min(files.len()).max(1);
    let copy_file = |name: &&String| -> Result<(), CommandError> {
        let target = destination.join(name);
        if target.exists() {
            return Err(CommandError::new("MAP_RESOURCE_CONFLICT", format!("地图工作副本资源 {name} 已存在"), false));
        }
        if let Some(parent) = target.parent() { fs::create_dir_all(parent).map_err(|e| CommandError::internal(e.to_string()))?; }
        fs::copy(source.join(name), target).map_err(|e| CommandError::internal(e.to_string()))?;
        Ok(())
    };
    std::thread::scope(|scope| {
        let handles = (0..workers).map(|worker| {
            let copy_file = &copy_file;
            scope.spawn(move || files.iter().skip(worker).step_by(workers).try_for_each(copy_file))
        }).collect::<Vec<_>>();
        let results = handles.into_iter().map(|handle| handle.join()
            .unwrap_or_else(|_| Err(CommandError::internal("地图工作副本复制线程异常退出")))).collect::<Vec<_>>();
        results.into_iter().collect::<Result<Vec<_>, _>>().map(|_| ())
    })
}

fn trace_append(phase: &str, started: std::time::Instant) {
    use std::io::Write;
    let message = format!("[map-append] {phase} {}ms", started.elapsed().as_millis());
    eprintln!("{message}");
    if let Some(path) = std::env::var_os("WC2_MAP_TRANSFER_TRACE") {
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{message}");
        }
    }
}
