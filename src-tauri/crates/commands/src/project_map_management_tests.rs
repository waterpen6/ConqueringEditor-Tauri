use super::*;

fn map_files(assets: &Path, id: u32) {
    let mut area = 2i32.to_le_bytes().to_vec();
    for x in [0i32, 8] {
        for value in [x, 0, 8, 8, x + 4, 4, x + 4, 4, x + 4, 4, 0] {
            area.extend_from_slice(&value.to_le_bytes());
        }
    }
    fs::write(assets.join(format!("area{id}.bin")), area).unwrap();
    let mut adjacency = 2i32.to_le_bytes().to_vec();
    for neighbor in [1i32, 0] {
        adjacency.extend_from_slice(&1i32.to_le_bytes());
        adjacency.extend_from_slice(&neighbor.to_le_bytes());
        for _ in 1..16 {
            adjacency.extend_from_slice(&(-1i32).to_le_bytes());
        }
    }
    fs::write(assets.join(format!("adjion{id}.bin")), adjacency).unwrap();
    let mut mark = 2i32.to_le_bytes().to_vec();
    mark.extend_from_slice(&1i32.to_le_bytes());
    mark.extend_from_slice(&0i16.to_le_bytes());
    mark.extend_from_slice(&1i16.to_le_bytes());
    fs::write(assets.join(format!("areamark{id}.raw")), mark).unwrap();
    fs::write(assets.join(format!("areatax{id}.xml")), b"<areas><area id=\"0\" type=\"normal\" tax=\"10\" industry=\"2\"/><area id=\"1\" type=\"normal\" tax=\"20\" industry=\"3\"/></areas>").unwrap();
    image::RgbaImage::from_pixel(512, 512, image::Rgba([70, 100, 90, 255]))
        .save(assets.join(format!("map{id}_1.png")))
        .unwrap();
}

fn fixture(count: u32) -> (tempfile::TempDir, WorkspaceService) {
    let root = tempfile::tempdir().unwrap();
    let assets = root.path().join("app/src/main/assets");
    fs::create_dir_all(&assets).unwrap();
    for id in 1..=count {
        map_files(&assets, id);
    }
    fs::write(assets.join("map.ini"), b"1\n").unwrap();
    fs::write(assets.join("country.xml"), b"country fixture unchanged").unwrap();
    fs::write(assets.join("flag.png"), b"flag fixture unchanged").unwrap();
    let mut service = WorkspaceService::new(root.path().join("working"));
    service.root = Some(root.path().to_path_buf());
    service.summary = Some(ProjectSummary {
        revision: 1,
        name: "fixture".into(),
        root_path: native_path_string(root.path()),
        game_project_version: None,
        mode: domain::ProjectMode::Conquest,
        active_scenario: String::new(),
        active_map_id: 1,
        map_count: count as usize,
        area_count: 2,
        country_count: 0,
        army_count: 0,
        dirty: false,
        dirty_import_ids: vec![],
        pending_deployment_import_ids: vec![],
        can_undo: false,
        can_redo: false,
    });
    (root, service)
}

fn request(
    service: &WorkspaceService,
    action: &str,
    id: u32,
) -> CommandEnvelope<ManageProjectMapPayload> {
    CommandEnvelope {
        api_version: domain::API_VERSION,
        operation_id: format!("test-map-{action}"),
        expected_revision: Some(1),
        payload: ManageProjectMapPayload {
            root_path: native_path_string(service.root.as_ref().unwrap()),
            action: action.into(),
            map_id: id,
            fingerprint: assets_fingerprint(
                &service.root.as_ref().unwrap().join("app/src/main/assets"),
            )
            .unwrap(),
            name: None,
            expected_name: None,
            import_id: None,
            source_map_id: None,
            source_map_ids: vec![],
            remove_map_ids: vec![],
            remove_bindings: false,
            remove_country_profiles: false,
            confirm: true,
        },
    }
}

#[test]
fn committed_exchange_refresh_reuses_unchanged_maps_and_rejects_unrecorded_changes() {
    let (root, mut service) = fixture(2);
    let project = fs::canonicalize(root.path()).unwrap();
    service.root = Some(project.clone());
    let assets = project.join("app/src/main/assets");
    let mut control = TransactionalOperationControl { total: IMPORT_TOTAL_STEPS,
        is_canceled: &|| false, begin_commit: &|| true, on_progress: &mut |_| {} };
    service.import_artifact_inner(CommandEnvelope { api_version: domain::API_VERSION,
        operation_id: "old-maps".into(), expected_revision: Some(1), payload: ImportArtifactPayload {
            artifact_path: native_path_string(&project), format_hint: Some("native-source".into())
        } }, None, &mut control).unwrap();
    let previous = service.imported_packages["old-maps"].clone();
    let descriptor = previous.contract.native_contract().unwrap().maps().iter().find(|map| map.map_id == 1).unwrap();
    let changed = BTreeSet::from(["maps/1/areas.json".into(), "areatax1.xml".into()]);
    let incoming = storage::prepare_derived_working_copy_with_changes(&previous.working_copy_path,
        &project.join("incoming"), "changed-map", &changed).unwrap();
    let mut map = previous.maps[&1].clone();
    map.areas.get_mut(&0).unwrap().tax = 42;
    let state = adapters::encode_native_area_map_state(&map).unwrap();
    fs::write(incoming.staging_root().join(&state.areas_relative_path), &state.areas_json).unwrap();
    fs::write(incoming.staging_root().join(&state.tax_relative_path), &state.tax_xml).unwrap();
    let transactions = deployment_transaction_root(&project, DeployTargetScope::App);
    let mut batch = storage::prepare_file_batch_exchange(&project.join("app"), &transactions, "fast-refresh").unwrap();
    for name in descriptor.files.native.iter().chain(&descriptor.files.runtime) {
        batch.stage_file(&Path::new("src/main/assets").join(name), &fs::read(incoming.staging_root().join(name)).unwrap()).unwrap();
    }
    batch.stage_removal(Path::new("src/main/assets/map1_1.png")).unwrap();
    batch.stage_file(Path::new("src/main/assets/mapeditor1.zip"),
        &adapters::encode_editor_map_sidecar(incoming.staging_root(), descriptor, 1).unwrap()).unwrap();
    batch.stage_file(Path::new("src/main/assets/maplist.xml"),
        &adapters::encode_native_map_list_for_manifests(previous.contract.native_contract().unwrap().maps()).unwrap()).unwrap();
    batch.commit().unwrap();
    fs::create_dir_all(project.join(".conquering-map-exchange")).unwrap();
    super::super::exchange_refresh::publish(&project, "fast-refresh").unwrap();
    let current = inspect_project_map_resource_state(&project).unwrap();
    let refreshed = service.prepare_external_exchange_snapshot(&project, &previous, &project.join("refresh"),
        "fresh-maps", 2, &current).unwrap().expect("verified transaction should use incremental refresh");
    assert_eq!(refreshed.maps[&1].areas[&0].tax, 42);
    assert_eq!(refreshed.maps[&2], previous.maps[&2]);
    assert!(adapters::native_source_matches_migration_report(&project, refreshed.migration_report.as_ref().unwrap()).unwrap());
    assert_eq!(previous.maps[&1].areas[&0].tax, 10);
    assert_eq!(fs::read(assets.join("country.xml")).unwrap(), b"country fixture unchanged");
    fs::write(assets.join("areatax2.xml"), b"<areas><area id='0' type='normal' tax='99' industry='2'/><area id='1' type='normal' tax='20' industry='3'/></areas>").unwrap();
    super::super::exchange_refresh::publish(&project, "fast-refresh").unwrap();
    let current = inspect_project_map_resource_state(&project).unwrap();
    assert!(service.prepare_external_exchange_snapshot(&project, &previous, &project.join("refresh"),
        "must-not-reuse", 2, &current).unwrap().is_none(), "an unrelated edit must invalidate the transaction proof");
}

