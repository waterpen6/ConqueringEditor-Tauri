use std::{path::{Path, PathBuf}, time::{Instant, SystemTime, UNIX_EPOCH}};
use commands::{ManageProjectMapPayload, WorkspaceService};
use domain::{CommandEnvelope, OpenProjectPayload, ImportArtifactPayload};
use sha2::{Digest, Sha256};

fn envelope<T>(operation: &str, revision: Option<u64>, payload: T) -> CommandEnvelope<T> {
    CommandEnvelope { api_version: domain::API_VERSION, operation_id: operation.into(), expected_revision: revision, payload }
}

fn write_json(path: &Path, value: &impl serde::Serialize) {
    storage::write_atomic(path, &serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    assert!(args.len() >= 5, "map_delete_probe <inspect|delete> <project> <working> <output> [map-id]");
    let root = PathBuf::from(&args[2]);
    let working = PathBuf::from(&args[3]);
    let output = PathBuf::from(&args[4]);
    std::fs::create_dir_all(&output).unwrap();
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    let operation = format!("map-delete-probe-{stamp}");
    if args[1] == "restore" {
        let prior: serde_json::Value = serde_json::from_slice(&std::fs::read(output.join("source-before.json")).unwrap()).unwrap();
        assert_eq!(Path::new(prior["root"].as_str().unwrap()), root);
        let old_id = prior["operation"].as_str().unwrap();
        let transactions = root.join(".conquering-editor-transactions");
        let app = root.join("app");
        let changes = storage::read_committed_file_batch_changes(&app, &transactions, old_id).unwrap();
        let mut exchange = storage::prepare_file_batch_exchange(&app, &transactions, &format!("{operation}-restore")).unwrap();
        for change in changes {
            let relative = Path::new(&change.path);
            exchange.expect_target_sha256(relative, change.next.as_ref().map(|(_, hash)| hash.as_str())).unwrap();
            if let Some((length, hash)) = change.previous {
                let bytes = std::fs::read(transactions.join(old_id).join("backup").join(relative)).unwrap();
                assert_eq!(bytes.len() as u64, length);
                assert_eq!(format!("{:x}", Sha256::digest(&bytes)), hash);
                exchange.stage_file(relative, &bytes).unwrap();
            } else {
                assert!(exchange.stage_removal(relative).unwrap());
            }
        }
        let restored = exchange.commit().unwrap();
        let hash = storage::directory_tree_sha256(&root.join("app/src/main/assets"), "restored", "PROBE_FAILED").unwrap();
        assert_eq!(Some(hash.as_str()), prior["hash"].as_str());
        if output.join("checkpoint-before.json").is_file() {
            let checkpoint: storage::ProjectSessionCheckpoint = serde_json::from_slice(
                &std::fs::read(output.join("checkpoint-before.json")).unwrap()).unwrap();
            let restored_checkpoint = storage::ProjectSessionCheckpoint::new(checkpoint.session_id, &root, &working,
                checkpoint.revision, checkpoint.resources, checkpoint.managed_resource_cache, checkpoint.pending_adoptions).unwrap();
            storage::write_project_session_checkpoint(&working, &restored_checkpoint).unwrap();
            storage::persist_portable_project_checkpoint(&root, &working, &restored_checkpoint).unwrap();
        }
        write_json(&output.join("verification.json"), &serde_json::json!({"sourceRestored":true,"hash":hash,"restoreManifest":restored.manifest_path}));
        println!("source restored and all resource bytes verified");
        return;
    }
    let mut service = WorkspaceService::new(working.clone());
    let opened_at = Instant::now();
    let opened = service.open_project(envelope(&format!("{operation}-open"), None,
        OpenProjectPayload { root_path: root.to_string_lossy().into(), fresh: false })).unwrap();
    eprintln!("probe open {}ms", opened_at.elapsed().as_millis());
    write_json(&output.join("before.json"), &opened);
    let revision = if !opened.cached_artifacts.iter().any(|artifact| !artifact.maps.is_empty()) {
        let imported = service.import_artifact(envelope(&format!("{operation}-maps"), Some(opened.summary.revision),
            ImportArtifactPayload { artifact_path: opened.summary.root_path.clone(), format_hint: Some("native-source".into()) })).unwrap();
        eprintln!("project map load completed before opening map management");
        imported.revision
    } else { opened.summary.revision };
    let catalog = service.list_project_maps().unwrap();
    write_json(&output.join("catalog.json"), &catalog);
    println!("{}", serde_json::to_string(&catalog).unwrap());
    if args[1] == "inspect" { return; }
    assert_eq!(args[1], "delete");
    let map_id: u32 = args.get(5).expect("map-id required").parse().unwrap();
    assert!(catalog.maps.iter().any(|map| map.map_id == map_id));
    assert!(!opened.summary.dirty, "Preserve unsaved drafts before deletion");
    let source_before = storage::directory_tree_sha256(&root.join("app/src/main/assets"), "before", "PROBE_FAILED").unwrap();
    if let Some(checkpoint) = storage::latest_project_session_checkpoint(&working, &root).unwrap() {
        write_json(&output.join("checkpoint-before.json"), &checkpoint);
    }
    write_json(&output.join("source-before.json"), &serde_json::json!({"root": root, "hash": source_before, "operation": operation, "mapId": map_id}));
    let started = Instant::now();
    let result = service.manage_project_map(envelope(&operation, Some(revision), ManageProjectMapPayload {
        root_path: opened.summary.root_path.clone(), action: "delete".into(), map_id,
        fingerprint: catalog.fingerprint, name: None, expected_name: None, import_id: None,
        source_map_id: None, source_map_ids: vec![], remove_map_ids: vec![map_id],
        remove_bindings: true, remove_country_profiles: false, confirm: true,
    }));
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    write_json(&output.join("deletion.json"), &serde_json::json!({"elapsedMs": elapsed, "result": result}));
    eprintln!("probe delete {elapsed:.3}ms");
    drop(service);
    if result.is_ok() {
        let restored = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("restore").arg(&root).arg(&working).arg(&output).status().unwrap();
        assert!(restored.success(), "Restore failed; transaction backups retained");
    }
    let source_after = storage::directory_tree_sha256(&root.join("app/src/main/assets"), "after", "PROBE_FAILED").unwrap();
    write_json(&output.join("verification.json"), &serde_json::json!({"sourceRestored":source_before == source_after, "elapsedMs":elapsed, "succeeded":result.is_ok()}));
    assert_eq!(source_before, source_after, "Original source files differ; recovery backup retained");
    result.unwrap();
}
