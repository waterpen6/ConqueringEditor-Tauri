use super::*;
use crate::{
    spawn_package_map_area_mask_prefetch, MapAreaMaskPrefetch,
    VerifiedWorkingCopyIdentity, MAP_AREA_MASK_CACHE_DIRECTORY,
};
use adapters::{
    native_source_report_requires_overview_upgrade,
    native_source_report_supports_fast_restore, render_native_map_overview,
    upgrade_native_source_report,
};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use storage::write_atomic;

#[cfg(test)]
#[path = "hash_tests.rs"]
mod hash_tests;

#[cfg(test)]
#[path = "cache_identity_tests.rs"]
mod cache_identity_tests;

#[derive(Default)]
pub(crate) struct ReusableProjectResources {
    pub(crate) imported_packages: BTreeMap<String, ImportedPackage>,
    pub(crate) map_area_mask_prefetch: Option<MapAreaMaskPrefetch>,
    pub(crate) imported_scenarios: BTreeMap<String, ImportedScenario>,
    pub(crate) scenario_tombstones: BTreeMap<String, ImportedScenarioTombstone>,
    pub(crate) imported_event_documents: BTreeMap<String, ImportedEventDocument>,
    pub(crate) managed_resources: Option<PreparedManagedResourceRegistry>,
    pub(crate) pending_managed_resources: ManagedResourceRegistry,
    pub(crate) managed_resource_checkpoint_cache: Option<ManagedResourceCheckpointCache>,
    pub(crate) semantic_history_hashes: Option<VerifiedSemanticHistoryHashes>,
    pub(crate) previews: Vec<ImportPreview>,
    pub(crate) warnings: Vec<ValidationIssue>,
}

