use super::*;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExchangeReceipt {
    version: u8,
    operation_id: String,
    resource_fingerprint: String,
}

pub(super) fn publish(root: &Path, operation_id: &str) -> Result<(), CommandError> {
    let state = project_path_support::inspect_map_resources_during_exchange(root)?;
    let receipt = ExchangeReceipt { version: 1, operation_id: operation_id.into(), resource_fingerprint: state.fingerprint };
    storage::write_atomic(&root.join(".conquering-map-exchange/latest.json"),
        &serde_json::to_vec(&receipt).map_err(|error| CommandError::internal(error.to_string()))?)
}

impl WorkspaceService {
    pub(crate) fn prepare_external_exchange_snapshot(&self, root: &Path, previous: &ImportedPackage,
        refresh_root: &Path, operation_id: &str, revision: u64, state: &ProjectMapResourceState)
        -> Result<Option<ImportedPackage>, CommandError> {
        let Some(previous_report) = &previous.migration_report else { return Ok(None); };
        let Some(mut manifest) = previous.contract.native_contract().and_then(|value| value.v3_manifest()).cloned()
            else { return Ok(None); };
        let receipt_path = root.join(".conquering-map-exchange/latest.json");
        match fs::symlink_metadata(&receipt_path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(CommandError::internal(error.to_string())),
            Ok(metadata) if source_entry_is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 4096 =>
                return Err(CommandError::new("INVALID_MAP_EXCHANGE_RECEIPT", "地图交换回执不是有效普通文件", false)),
            _ => {},
        }
        let receipt: ExchangeReceipt = serde_json::from_slice(&read_working_copy_file(root, &receipt_path)?)
            .map_err(|error| CommandError::new("INVALID_MAP_EXCHANGE_RECEIPT", error.to_string(), false))?;
        if receipt.version != 1 || receipt.resource_fingerprint != state.fingerprint { return Ok(None); }
        let entries = storage::read_committed_file_batch_changes(&root.join("app"),
            &deployment_transaction_root(root, DeployTargetScope::App), &receipt.operation_id)?;
        let mut changes = adapters::NativeSourceFileChanges::new();
        let mut changed_ids = BTreeSet::new();
        for entry in entries {
            let Some(name) = entry.path.strip_prefix("src/main/assets/") else { return Ok(None); };
            if let Some(id) = managed_map_file_id(name) { changed_ids.insert(id); }
            changes.insert(name.to_owned(), (entry.previous, entry.next));
        }
        if changed_ids.is_empty() { return Ok(None); }
        let Some(mut report) = adapters::native_source_report_after_replacement(&previous.source_path, previous_report, &changes)?
            else { return Ok(None); };
        let assets = fs::canonicalize(root.join("app/src/main/assets")).map_err(|error| CommandError::internal(error.to_string()))?;
        let names = adapters::read_native_map_names(&assets)?;
        let mut updated = Vec::new();
        for &id in &changed_ids {
            let Some(mut descriptor) = adapters::inspect_editor_map_descriptor(&assets, id)? else { return Ok(None); };
            let remap = |name: &String| -> Result<String, CommandError> {
                let source_id = managed_map_file_id(name).unwrap_or(id);
                remap_deploy_file_name(name, source_id, id).ok_or_else(|| CommandError::internal("地图交换资源路径无法对应"))
            };
            descriptor.files.native = descriptor.files.native.iter().map(remap).collect::<Result<_, _>>()?;
            descriptor.files.runtime = descriptor.files.runtime.iter().map(remap).collect::<Result<_, _>>()?;
            descriptor.name = names.get(&id).cloned().ok_or_else(|| CommandError::internal("更新地图不在来源目录中"))?;
            updated.push(descriptor);
        }
        let files = |map: &NativePackageMapManifestV3| map.files.native.iter().chain(&map.files.runtime)
            .chain(&map.files.metadata).chain(&map.files.editor_assets).chain(map.files.source.iter()).cloned().collect::<BTreeSet<_>>();
        let old_files: BTreeSet<_> = manifest.maps.iter().filter(|map| changed_ids.contains(&map.map_id)).flat_map(files).collect();
        let mut writable = old_files.clone();
        writable.extend(updated.iter().flat_map(files));
        writable.extend(["manifest.json".into(), MAP_LIST_FILE.into()]);
        let transaction = storage::prepare_derived_working_copy_with_changes(&previous.working_copy_path,
            &refresh_root.join("imports"), operation_id, &writable)?;
        for name in &old_files {
            fs::remove_file(transaction.staging_root().join(name)).map_err(|error| CommandError::internal(error.to_string()))?;
        }
        for descriptor in &mut updated {
            let runtime = descriptor.files.native.iter().chain(&descriptor.files.runtime).collect::<Vec<_>>();
            let workers = std::thread::available_parallelism().map(usize::from).unwrap_or(1).min(8).min(runtime.len()).max(1);
            std::thread::scope(|scope| {
                let jobs = (0..workers).map(|worker| {
                    let runtime = &runtime; let source = &assets; let destination = transaction.staging_root();
                    scope.spawn(move || runtime.iter().skip(worker).step_by(workers).try_for_each(|name| {
                        let bytes = read_working_copy_file(source, &source.join(name))?;
                        let target = destination.join(name);
                        if let Some(parent) = target.parent() { fs::create_dir_all(parent).map_err(|error| CommandError::internal(error.to_string()))?; }
                        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|error| CommandError::internal(error.to_string()))?;
                        file.write_all(&bytes).map_err(|error| CommandError::internal(error.to_string()))
                    }))
                }).collect::<Vec<_>>();
                let results = jobs.into_iter().map(|job| job.join().unwrap_or_else(|_| Err(CommandError::internal("更新地图复制线程异常退出")))).collect::<Vec<_>>();
                results.into_iter().collect::<Result<Vec<_>, _>>().map(|_| ())
            })?;
            *descriptor = adapters::restore_editor_map_sidecar(&assets, transaction.staging_root(), descriptor,
                &format!("adjion{}.bin", descriptor.map_id))?.ok_or_else(|| CommandError::internal("更新地图的编辑元数据消失"))?;
            descriptor.name = names[&descriptor.map_id].clone();
        }
        manifest.maps.retain(|map| !changed_ids.contains(&map.map_id));
        manifest.maps.extend(updated);
        manifest.maps.sort_by_key(|map| map.map_id);
        manifest.map_ids = manifest.maps.iter().map(|map| map.map_id).collect();
        if manifest.maps.iter().any(|map| map.compatibility.is_some()) { manifest.version = manifest.version.max(4); }
        let list = adapters::encode_native_map_list_update(&assets, &manifest.maps, &changed_ids)?;
        fs::write(transaction.staging_root().join(MAP_LIST_FILE), list).map_err(|error| CommandError::internal(error.to_string()))?;
        fs::write(transaction.staging_root().join("manifest.json"), serde_json::to_vec(&manifest)
            .map_err(|error| CommandError::internal(error.to_string()))?).map_err(|error| CommandError::internal(error.to_string()))?;
        let (contract, loaded) = adapters::load_verified_native_package_selected_maps(transaction.staging_root(), &manifest, &changed_ids)?;
        let mut maps = previous.maps.clone();
        let mut viewport_indexes = previous.viewport_indexes.clone();
        for map in loaded {
            viewport_indexes.insert(map.map_id, ViewportIndex::build(&map, revision)?);
            maps.insert(map.map_id, map);
        }
        report.generated_files = contract.maps().iter().flat_map(|map| map.files.metadata.iter().chain(&map.files.editor_assets).cloned()).collect();
        let working_copy_path = transaction.commit()?;
        Ok(Some(ImportedPackage { source_path: previous.source_path.clone(), source_artifact_sha256: None,
            saved_working_copy_path: working_copy_path.clone(), deployed_working_copy_path: working_copy_path.clone(),
            working_copy_path, contract: ProjectArtifactContract::Native(contract), maps, viewport_indexes,
            migration_report: Some(report), verified_working_copy_identity: None, native_source_cache_verified: true }))
    }
}