#[test]
fn editor_sidecar_does_not_override_current_runtime_completeness() {
    let (root, _service) = fixture(1);
    let normalized = temporary_snapshot().unwrap();
    let imported = extract_native_source(&root.path().join("app/src/main/assets"), normalized.path()).unwrap();
    let mut descriptor = imported.contract.maps()[0].clone();
    descriptor.name = "Preserved editor name".into();
    assert!(descriptor.runtime_visuals_complete());
    let sidecar = adapters::encode_editor_map_sidecar(normalized.path(), &descriptor, 1).unwrap();
    fs::write(normalized.path().join("mapeditor1.zip"), sidecar).unwrap();
    fs::remove_file(normalized.path().join("map1_1.webp")).unwrap();
    let restored = temporary_snapshot().unwrap();
    let result = extract_native_source(&normalized.path().join("area1.bin"), restored.path()).unwrap();
    assert_eq!(result.contract.maps()[0].name, "Preserved editor name");
    assert!(!result.contract.maps()[0].runtime_visuals_complete());
}

#[test]
fn catalog_lists_physical_maps_and_missing_lists() {
    let (_root, service) = fixture(2);
    let catalog = service.list_project_maps().unwrap();
    assert_eq!(catalog.maps.len(), 2);
    assert_eq!(catalog.maps[0].area_count, 2);
    assert!(catalog.missing_scenario_lists);
}

#[test]
fn quick_catalog_retains_missing_list_repair_and_requires_full_mutation_validation() {
    let (root, mut service) = fixture(2);
    let project = fs::canonicalize(root.path()).unwrap();
    service.root = Some(project.clone());
    let mut control = TransactionalOperationControl { total: IMPORT_TOTAL_STEPS,
        is_canceled: &|| false, begin_commit: &|| true, on_progress: &mut |_| {} };
    service.import_artifact_inner(CommandEnvelope { api_version: domain::API_VERSION,
        operation_id: "catalog-maps".into(), expected_revision: Some(1), payload: ImportArtifactPayload {
            artifact_path: native_path_string(&project), format_hint: Some("native-source".into())
        } }, None, &mut control).unwrap();
    fs::write(project.join("app/src/main/assets/maplist.xml"), b"<maps><map id=\"1\" name=\"Latest name\"/></maps>").unwrap();
    let catalog = service.list_project_map_summaries().unwrap();
    assert_eq!(catalog.maps.len(), 2);
    assert_eq!(catalog.maps[0].name, "Latest name");
    assert!(catalog.missing_scenario_lists);
    assert!(catalog.fingerprint.is_empty());
    let mut deletion = request(&service, "delete", 1);
    deletion.payload.fingerprint = catalog.fingerprint;
    assert_eq!(service.manage_project_map(deletion).unwrap_err().code, "MAP_MANAGEMENT_SOURCE_CHANGED");
}

#[test]
fn duplicate_map_imports_remap_every_resource_to_independent_slots() {
    let (root, _service) = fixture(1);
    let normalized = temporary_snapshot().unwrap();
    let extracted = extract_native_source(&root.path().join("app/src/main/assets"), normalized.path()).unwrap();
    let map = &extracted.contract.maps()[0];
    let mut all_targets = BTreeSet::new();
    for target in [2, 3] {
        let mappings = deploy_file_mappings(map, target).unwrap();
        assert!(mappings.iter().any(|mapping| mapping.target_path == format!("mapicon-m{target}-editor-map-marker.png")));
        for mapping in mappings {
            assert_eq!(managed_map_file_id(&mapping.target_path), Some(target));
            assert!(all_targets.insert(mapping.target_path));
        }
    }
}

#[test]
fn rename_is_persisted_and_country_files_are_untouched() {
    let (root, mut service) = fixture(2);
    let mut request = request(&service, "rename", 1);
    request.payload.name = Some("First & second".into());
    let result = service.manage_project_map(request).unwrap();
    let assets = root.path().join("app/src/main/assets");
    assert_eq!(
        fs::read(assets.join("country.xml")).unwrap(),
        b"country fixture unchanged"
    );
    assert_eq!(
        fs::read(assets.join("flag.png")).unwrap(),
        b"flag fixture unchanged"
    );
    assert!(!Path::new(&result.value.backup_path)
        .join("area1.bin")
        .exists());
    assert!(Path::new(&result.value.backup_path).is_dir());
    assert!(result.value.metadata_update.is_some());
    assert!(result.value.reloaded_project.is_none());
    assert_eq!(service.project_summary().unwrap().revision, 2);
    let restored = temporary_snapshot().unwrap();
    let imported = extract_native_source(&assets, restored.path()).unwrap();
    assert_eq!(imported.contract.maps()[0].name, "First & second");
    assert_eq!(imported.contract.maps().len(), 2);
}