pub(crate) fn load_reusable_project_resources(
    working_copy_root: &Path,
    project_root: &Path,
    scenario_resources: &[ScenarioResourceDescriptor],
    scenario_events_resource: Option<&ScenarioEventsResourceDescriptor>,
    revision: u64,
    restore_scenarios: bool,
    active_map_id: u32,
) -> Result<ReusableProjectResources, CommandError> {
    let _checkpoint_started = std::time::Instant::now();
    let profile = |stage: &str| {
        if let Some(path) = std::env::var_os("CE_OPEN_PROFILE") {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(file, "[restore-profile] {stage} {}ms", _checkpoint_started.elapsed().as_millis());
            }
        }
    };
    let checkpoint = latest_project_session_checkpoint(working_copy_root, project_root)?;
    profile("latest-checkpoint");
    let package_count = checkpoint.as_ref().map_or(0, |checkpoint| checkpoint.resources.iter()
        .filter(|resource| resource.resource_kind == ProjectSessionResourceKind::ProjectArtifact).count());
    let (hash_sender, hash_receiver) = std::sync::mpsc::sync_channel::<(String, String)>(package_count.max(1));
    let _semantic_history_started = std::time::Instant::now();
    let semantic_history_worker = checkpoint.as_ref().map(|checkpoint| {
        let working_copy_root = working_copy_root.to_path_buf();
        let resources = checkpoint.resources.iter().filter(|resource|
            restore_scenarios || !resource_versions_are_clean(resource)
                || !matches!(resource.resource_kind,
                    ProjectSessionResourceKind::Scenario | ProjectSessionResourceKind::ScenarioEvents)
        ).cloned().collect::<Vec<_>>();
        std::thread::spawn(move || {
            storage::prehash_semantic_history_resources_with_observer(&working_copy_root, &resources, &mut |locator, hash| {
                for resource in resources.iter().filter(|resource|
                    resource.resource_kind == ProjectSessionResourceKind::ProjectArtifact && resource.current_version == locator) {
                    let _ = hash_sender.send((resource.resource_id.clone(), hash.to_owned()));
                }
            })
        })
    });
    let source_tree_worker = checkpoint.as_ref().filter(|checkpoint| checkpoint.managed_resource_cache.is_some()).map(|_| {
        let source = project_root.join("app/src/main");
        std::thread::spawn(move || directory_tree_sha256(&source, "受管资源来源树", "MANAGED_RESOURCE_CACHE_SOURCE_INVALID"))
    });
    #[cfg(debug_assertions)]
    eprintln!(
        "[project-cache] latest-checkpoint {} ms",
        _checkpoint_started.elapsed().as_millis()
    );

    let assets_root = project_root.join("app/src/main/assets");
    let scenario_by_name = scenario_resources
        .iter()
        .map(|descriptor| (descriptor.file_name.to_ascii_lowercase(), descriptor))
        .collect::<BTreeMap<_, _>>();
    let mut reusable = ReusableProjectResources::default();
    let mut restored_scenario_names = BTreeSet::new();
    let mut rejected_candidates = 0usize;
    let mut reused_managed_provider_count = 0usize;

    
    
    if let Some(checkpoint) = checkpoint.as_ref() {
        let (source_sender, source_receiver) = std::sync::mpsc::sync_channel::<bool>(1);
        let package_worker = if checkpoint.resources.iter().any(|resource|
            resource.resource_kind == ProjectSessionResourceKind::ProjectArtifact && !resource_versions_are_clean(resource)) {
            None
        } else {
            let candidates = checkpoint.resources.iter().filter(|resource|
                resource.resource_kind == ProjectSessionResourceKind::ProjectArtifact
                    && resource.migration_report.as_ref().is_some_and(|report|
                        !native_source_report_requires_overview_upgrade(report))
            ).cloned().collect::<Vec<_>>();
            let working = working_copy_root.to_path_buf();
            let project = project_root.to_path_buf();
            let assets = assets_root.clone();
            Some(std::thread::spawn(move || {
                let mut results = BTreeMap::new();
                let mut prefetch = None;
                let mut verified_source = None;
                let mut verified_package_hashes = BTreeMap::new();
                for resource in candidates {
                    
                    
                    let mut parsed = restore_package(&working, &resource, revision);
                    
                    
                    let verified_hash = if parsed.is_ok() {
                        while !verified_package_hashes.contains_key(&resource.resource_id) {
                            match hash_receiver.recv() {
                                Ok((id, hash)) => { verified_package_hashes.insert(id, hash); }
                                Err(_) => break,
                            }
                        }
                        verified_package_hashes.remove(&resource.resource_id)
                    } else { None };
                    let mut candidate_prefetch = None;
                    if let (Ok(imported), Some(sha256)) = (&mut parsed, verified_hash) {
                        imported.verified_working_copy_identity = Some(VerifiedWorkingCopyIdentity {
                            path: imported.working_copy_path.clone(), sha256,
                        });
                        candidate_prefetch = spawn_package_map_area_mask_prefetch(
                            working.join(MAP_AREA_MASK_CACHE_DIRECTORY), &resource.resource_id, imported, active_map_id);
                        if let (Some(map), Some(index)) = (imported.maps.get(&active_map_id), imported.viewport_indexes.get(&active_map_id)) {
                            if let Err(error) = index.warm_display_regions(map) { parsed = Err(error); }
                        }
                    }
                    let source_matches = *verified_source.get_or_insert_with(|| source_receiver.recv().unwrap_or(false));
                    let result = try_restore_package(&working, &project, &assets, &resource, revision, source_matches, Some(parsed));
                    let restored = matches!(&result, Ok(Some(_)));
                    results.insert(resource.resource_id, result);
                    if restored { prefetch = candidate_prefetch; break; }
                }
                (results, prefetch)
            }))
        };
        let source_tree_result = source_tree_worker.map(|worker| worker.join()
            .unwrap_or_else(|_| Err(CommandError::internal("受管资源来源树校验线程意外终止"))));
        profile("source-tree");
        let source_tree_matches = matches!((&source_tree_result, &checkpoint.managed_resource_cache),
            (Some(Ok(actual)), Some(cache)) if actual == &cache.source_tree_sha256);
        if package_worker.is_some() { let _ = source_sender.send(source_tree_matches); }
        if let Some(worker) = semantic_history_worker {
            match worker.join().map_err(|_| CommandError::internal("语义历史资源预哈希线程意外终止"))? {
                Ok(hashes) => reusable.semantic_history_hashes = Some(hashes),
                Err(_error) => {
                    #[cfg(debug_assertions)]
                    eprintln!("[project-cache] semantic-prehash unavailable={}", _error.code);
                }
            }
        }
        let managed_result = match source_tree_result {
            Some(Ok(hash)) => try_restore_managed_resources(working_copy_root, project_root, checkpoint,
                &hash, reusable.semantic_history_hashes.as_ref()),
            Some(Err(error)) => Err(error),
            None => Ok(None),
        };
        profile("managed-restore");
        let (mut package_results, prefetch) = package_worker.map(|worker| worker.join()
            .map_err(|_| CommandError::internal("地图恢复线程意外终止"))).transpose()?.unwrap_or_default();
        reusable.map_area_mask_prefetch = prefetch;
        profile("package-worker");
        match managed_result {
            Ok(Some((prepared, cache))) => {
                reused_managed_provider_count = cache.provider_ids.len();
                reusable.managed_resources = Some(prepared);
                reusable.managed_resource_checkpoint_cache = Some(cache);
            }
            Ok(None) => {}
            Err(_) => rejected_candidates += 1,
        }
        if reusable.managed_resources.is_none() {
            for resource in checkpoint.resources.iter().filter(|resource| {
                resource.resource_kind == ProjectSessionResourceKind::ManagedProjectResource
                    && !resource_versions_are_clean(resource)
            }) {
                let restored = (|| -> Result<(), CommandError> {
                    let restored = restore_managed_session_resource(working_copy_root, project_root, resource)?;
                    reusable.pending_managed_resources.insert_restored(
                        &resource.resource_id,
                        restored,
                        resolve_deployed_working_copy_path(working_copy_root, resource)?,
                    )
                })();
                if let Err(error) = restored {
                    return Err(CommandError::new(
                        "SESSION_PENDING_RESOURCE_RESTORE_FAILED",
                        format!("无法恢复已编辑的资源 {}：{}；原工作副本已保留", resource.resource_id, error.message),
                        false,
                    ));
                }
            }
        }
        let source_tree_verified = reusable.managed_resources.is_some();
        for resource in &checkpoint.resources {
            if !resource_versions_are_clean(resource)
                && resource.resource_kind != ProjectSessionResourceKind::ManagedProjectResource
            {
                let restored = (|| -> Result<(), CommandError> {
                    match resource.resource_kind {
                        ProjectSessionResourceKind::ProjectArtifact => {
                            let imported = restore_package(working_copy_root, resource, revision)?;
                            reusable.previews.push(package_preview_from_cache(
                                &resource.resource_id, &imported, resource, None,
                                reusable.semantic_history_hashes.as_ref(), true,
                            )?.0);
                            reusable.imported_packages.insert(resource.resource_id.clone(), imported);
                        }
                        ProjectSessionResourceKind::Scenario => {
                            match project_session_resource_version_presence(working_copy_root, resource, &resource.current_version)? {
                                ProjectSessionResourceVersionPresence::Present => {
                                    let imported = restore_scenario(working_copy_root, resource)?;
                                    restored_scenario_names.insert(imported.scenario.file_name.to_ascii_lowercase());
                                    reusable.previews.push(scenario_preview(&resource.resource_id, &imported));
                                    reusable.imported_scenarios.insert(resource.resource_id.clone(), imported);
                                }
                                ProjectSessionResourceVersionPresence::Absent => {
                                    let tombstone = restore_scenario_tombstone(working_copy_root, resource)?;
                                    restored_scenario_names.insert(tombstone.identity.file_name.to_ascii_lowercase());
                                    reusable.scenario_tombstones.insert(resource.resource_id.clone(), tombstone);
                                }
                            }
                        }
                        ProjectSessionResourceKind::ScenarioEvents => {
                            let imported = restore_events(working_copy_root, resource)?;
                            reusable.previews.push(event_preview(&resource.resource_id, &imported));
                            reusable.imported_event_documents.insert(resource.resource_id.clone(), imported);
                        }
                        ProjectSessionResourceKind::ManagedProjectResource => unreachable!(),
                    }
                    Ok(())
                })();
                if let Err(error) = restored {
                    return Err(CommandError::new(
                        "SESSION_PENDING_RESOURCE_RESTORE_FAILED",
                        format!("无法恢复已编辑的资源 {}：{}；原工作副本已保留", resource.resource_id, error.message),
                        false,
                    ));
                }
                continue;
            }
            let saved_document = matches!(resource.resource_kind,
                ProjectSessionResourceKind::Scenario | ProjectSessionResourceKind::ScenarioEvents)
                && resource.current_version == resource.saved_version;
            let pending_document = saved_document && !resource_versions_are_clean(resource);
            if !resource_versions_are_clean(resource)
                && !saved_document
                && !generated_event_resource_is_saved(resource, &assets_root)
            {
                continue;
            }
            let restored = match resource.resource_kind {
                ProjectSessionResourceKind::ProjectArtifact
                    if reusable.imported_packages.is_empty() => package_results.remove(&resource.resource_id).unwrap_or_else(|| try_restore_package(
                        working_copy_root,
                        project_root,
                        &assets_root,
                        resource,
                        revision,
                        source_tree_verified,
                        None,
                    ))
                    .map(|item| item.map(CachedResource::Package)),
                ProjectSessionResourceKind::Scenario if restore_scenarios || pending_document => try_restore_scenario(
                    working_copy_root,
                    &scenario_by_name,
                    &restored_scenario_names,
                    resource,
                )
                .map(|item| item.map(CachedResource::Scenario)),
                ProjectSessionResourceKind::ScenarioEvents
                    if (restore_scenarios || pending_document) && reusable.imported_event_documents.is_empty() => {
                        try_restore_events(
                            working_copy_root,
                            &assets_root,
                            scenario_events_resource,
                            resource,
                        )
                        .map(|item| item.map(Box::new).map(CachedResource::Events))
                }
                _ => Ok(None),
            };

            match restored {
                Ok(Some(CachedResource::Package(mut imported))) => {
                    profile("package-loaded");
                    let import_id = resource.resource_id.clone();
                    let working_copy_upgraded = !imported.native_source_cache_verified
                        && imported.migration_report.is_some();
                    let (preview, capability_checkpoint) = match package_preview_from_cache(
                        &import_id,
                        &imported,
                        resource,
                        checkpoint.managed_resource_cache.as_ref(),
                        reusable.semantic_history_hashes.as_ref(),
                        !working_copy_upgraded,
                    ) {
                        Ok(prepared) => prepared,
                        Err(_) => {
                            rejected_candidates += 1;
                            continue;
                        }
                    };
                    if working_copy_upgraded {
                        imported.native_source_cache_verified = true;
                    }
                    imported.verified_working_copy_identity = Some(VerifiedWorkingCopyIdentity {
                        path: imported.working_copy_path.clone(),
                        sha256: capability_checkpoint.working_copy_sha256.clone(),
                    });
                    reusable.previews.push(preview);
                    if let Some(cache) = reusable.managed_resource_checkpoint_cache.as_mut() {
                        cache
                            .project_artifact_capabilities
                            .insert(import_id.clone(), capability_checkpoint);
                    }
                    reusable.imported_packages.insert(import_id, imported);
                    profile("map-restore");
                }
                Ok(Some(CachedResource::Scenario(imported))) => {
                    
                    
                    let import_id = resource.resource_id.clone();
                    restored_scenario_names.insert(imported.scenario.file_name.to_ascii_lowercase());
                    reusable
                        .previews
                        .push(scenario_preview(&import_id, &imported));
                    reusable.imported_scenarios.insert(import_id, imported);
                }
                Ok(Some(CachedResource::Events(imported))) => {
                    let import_id = resource.resource_id.clone();
                    reusable.previews.push(event_preview(&import_id, &imported));
                    reusable.imported_event_documents.insert(import_id, *imported);
                }
                Ok(None) => {}
                Err(_) => rejected_candidates += 1,
            }
        }

    }

    for resource_id in reusable.imported_packages.keys()
        .chain(reusable.imported_scenarios.keys())
        .chain(reusable.imported_event_documents.keys()) {
        storage::validate_project_session_resource_id(resource_id)?;
    }
    let reused_count = reusable.imported_packages.len()
        + reusable.imported_scenarios.len()
        + reusable.imported_event_documents.len();
    if reused_count > 0 {
        reusable.warnings.push(ValidationIssue::info(
            "PROJECT_DATA_REUSED",
            format!(
                "已直接使用上次准备好的 {} 份地图、{} 个剧本和 {} 份事件数据。",
                reusable.imported_packages.len(),
                reusable.imported_scenarios.len(),
                reusable.imported_event_documents.len()
            ),
        ));
    }
    if reused_managed_provider_count > 0 {
        reusable.warnings.push(ValidationIssue::info(
            "MANAGED_PROJECT_RESOURCES_REUSED",
            format!(
                "已从同一完整检查点复用 {reused_managed_provider_count} 个受管资源 Provider；来源树 SHA-256 与工作副本内容均已复检。"
            ),
        ));
    }
    if rejected_candidates > 0 && reused_count == 0 {
        reusable.warnings.push(ValidationIssue::info(
            "PROJECT_DATA_REFRESH_REQUIRED",
            "上次准备的数据已发生变化，将自动重新读取。",
        ));
    }
    Ok(reusable)
}

