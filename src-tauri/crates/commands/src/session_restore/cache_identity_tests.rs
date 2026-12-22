use super::*;
use storage::{write_project_session_checkpoint, SemanticHistoryResourceChange, SemanticHistoryEventPayload};

#[test]
fn cached_scenario_keeps_its_identity_through_reopen_save_and_history() {
    let project = tempfile::tempdir().unwrap();
    let working = tempfile::tempdir().unwrap();
    let assets = project.path().join("app/src/main/assets");
    let locator = "imports/scenario-stable";
    let version = working.path().join(locator);
    fs::create_dir_all(&assets).unwrap();
    fs::create_dir_all(&version).unwrap();
    let file_name = "conquest_1.xml";
    let xml = br#"<battle map="1"><list name="country"/><list name="area"/></battle>"#;
    fs::write(assets.join(file_name), xml).unwrap();
    fs::write(version.join(file_name), xml).unwrap();
    let resource = ProjectSessionResource {
        resource_id: "import-scenario-stable".into(),
        resource_kind: ProjectSessionResourceKind::Scenario,
        format: "scenario-xml".into(),
        source_path: Some(assets.join(file_name).to_string_lossy().into_owned()),
        source_artifact_sha256: None,
        source_baseline_sha256: Some(scenario_owned_source_fingerprint(&assets, file_name, "conquest_1.bin").unwrap()),
        current_version: locator.into(), saved_version: locator.into(), deployed_version: Some(locator.into()),
        migration_report: None,
    };
    let descriptor = ScenarioResourceDescriptor {
        resource_id: format!("app/src/main/assets/{file_name}"),
        relative_path: format!("app/src/main/assets/{file_name}"),
        artifact_path: assets.join(file_name).to_string_lossy().into_owned(),
        file_name: file_name.into(), mode: CanonicalScenarioMode::Conquest, countries: Vec::new(),
        catalog_preview: None,
    };
    let checkpoint = ProjectSessionCheckpoint::new("scenario-session", project.path(), working.path(), 1,
        vec![resource.clone()], None, vec![]).unwrap();
    write_project_session_checkpoint(working.path(), &checkpoint).unwrap();

    for revision in [2, 3] {
        let restored = load_reusable_project_resources(working.path(), project.path(),
            std::slice::from_ref(&descriptor), None, revision, true, 1).unwrap();
        assert!(restored.imported_scenarios.contains_key(&resource.resource_id));
        assert!(!restored.imported_scenarios.contains_key(&descriptor.resource_id));
        let preview = restored.previews.iter().find(|preview| preview.scenario.is_some()).unwrap();
        assert_eq!(preview.import_id, resource.resource_id);
        let restored_resource = ProjectSessionResource { resource_id: preview.import_id.clone(), ..resource.clone() };
        let next = ProjectSessionCheckpoint::new("scenario-session", project.path(), working.path(), revision,
            vec![restored_resource.clone()], None, vec![]).unwrap();
        write_project_session_checkpoint(working.path(), &next).unwrap();
        let mut history = storage::create_semantic_history_session(working.path(), project.path(), &format!("history-{revision}")).unwrap();
        history.append(SemanticHistoryEventPayload {
            operation_id: format!("reopen-{revision}"), action: SemanticHistoryAction::SessionStarted,
            revision_before: revision, revision_after: revision, edit_id: None, descriptor: None,
            resource_changes: vec![SemanticHistoryResourceChange::pending(&resource.resource_id, None, Some(restored_resource))],
        }).unwrap();
        assert!(scan_semantic_history_session(working.path(), &format!("history-{revision}")).unwrap().issues.is_empty());
    }

    let mut invalid = latest_project_session_checkpoint(working.path(), project.path()).unwrap().unwrap();
    invalid.resources[0].resource_id = descriptor.resource_id.clone();
    let error = write_project_session_checkpoint(working.path(), &invalid).unwrap_err();
    assert!(error.message.contains(&descriptor.resource_id));
    let retained = latest_project_session_checkpoint(working.path(), project.path()).unwrap().unwrap();
    assert_eq!(retained.revision, 3);
    assert_eq!(retained.resources[0].resource_id, resource.resource_id);
}

#[test]
fn resource_identity_contract_rejects_paths_but_retains_supported_long_ids() {
    for invalid in ["", "app/src/main/assets/conquest_1.xml", "../scenario", "C:\\scenario.xml", "scenario.xml", "剧本"] {
        assert!(storage::validate_project_session_resource_id(invalid).is_err());
    }
    assert!(storage::validate_project_session_resource_id(&"a".repeat(80)).is_ok());
    assert!(storage::validate_project_session_resource_id(&"a".repeat(81)).is_err());
    assert!(storage::validate_project_session_resource_id("import-scenario_1").is_ok());
}

#[test]
fn shared_enable_checkpoint_recovers_baseline_without_losing_saved_edits() {
    let project = tempfile::tempdir().unwrap();
    let working = tempfile::tempdir().unwrap();
    let assets = project.path().join("app/src/main/assets");
    let deployed = working.path().join("imports/shared-original");
    let current = working.path().join("versions/shared-edited");
    let file_name = "battle_allies1.xml";
    let original = br#"<battle map="1" areasenable="conquest_1.bin"><list name="country"/><list name="area"/></battle>"#;
    let edited = br#"<battle map="1" areasenable="conquest_1.bin" modNote="keep-user-edit"><list name="country"/><list name="area"/></battle>"#;
    for root in [&assets, &deployed, &current] {
        fs::create_dir_all(root).unwrap();
        fs::write(root.join(file_name), original).unwrap();
        fs::write(root.join("conquest_1.bin"), [1, 0, 0, 0, 1]).unwrap();
    }
    fs::write(current.join(file_name), edited).unwrap();
    let resource = ProjectSessionResource {
        resource_id: "import-shared-scenario".into(), resource_kind: ProjectSessionResourceKind::Scenario,
        format: "scenario-xml".into(), source_path: Some(assets.join(file_name).to_string_lossy().into_owned()),
        source_artifact_sha256: None, source_baseline_sha256: None,
        current_version: "versions/shared-edited".into(), saved_version: "versions/shared-edited".into(),
        deployed_version: Some("imports/shared-original".into()), migration_report: None,
    };
    let restored = restore_scenario(working.path(), &resource).unwrap();
    assert!(restored.source_baseline_sha256.is_some());
    assert_eq!(fs::read(restored.working_copy_path.join(file_name)).unwrap(), edited);
    assert_eq!(fs::read(assets.join(file_name)).unwrap(), original);
    fs::write(assets.join("conquest_1.bin"), [1, 0, 0, 0, 0]).unwrap();
    assert!(restore_scenario(working.path(), &resource).unwrap().source_baseline_sha256.is_none());
    assert_eq!(fs::read(current.join(file_name)).unwrap(), edited);
}