#[test]
fn rename_metadata_checks_current_name_and_preserves_unrelated_edits() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    fs::write(assets.join("maplist.xml"), b"<maps><map id=\"1\" name=\"Before\"/></maps>").unwrap();
    let mut rename = request(&service, "rename", 1);
    rename.payload.fingerprint.clear();
    rename.payload.expected_name = Some("Before".into());
    rename.payload.name = Some("After & 名称".into());
    fs::write(assets.join("country.xml"), b"concurrent unrelated edit").unwrap();
    let result = service.manage_project_map(rename).unwrap();
    assert_eq!(adapters::read_native_map_names(&assets).unwrap()[&1], "After & 名称");
    assert_eq!(fs::read(assets.join("country.xml")).unwrap(), b"concurrent unrelated edit");
    assert_eq!(result.value.metadata_update.unwrap().fingerprint, "");
    let mut stale = request(&service, "rename", 1);
    stale.expected_revision = Some(service.project_summary().unwrap().revision);
    stale.payload.fingerprint.clear();
    stale.payload.expected_name = Some("Before".into());
    stale.payload.name = Some("Must not overwrite".into());
    assert_eq!(service.manage_project_map(stale).unwrap_err().code, "MAP_MANAGEMENT_SOURCE_CHANGED");
    assert_eq!(adapters::read_native_map_names(&assets).unwrap()[&1], "After & 名称");
}

#[test]
fn delete_preserves_other_maps_and_prevents_last_map_removal() {
    let (root, mut service) = fixture(2);
    let result = service
        .manage_project_map(request(&service, "delete", 2))
        .unwrap();
    let assets = root.path().join("app/src/main/assets");
    assert_eq!(result.value.map_ids, [1]);
    assert!(assets.join("area1.bin").exists());
    assert!(!assets.join("area2.bin").exists());
    let (_single, mut service) = fixture(1);
    assert_eq!(
        service
            .manage_project_map(request(&service, "delete", 1))
            .unwrap_err()
            .code,
        "LAST_PROJECT_MAP"
    );
}

#[test]
fn changed_assets_and_unconfirmed_operations_are_rejected() {
    let (root, mut service) = fixture(1);
    let mut stale = request(&service, "rename", 1);
    stale.payload.name = Some("new".into());
    fs::write(
        root.path().join("app/src/main/assets/country.xml"),
        b"changed",
    )
    .unwrap();
    assert_eq!(
        service.manage_project_map(stale).unwrap_err().code,
        "MAP_MANAGEMENT_SOURCE_CHANGED"
    );
    let mut unconfirmed = request(&service, "initialize", 0);
    unconfirmed.payload.confirm = false;
    assert_eq!(
        service.manage_project_map(unconfirmed).unwrap_err().code,
        "MAP_MANAGEMENT_CONFIRMATION_REQUIRED"
    );
}

#[test]
fn missing_lists_can_be_repaired_without_losing_country_configuration() {
    let (root, mut service) = fixture(1);
    let assets = root.path().join("app/src/main/assets");
    fs::write(assets.join(CONQUEST_COUNTRY_BINDINGS_FILE), b"<countries/>").unwrap();
    service
        .manage_project_map(request(&service, "initialize", 0))
        .unwrap();
    assert!(inspect_battle_presentation(&assets).unwrap().initialized);
    let list = inspect_conquest_list_for_map_replacement(&assets)
        .unwrap()
        .project;
    assert!(list.initialized);
    assert!(list.entries.is_empty());
    adapters::generate_conquest_list_addition(&assets, &list, 1).unwrap();
    assert_eq!(
        fs::read(assets.join(CONQUEST_COUNTRY_BINDINGS_FILE)).unwrap(),
        b"<countries/>"
    );
}

fn import_source(service: &mut WorkspaceService, assets: &Path) -> tempfile::TempDir {
    let source = temporary_snapshot().unwrap();
    let source_path = fs::canonicalize(source.path()).unwrap();
    let extracted = extract_native_source(assets, source.path()).unwrap();
    let contract = ProjectArtifactContract::Native(extracted.contract);
    let maps = load_verified_project_artifact_working_copy(source.path(), &contract).unwrap();
    service.imported_packages.insert(
        "source".into(),
        ImportedPackage {
            source_path: assets.to_path_buf(),
            source_artifact_sha256: None,
            working_copy_path: source_path.clone(),
            verified_working_copy_identity: None,
            saved_working_copy_path: source_path.clone(),
            deployed_working_copy_path: source_path,
            native_source_cache_verified: false,
            contract,
            maps: maps.into_iter().map(|map| (map.map_id, map)).collect(),
            viewport_indexes: BTreeMap::new(),
            migration_report: None,
        },
    );
    source
}

fn derive_source_file_edits(service: &mut WorkspaceService, map_ids: &[u32]) {
    let imported = service.imported_packages.get_mut("source").unwrap();
    let transaction = prepare_derived_working_copy(&imported.working_copy_path,
        &service.working_copy_root.as_ref().unwrap().join("versions/source"), "edited-maps").unwrap();
    for id in map_ids {
        let path = transaction.staging_root().join(format!("areatax{id}.xml"));
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend_from_slice(b"\n<!-- retained map edit -->\n");
        write_atomic(&path, &bytes).unwrap();
    }
    load_verified_project_artifact_working_copy(transaction.staging_root(), &imported.contract).unwrap();
    imported.working_copy_path = transaction.commit().unwrap();
    imported.saved_working_copy_path = imported.working_copy_path.clone();
    service.summary.as_mut().unwrap().pending_deployment_import_ids = vec!["source".into()];
}

#[test]
fn single_map_deployment_baselines_preserve_other_maps_until_each_is_deployed() {
    let (root, mut service) = fixture(2);
    let _source = import_source(&mut service, &root.path().join("app/src/main/assets"));
    derive_source_file_edits(&mut service, &[1, 2]);
    let imported = service.imported_packages.get_mut("source").unwrap();
    assert_eq!(map_deployment_baseline::changed_map_ids(imported).unwrap(), BTreeSet::from([1, 2]));
    let original = imported.deployed_working_copy_path.clone();
    let baseline = map_deployment_baseline::prepare_map_deployment_baseline(imported, 1,
        service.working_copy_root.as_ref().unwrap(), "source", "deploy-first").unwrap();
    assert_ne!(baseline, imported.working_copy_path);
    assert_eq!(fs::read(baseline.join("areatax1.xml")).unwrap(), fs::read(imported.working_copy_path.join("areatax1.xml")).unwrap());
    assert_eq!(fs::read(baseline.join("areatax2.xml")).unwrap(), fs::read(original.join("areatax2.xml")).unwrap());
    imported.deployed_working_copy_path = baseline;
    assert_eq!(map_deployment_baseline::changed_map_ids(imported).unwrap(), BTreeSet::from([2]));
    let complete = map_deployment_baseline::prepare_map_deployment_baseline(imported, 2,
        service.working_copy_root.as_ref().unwrap(), "source", "deploy-second").unwrap();
    assert_eq!(complete, imported.working_copy_path);
}