fn package_preview_from_cache(
    import_id: &str,
    imported: &ImportedPackage,
    resource: &ProjectSessionResource,
    checkpoint_cache: Option<&ManagedResourceCheckpointCache>,
    semantic_history_hashes: Option<&VerifiedSemanticHistoryHashes>,
    allow_cached_hash: bool,
) -> Result<(ImportPreview, ProjectArtifactCapabilityCheckpoint), CommandError> {
    let _started = std::time::Instant::now();
    let semantic_history_sha256 = allow_cached_hash
        .then(|| {
            semantic_history_hashes
                .and_then(|hashes| hashes.hash_for_locator(&resource.current_version))
        })
        .flatten();
    let cached_candidate = allow_cached_hash
        .then(|| {
            checkpoint_cache
                .and_then(|cache| cache.project_artifact_capabilities.get(import_id))
                .filter(|cached| cached.current_version == resource.current_version)
                .filter(|cached| cached.capabilities_by_map.values().all(|entries| {
                    entries
                        .iter()
                        .any(|entry| entry.capability == "map-resize-edit")
                }))
        })
        .flatten();
    let semantic_cache_hit = cached_candidate.is_some_and(|cached| {
        semantic_history_sha256.is_some()
            && cached.semantic_history_sha256.as_deref() == semantic_history_sha256
    });
    let working_copy_sha256 = if let Some(hash) = allow_cached_hash.then(|| semantic_history_hashes
        .and_then(|hashes| hashes.directory_hash_for_locator(&resource.current_version))).flatten() {
        hash.to_owned()
    } else if semantic_cache_hit {
        cached_candidate
            .expect("已确认工程制品语义摘要缓存命中")
            .working_copy_sha256
            .clone()
    } else {
        directory_tree_sha256(
            &imported.working_copy_path,
            "工程制品工作副本",
            "PROJECT_ARTIFACT_CACHE_WORKING_COPY_INVALID",
        )?
    };
    let cached = cached_candidate.filter(|cached| {
        cached.working_copy_sha256 == working_copy_sha256
    });
    let report = cached
        .map(|cached| ProjectArtifactCapabilityReport {
            capabilities: cached.capabilities.clone(),
            capabilities_by_map: cached.capabilities_by_map.clone(),
        })
        .unwrap_or_else(|| {
            project_artifact_capability_report(
                &imported.working_copy_path,
                &imported.contract,
                &imported.maps,
            )
        });
    let preview = package_preview_with_report(import_id, imported, &report);
    #[cfg(debug_assertions)]
    eprintln!(
        "[project-cache] package-preview {} ms cached={} semantic={}",
        _started.elapsed().as_millis(),
        cached.is_some(),
        semantic_cache_hit
    );
    Ok((
        preview,
        ProjectArtifactCapabilityCheckpoint {
            current_version: resource.current_version.clone(),
            working_copy_sha256,
            semantic_history_sha256: semantic_history_sha256.map(str::to_owned),
            capabilities: report.capabilities,
            capabilities_by_map: report.capabilities_by_map,
        },
    ))
}

