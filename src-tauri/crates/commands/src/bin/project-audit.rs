use std::{fs, path::PathBuf, time::Instant};
use commands::WorkspaceService;
use domain::{CommandEnvelope, ImportArtifactPayload, MapVisualAssetPayload, MapVisualManifestPayload, OpenProjectPayload, API_VERSION};
use serde_json::{json, Value};

fn request<T>(id: &str, revision: Option<u64>, payload: T) -> CommandEnvelope<T> {
    CommandEnvelope { api_version: API_VERSION, operation_id: id.into(), expected_revision: revision, payload }
}

fn open(project: &PathBuf, output: &PathBuf) -> Result<Value, domain::CommandError> {
    let start = Instant::now();
    let mut service = WorkspaceService::new(output.join("working-copies"));
    let mut progress = |update: commands::WorkspaceOperationProgressUpdate| {
        eprintln!("{} ms [{}] {}", start.elapsed().as_millis(), update.phase, update.message);
    };
    let opened = service.open_project_with_control(request("audit-open", None, OpenProjectPayload {
        root_path: project.to_string_lossy().into_owned(), fresh: true,
    }), &|| false, &|| true, &mut progress)?;
    let open_ms = start.elapsed().as_millis();
    let maps = if let Some(maps) = opened.cached_artifacts.iter().find(|item| !item.maps.is_empty()) {
        maps.clone()
    } else {
        service.import_artifact_with_control(request("audit-maps", Some(service.project_summary()?.revision), ImportArtifactPayload {
            artifact_path: project.join("app/src/main/assets").to_string_lossy().into_owned(),
            format_hint: Some("native-source".into()),
        }), &|| false, &|| true, &mut progress)?.value
    };
    let mut map_results = Vec::new();
    for map in &maps.maps {
        let before = Instant::now();
        let manifest = service.prepare_map_visual_manifest(request("audit-map-visual", Some(service.project_summary()?.revision), MapVisualManifestPayload {
            import_id: maps.import_id.clone(), map_id: map.map_id,
        }))?.run()?;
        let mut bytes = 0;
        for key in manifest.area_atlases.iter().map(|atlas| &atlas.asset_key)
            .chain(manifest.overview.iter().map(|overview| &overview.asset_key)) {
            bytes += service.prepare_map_visual_asset(request("audit-map-image", Some(service.project_summary()?.revision), MapVisualAssetPayload {
                import_id: maps.import_id.clone(), map_id: map.map_id, asset_key: key.clone(),
            }))?.run()?.len();
        }
        map_results.push(json!({"map": map, "displayBounds": manifest.display_bounds,
            "backgroundTiles": manifest.background_tiles.len(), "areaAtlases": manifest.area_atlases.len(),
            "visualBytesRead": bytes, "visualMs": before.elapsed().as_millis()}));
    }
    let map_ms = start.elapsed().as_millis();
    let resources = &opened.scenario_resources;
    let mut scenarios = Vec::new();
    for (index, resource) in resources.iter().enumerate() {
        let before = Instant::now();
        let imported = service.import_artifact(request(&format!("audit-scenario-{index}"), Some(service.project_summary()?.revision), ImportArtifactPayload {
            artifact_path: resource.artifact_path.clone(), format_hint: Some("scenario-xml".into()),
        }));
        match imported {
            Ok(result) => {
                let scenario = result.value.scenario.as_ref();
                scenarios.push(json!({"file":resource.file_name,"ok":true,"elapsedMs":before.elapsed().as_millis(),
                    "countries":scenario.map(|s|s.countries.len()),"areas":scenario.map(|s|s.areas.len()),"warnings":result.warnings}));
            }
            Err(error) => scenarios.push(json!({"file":resource.file_name,"ok":false,"error":error})),
        }
        eprintln!("scenario {}/{} {}", index + 1, resources.len(), resource.file_name);
    }
    let validation = service.validate_project_with_control(request("audit-validate", Some(service.project_summary()?.revision), json!({})),
        &|| false, &mut progress)?;
    Ok(json!({"project": project, "openMs": open_ms, "mapsLoadedMs":map_ms, "totalMs":start.elapsed().as_millis(),
        "openWarnings":opened.warnings,"maps":map_results,"scenarios":scenarios,"validation":validation.value}))
}

