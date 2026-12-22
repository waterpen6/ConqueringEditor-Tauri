use super::*;

fn write(root: &Path, name: &str, bytes: &[u8]) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn write_map(root: &Path, map: &CanonicalMap) {
    let state = adapters::encode_native_area_map_state(map).unwrap();
    write(root, &state.areas_relative_path, &state.areas_json);
    write(root, &state.tax_relative_path, &state.tax_xml);
    write(root, &state.area_binary_relative_path, &state.area_binary);
}

#[test]
#[ignore = "Set MAP_ROUNDTRIP_ARTIFACTS and MAP_EDITOR_ROOT; uses disposable project data and the real Electron codec"]
fn map_editor_visual_editor_roundtrip_preserves_changes() {
    verify_roundtrip("return");
    verify_roundtrip("resize");
    verify_roundtrip("authored");
}

#[test]
#[ignore = "Set MAP_ROUNDTRIP_ARTIFACTS; validates the desktop editor's real transactional game save"]
fn map_editor_game_sidecar_is_readable_by_visual_editor() {
    let artifacts = PathBuf::from(std::env::var_os("MAP_ROUNDTRIP_ARTIFACTS").unwrap());
    let project = PathBuf::from(fs::read_to_string(artifacts.join("deployed-authored.zip.project.txt")).unwrap());
    let temp = tempfile::tempdir().unwrap();
    let restored = adapters::extract_native_source(&project, temp.path()).unwrap();
    let maps = load_verified_project_artifact_working_copy(temp.path(), &ProjectArtifactContract::Native(restored.contract.clone())).unwrap();
    assert_eq!(maps[0].areas[&3].entry_costs.get(&0), Some(&7));
    assert!(restored.contract.maps()[0].files.editor_assets.contains(&"maps/1/editor-project.wc2map".into()));
    let original = tempfile::tempdir().unwrap();
    adapters::extract_native_package_archive_any(&artifacts.join("authored.zip"), original.path()).unwrap();
    assert_eq!(fs::read(temp.path().join("maps/1/editor-project.wc2map")).unwrap(),
        fs::read(original.path().join("maps/1/editor-project.wc2map")).unwrap());
    println!("desktop game save -> visual editor: original authoring archive preserved byte for byte");
}