fn try_restore_managed_resources(
    working_copy_root: &Path,
    project_root: &Path,
    checkpoint: &ProjectSessionCheckpoint,
    source_tree_sha256: &str,
    verified_hashes: Option<&VerifiedSemanticHistoryHashes>,
) -> Result<
    Option<(PreparedManagedResourceRegistry, ManagedResourceCheckpointCache)>,
    CommandError,
> {
    let _restore_started = std::time::Instant::now();
    let Some(checkpoint_cache) = checkpoint.managed_resource_cache.as_ref() else {
        return Ok(None);
    };
    let mut cache = checkpoint_cache.clone();
    
    
    if source_tree_sha256 != cache.source_tree_sha256 { return Ok(None); }
    let providers = managed_resource_providers();
    let mut expected_provider_ids = providers
        .iter()
        .map(|provider| provider.resource_id.to_owned())
        .collect::<Vec<_>>();
    expected_provider_ids.sort();
    if cache.provider_ids != expected_provider_ids {
        return Ok(None);
    }
    let managed_resources = checkpoint
        .resources
        .iter()
        .filter(|resource| {
            resource.resource_kind == ProjectSessionResourceKind::ManagedProjectResource
        })
        .map(|resource| (resource.resource_id.as_str(), resource))
        .collect::<BTreeMap<_, _>>();
    let complete_working_copy_hashes = cache.working_copy_sha256.len() == managed_resources.len()
        && managed_resources
            .keys()
            .all(|resource_id| cache.working_copy_sha256.contains_key(*resource_id));
    if managed_resources
        .values()
        .any(|resource| resource.current_version != resource.saved_version
            || resource.deployed_version.is_none()
            || (!resource_versions_are_clean(resource) && !complete_working_copy_hashes))
        || managed_resources
            .keys()
            .any(|resource_id| !expected_provider_ids.iter().any(|id| id == resource_id))
    {
        return Ok(None);
    }

    
    let worker_count = providers.len().min(std::thread::available_parallelism()
        .map(|count| count.get().div_ceil(4).min(4)).unwrap_or(1));
    let next_provider_index = AtomicUsize::new(0);
    let restored_resources = std::thread::scope(|scope| {
        let mut workers = Vec::with_capacity(worker_count);
        let providers = &providers;
        let managed_resources = &managed_resources;
        let cache = &cache;
        for _ in 0..worker_count {
            let next_provider_index = &next_provider_index;
            workers.push(scope.spawn(move || {
                let mut restored = Vec::new();
                loop {
                    let provider_index = next_provider_index.fetch_add(1, Ordering::Relaxed);
                    let Some(provider) = providers.get(provider_index) else {
                        break;
                    };
                    let Some(resource) = managed_resources.get(provider.resource_id) else {
                        continue;
                    };
                    restored.push(restore_managed_provider(ManagedProviderRestoreRequest {
                        provider_index,
                        provider: *provider,
                        providers: providers.as_slice(),
                        resource,
                        cache,
                        complete_working_copy_hashes,
                        working_copy_root,
                        project_root,
                        verified_hashes,
                    })?);
                }
                Ok::<_, CommandError>(restored)
            }));
        }
        let mut restored = Vec::with_capacity(managed_resources.len());
        let mut restore_error = None;
        for worker in workers {
            match worker
                .join()
                .map_err(|_| CommandError::internal("受管资源缓存恢复线程意外终止"))?
            {
                Ok(batch) => restored.extend(batch),
                Err(error) if restore_error.is_none() => restore_error = Some(error),
                Err(_) => {}
            }
        }
        restore_error.map_or(Ok(restored), Err)
    })?;
    let mut restored_resources = restored_resources;
    restored_resources.sort_by_key(|resource| resource.provider_index);

    let mut registry = ManagedResourceRegistry::default();
    for restored in restored_resources {
        cache.working_copy_sha256.insert(
            restored.provider_id.to_owned(),
            restored.working_copy_sha256,
        );
        registry.insert_restored(
            restored.provider_id,
            restored.resource,
            restored.deployed_working_copy_path,
        )?;
    }
    if registry.descriptors().len() != managed_resources.len() {
        return Ok(None);
    }
    cache.restore_schema = Some(MANAGED_RESOURCE_CHECKPOINT_RESTORE_SCHEMA.into());
    #[cfg(debug_assertions)]
    eprintln!(
        "[managed-cache] restored {} providers in {} ms",
        managed_resources.len(),
        _restore_started.elapsed().as_millis()
    );

    Ok(Some((
        PreparedManagedResourceRegistry {
            registry,
            capabilities: cache.capabilities.clone(),
            warnings: cache.warnings.clone(),
        },
        cache,
    )))
}