fn build(project: &PathBuf, environment: &PathBuf) -> Result<Value, domain::CommandError> {
    let start = Instant::now();
    eprintln!("Creating build plan for {}", project.display());
    let plan = remake_build::create_build_plan_with_environment(project, remake_build::BuildVariant::Debug, Some(environment))?;
    eprintln!("Build plan ready; executing Gradle");
    let artifact = remake_build::run_build_plan(&plan, || false, |update| eprintln!("[{}] {}", update.phase, update.message))?;
    Ok(json!({"project":project,"elapsedMs":start.elapsed().as_millis(),"artifact":artifact.path,
        "bytes":artifact.bytes,"sha256":artifact.sha256,"abis":artifact.abis}))
}

fn resources(project: &PathBuf, output: &PathBuf) -> Result<Value, domain::CommandError> {
    let assets = project.join("app/src/main/assets");
    let isolated = output.join("saved-resources");
    fs::create_dir_all(&isolated).unwrap();
    let titles = adapters::inspect_main_menu_title_atlases(&assets)?;
    for file in adapters::read_main_menu_title_atlas_files(&assets, &titles)? {
        fs::write(isolated.join(&file.relative_path), file.bytes).unwrap();
    }
    assert_eq!(adapters::inspect_main_menu_title_atlases(&isolated)?, titles);
    let campaigns = adapters::inspect_campaign_card_atlases(&assets)?;
    for file in adapters::read_campaign_card_atlas_files(&assets, &campaigns)? {
        fs::write(isolated.join(&file.relative_path), file.bytes).unwrap();
    }
    assert_eq!(adapters::inspect_campaign_card_atlases(&isolated)?, campaigns);
    let entries = adapters::inspect_battle_entry_atlases(&assets)?;
    for file in adapters::read_battle_entry_atlas_files(&assets, &entries)? {
        fs::write(isolated.join(&file.relative_path), file.bytes).unwrap();
    }
    assert_eq!(adapters::inspect_battle_entry_atlases(&isolated)?, entries);
    let strings = adapters::inspect_string_tables(&assets)?;
    for file in adapters::read_string_table_state_files(&assets, &strings.contract)? {
        fs::write(isolated.join(&file.relative_path), file.bytes).unwrap();
    }
    let document = strings.project.documents.iter().find(|doc| doc.file_name == "stringtable_cn_iPad.xml").unwrap();
    let entry = &document.entries[0];
    let patch = domain::StringTableValuePatch { locale: document.locale, device: document.device,
        key: entry.key.clone(), value: format!("{}兼容保存验证", entry.value) };
    let update = adapters::encode_string_table_updates(&isolated, &strings.contract, &[patch.clone()])?;
    for file in update.changed_files { fs::write(isolated.join(file.relative_path), file.bytes).unwrap(); }
    let reopened = adapters::inspect_string_tables(&isolated)?;
    assert_eq!(reopened.project.documents.iter().find(|doc| doc.file_name == document.file_name).unwrap()
        .entries.iter().find(|item| item.key == entry.key).unwrap().value, patch.value);
    let music = adapters::inspect_battle_music(&assets)?;
    let backgrounds = adapters::inspect_main_menu_backgrounds(&assets)?;
    for file in adapters::read_main_menu_background_files(&assets, &backgrounds)? {
        fs::write(isolated.join(file.relative_path), file.bytes).unwrap();
    }
    assert_eq!(adapters::inspect_main_menu_backgrounds(&isolated)?, backgrounds);
    Ok(json!({"project":project,"titles":titles.project,"campaignsReopened":true,"battleEntriesReopened":true,
        "stringTablesSavedAndReopened":strings.project.documents.len(),"music":music.project,"backgrounds":backgrounds.project}))
}