fn verify_roundtrip(mode: &str) {
    let artifacts = PathBuf::from(std::env::var_os("MAP_ROUNDTRIP_ARTIFACTS").unwrap());
    let editor = PathBuf::from(std::env::var_os("MAP_EDITOR_ROOT").unwrap());
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    let source = root.join("visual-working-copy");
    fs::create_dir(&source).unwrap();
    let package = adapters::extract_native_package_archive_any(&artifacts.join(if mode == "authored" { "authored.zip" } else { "initial.zip" }), &source).unwrap();
    let contract = ProjectArtifactContract::Native(package.contract.clone());
    let mut old = load_verified_project_artifact_working_copy(&source, &contract).unwrap().remove(0);
    assert_eq!(old.area_count(), 4);
    assert_eq!(old.areas[&3].entry_costs.get(&0), Some(&7));
    old.areas.get_mut(&0).unwrap().tax = 70;
    old.areas.get_mut(&1).unwrap().industry = 42;
    write_map(&source, &old);
    if mode != "authored" {
        let texture = source.join("m1_zone1_1.webp");
        let mut pixels = image::load_from_memory(&fs::read(&texture).unwrap()).unwrap().to_rgba8();
        for pixel in pixels.pixels_mut().filter(|pixel| pixel[3] > 0).take(64) {
            pixel[0] = 213; pixel[1] = 91; pixel[2] = 37;
        }
        pixels.save_with_format(&texture, image::ImageFormat::WebP).unwrap();
    }
    load_verified_project_artifact_working_copy(&source, &contract).unwrap();
    let exported = root.join("visual-export.zip");
    adapters::write_native_package_map_selection_archive(&source, &package.contract, &BTreeSet::from([1]), &exported).unwrap();
    fs::copy(&exported, artifacts.join("visual-export.zip")).unwrap();

    let returned = root.join("returned.zip");
    let mut command = std::process::Command::new(editor.join("node_modules/electron/dist/electron.exe"));
    command.current_dir(&editor).args(["scripts/verify-editor-roundtrip.cjs", if mode == "authored" { "authored-return" } else { mode }])
        .arg(&returned).arg(&exported).env_remove("ELECTRON_RUN_AS_NODE");
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command.output().unwrap();
    fs::write(artifacts.join(format!("map-{mode}-test.log")), [&output.stdout[..], &output.stderr[..]].concat()).unwrap();
    assert!(output.status.success(), "map editor return failed: {}", String::from_utf8_lossy(&output.stderr));
    fs::copy(&returned, artifacts.join(format!("{mode}.zip"))).unwrap();

    let incoming = root.join("incoming");
    fs::create_dir(&incoming).unwrap();
    let returned_package = adapters::extract_native_package_archive_any(&returned, &incoming).unwrap();
    let mut maps = load_verified_project_artifact_working_copy(&incoming, &ProjectArtifactContract::Native(returned_package.contract.clone())).unwrap();
    assert_eq!(maps[0].areas[&0].tax, 91);
    assert_eq!(maps[0].areas[&1].industry, 42);
    assert_eq!(maps[0].adjacency, old.adjacency);
    assert_eq!(maps[0].one_way_edges, old.one_way_edges);
    assert_eq!(maps[0].blocked_edges, old.blocked_edges);
    assert_eq!(maps[0].areas[&3].entry_costs, old.areas[&3].entry_costs);
    assert_eq!(maps[0].width, if mode == "resize" { 1024 } else { 512 });
    assert_eq!(maps[0].height, if mode == "resize" { 512 } else { 256 });

    
    old.areas.get_mut(&1).unwrap().tax = 88;
    write_map(&source, &old);
    let game = root.join("game");
    let assets = game.join("app/src/main/assets");
    fs::create_dir_all(&assets).unwrap();
    for file in package.contract.maps()[0].files.native.iter().chain(&package.contract.maps()[0].files.runtime) {
        write(&assets, file, &fs::read(source.join(file)).unwrap());
    }
    let sidecar = adapters::encode_editor_map_sidecar(&source, &package.contract.maps()[0], 1).unwrap();
    write(&assets, "mapeditor1.zip", &sidecar);
    write(&assets, "map.ini", b"1\n");
    write(&assets, "user-image.bin", b"preserved custom artwork");
    write(&assets, "conquest_1.xml", br#"<battle map="1" areasenable="enabled.bin" worldWrap="0" taxMode="independent" maintenanceMoneyRate="17"><list name="country"><country id="aa" name="aa" money="700" industry="90" alliance="A"/></list><list name="area"><area id="0" country="aa"><army type="infantry" level="1"/></area></list><list name="tax"><area id="0" tax="15" industry="8"/></list><list name="diplomacy" enabled="1" allowAlliedAttack="0"/></battle>"#);
    let mut mask = 4i32.to_le_bytes().to_vec(); mask.extend_from_slice(&[1, 0, 1, 0]);
    write(&assets, "enabled.bin", &mask);
    let scenario_before = fs::read(assets.join("conquest_1.xml")).unwrap();
    let inspected = adapters::inspect_scenario_xml(&assets.join("conquest_1.xml")).unwrap();
    let mut scenario_expected = inspected.scenario.clone();
    assert!(inspected.world_wrap_eligibility.eligible);
    assert_eq!(inspected.world_wrap_eligibility.enabled_area_count, Some(2));
    let enabled = adapters::encode_scenario_world_wrap_state(&assets, &inspected.contract, true, false).unwrap();
    write(&assets, &enabled.relative_path, &enabled.bytes);
    let enabled_inspection = adapters::inspect_scenario_xml(&assets.join("conquest_1.xml")).unwrap();
    assert!(enabled_inspection.scenario.world_wrap);
    assert_eq!(fs::read(assets.join("enabled.bin")).unwrap(), mask);
    let disabled = adapters::encode_scenario_world_wrap_state(&assets, &enabled_inspection.contract, false, false).unwrap();
    write(&assets, &disabled.relative_path, &disabled.bytes);
    assert_eq!(fs::read(assets.join("conquest_1.xml")).unwrap(), scenario_before);
    let mut service = WorkspaceService::new(root.join("workspace"));
    service.root = Some(game.clone());
    service.summary = Some(ProjectSummary {
        revision: 1, name: "Roundtrip".into(), root_path: native_path_string(&game), game_project_version: None,
        mode: domain::ProjectMode::Conquest, active_scenario: "conquest_1".into(), active_map_id: 1,
        map_count: 1, area_count: 4, country_count: 0, army_count: 0, dirty: false,
        dirty_import_ids: vec![], pending_deployment_import_ids: vec![], can_undo: false, can_redo: false,
    });
    let inventory = collect_map_replacement_inventory(&assets).unwrap();
    let related = migration_apply::prepare_auto_migration(&service, &assets, &inventory,
        returned_package.contract.maps(), &mut maps, &incoming, false).unwrap();
    assert_eq!(related.conflicts.scenario_count, 0, "{:?}", related.conflicts.samples);
    assert_eq!(related.conflicts.event_count, 0, "{:?}", related.conflicts.samples);
    assert_eq!(maps[0].areas[&0].tax, 91);
    assert_eq!(maps[0].areas[&1].tax, 88);
    assert_eq!(maps[0].areas[&1].industry, 42);
    assert!(!related.files.contains_key("user-image.bin"));
    assert_eq!(fs::read(assets.join("conquest_1.xml")).unwrap(), scenario_before);
    assert_eq!(fs::read(assets.join("enabled.bin")).unwrap(), mask);
    for file in package.contract.maps()[0].files.native.iter().chain(&package.contract.maps()[0].files.runtime).filter(|_| mode != "resize") {
        if file.ends_with(".png") || file.ends_with(".webp") || file.ends_with(".raw") {
            assert_eq!(fs::read(source.join(file)).unwrap(), fs::read(incoming.join(file)).unwrap(), "artwork or hit grid changed: {file}");
        }
    }
    let migrated_assets = root.join("migrated-related");
    write(&migrated_assets, "conquest_1.xml", &scenario_before);
    write(&migrated_assets, "enabled.bin", &mask);
    for (name, bytes) in &related.files { write(&migrated_assets, name, bytes); }
    let after = adapters::inspect_scenario_xml(&migrated_assets.join("conquest_1.xml")).unwrap();
    if mode == "resize" {
        
        scenario_expected.stable_army_ids = true;
        for army in scenario_expected.areas.values_mut().flat_map(|area| &mut area.armies) {
            army.source_attributes.insert("editorInstanceId".into(), army.instance_id.clone());
            army.source_attributes.insert("cards".into(), "0".into());
        }
    }
    assert_eq!(after.scenario, scenario_expected, "scenario armies, countries, economy, diplomacy or rules changed");
    assert_eq!(fs::read(migrated_assets.join("enabled.bin")).unwrap(), mask);

    
    old.areas.get_mut(&1).unwrap().tax = 99;
    write_map(&source, &old);
    service.imported_packages.insert("saved-map".into(), ImportedPackage {
        source_path: assets.clone(), source_artifact_sha256: None, working_copy_path: source.clone(),
        verified_working_copy_identity: None, saved_working_copy_path: source.clone(),
        deployed_working_copy_path: root.join("previous-deployment"), native_source_cache_verified: false,
        contract: contract.clone(), maps: BTreeMap::from([(1, old.clone())]), viewport_indexes: BTreeMap::new(), migration_report: None,
    });
    let mut saved_maps = load_verified_project_artifact_working_copy(&incoming, &ProjectArtifactContract::Native(returned_package.contract.clone())).unwrap();
    let saved_result = migration_apply::prepare_auto_migration(&service, &assets, &inventory,
        returned_package.contract.maps(), &mut saved_maps, &incoming, false).unwrap();
    assert_eq!(saved_result.conflicts.scenario_count, 0, "{:?}", saved_result.conflicts.samples);
    assert_eq!(saved_maps[0].areas[&1].tax, 99);
    
    let mut conflicting_old = old.clone();
    conflicting_old.areas.get_mut(&0).unwrap().tax = 120;
    let mut conflicting_new = maps[0].clone();
    let trace = adapters::read_map_roundtrip(&incoming, &conflicting_new).unwrap().unwrap();
    let plan = adapters::plan_map_area_migration(&conflicting_old, &conflicting_new, Some(&trace)).unwrap();
    let error = migration_economy::migrate_map_economy(&conflicting_old, &mut conflicting_new, &plan, Some(&trace), &mut plan.report.clone()).unwrap_err();
    assert_eq!(error.code, "MAP_MIGRATION_CONFLICT");
    println!("real codec {mode} passed: artwork, topology, movement costs, economy, saved drafts, concurrent changes and scenario files");
}