struct RestoredManagedCheckpointResource {
    provider_index: usize,
    provider_id: &'static str,
    resource: Box<dyn ManagedProjectResource>,
    deployed_working_copy_path: PathBuf,
    working_copy_sha256: String,
}

struct ManagedProviderRestoreRequest<'a> {
    verified_hashes: Option<&'a VerifiedSemanticHistoryHashes>,
    provider_index: usize,
    provider: ManagedResourceProviderRegistration,
    providers: &'a [ManagedResourceProviderRegistration],
    resource: &'a ProjectSessionResource,
    cache: &'a ManagedResourceCheckpointCache,
    complete_working_copy_hashes: bool,
    working_copy_root: &'a Path,
    project_root: &'a Path,
}

fn restore_managed_provider(
    request: ManagedProviderRestoreRequest<'_>,
) -> Result<RestoredManagedCheckpointResource, CommandError> {
    let ManagedProviderRestoreRequest {
        verified_hashes,
        provider_index,
        provider,
        providers,
        resource,
        cache,
        complete_working_copy_hashes,
        working_copy_root,
        project_root,
    } = request;
    let _provider_started = std::time::Instant::now();
    let source = canonical_directory(&required_source_path(resource)?, "受管资源来源目录")?;
    let expected_source = canonical_directory(
        &registered_resource_source_path(providers, provider.resource_id, project_root)?,
        "Provider 声明的受管资源来源目录",
    )?;
    if source != expected_source {
        return Err(CommandError::new(
            "MANAGED_RESOURCE_CACHE_MISS",
            format!("受管资源 {} 的来源身份已变化", provider.resource_id),
            true,
        ));
    }
    let working_copy_path =
        resolve_working_copy_locator(working_copy_root, &resource.current_version)?;
    let _working_hash_started = std::time::Instant::now();
    let actual_working_copy_sha256 = match verified_hashes.and_then(|hashes|
        hashes.directory_hash_for_locator(&resource.current_version)) {
        Some(hash) => hash.to_owned(),
        None => directory_tree_sha256(
        &working_copy_path,
        "受管资源工作副本",
        "MANAGED_RESOURCE_CACHE_WORKING_COPY_INVALID",
        )?,
    };
    let _working_hash_ms = _working_hash_started.elapsed().as_millis();
    if complete_working_copy_hashes
        && cache
            .working_copy_sha256
            .get(provider.resource_id)
            .is_none_or(|expected| expected != &actual_working_copy_sha256)
    {
        return Err(CommandError::new(
            "MANAGED_RESOURCE_CACHE_MISS",
            format!("受管资源 {} 的工作副本摘要已变化", provider.resource_id),
            true,
        ));
    }
    let _provider_restore_started = std::time::Instant::now();
    let checkpoint_verified = complete_working_copy_hashes
        && cache.restore_schema.as_deref()
            == Some(MANAGED_RESOURCE_CHECKPOINT_RESTORE_SCHEMA);
    let restored = restore_registered_resource(
        providers,
        provider.resource_id,
        ManagedResourceRestoreRequest {
            source_path: source.clone(),
            working_copy_path: working_copy_path.clone(),
            saved_working_copy_path: working_copy_path.clone(),
            source_baseline_sha256: resource.source_baseline_sha256.clone(),
            checkpoint_verified,
        },
    )?;
    let _restored_ms = _provider_restore_started.elapsed().as_millis();
    if restored.descriptor().format != resource.format {
        return Err(CommandError::new(
            "MANAGED_RESOURCE_CACHE_MISS",
            format!("受管资源 {} 的恢复格式已变化", provider.resource_id),
            true,
        ));
    }
    let _source_verify_started = std::time::Instant::now();
    restored.verify_deployment_source()?;
    let _source_verify_ms = _source_verify_started.elapsed().as_millis();
    let (_state_files_ms, _source_match_ms) = if complete_working_copy_hashes {
        (0, 0)
    } else {
        let _state_verify_started = std::time::Instant::now();
        let state_files = restored.state_files()?;
        let _state_files_ms = _state_verify_started.elapsed().as_millis();
        if !source_state_files_match(&source, &state_files)? {
            return Err(CommandError::new(
                "MANAGED_RESOURCE_CACHE_MISS",
                format!("受管资源 {} 的来源内容已变化", provider.resource_id),
                true,
            ));
        }
        (
            _state_files_ms,
            _state_verify_started
                .elapsed()
                .as_millis()
                .saturating_sub(_state_files_ms),
        )
    };
    #[cfg(debug_assertions)]
    eprintln!(
        "[managed-cache] provider {} total={} hash={} restore={} source={} states={} match={} ms",
        provider.resource_id,
        _provider_started.elapsed().as_millis(),
        _working_hash_ms,
        _restored_ms,
        _source_verify_ms,
        _state_files_ms,
        _source_match_ms
    );
    Ok(RestoredManagedCheckpointResource {
        provider_index,
        provider_id: provider.resource_id,
        resource: restored,
        deployed_working_copy_path: resolve_working_copy_locator(
            working_copy_root,
            resource.deployed_version.as_deref().ok_or_else(||
                CommandError::internal("受管资源检查点缺少已部署版本"))?,
        )?,
        working_copy_sha256: actual_working_copy_sha256,
    })
}