fn cards(project: &PathBuf, output: &PathBuf) -> Result<Value, domain::CommandError> {
    let source = project.join("app/src/main/assets");
    let isolated = output.join("saved-cards");
    fs::create_dir_all(&isolated).unwrap();
    fs::copy(source.join("carddef.xml"), isolated.join("carddef.xml")).unwrap();
    let before = adapters::inspect_card_definitions(&isolated)?;
    let group = before.groups.iter().find(|g| g.country_id == "others").unwrap();
    let mut definition = group.definitions.iter().find(|c| c.id == "21").unwrap().clone();
    let identity = definition.identity("others");
    definition.price = "51".into();
    definition.title = "科研兼容保存验证".into();
    let saved = adapters::encode_card_definition_mutation(&isolated, &adapters::CardDefinitionMutation::Put {
        original: Some(identity),
        placement: Box::new(domain::CanonicalCardDefinitionPlacement { country_id: "others".into(), definition }),
    })?;
    fs::write(isolated.join("carddef.xml"), &saved.bytes).unwrap();
    let reopened = adapters::inspect_card_definitions(&isolated)?;
    assert_eq!(reopened, saved.catalog);
    let warnings = remake_build::prepare_legacy_project_compatibility(project)?;
    Ok(json!({"project": project, "defaultCards": group.definitions.len(), "original": before,
        "savedAndReopened": true, "sourceAssetUnchanged": true, "compatibilityWarnings": warnings}))
}

fn upgrade_background(project: &PathBuf, output: &PathBuf) -> Result<Value, domain::CommandError> {
    let assets = project.join("app/src/main/assets");
    let name = "mainbg-640h@2x.webp";
    if assets.join(name).exists() || assets.join("mainbg-640h@2x.png").exists() {
        return Ok(json!({"alreadyPresent":true}));
    }
    let generated = adapters::generate_main_menu_backgrounds(&assets.join("mainbg-568h@2x.png"))?;
    let file = generated.files.into_iter().find(|file| file.relative_path == name).unwrap();
    let relative = std::path::Path::new("app/src/main/assets").join(name);
    let mut transaction = storage::prepare_file_batch_exchange(project, &output.join("transaction"), "legacy-background-v1")?;
    transaction.stage_file(&relative, &file.bytes)?;
    transaction.expect_target_sha256(&relative, None)?;
    let receipt = transaction.commit()?;
    let inspected = adapters::inspect_main_menu_backgrounds(&assets)?;
    assert!(inspected.project.complete);
    Ok(json!({"project":project,"added":relative,"backup":receipt.backup_path,"originalsPreserved":true}))
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert!(args.len() == 3 || args.len() == 4, "project-audit <open|build> <project> <output> [environment-root]");
    let project = PathBuf::from(&args[1]);
    let output = PathBuf::from(&args[2]);
    fs::create_dir_all(&output).expect("audit output");
    let result = match args[0].as_str() {
        "snapshot" | "roundtrip" => roundtrip(&project, &output, args[0] == "roundtrip"),
        "apply-upgrade" => apply_upgrade(&project, &output, &PathBuf::from(args.get(3).expect("staged-project required"))),
        "open" => open(&project, &output),
        "resources" => resources(&project, &output),
        "cards" => cards(&project, &output),
        "upgrade-background" => upgrade_background(&project, &output),
        "build" => {
            let root = project.clone();
            let environment = PathBuf::from(args.get(3).expect("environment-root required"));
            std::thread::Builder::new().name("apk-audit".into()).stack_size(2 * 1024 * 1024)
                .spawn(move || build(&root, &environment)).expect("build worker").join().expect("build worker result")
        }
        _ => panic!("unknown audit mode"),
    };
    let (value, failed) = match result {
        Ok(value) => {
            let failed = value["scenarios"].as_array().is_some_and(|items| items.iter().any(|item| item["ok"] == false))
                || value["validation"].as_array().is_some_and(|items| items.iter().any(|item| item["level"] == "error"));
            (value, failed)
        }
        Err(error) => (json!({"project":project,"error":error}), true),
    };
    let report = output.join(format!("{}-report.json", args[0]));
    fs::write(&report, serde_json::to_vec_pretty(&value).unwrap()).expect("write audit report");
    println!("{}", report.display());
    if failed { std::process::exit(1); }
}


