use super::*;

#[test]
fn region_cache_checks_content_and_bounds_and_keeps_sources_separate() {
    let root = tempfile::tempdir().unwrap();
    let region = MapVisualAreaMaskRegion { left: 0, top: 0, width: 4, height: 4, sample_step: 2 };
    let path = map_area_mask_region_cache_path(root.path(), "verified-map-a", &region);
    let bytes = [1, 0, 2, 0, 3, 0, 4, 0];
    write_cached_map_area_mask(root.path(), &path, &bytes).unwrap();
    assert_eq!(read_cached_map_area_mask(&path, 8).unwrap(), Some(bytes.to_vec()));
    assert!(read_cached_map_area_mask(&path, 6).unwrap().is_none());
    fs::write(&path, [1, 0, 2, 0, 3, 0, 5, 0]).unwrap();
    assert!(read_cached_map_area_mask(&path, 8).unwrap().is_none());
    assert_ne!(path, map_area_mask_region_cache_path(root.path(), "verified-map-b", &region));
    assert_ne!(path, map_area_mask_region_cache_path(root.path(), "verified-map-a", &MapVisualAreaMaskRegion { left: 2, ..region.clone() }));
    assert_ne!(path, map_area_mask_region_cache_path(root.path(), "verified-map-a", &MapVisualAreaMaskRegion { sample_step: 1, ..region }));
}

#[test]
fn region_cache_obeys_the_shared_disk_budget() {
    let root = tempfile::tempdir().unwrap();
    let region = MapVisualAreaMaskRegion { left: 0, top: 0, width: 4, height: 4, sample_step: 2 };
    let mut last = PathBuf::new();
    for index in 0..MAP_AREA_MASK_CACHE_MAX_ENTRIES + 3 {
        last = map_area_mask_region_cache_path(root.path(), &format!("map-{index}"), &region);
        write_cached_map_area_mask(root.path(), &last, &[0; 8]).unwrap();
    }
    let entries = fs::read_dir(root.path()).unwrap().filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|extension| extension == "rg16")).count();
    assert_eq!(entries, MAP_AREA_MASK_CACHE_MAX_ENTRIES);
    assert_eq!(read_cached_map_area_mask(&last, 8).unwrap(), Some(vec![0; 8]));
}

#[test]
fn old_scenario_descriptors_still_decode_without_catalog_projection() {
    let descriptor: ScenarioResourceDescriptor = serde_json::from_value(serde_json::json!({
        "resourceId": "app/src/main/assets/conquest_1.xml",
        "relativePath": "app/src/main/assets/conquest_1.xml",
        "artifactPath": "C:/legacy/app/src/main/assets/conquest_1.xml",
        "fileName": "conquest_1.xml", "mode": "conquest"
    })).unwrap();
    assert!(descriptor.catalog_preview.is_none());
    assert!(descriptor.countries.is_empty());
}

#[test]
fn early_recovery_scan_plus_verified_current_checkpoint_matches_full_rescan() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("project");
    let working = root.path().join("working");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(working.join("session-checkpoints")).unwrap();
    for operation in ["txn-first", "txn-second"] {
        let path = working.join("transactions").join(operation);
        fs::create_dir_all(path.join("map")).unwrap();
        fs::write(path.join(".conquering-editor-batch.json"), serde_json::to_vec(&serde_json::json!({
            "version":1,"kind":"working-copy-batch","operationId":operation,"ownerPid":std::process::id(),
            "state":"committed","members":["map"]
        })).unwrap()).unwrap();
    }
    let resource = |operation: &str| storage::ProjectSessionResource {
        resource_id: "import-a".into(), resource_kind: storage::ProjectSessionResourceKind::ProjectArtifact,
        format: "native-v3".into(), source_path: None, source_artifact_sha256: None,
        current_version: format!("transactions/{operation}/map"), saved_version: format!("transactions/{operation}/map"),
        deployed_version: Some(format!("transactions/{operation}/map")), source_baseline_sha256: None, migration_report: None,
    };
    let checkpoint = ProjectSessionCheckpoint::new("current", &project, &working, 1,
        vec![resource("txn-first")], None, Vec::new()).unwrap();
    let snapshot = WorkingCopyRecoverySnapshot {
        working_copy_root: working.clone(), project_root: checkpoint.project_root.clone(),
        pending_batch_adoption_ids: BTreeSet::new(),
    };
    for name in ["current", "other-invalid"] {
        fs::write(working.join("session-checkpoints").join(format!("{name}.json")), b"{}").unwrap();
    }
    let mut early = snapshot.build_overview(1).unwrap();
    assert_eq!(early.checkpoint_issues.len(), 2);
    storage::write_project_session_checkpoint(&working, &checkpoint).unwrap();
    let verified = storage::latest_project_session_checkpoint(&working, &project).unwrap().unwrap();
    WorkingCopyRecoverySnapshot::include_checkpoint(&mut early, &verified);
    let expected = snapshot.build_overview(1).unwrap();
    assert_eq!(early, expected);
    assert_eq!(early.checkpoint_issues.len(), 1, "unrelated corruption must remain visible");
    assert_eq!(early.items[0].allowed_actions, vec![WorkingCopyRecoveryAction::ConfirmAdoption]);
    WorkingCopyRecoverySnapshot::include_checkpoint(&mut early, &verified);
    assert_eq!(early, expected, "merging the same receipt is idempotent");

    let replaced = ProjectSessionCheckpoint::new("current", &project, &working, 2,
        vec![resource("txn-second")], None, Vec::new()).unwrap();
    storage::write_project_session_checkpoint(&working, &replaced).unwrap();
    let verified = storage::latest_project_session_checkpoint(&working, &project).unwrap().unwrap();
    WorkingCopyRecoverySnapshot::include_checkpoint(&mut early, &verified);
    assert_eq!(early, snapshot.build_overview(1).unwrap(), "reused session IDs must replace old references");
    assert_eq!(early.items[0].allowed_actions, vec![WorkingCopyRecoveryAction::Quarantine]);
    assert_eq!(early.items[1].allowed_actions, vec![WorkingCopyRecoveryAction::ConfirmAdoption]);
    assert!(recovery_item_actions(&WorkingCopyRecoveryItemStatus::Invalid, &["current".into()], false).is_empty());
    assert!(recovery_item_actions(&WorkingCopyRecoveryItemStatus::PendingPartial, &[], true).is_empty());
}