enum CachedResource {
    Package(ImportedPackage),
    Scenario(ImportedScenario),
    Events(Box<ImportedEventDocument>),
}

fn try_restore_package(
    working_copy_root: &Path,
    project_root: &Path,
    assets_root: &Path,
    resource: &ProjectSessionResource,
    revision: u64,
    source_tree_verified: bool,
    parsed: Option<Result<ImportedPackage, CommandError>>,
) -> Result<Option<ImportedPackage>, CommandError> {
    let _started = std::time::Instant::now();
    let source_path = required_source_path(resource)?;
    let Some(report) = resource.migration_report.as_ref() else {
        return Ok(None);
    };
    if !same_existing_path(&source_path, assets_root) && !same_existing_path(&source_path, project_root) {
        return Ok(None);
    }
    let _source_started = std::time::Instant::now();
    let report_supports_fast_restore = native_source_report_supports_fast_restore(report);
    let source_matches = report_supports_fast_restore
        && (source_tree_verified
            || native_source_matches_migration_report(&source_path, report)?);
    #[cfg(debug_assertions)]
    eprintln!(
        "[project-cache] native-source {} ms cached={}",
        _source_started.elapsed().as_millis(),
        source_tree_verified && report_supports_fast_restore
    );
    if !source_matches {
        return Ok(None);
    }
    let _restore_started = std::time::Instant::now();
    let mut restored = parsed.unwrap_or_else(|| restore_package(working_copy_root, resource, revision))?;
    if native_source_report_requires_overview_upgrade(report) {
        let _upgrade_started = std::time::Instant::now();
        for map in restored.maps.values() {
            let overview = render_native_map_overview(&restored.working_copy_path, map)?;
            let target = restored
                .working_copy_path
                .join(format!("maps/{}/assets/minimap-overview.webp", map.map_id));
            write_atomic(&target, &overview)?;
        }
        restored.migration_report = Some(upgrade_native_source_report(report));
        
        
        restored.native_source_cache_verified = false;
        #[cfg(debug_assertions)]
        eprintln!(
            "[project-cache] native-overview-upgrade {} ms",
            _upgrade_started.elapsed().as_millis()
        );
    }
    #[cfg(debug_assertions)]
    eprintln!(
        "[project-cache] restore-package {} ms total={} ms",
        _restore_started.elapsed().as_millis(),
        _started.elapsed().as_millis()
    );
    Ok(Some(restored))
}