fn roundtrip(project: &PathBuf, output: &PathBuf, edit: bool) -> Result<Value, domain::CommandError> {
    let mut service = WorkspaceService::new(output.join("working-copies"));
    let opened = service.open_project_with_control(request("roundtrip-open", None, OpenProjectPayload {
        root_path: project.to_string_lossy().into_owned(), fresh: true,
    }), &|| false, &|| true, &mut |p| eprintln!("[{}] {}", p.phase, p.message))?;
    fs::write(output.join("before.json"), serde_json::to_vec_pretty(&opened).unwrap()).unwrap();
    if !edit { return Ok(json!({"snapshot":output.join("before.json")})); }
    
    
    assert!(project.join(".audit-isolated-project").is_file(), "roundtrip requires an isolated project marker");
    let spec: Value = serde_json::from_slice(&fs::read(output.join("steps.json")).unwrap()).unwrap();
    let mut receipts = Vec::new();
    let mut scenario_expectations = Vec::new();
    for (index, edit) in spec["scenarioEdits"].as_array().into_iter().flatten().enumerate() {
        let file = edit["file"].as_str().unwrap();
        let imported = service.import_artifact(request(&format!("scenario-import-{index}"), Some(service.project_summary()?.revision), ImportArtifactPayload {
            artifact_path:project.join("app/src/main/assets").join(file).to_string_lossy().into_owned(), format_hint:Some("scenario-xml".into()),
        }))?.value;
        let scenario = imported.scenario.as_ref().unwrap();
        let mut country = scenario.countries.iter().find(|country| country.id == edit["countryId"].as_str().unwrap()).unwrap().clone();
        country.money = edit["money"].as_str().unwrap().into();
        country.defeated = edit["defeated"].as_str().unwrap().into();
        let result = service.execute_command(request(&format!("scenario-edit-{index}"), Some(service.project_summary()?.revision), domain::EditorCommand::PutScenarioCountry {
            import_id:imported.import_id, scenario_id:scenario.id.clone(), original_id:Some(country.id.clone()), country:Box::new(country.clone()),
        }))?;
        receipts.push(json!({"name":file,"result":result}));
        scenario_expectations.push((file.to_owned(), country));
    }
    for (i, step) in spec["steps"].as_array().unwrap().iter().enumerate() {
        let command: domain::EditorCommand = serde_json::from_value(step["command"].clone()).unwrap();
        eprintln!("step {} {}", i + 1, step["name"]);
        let result = service.execute_command(request(&format!("roundtrip-{i}"), Some(service.project_summary()?.revision), command))?;
        receipts.push(json!({"name":step["name"],"result":result}));
        fs::write(output.join("receipts.json"), serde_json::to_vec_pretty(&receipts).unwrap()).unwrap();
    }
    service.execute_command(request("roundtrip-save", Some(service.project_summary()?.revision), domain::EditorCommand::SaveCheckpoint))?;
    let plan = service.plan_deploy(request("roundtrip-plan", Some(service.project_summary()?.revision), domain::DeployPlanRequest::ScenarioResources {
        kind:domain::ScenarioResourceDeploymentKind::ScenarioResources,
    }))?;
    fs::write(output.join("deploy-plan.json"), serde_json::to_vec_pretty(&plan).unwrap()).unwrap();
    if plan.value.blocked { return Err(domain::CommandError::new("AUDIT_DEPLOY_BLOCKED", plan.value.reasons.join("; "), false)); }
    let apply_id = format!("roundtrip-apply-{}", output.file_name().unwrap().to_string_lossy());
    let deployed = service.apply_deploy(request(&apply_id, Some(service.project_summary()?.revision), domain::DeployApplyRequest { plan_id:plan.value.plan_id }))?;
    drop(service);
    let mut reader = WorkspaceService::new(output.join("independent-readback"));
    let reopened = reader.open_project_with_control(request("roundtrip-reopen", None, OpenProjectPayload {
        root_path:project.to_string_lossy().into_owned(), fresh:true,
    }), &|| false, &|| true, &mut |_| {})?;
    let event_resource = reopened.scenario_events_resource.clone();
    let mut actual = serde_json::to_value(reopened).unwrap();
    let mut checks = Vec::new();
    for (index, (file, expected)) in scenario_expectations.iter().enumerate() {
        let imported = reader.import_artifact(request(&format!("scenario-readback-{index}"), Some(reader.project_summary()?.revision), ImportArtifactPayload {
            artifact_path:project.join("app/src/main/assets").join(file).to_string_lossy().into_owned(), format_hint:Some("scenario-xml".into()),
        }))?.value;
        let scenario = imported.scenario.unwrap();
        let country = scenario.countries.iter().find(|country| country.id == expected.id);
        checks.push(json!({"scenario":file,"expected":expected,"actual":country,"passed":country == Some(expected)}));
    }
    if let Some(resource) = event_resource {
        let imported = reader.import_artifact(request("event-readback", Some(reader.project_summary()?.revision), ImportArtifactPayload {
            artifact_path:resource.artifact_path, format_hint:Some("scenario-events-xml".into()),
        }))?.value;
        actual["eventDocument"] = serde_json::to_value(imported.scenario_events).unwrap();
    }
    fs::write(output.join("after.json"), serde_json::to_vec_pretty(&actual).unwrap()).unwrap();
    for check in spec["checks"].as_array().unwrap() {
        let pointer = check["pointer"].as_str().unwrap();
        let value = actual.pointer(pointer);
        checks.push(json!({"pointer":pointer,"expected":check["value"],"actual":value,"passed":value == Some(&check["value"])}));
    }
    let passed = checks.iter().all(|c| c["passed"] == true);
    let report = json!({"passed":passed,"steps":receipts.len(),"checks":checks,"deployment":deployed});
    fs::write(output.join("roundtrip-checks.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    if !passed { return Err(domain::CommandError::new("AUDIT_READBACK_MISMATCH", "deployed values differ from requested values", false)); }
    Ok(report)
}

fn apply_upgrade(project: &PathBuf, output: &PathBuf, stage: &PathBuf) -> Result<Value, domain::CommandError> {
    use sha2::{Digest, Sha256};
    use std::path::Component;
    let plan: Value = serde_json::from_slice(&fs::read(output.join("upgrade-plan.json")).unwrap()).unwrap();
    assert_eq!(plan["target"].as_str().unwrap(), project.to_str().unwrap());
    assert_eq!(plan["source"].as_str().unwrap(), stage.to_str().unwrap());
    let mut transaction = storage::prepare_file_batch_exchange(project, &output.join("transaction"), "mod-editor-upgrade-v1")?;
    for item in plan["files"].as_array().unwrap() {
        let relative = std::path::Path::new(item["path"].as_str().unwrap());
        assert!(relative.components().all(|component| matches!(component, Component::Normal(_))));
        let bytes = fs::read(stage.join(relative)).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), item["afterSha256"].as_str().unwrap(), "staged file changed");
        transaction.stage_file(relative, &bytes)?;
        transaction.expect_target_sha256(relative, item["beforeSha256"].as_str())?;
    }
    let receipt = transaction.commit()?;
    for item in plan["files"].as_array().unwrap() {
        assert_eq!(format!("{:x}", Sha256::digest(fs::read(project.join(item["path"].as_str().unwrap())).unwrap())), item["afterSha256"].as_str().unwrap());
    }
    Ok(json!({"project":project,"stage":stage,"files":plan["files"].as_array().unwrap().len(),"backupPath":receipt.backup_path,"independentReadback":true}))
}
