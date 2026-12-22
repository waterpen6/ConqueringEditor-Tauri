use super::*;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameMapExchangeRequest {
    pub action: String,
    pub project_root: String,
    pub archive_path: String,
    #[serde(default)]
    pub expected_fingerprint: Option<String>,
}

pub fn exchange_game_maps(request: GameMapExchangeRequest) -> Result<serde_json::Value, CommandError> {
    let started = std::time::Instant::now();
    let root = resolve_remake_project_root(&request.project_root)?;
    ensure_valid_remake_root(&root)?;
    let scratch = tempfile::Builder::new().prefix("wc2-map-exchange-").tempdir()
        .map_err(|e| CommandError::internal(e.to_string()))?;
    let mut service = WorkspaceService::new(scratch.path().join("workspace"));
    service.detached_map_exchange = true;
    service.root = Some(root.clone());
    service.summary = Some(inspect_remake_project(&root, 1)?);
    service.ensure_no_deployment_recovery_attention()?;
    trace_exchange("opened", started);
    let envelope = |payload| CommandEnvelope { api_version: domain::API_VERSION,
        operation_id: "map-exchange-import".into(), expected_revision: Some(1), payload };
    match request.action.as_str() {
        "read" => {
            let maps_root = scratch.path().join("maps");
            fs::create_dir(&maps_root).map_err(|error| CommandError::internal(format!(
                "无法创建地图交换工作副本目录 {}：{error}", maps_root.display())))?;
            let state = inspect_project_map_resource_state(&root)?;
            let extracted = adapters::extract_native_source(&root, &maps_root)?;
            let ids = extracted.contract.maps().iter().map(|map| map.map_id).collect();
            let assets = root.join("app/src/main/assets");
            let gameplay = adapters::inspect_gameplay_rules(&assets)?;
            let object_scale = adapters::inspect_map_object_scale(&assets)?;
            let output = Path::new(&request.archive_path);
            let transaction = prepare_atomic_file_write(output, "map-exchange-export")?;
            if transaction.target_path().starts_with(&root) {
                return Err(CommandError::new("UNSAFE_PATH", "读取地图的临时归档不能写入来源游戏工程", false));
            }
            adapters::write_native_package_map_selection_with_gameplay(
                &maps_root, &extracted.contract, &ids,
                transaction.staging_path(), Some((&gameplay, assets.as_path())), Some(&object_scale))?;
            inspect_project_artifact_archive(transaction.staging_path(), ArtifactKind::NativePackage)?;
            let latest = inspect_project_map_resource_state(&root)?;
            if latest.fingerprint != state.fingerprint {
                return Err(CommandError::new("MAP_RESOURCES_CHANGED", "提取地图期间来源发生变化，请重试", true));
            }
            let path = transaction.commit()?;
            Ok(serde_json::json!({ "archivePath": path, "mapIds": ids, "migration": extracted.report,
                "warnings": extracted.warnings, "resourceFingerprint": latest.fingerprint }))
        }
        "write" => {
            let _exchange_lock = storage::acquire_working_copy_root_lock(
                &root.join(".conquering-map-exchange"), "map-exchange")?;
            if let Some(expected) = &request.expected_fingerprint {
                if project_path_support::inspect_map_resources_during_exchange(&root)?.fingerprint != *expected {
                    return Err(CommandError::new("MAP_RESOURCES_CHANGED", "来源地图在打开后发生变化，已保留本地编辑及来源工程", true));
                }
            }
            let mut control = TransactionalOperationControl { total: IMPORT_TOTAL_STEPS,
                is_canceled: &|| false, begin_commit: &|| true, on_progress: &mut |_| {} };
            let imported = service.import_artifact_inner(envelope(ImportArtifactPayload {
                artifact_path: request.archive_path, format_hint: Some("native-v4".into()),
            }), None, &mut control)?;
            trace_exchange("imported", started);
            let operation_id = format!("map-exchange-{}", std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).map_err(|e| CommandError::internal(e.to_string()))?.as_nanos());
            let result = service.apply_detached_project_maps(imported.value.import_id, imported.value.map_ids, operation_id)?;
            trace_exchange("applied", started);
            Ok(serde_json::json!({ "kind": "game-project", "filePath": result.value.root_path,
                "backupPath": result.value.backup_path, "mapIds": result.value.map_ids,
                "replacedFileCount": result.value.replaced_file_count, "warnings": result.warnings,
                "resourceFingerprint": project_path_support::inspect_map_resources_during_exchange(&root)?.fingerprint }))
        }
        _ => Err(CommandError::new("INVALID_MAP_EXCHANGE", "未知地图交换操作", false)),
    }
}

pub(super) fn trace_exchange(phase: &str, started: std::time::Instant) {
    if std::env::var_os("WC2_MAP_EXCHANGE_TIMING").is_some() {
        eprintln!("[map-exchange] {phase} {}ms", started.elapsed().as_millis());
    }
}