fn try_restore_scenario(
    working_copy_root: &Path,
    scenario_by_name: &BTreeMap<String, &ScenarioResourceDescriptor>,
    restored_names: &BTreeSet<String>,
    resource: &ProjectSessionResource,
) -> Result<Option<ImportedScenario>, CommandError> {
    let source_path = required_source_path(resource)?;
    let Some(file_name) = source_path.file_name().and_then(|value| value.to_str()) else {
        return Ok(None);
    };
    let key = file_name.to_ascii_lowercase();
    let Some(descriptor) = scenario_by_name.get(&key) else {
        return Ok(None);
    };
    if restored_names.contains(&key)
        || !same_existing_path(&source_path, Path::new(&descriptor.artifact_path))
    {
        return Ok(None);
    }
    let imported = restore_scenario(working_copy_root, resource)?;
    let Some(expected_fingerprint) = imported.source_baseline_sha256.as_deref() else {
        return Ok(None);
    };
    let Some(stem) = file_name.strip_suffix(".xml") else {
        return Ok(None);
    };
    let source_root = source_path
        .parent()
        .ok_or_else(|| CommandError::internal("剧本文件缺少资源目录"))?;
    let actual_fingerprint = scenario_owned_source_fingerprint(
        source_root,
        file_name,
        imported.scenario.areas_enable.as_deref().unwrap_or(&format!("{stem}.bin")),
    )?;
    if actual_fingerprint != expected_fingerprint {
        return Ok(None);
    }
    if imported.scenario.file_name != descriptor.file_name {
        return Ok(None);
    }
    Ok(Some(imported))
}

