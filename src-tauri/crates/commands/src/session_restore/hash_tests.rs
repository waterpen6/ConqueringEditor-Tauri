use sha2::{Digest, Sha256};
use storage::{directory_tree_sha256, prehash_semantic_history_resources, ProjectSessionResource, ProjectSessionResourceKind};

fn large_report_fixture(root: &std::path::Path) -> ProjectSessionResource {
    let locator = "imports/large-report";
    std::fs::create_dir_all(root.join(locator)).unwrap();
    std::fs::write(root.join(locator).join("fixture.bin"), b"immutable resource").unwrap();
    ProjectSessionResource {
        resource_id: "import-large-report".into(), resource_kind: ProjectSessionResourceKind::ProjectArtifact,
        format: "native-v4".into(), source_path: Some(root.to_string_lossy().into_owned()),
        current_version: locator.into(), saved_version: locator.into(), deployed_version: Some(locator.into()),
        source_artifact_sha256: None, source_baseline_sha256: None,
        migration_report: Some(domain::ArtifactMigrationReport {
            protocol: "native-source-migration/v6".into(), source_kind: "directory".into(),
            source_root: root.to_string_lossy().into_owned(), source_fingerprint: "a".repeat(64),
            selected_files: (1..=10000).map(|id| format!("assets/fixture-background-resource-{id:05}@2x.webp")).collect(),
            generated_files: vec!["manifest.json".into()], converted_files: vec![], ignored_file_count: 0, ignored_files: vec![],
        }),
    }
}

#[test]
fn large_migration_reports_round_trip_in_import_save_and_session_start() {
    use storage::{create_semantic_history_session, scan_semantic_history_session, SemanticHistoryAction as Action,
        SemanticHistoryEventPayload as Payload, SemanticHistoryResourceChange as Change, SemanticHistoryWriter};
    let root = tempfile::tempdir().unwrap();
    let resource = large_report_fixture(root.path());
    let payload = |operation: &str, action, changes| Payload {
        operation_id: operation.into(), action, revision_before: 1, revision_after: 1,
        edit_id: None, descriptor: None, resource_changes: changes,
    };
    let mut writer = create_semantic_history_session(root.path(), root.path(), "large-report-session").unwrap();
    writer.append(payload("start", Action::SessionStarted, vec![])).unwrap();
    writer.append(payload("import", Action::Import, vec![Change::pending(&resource.resource_id, None, Some(resource.clone()))])).unwrap();
    writer.append(payload("save", Action::Save, vec![Change::pending(&resource.resource_id, Some(resource.clone()), Some(resource.clone()))])).unwrap();
    let event_path = root.path().join("semantic-history/large-report-session/events/00000000000000000002.json");
    assert!(std::fs::metadata(&event_path).unwrap().len() > 256 * 1024);
    let scan = scan_semantic_history_session(root.path(), "large-report-session").unwrap();
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
    assert_eq!(scan.events.len(), 3);
    assert_eq!(scan.events[1].payload.resource_changes[0].after.as_ref().unwrap().migration_report, resource.migration_report);
    
    std::fs::write(event_path, serde_json::to_vec_pretty(&scan.events[1]).unwrap()).unwrap();
    let legacy_scan = scan_semantic_history_session(root.path(), "large-report-session").unwrap();
    assert!(legacy_scan.issues.is_empty());
    let mut resumed = SemanticHistoryWriter::resume(&legacy_scan).unwrap();
    resumed.append(payload("save-again", Action::Save, vec![])).unwrap();
    let mut next = create_semantic_history_session(root.path(), root.path(), "large-reopen").unwrap();
    next.append(payload("reopen", Action::SessionStarted, vec![Change::pending(resource.resource_id.clone(), None, Some(resource))])).unwrap();
    assert!(scan_semantic_history_session(root.path(), "large-reopen").unwrap().issues.is_empty());
}

#[test]
fn oversized_derived_cache_does_not_discard_checkpoint_resource_state() {
    let root = tempfile::tempdir().unwrap();
    let resource = large_report_fixture(root.path());
    let cache = storage::ManagedResourceCheckpointCache {
        provider_ids: vec!["fixture-provider".into()], source_tree_sha256: "a".repeat(64), restore_schema: None,
        working_copy_sha256: Default::default(), project_artifact_capabilities: Default::default(), country_visual_projection: None,
        capabilities: vec![], warnings: vec![domain::ValidationIssue::info("FIXTURE", "x".repeat(400 * 1024))],
    };
    let checkpoint = storage::ProjectSessionCheckpoint::new("large-checkpoint", root.path(), root.path(), 1,
        vec![resource.clone()], Some(cache.clone()), vec![]).unwrap();
    assert!(checkpoint.managed_resource_cache.is_none());
    let path = storage::write_project_session_checkpoint(root.path(), &checkpoint).unwrap();
    let persisted: storage::ProjectSessionCheckpoint = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(persisted.resources, vec![resource.clone()]);
    let mut invalid = cache;
    invalid.source_tree_sha256 = "invalid".into();
    assert!(storage::ProjectSessionCheckpoint::new("invalid-cache", root.path(), root.path(), 1,
        vec![resource], Some(invalid), vec![]).is_err());
}

#[test]
fn combined_startup_hashes_preserve_both_existing_contracts() {
    let root = tempfile::tempdir().unwrap();
    let locator = "project-resources/fixture/version-one";
    let version = root.path().join(locator);
    std::fs::create_dir_all(version.join("nested/empty-directory")).unwrap();
    let files: [(&str, &[u8]); 2] = [("empty.bin", b""), ("nested/texture.bin", b"original texture")];
    let mut expected = Sha256::new();
    expected.update(b"CE-RESOURCE-TREE-V1\0");
    for (path, bytes) in files {
        std::fs::write(version.join(path), bytes).unwrap();
        expected.update((path.len() as u32).to_le_bytes());
        expected.update(path.as_bytes());
        expected.update((bytes.len() as u64).to_le_bytes());
        expected.update(bytes);
    }
    let resource = ProjectSessionResource {
        resource_id: "fixture".into(), resource_kind: ProjectSessionResourceKind::ManagedProjectResource,
        format: "fixture-v1".into(), source_path: None, source_artifact_sha256: None,
        current_version: locator.into(), saved_version: locator.into(), deployed_version: None,
        source_baseline_sha256: None, migration_report: None,
    };
    let before = prehash_semantic_history_resources(root.path(), &[resource.clone()]).unwrap();
    assert_eq!(before.hash_for_locator(locator), Some(format!("{:x}", expected.finalize()).as_str()));
    assert_eq!(before.directory_hash_for_locator(locator), Some(directory_tree_sha256(&version, "fixture", "FIXTURE").unwrap().as_str()));
    std::fs::create_dir(version.join("another-empty-directory")).unwrap();
    let after = prehash_semantic_history_resources(root.path(), &[resource.clone()]).unwrap();
    assert_eq!(before.hash_for_locator(locator), after.hash_for_locator(locator));
    assert_ne!(before.directory_hash_for_locator(locator), after.directory_hash_for_locator(locator));
    assert_eq!(after.directory_hash_for_locator(locator), Some(directory_tree_sha256(&version, "fixture", "FIXTURE").unwrap().as_str()));
    std::fs::write(version.join("nested/texture.bin"), b"modified texture").unwrap();
    let changed = prehash_semantic_history_resources(root.path(), &[resource]).unwrap();
    assert_ne!(after.hash_for_locator(locator), changed.hash_for_locator(locator));
    assert_ne!(after.directory_hash_for_locator(locator), changed.directory_hash_for_locator(locator));
}