#[test]
fn appending_one_map_does_not_retire_other_pending_maps() {
    let (root, mut service) = fixture(2);
    let _source = import_source(&mut service, &root.path().join("app/src/main/assets"));
    derive_source_file_edits(&mut service, &[2]);
    let mut addition = request(&service, "add", 3);
    addition.payload.import_id = Some("source".into());
    addition.payload.source_map_id = Some(1);
    assert_eq!(service.manage_project_map(addition).unwrap_err().code, "MAP_MANAGEMENT_PENDING_EDITS");
    assert!(!root.path().join("app/src/main/assets/area3.bin").exists());
    assert!(service.imported_packages.contains_key("source"));
}

#[test]
fn catalog_counts_legacy_scenario_references() {
    let (root, service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    fs::write(assets.join("conquest.xml"), b"<battle map=\"2\"><country name=\"aa\"/></battle>").unwrap();
    let catalog = service.list_project_maps().unwrap();
    assert_eq!(catalog.maps.iter().find(|map| map.map_id == 2).unwrap().scenario_files, ["conquest.xml"]);
}

#[test]
fn appending_a_map_remaps_its_id_without_replacing_existing_maps() {
    let (root, mut service) = fixture(1);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    let before = fs::read(assets.join("area1.bin")).unwrap();
    let mut addition = request(&service, "add", 2);
    addition.payload.import_id = Some("source".into());
    addition.payload.source_map_id = Some(1);
    service.manage_project_map(addition).unwrap();
    assert_eq!(fs::read(assets.join("area1.bin")).unwrap(), before);
    assert_eq!(fs::read(assets.join("area2.bin")).unwrap(), before);
    assert!(assets.join("mapeditor2.zip").exists());
    assert_eq!(
        fs::read(assets.join("country.xml")).unwrap(),
        b"country fixture unchanged"
    );
}

#[test]
fn importing_maps_appends_without_rebinding_or_rewriting_old_resources() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    fs::write(assets.join("conquest_events.xml"), b"legacy events kept verbatim").unwrap();
    fs::write(assets.join("battle_keep.xml"), b"<scenario map='1'/>").unwrap();
    fs::write(assets.join("map.ini"), b"2\r\n").unwrap();
    let before = ["area1.bin", "area2.bin", "areamark1.raw", "areamark2.raw", "map.ini", "battle_keep.xml", "conquest_events.xml", "country.xml"]
        .into_iter().map(|name| (name, fs::read(assets.join(name)).unwrap())).collect::<Vec<_>>();
    let mut addition = request(&service, "import", 0);
    addition.payload.import_id = Some("source".into());
    addition.payload.source_map_ids = vec![1, 2];
    let result = service.manage_project_map(addition).unwrap().value;
    assert_eq!(result.map_ids, vec![1, 2, 3, 4]);
    assert_eq!(result.removed_scenario_file_count, 0);
    assert_eq!(result.removed_event_file_count, 0);
    for (name, bytes) in before { assert_eq!(fs::read(assets.join(name)).unwrap(), bytes, "{name}"); }
    assert!(assets.join("area3.bin").exists());
    assert!(assets.join("area4.bin").exists());
    assert!(!assets.join("battlelist.xml").exists());
}

