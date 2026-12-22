use super::*;

#[test]
fn production_levels_preserve_old_runtime_and_require_extended_loader_only_when_used() {
    let root = tempfile::tempdir().unwrap();
    let assets = root.path().join("app/src/main/assets");
    let code = root.path().join("app/src/main/cpp/code/basicElements");
    fs::create_dir_all(&assets).unwrap();
    fs::create_dir_all(&code).unwrap();
    fs::write(assets.join("armydef.xml"), r#"<armies><country name="others"><army type="infantry" strength="60" movement="2" minatk="1" maxatk="6" productionrule="both" productioncitylevel="4" productionindustrylevel="3"/></country></armies>"#).unwrap();
    let mut catalog = adapters::inspect_army_definitions(&assets).unwrap();
    fs::write(code.join("ArmyDefs.cpp"), r#""productionrule" "productioncitylevel" "productionindustrylevel""#).unwrap();
    fs::write(code.join("GameUseCard.cpp"), "productionArmy->productionRule productionArmy->productionCityLevel productionArmy->productionIndustryLevel").unwrap();
    ensure_army_production_runtime(root.path(), &catalog).unwrap();
    catalog.groups[0].definitions[0].attributes.insert("productioncitylevel".into(), "10".into());
    assert_eq!(ensure_army_production_runtime(root.path(), &catalog).unwrap_err().code, "ARMY_PRODUCTION_RUNTIME_UNSUPPORTED");
    catalog.groups[0].definitions[0].attributes.insert("productionrule".into(), "any".into());
    ensure_army_production_runtime(root.path(), &catalog).unwrap();
    catalog.groups[0].definitions[0].attributes.insert("productionrule".into(), "both".into());
    catalog.groups[0].definitions[0].attributes.insert("productionindustrylevel".into(), "10".into());
    fs::write(code.join("ArmyDefs.cpp"), r#""productionrule" QueryArmyAbilityInt(element, "productioncitylevel", 1, 1, 10); QueryArmyAbilityInt(element, "productionindustrylevel", 1, 1, 10);"#).unwrap();
    ensure_army_production_runtime(root.path(), &catalog).unwrap();
}

#[test]
fn map_resource_metadata_detects_edits_and_rejects_wrong_entry_types() {
    let root = tempfile::tempdir().unwrap();
    let assets = root.path().join("app/src/main/assets");
    fs::create_dir_all(&assets).unwrap();
    fs::write(assets.join("area1.bin"), b"first").unwrap();
    fs::write(assets.join("unrelated.dat"), b"not a map resource").unwrap();
    let first = inspect_project_map_resource_state(root.path()).unwrap();
    assert!(first.issue.is_none());
    fs::write(assets.join("unrelated.dat"), b"unrelated edit").unwrap();
    assert_eq!(inspect_project_map_resource_state(root.path()).unwrap().fingerprint, first.fingerprint);
    fs::write(assets.join("area1.bin"), b"changed map bytes").unwrap();
    let changed = inspect_project_map_resource_state(root.path()).unwrap();
    assert_ne!(changed.fingerprint, first.fingerprint);
    fs::create_dir(assets.join("map1_1.webp")).unwrap();
    assert!(inspect_project_map_resource_state(root.path()).unwrap().issue.is_some());
}

#[test]
fn scaled_visuals_require_loader_and_all_render_paths() {
    let root = tempfile::tempdir().unwrap();
    assert!(!project_supports_scaled_area_visuals(root.path()).unwrap());
    let code = root.path().join("app/src/main/cpp/code");
    fs::create_dir_all(code.join("guiInteraction")).unwrap();
    fs::write(
        code.join("MapExtension.cpp"),
        r#"
        image->Attribute("scale");
        StreamedAreaScaleById[areaId] = renderScale;
        float AreaImageRenderScale(int areaId) { return StreamedAreaScaleById[areaId]; }
    "#,
    )
    .unwrap();
    assert!(!project_supports_scaled_area_visuals(root.path()).unwrap());
    fs::write(
        code.join("guiInteraction/CScene.cpp"),
        r#"
        RenderEx(AreaImageRenderScale(SelectedAreaID));
        RenderEx(AreaImageRenderScale(i));
        RenderEx(AreaImageRenderScale(RenderArea->id));
    "#,
    )
    .unwrap();
    assert!(!project_supports_scaled_area_visuals(root.path()).unwrap());
    fs::write(
        code.join("FogOfWar.cpp"),
        "zoneScale * AreaImageRenderScale(areaId)",
    )
    .unwrap();
    assert!(project_supports_scaled_area_visuals(root.path()).unwrap());
    fs::write(code.join("guiInteraction/CScene.cpp"), "RenderEx(1.0f)").unwrap();
    assert!(!project_supports_scaled_area_visuals(root.path()).unwrap());
}

#[test]
#[ignore = "Set NATIVE_SOURCE_COMPAT_TARGET to check an external runtime without modifying it"]
fn external_runtime_supports_scaled_area_visuals() {
    let root = PathBuf::from(std::env::var_os("NATIVE_SOURCE_COMPAT_TARGET").unwrap());
    assert!(project_supports_scaled_area_visuals(&root).unwrap());
    if let Some(source) = std::env::var_os("NATIVE_SOURCE_COMPAT_WORKING_COPY") {
        let source = PathBuf::from(source);
        let (contract, _) =
            adapters::inspect_project_artifact_working_copy(&source, "native-v4").unwrap();
        for map in contract.native_contract().unwrap().maps() {
            assert_eq!(
                map_visual_scale_deployment_blocker(&root, &source, map).unwrap(),
                None
            );
        }
    }
}
