use super::*;

fn fixture(root: &Path) -> BTreeMap<String, ImportedScenario> {
    fs::create_dir_all(root).unwrap();
    fs::write(root.join("battle_allies1.xml"), br#"<battle map="1" areasenable="battle_allies1.bin"><list name="country"/><list name="area"/></battle>"#).unwrap();
    let mut map = 3_i32.to_le_bytes().to_vec();
    map.resize(4 + 3 * 44, 0);
    fs::write(root.join("area1.bin"), map).unwrap();
    
    fs::write(root.join("battle_allies1.bin"), [5, 0, 0, 0, 0, 2, 255, 9, 8]).unwrap();
    let inspection = inspect_scenario_xml(&root.join("battle_allies1.xml")).unwrap();
    BTreeMap::from([("scenario".into(), ImportedScenario {
        source_path: root.join("battle_allies1.xml"),
        working_copy_path: root.into(), saved_working_copy_path: root.into(), deployed_working_copy_path: root.into(),
        source_baseline_sha256: None,
        contract: inspection.contract, scenario: inspection.scenario,
        world_wrap_eligibility: inspection.world_wrap_eligibility, area_enable_state: inspection.area_enable_state,
    })])
}

#[test]
fn sparse_scenario_readback_preserves_legacy_tables_without_copying_textures() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let staged = temp.path().join("staged");
    let imports = fixture(&source);
    fs::create_dir(&staged).unwrap();
    fs::create_dir(source.join("textures")).unwrap();
    fs::write(source.join("textures/unrelated.webp"), b"untouched").unwrap();
    fs::copy(source.join("battle_allies1.xml"), staged.join("battle_allies1.xml")).unwrap();
    with_staged_scenario_assets(&source, &staged, DeployTargetScope::App,
        &["src/main/assets/battle_allies1.xml".into()], &[], &imports, &["scenario".into()], |root| {
            assert!(!root.join("textures").exists());
            assert_eq!(fs::read(root.join("battle_allies1.bin")).unwrap(), [5, 0, 0, 0, 0, 2, 255, 9, 8]);
            let actual = inspect_scenario_xml(&root.join("battle_allies1.xml"))?;
            assert_eq!(actual.scenario, imports["scenario"].scenario);
            assert_eq!(actual.area_enable_state, imports["scenario"].area_enable_state);
            Ok(())
        }).unwrap();
    assert_eq!(fs::read(source.join("textures/unrelated.webp")).unwrap(), b"untouched");
}

#[test]
fn sparse_scenario_readback_rejects_corrupt_staged_dependency() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let staged = temp.path().join("staged");
    let imports = fixture(&source);
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("battle_allies1.bin"), [3, 0, 0, 0, 1]).unwrap();
    let result = with_staged_scenario_assets(&source, &staged, DeployTargetScope::App,
        &["src/main/assets/battle_allies1.bin".into()], &[], &imports, &["scenario".into()], |root| {
            inspect_scenario_xml(&root.join("battle_allies1.xml")).map(drop)
        });
    assert!(result.is_err());
    assert_eq!(fs::read(source.join("battle_allies1.bin")).unwrap(), [5, 0, 0, 0, 0, 2, 255, 9, 8]);
}

#[test]
fn sparse_scenario_readback_does_not_resurrect_removed_dependency() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let staged = temp.path().join("staged");
    let imports = fixture(&source);
    fs::create_dir(&staged).unwrap();
    with_staged_scenario_assets(&source, &staged, DeployTargetScope::App, &[],
        &["src/main/assets/battle_allies1.bin".into()], &imports, &["scenario".into()], |root| {
            assert!(!root.join("battle_allies1.bin").exists());
            assert!(inspect_scenario_xml(&root.join("battle_allies1.xml"))?.area_enable_state.is_none());
            Ok(())
        }).unwrap();
    assert!(source.join("battle_allies1.bin").is_file());
}