#[test]
fn append_reuses_verified_maps_and_detects_unrelated_source_changes() {
    let (root, mut service) = fixture(1);
    let assets = root.path().join("app/src/main/assets");
    let old = import_source(&mut service, &assets);
    let report_dir = temporary_snapshot().unwrap();
    let report = extract_native_source(&assets, report_dir.path()).unwrap().report;
    let mut previous = service.imported_packages.remove("source").unwrap();
    previous.migration_report = Some(report.clone());
    previous.native_source_cache_verified = true;
    service.imported_packages.insert("project".into(), previous);
    let source_root = temporary_snapshot().unwrap();
    let source_assets = source_root.path().join("assets");
    fs::create_dir(&source_assets).unwrap();
    map_files(&source_assets, 2);
    let _source = import_source(&mut service, &source_assets);
    let source = service.imported_packages["source"].clone();
    let descriptor = source.contract.native_map(2).unwrap().clone();
    let mut maps = service.imported_packages["project"].contract.native_contract().unwrap().maps().to_vec();
    maps.push(descriptor.clone());
    let list = adapters::encode_native_map_list_update(&assets, &maps, &BTreeSet::from([2])).unwrap();
    let (_, combined) = service.prepare_appended_map_snapshot(root.path(), &assets, &source,
        &[(descriptor.clone(), 2)], &list, "append-verified").unwrap().unwrap();
    assert_eq!(combined.maps.keys().copied().collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(fs::read(old.path().join("area1.bin")).unwrap(), fs::read(combined.working_copy_path.join("area1.bin")).unwrap());
    let mut written = BTreeMap::new();
    use sha2::{Digest, Sha256};
    for mapping in deploy_file_mappings(&descriptor, 2).unwrap() {
        let bytes = read_map_deployment_file(&source.working_copy_path, &descriptor, 2, &mapping).unwrap();
        fs::write(assets.join(&mapping.target_path), &bytes).unwrap();
        written.insert(mapping.target_path, format!("{:x}", Sha256::digest(&bytes)));
    }
    fs::write(assets.join(MAP_LIST_FILE), &list).unwrap();
    written.insert(MAP_LIST_FILE.into(), format!("{:x}", Sha256::digest(&list)));
    let refreshed = adapters::native_source_report_after_append(&assets, &report, None, &written).unwrap();
    assert!(adapters::native_source_matches_migration_report(&assets, &refreshed).unwrap());
    fs::write(assets.join("areatax1.xml"), b"changed").unwrap();
    assert!(adapters::native_source_report_after_append(&assets, &report, None, &written).is_err());
}

#[test]
fn append_renumbers_into_verified_snapshot_without_reloading_existing_maps() {
    let (root, mut service) = fixture(1);
    let assets = root.path().join("app/src/main/assets");
    let _old = import_source(&mut service, &assets);
    let report_root = temporary_snapshot().unwrap();
    let report = extract_native_source(&assets, report_root.path()).unwrap().report;
    let mut previous = service.imported_packages.remove("source").unwrap();
    let copies = service.working_copy_root.as_ref().unwrap().join("imports");
    let old_copy = prepare_derived_working_copy(&previous.working_copy_path, &copies, "original").unwrap().commit().unwrap();
    previous.working_copy_path = old_copy.clone();
    previous.saved_working_copy_path = old_copy.clone();
    previous.deployed_working_copy_path = old_copy;
    previous.migration_report = Some(report);
    previous.native_source_cache_verified = true;
    service.imported_packages.insert("project".into(), previous);
    let source_root = temporary_snapshot().unwrap();
    let source_assets = source_root.path().join("assets");
    fs::create_dir(&source_assets).unwrap();
    map_files(&source_assets, 1);
    let _source = import_source(&mut service, &source_assets);
    let source = service.imported_packages.get_mut("source").unwrap();
    let new_copy = prepare_derived_working_copy(&source.working_copy_path, &copies, "incoming").unwrap().commit().unwrap();
    source.working_copy_path = new_copy.clone();
    source.saved_working_copy_path = new_copy.clone();
    source.deployed_working_copy_path = new_copy;
    let expected = source.maps[&1].areas.clone();
    let original = fs::read(assets.join("area1.bin")).unwrap();
    let mut command = request(&service, "import", 0);
    command.payload.import_id = Some("source".into());
    command.payload.source_map_ids = vec![1];
    let result = service.manage_project_map(command).unwrap();
    assert!(result.value.reload_error.is_none(), "{:?}", result.value.reload_error);
    assert!(result.value.metadata_update.as_ref().unwrap().artifact.is_some());
    assert!(result.value.reloaded_project.is_none());
    let package = &service.imported_packages["project"];
    assert_eq!(package.maps[&2].areas, expected);
    assert!(package.verified_working_copy_identity.is_some());
    assert_eq!(fs::read(assets.join("area1.bin")).unwrap(), original);
    assert!(assets.join("mapeditor2.zip").is_file());
}

#[test]
fn replacement_recreates_lists_and_preserves_country_resources() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    fs::write(assets.join(CONQUEST_COUNTRY_BINDINGS_FILE), b"<countries/>").unwrap();
    fs::write(assets.join("battlelist.xml"), b"<battlelist></battlelist>").unwrap();
    fs::write(
        assets.join("conquestlist.xml"),
        b"<battlelist></battlelist>",
    )
    .unwrap();
    let plan = service
        .prepare_project_map_replacement(CommandEnvelope {
            api_version: domain::API_VERSION,
            operation_id: "prepare-map-test".into(),
            expected_revision: Some(1),
            payload: PrepareProjectMapReplacementPayload {
                import_id: "source".into(),
                map_ids: vec![1],
                remove_scenarios: true,
                remove_events: true,
                preserve_country_resources: true,
            },
        })
        .unwrap()
        .value;
    assert!(!plan.blocked, "{:?}", plan.reasons);
    let result = service
        .apply_project_map_replacement(CommandEnvelope {
            api_version: domain::API_VERSION,
            operation_id: "apply-map-test".into(),
            expected_revision: Some(1),
            payload: ApplyProjectMapReplacementPayload {
                import_id: "source".into(),
                map_ids: vec![1],
                plan_token: plan.plan_token,
                confirm_cleanup: true,
                remove_scenarios: true,
                remove_events: true,
                preserve_country_resources: true,
            },
        })
        .unwrap();
    assert_eq!(result.value.map_ids, [1]);
    assert!(assets.join("area2.bin").exists());
    assert!(inspect_battle_presentation(&assets).unwrap().initialized);
    let list = inspect_conquest_list_for_map_replacement(&assets)
        .unwrap()
        .project;
    assert!(list.initialized);
    adapters::generate_conquest_list_addition(&assets, &list, 1).unwrap();
    for (file, mode) in [
        ("battle_axis1.xml", domain::CanonicalScenarioMode::Battle),
        ("conquest_1.xml", domain::CanonicalScenarioMode::Conquest),
    ] {
        adapters::generate_scenario_template_v1(&assets, file, mode, 1).unwrap();
    }
    assert_eq!(
        fs::read(assets.join(CONQUEST_COUNTRY_BINDINGS_FILE)).unwrap(),
        b"<countries/>"
    );
    assert_eq!(
        fs::read(assets.join("country.xml")).unwrap(),
        b"country fixture unchanged"
    );
}

#[test]
fn deleting_a_referenced_map_is_blocked() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let generated = adapters::generate_scenario_template_v1(
        &assets,
        "conquest_1.xml",
        domain::CanonicalScenarioMode::Conquest,
        2,
    )
    .unwrap();
    fs::write(assets.join("conquest_1.xml"), &generated.xml.bytes).unwrap();
    let result = service.manage_project_map(request(&service, "delete", 2));
    assert_eq!(result.unwrap_err().code, "MAP_IN_USE");
    assert!(assets.join("area2.bin").exists());
}