fn try_restore_events(
    working_copy_root: &Path,
    assets_root: &Path,
    descriptor: Option<&ScenarioEventsResourceDescriptor>,
    resource: &ProjectSessionResource,
) -> Result<Option<ImportedEventDocument>, CommandError> {
    let source_path = required_source_path(resource)?;
    let Some(descriptor) = descriptor else {
        if !generated_event_resource_is_saved(resource, assets_root)
            || source_path != assets_root.join("scenario_events.xml")
        {
            return Ok(None);
        }
        return restore_events(working_copy_root, resource).map(Some);
    };
    if !same_existing_path(&source_path, Path::new(&descriptor.artifact_path)) {
        return Ok(None);
    }
    let Some(expected_fingerprint) = resource.source_baseline_sha256.as_deref() else {
        return Ok(None);
    };
    let inspection = inspect_scenario_events_xml(&source_path)?;
    if scenario_events_source_fingerprint(&inspection.contract) != expected_fingerprint {
        return Ok(None);
    }
    restore_events(working_copy_root, resource).map(Some)
}

fn resource_versions_are_clean(resource: &ProjectSessionResource) -> bool {
    resource.current_version == resource.saved_version
        && resource.deployed_version.as_deref() == Some(resource.current_version.as_str())
}

fn generated_event_resource_is_saved(
    resource: &ProjectSessionResource,
    assets_root: &Path,
) -> bool {
    if resource.resource_kind != ProjectSessionResourceKind::ScenarioEvents
        || resource.source_baseline_sha256.is_some()
        || resource.current_version != resource.saved_version
    {
        return false;
    }
    let Ok(source_path) = required_source_path(resource) else {
        return false;
    };
    if source_path != assets_root.join("scenario_events.xml") {
        return false;
    }
    matches!(
        fs::symlink_metadata(source_path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    )
}

fn same_existing_path(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}