#[test]
fn deleting_referenced_map_updates_session_without_reloading_unrelated_resources() {
    let (root, mut service) = fixture(2);
    let project = fs::canonicalize(root.path()).unwrap();
    service.root = Some(project.clone());
    service.working_copy_root = Some(project.join("working"));
    let assets = project.join("app/src/main/assets");
    let cpp = project.join("app/src/main/cpp");
    fs::create_dir_all(cpp.join("code")).unwrap();
    fs::write(cpp.join("CMakeLists.txt"), b"code/GameBattleStartEnd.cpp\n").unwrap();
    fs::write(cpp.join("code/GameBattleStartEnd.cpp"), b"void CGameManager::NewGame(int mode, int map, int series, int level) { GetBattleFileName(mode, map, series, level, name); }").unwrap();
    scenario_with_countries(&assets, "conquest_1.xml", 1);
    scenario_with_countries(&assets, "conquest_2.xml", 2);
    fs::write(assets.join("scenario_events.xml"), br#"<scenarioEvents><scenario file="conquest_1.xml"><event id="keep"><trigger area="0"/><future keep="exact"/></event></scenario><scenario file="conquest_2.xml"><event id="remove"/></scenario></scenarioEvents>"#).unwrap();
    let before = fs::read(assets.join("conquest_1.xml")).unwrap();
    let mut control = TransactionalOperationControl { total: IMPORT_TOTAL_STEPS,
        is_canceled: &|| false, begin_commit: &|| true, on_progress: &mut |_| {} };
    for (id, path, format) in [("project", project.clone(), "native-source"),
        ("scenario", assets.join("conquest_2.xml"), "scenario-xml"),
        ("events", assets.join("scenario_events.xml"), "scenario-events-xml")] {
        service.import_artifact_inner(CommandEnvelope { api_version: domain::API_VERSION,
            operation_id: id.into(), expected_revision: Some(1), payload: ImportArtifactPayload {
                artifact_path: native_path_string(&path), format_hint: Some(format.into()),
            } }, None, &mut control).unwrap();
    }
    let package = service.imported_packages.get_mut("project").unwrap();
    package.verified_working_copy_identity = Some(VerifiedWorkingCopyIdentity {
        path: package.working_copy_path.clone(),
        sha256: assets_fingerprint(&package.working_copy_path).unwrap(),
    });
    let expected = package.maps[&1].clone();
    let retained_events = service.imported_event_documents["events"].document.scenarios[0].clone();
    let mut delete = request(&service, "delete", 2);
    delete.payload.remove_bindings = true;
    let result = service.manage_project_map(delete).unwrap().value;
    assert!(result.reload_error.is_none(), "{:?}", result.reload_error);
    assert!(result.reloaded_project.is_none());
    let update = result.metadata_update.unwrap();
    assert_eq!(update.artifact.unwrap().map_ids, [1]);
    let changes = update.change_set.unwrap();
    assert_eq!(changes.scenario_lifecycle_updates.len(), 1);
    assert_eq!(changes.event_artifact_updates.len(), 1);
    assert_eq!(service.imported_event_documents["events"].document.scenarios, [retained_events]);
    assert!(fs::read_to_string(assets.join("scenario_events.xml")).unwrap().contains("<future keep=\"exact\"/>") );
    assert!(!changes.scenario_lifecycle_updates[0].present);
    assert!(!service.imported_scenarios.contains_key("scenario"));
    assert_eq!(service.imported_packages["project"].maps[&1], expected);
    assert_eq!(fs::read(assets.join("conquest_1.xml")).unwrap(), before);
    assert!(!assets.join("conquest_2.xml").exists());
    assert_eq!(fs::read(assets.join("country.xml")).unwrap(), b"country fixture unchanged");
    let checkpoint = storage::latest_project_session_checkpoint(&project.join("working"), &project).unwrap().unwrap();
    assert!(!checkpoint.resources.iter().any(|resource| resource.resource_id == "scenario"));
}

#[test]
fn preservation_is_explicit_and_backward_compatible() {
    let management: ManageProjectMapPayload = serde_json::from_value(serde_json::json!({
        "rootPath": "F:/game", "action": "import", "mapId": 0, "fingerprint": "current", "confirm": true,
    })).unwrap();
    assert!(!management.remove_country_profiles);
    let payload: PrepareProjectMapReplacementPayload = serde_json::from_value(serde_json::json!({
        "importId":"source", "mapIds":[1], "removeScenarios":true, "removeEvents":true,
    }))
    .unwrap();
    assert!(payload.preserve_country_resources);
    let inventory = MapReplacementInventory {
        map_files: vec!["area1.bin".into(), "area2.bin".into(), "map.ini".into()],
        related_files: vec![
            CONQUEST_COUNTRY_BINDINGS_FILE.into(),
            "battlelist.xml".into(),
        ],
        ..Default::default()
    };
    assert_eq!(inventory.selected_cleanup_files(&BTreeSet::from([1])), ["area1.bin"]);
}

#[test]
fn country_profile_cleanup_requires_an_explicit_map_import_cleanup() {
    let (_root, mut service) = fixture(2);
    for (action, removed, bindings) in [("delete", vec![1], true), ("import", vec![], true), ("import", vec![1], false)] {
        let mut operation = request(&service, action, 1);
        operation.payload.remove_country_profiles = true;
        operation.payload.remove_map_ids = removed;
        operation.payload.remove_bindings = bindings;
        assert_eq!(service.manage_project_map(operation).unwrap_err().code, "INVALID_MAP_MANAGEMENT_ACTION");
    }
}

#[test]
fn country_static_cleanup_preserves_other_scenarios_and_shared_artwork() {
    let (root, service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let project = domain::CanonicalCountryProfileProject {
        initialized: true,
        profiles: ["aa", "bb", "unused"].into_iter().map(|id| domain::CanonicalCountryProfile {
            display_name: format!("Name {id}"), country: domain::CanonicalScenarioCountry::default_for(id),
        }).collect(),
        ..Default::default()
    };
    write_atomic(&assets.join(adapters::COUNTRY_PROFILES_FILE), &adapters::generate_country_profiles(&project).unwrap().bytes).unwrap();
    let original_profiles = fs::read(assets.join(adapters::COUNTRY_PROFILES_FILE)).unwrap();
    let names = br#"<country_display_names version="1"><country id="aa" name="A"/><country id="bb" name="B"/><country id="unused" name="Unused"/><extension custom="retained"/></country_display_names>"#;
    fs::write(assets.join(adapters::COUNTRY_DISPLAY_NAMES_FILE), names).unwrap();
    for (file, map, ids) in [("battle_axis1.xml", 1, vec!["aa", "bb"]), ("battle_axis2.xml", 2, vec!["bb"])] {
        let countries = ids.into_iter().map(|id| format!(r#"<country id="{id}" name="{id}"/>"#)).collect::<String>();
        fs::write(assets.join(file), format!(r#"<battle map="{map}"><list name="country">{countries}</list><list name="area"/></battle>"#)).unwrap();
    }
    let staged = temporary_snapshot().unwrap();
    fs::write(staged.path().join(adapters::COUNTRY_DISPLAY_NAMES_FILE), names).unwrap();
    let removed = BTreeSet::from(["battle_axis1.xml".into()]);
    let result = service.stage_map_country_cleanup(root.path(), &assets, staged.path(), &removed, false).unwrap();
    assert_eq!(result.removed_ids, BTreeSet::from(["aa".into()]));
    let after = adapters::inspect_country_profiles(staged.path()).unwrap();
    assert_eq!(after.profiles.iter().map(|entry| entry.country.id.as_str()).collect::<Vec<_>>(), ["bb", "unused"]);
    let after_names = fs::read_to_string(staged.path().join(adapters::COUNTRY_DISPLAY_NAMES_FILE)).unwrap();
    assert!(after_names.contains(r#"<country id="bb" name="B"/>"#));
    assert!(after_names.contains(r#"<extension custom="retained"/>"#));
    assert_eq!(fs::read(assets.join(adapters::COUNTRY_PROFILES_FILE)).unwrap(), original_profiles);
    assert_eq!(fs::read(assets.join("flag.png")).unwrap(), b"flag fixture unchanged");

    let all_staged = temporary_snapshot().unwrap();
    fs::write(all_staged.path().join(adapters::COUNTRY_DISPLAY_NAMES_FILE), names).unwrap();
    let removed = BTreeSet::from(["battle_axis1.xml".into(), "battle_axis2.xml".into()]);
    let all = service.stage_map_country_cleanup(root.path(), &assets, all_staged.path(), &removed, true).unwrap();
    assert_eq!(all.removed_ids, BTreeSet::from(["aa".into(), "bb".into(), "unused".into()]));
    assert!(adapters::inspect_country_profiles(all_staged.path()).unwrap().profiles.is_empty());
}

#[test]
fn country_static_cleanup_supports_legacy_projects_without_profiles() {
    let (root, service) = fixture(1);
    let assets = root.path().join("app/src/main/assets");
    let staged = temporary_snapshot().unwrap();
    let result = service.stage_map_country_cleanup(root.path(), &assets, staged.path(), &BTreeSet::new(), true).unwrap();
    assert_eq!(result.written, 0);
    assert!(!staged.path().join(adapters::COUNTRY_PROFILES_FILE).exists());
    assert_eq!(fs::read(assets.join("country.xml")).unwrap(), b"country fixture unchanged");
}

#[test]
fn legacy_map_pages_are_owned_by_their_map_only() {
    assert_eq!(managed_map_file_id("m2_zone4_12.png"), Some(2));
    assert_eq!(managed_map_file_id("m2_zone4_255.pvr.ccz"), Some(2));
    assert_eq!(managed_map_file_id("map2_1.pvr.ccz"), Some(2));
    assert_eq!(managed_map_file_id("m2_zone4_256.png"), None);
    assert_eq!(managed_map_file_id("country2.png"), None);
}

fn scenario_with_countries(assets: &Path, file: &str, map_id: u32) {
    let generated = adapters::generate_scenario_template_v1(
        assets, file, domain::CanonicalScenarioMode::Conquest, map_id,
    ).unwrap();
    for state in generated.runtime_files {
        fs::write(assets.join(state.relative_path), state.bytes).unwrap();
    }
    let bin = file.replace(".xml", ".bin");
    fs::write(assets.join(file), format!(r#"<battle map="{map_id}" areasenable="{bin}" taxMode="independent" maintenanceMoneyRate="17">
<list name="country"><country id="aa" name="aa" money="700" industry="90" alliance="A"/></list>
<list name="area"><area id="0" country="aa"><army type="infantry" level="1"/></area></list>
<list name="tax"><area id="0" tax="15" industry="8"/></list>
<list name="diplomacy" enabled="1" allowAlliedAttack="0"/>
</battle>"#)).unwrap();
}

#[test]
fn map_reset_preserves_countries_diplomacy_other_scenarios_and_shared_assets() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    scenario_with_countries(&assets, "conquest_1.xml", 1);
    scenario_with_countries(&assets, "conquest_2.xml", 2);
    let before = inspect_scenario_xml(&assets.join("conquest_1.xml")).unwrap().scenario;
    let protected = ["conquest_2.xml", "conquest_2.bin", "area2.bin", "country.xml", "flag.png"]
        .map(|name| (name, fs::read(assets.join(name)).unwrap()));
    let inventory = collect_map_replacement_inventory(&assets).unwrap();
    let mut map = service.imported_packages["source"].contract.native_map(1).unwrap().clone();
    map.area_count = 3;
    let prepared = prepare_map_related_replacement(&assets, &inventory, &[map], true, true).unwrap();
    assert_eq!(prepared.conflicts.scenario_count, 0, "{:?}", prepared.conflicts.samples);
    let after = adapters::parse_scenario_xml(&prepared.files["conquest_1.xml"], "conquest_1.xml").unwrap();
    assert_eq!(after.countries, before.countries);
    assert_eq!(after.diplomacy, before.diplomacy);
    assert_eq!(after.maintenance, before.maintenance);
    assert_eq!(after.tax_rules.mode, before.tax_rules.mode);
    assert!(after.areas.is_empty());
    assert!(after.tax_rules.overrides.is_empty());
    assert_eq!(prepared.files["conquest_1.bin"], [3, 0, 0, 0, 0, 0, 0]);
    assert_eq!(prepared.files.len(), 2);
    for (name, bytes) in protected { assert_eq!(fs::read(assets.join(name)).unwrap(), bytes); }
}

#[test]
fn shared_area_enable_file_is_detached_without_overwriting_its_other_owner() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    scenario_with_countries(&assets, "conquest_1.xml", 1);
    scenario_with_countries(&assets, "conquest_2.xml", 2);
    let second = fs::read_to_string(assets.join("conquest_2.xml")).unwrap();
    fs::write(assets.join("conquest_2.xml"), second.replace("conquest_2.bin", "conquest_1.bin")).unwrap();
    let inventory = collect_map_replacement_inventory(&assets).unwrap();
    let map = service.imported_packages["source"].contract.native_map(1).unwrap().clone();
    let result = prepare_map_related_replacement(&assets, &inventory, &[map], true, true).unwrap();
    assert_eq!(result.conflicts.scenario_count, 0);
    assert!(!result.files.contains_key("conquest_1.bin"));
    assert!(result.files.contains_key("conquest_1-map-reset.bin"));
    let after = adapters::parse_scenario_xml(&result.files["conquest_1.xml"], "conquest_1.xml").unwrap();
    assert_eq!(after.areas_enable.as_deref(), Some("conquest_1-map-reset.bin"));
}

#[test]
fn map_events_are_disabled_in_place_without_losing_event_content_or_assets() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    scenario_with_countries(&assets, "conquest_1.xml", 1);
    scenario_with_countries(&assets, "conquest_2.xml", 2);
    let source = r#"<scenarioEvents>
<scenario file="conquest_1.xml">
<event id="old" enabled="false"><trigger area="0"/><future keep="exact"/></event>
<event id="reactivate"><actions><action type="enableEvent" eventId="old"/></actions></event>
<event id="income"><actions><action type="money" country="aa" amount="10"/></actions></event>
</scenario>
<scenario file="conquest_2.xml"><event id="other"><trigger area="1"/></event></scenario>
</scenarioEvents>"#;
    fs::write(assets.join("scenario_events.xml"), source).unwrap();
    fs::create_dir_all(assets.join("event_images")).unwrap();
    let image_path = assets.join("event_images/orphan.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([40, 80, 120, 255])).save(&image_path).unwrap();
    let original_image = fs::read(&image_path).unwrap();
    let inventory = collect_map_replacement_inventory(&assets).unwrap();
    let map = service.imported_packages["source"].contract.native_map(1).unwrap().clone();
    let result = prepare_map_related_replacement(&assets, &inventory, &[map], true, true).unwrap();
    assert_eq!(result.conflicts.event_count, 0, "{:?}", result.conflicts.samples);
    let actual = String::from_utf8(result.files["scenario_events.xml"].clone()).unwrap();
    assert_eq!(actual, source.replace("<event id=\"reactivate\">", "<event id=\"reactivate\" enabled=\"0\">"));
    assert_eq!(fs::read(&image_path).unwrap(), original_image);
    assert!(inventory.selected_cleanup_files(&BTreeSet::from([1])).iter().all(|path| managed_map_file_id(path) == Some(1)));
}

#[test]
fn map_list_updates_preserve_unselected_entries_and_existing_grid_metadata() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    let original = "<maps>\n<!-- keep -->\n<map id='1' name='first' gridSize='8'/>\n<map id='2' name='second' grid='8'/>\n</maps>";
    fs::write(assets.join("maplist.xml"), original).unwrap();
    let mut maps = service.imported_packages["source"].contract.native_contract().unwrap().maps().to_vec();
    maps[0].name = "Renamed".into();
    let bytes = adapters::encode_native_map_list_update(&assets, &maps, &BTreeSet::from([1])).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("<map id='2' name='second' grid='8'/>"));
    assert!(text.contains("<!-- keep -->"));
    assert!(text.contains("gridSize=\"8\""));
    assert!(text.contains("name=\"Renamed\""));
    assert_eq!(fs::read_to_string(assets.join("maplist.xml")).unwrap(), original);
}

#[test]
fn replacement_rejects_country_deletion_and_unselected_pending_map_edits() {
    let (root, mut service) = fixture(2);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    let plan = service.build_project_map_replacement("source", &[1], true, true, false).unwrap();
    assert!(plan.plan.blocked);
    derive_source_file_edits(&mut service, &[2]);
    let plan = service.build_project_map_replacement("source", &[1], false, false, true).unwrap();
    assert!(plan.plan.blocked);
    assert!(assets.join("area2.bin").exists());
}

#[test]
fn replacement_accepts_unselected_maps_without_actual_pending_changes() {
    let (root, mut service) = fixture(2);
    let _source = import_source(&mut service, &root.path().join("app/src/main/assets"));
    derive_source_file_edits(&mut service, &[1]);
    let plan = service.build_project_map_replacement("source", &[1], false, false, true).unwrap();
    assert!(!plan.plan.blocked, "{:?}", plan.plan.reasons);
}

#[test]
fn legacy_map_reset_keeps_country_data_and_comments_out_only_map_commands() {
    let (root, mut service) = fixture(1);
    let assets = root.path().join("app/src/main/assets");
    let _source = import_source(&mut service, &assets);
    fs::write(assets.join("conquest.xml"), r#"<battle name="legacy" map="1"><country name="aa" ai="1" money="900"><area id="0" army="infantry"/></country></battle>"#).unwrap();
    let before = inspect_legacy_map_scenario_xml(&assets.join("conquest.xml")).unwrap();
    let files = adapters::encode_legacy_scenario_map_reset(&assets, &before, 3, "conquest-map-reset.bin").unwrap();
    let xml = String::from_utf8(files[0].bytes.clone()).unwrap();
    assert!(xml.contains(r#"<country name="aa" ai="1" money="900">"#));
    assert!(xml.contains(r#"<!-- map-detached: <area id="0" army="infantry"/> -->"#));
    assert_eq!(files[1].bytes, [3, 0, 0, 0, 0, 0, 0]);
    let script = r#"<script><cmd name="show text" id="intro"/><cmd name="sel area" id="0"/><cmd name="wait"/></script>"#;
    fs::write(assets.join("tutorails_script1.xml"), script).unwrap();
    let result = adapters::encode_detached_tutorial_commands(&assets, "tutorails_script1.xml").unwrap();
    assert_eq!(String::from_utf8(result.bytes).unwrap(), script.replace(
        r#"<cmd name="sel area" id="0"/>"#,
        r#"<!-- map-detached: <cmd name="sel area" id="0"/> -->"#,
    ));
}

#[test]
#[ignore = "Set NATIVE_SOURCE_COMPAT_TARGET to a real runtime; no project files are modified"]
fn empty_lists_allow_creation_on_the_existing_runtime() {
    let root = PathBuf::from(std::env::var_os("NATIVE_SOURCE_COMPAT_TARGET").unwrap());
    let lists = tempfile::tempdir().unwrap();
    for name in ["battlelist.xml", "conquestlist.xml"] {
        fs::write(lists.path().join(name), b"<battlelist>\n</battlelist>\n").unwrap();
    }
    let battle = inspect_battle_presentation(lists.path()).unwrap();
    let conquest = inspect_conquest_list_for_map_replacement(lists.path())
        .unwrap()
        .project;
    let report =
        adapters::inspect_scenario_runtime_identity(&root, &[], &conquest, &battle).unwrap();
    assert!(report.lifecycle_ready, "{:?}", report.blockers);
    let capabilities = project_scenario_lifecycle_capabilities(Some(&report), None);
    assert!(capabilities
        .iter()
        .all(|capability| capability.status == CapabilityStatus::Supported));
}
