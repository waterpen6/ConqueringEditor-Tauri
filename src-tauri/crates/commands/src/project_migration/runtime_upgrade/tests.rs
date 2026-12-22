use super::*;

fn write(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    let current = root.join("旧工程");
    let template = root.join("新模板");
    for (project, package, version) in [(&current, "com.user.game", 17), (&template, "com.template.game", 1)] {
        for directory in DIRECTORIES { fs::create_dir_all(project.join(directory)).unwrap(); }
        for file in ["build.gradle", "settings.gradle", "gradle/wrapper/gradle-wrapper.properties"] {
            write(project, file, b"// same build contract\n");
        }
        write(project, "gradlew.bat", b"gradle wrapper");
        write(project, "app/build.gradle", format!(
            "android {{\n defaultConfig {{\n applicationId \"{package}\"\n versionCode {version}\n versionName \"{version}\"\n }}\n}}\n"
        ).as_bytes());
        write(project, "app/src/main/AndroidManifest.xml", format!(
            "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"{package}\" android:versionCode=\"{version}\" android:versionName=\"{version}\"><application /></manifest>"
        ).as_bytes());
        write(project, "app/src/simulation/AndroidManifest.xml", b"<manifest><application /></manifest>");
        write(project, "app/src/main/cpp/code/Game.cpp", b"old logic");
        write(project, "app/proguard-rules.pro", b"-keep class com.easytech.** { *; }");
        write(project, "GAME_PROJECT_VERSION", b"0.0.1\n");
    }
    write(&template, "app/src/main/cpp/code/Game.cpp", b"new logic");
    write(&template, "app/src/main/cpp/code/NewHeader.h", b"new header");
    write(&template, MANIFEST, &serde_json::to_vec(&serde_json::json!({
        "schemaVersion": 1, "runtimeVersion": "2026.09.26.2",
        "runtimeDirectories": DIRECTORIES, "runtimeFiles": FILES,
        "addMissingAssets": OPTIONAL_RUNTIME_ASSETS, "futureTemplate": {"enabled": true}
    })).unwrap());
    for asset in OPTIONAL_RUNTIME_ASSETS { write(&template, asset, b"runtime default"); }
    (temp, current, template)
}

fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = Vec::new();
    collect_migration_files(root, root, &mut files).unwrap();
    files.into_iter().map(|path| (path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), fs::read(path).unwrap())).collect()
}

fn record_custom_baseline(current: &Path, template: &Path) {
    let contracts = BUILD_CONTRACT.iter().map(|relative| (
        relative.to_string(), customizations::BuildContract {
            template: customizations::contract_hash(relative, &fs::read(template.join(relative)).unwrap()).unwrap(),
            installed: customizations::contract_hash(relative, &fs::read(current.join(relative)).unwrap()).unwrap(),
        },
    )).collect();
    let baseline = customizations::Baseline { schema_version: 1,
        template_files: runtime_inventory(template, true).unwrap(), build_contracts: contracts };
    write(current, customizations::BASELINE, &serde_json::to_vec_pretty(&baseline).unwrap());
}

#[test]
fn mod_upgrade_preserves_custom_logic_and_advances_baseline_atomically() {
    let (_temp, current, template) = fixture();
    write(&current, "app/src/main/cpp/code/Game.cpp", b"new logic");
    write(&current, "app/src/main/cpp/code/NewHeader.h", b"new header");
    write(&current, "app/build.gradle", b"android {\n defaultConfig {\n applicationId \"com.user.game\"\n versionCode 17\n versionName \"17\"\n }\n customSigning()\n}\n");
    record_custom_baseline(&current, &template);
    write(&current, "app/src/main/cpp/code/Game.cpp", b"MOD combat, music and campaign logic");
    fs::remove_file(current.join("app/src/main/cpp/code/NewHeader.h")).unwrap();
    write(&template, "app/src/main/cpp/code/NewFeature.cpp", b"next template feature");
    write(&template, VERSION_MARKER, b"0.0.2\n");
    upgrade_runtime(&current, &template, "mod-upgrade").unwrap();
    assert_eq!(fs::read(current.join("app/src/main/cpp/code/Game.cpp")).unwrap(), b"MOD combat, music and campaign logic");
    assert!(!current.join("app/src/main/cpp/code/NewHeader.h").exists());
    assert_eq!(fs::read(current.join("app/src/main/cpp/code/NewFeature.cpp")).unwrap(), b"next template feature");
    assert!(String::from_utf8(fs::read(current.join("app/build.gradle")).unwrap()).unwrap().contains("customSigning()"));
    let (baseline, _) = customizations::load(&current).unwrap().unwrap();
    assert_eq!(baseline.template_files, runtime_inventory(&template, true).unwrap());
    let after = snapshot(&current);
    upgrade_runtime(&current, &template, "mod-repeat").unwrap();
    assert_eq!(snapshot(&current), after);
    write(&template, "app/src/main/cpp/code/Game.cpp", b"conflicting template combat");
    assert!(upgrade_runtime(&current, &template, "mod-conflict").is_err());
    assert_eq!(snapshot(&current), after);
}

#[test]
fn unmarked_mod_keeps_historical_deletions_and_remains_upgradable() {
    let (_temp, current, template) = fixture();
    let deleted = "app/src/main/cpp/code/NewHeader.h";
    let custom = "app/src/main/cpp/code/Game.cpp";
    let history = runtime_inventory(&template, true).unwrap();
    write(&template, "conquering-template-history-v1.json", &serde_json::to_vec(&serde_json::json!({
        "schemaVersion": 1, "releases": [{
            "version": "0.0.1", "archiveSha256": "a".repeat(64), "templateFiles": history
        }]
    })).unwrap());
    fs::remove_file(current.join(VERSION_MARKER)).unwrap();
    write(&current, custom, b"user combat implementation");
    let addition = "app/src/main/cpp/code/NextFeature.h";
    write(&template, addition, b"new feature");

    upgrade_runtime(&current, &template, "unmarked-deletion").unwrap();
    assert!(!current.join(deleted).exists());
    assert!(!current.join(VERSION_MARKER).exists());
    assert_eq!(fs::read(current.join(custom)).unwrap(), b"user combat implementation");
    assert_eq!(fs::read(current.join(addition)).unwrap(), b"new feature");
    assert_eq!(upgrade_runtime(&current, &template, "unmarked-repeat").unwrap().file_count, 0);

    let after = snapshot(&current);
    write(&template, deleted, b"changed upstream header");
    assert!(upgrade_runtime(&current, &template, "unmarked-deletion-conflict").is_err());
    assert_eq!(snapshot(&current), after);
}

#[test]
fn mod_baseline_cannot_authorize_later_build_changes_or_path_escape() {
    let (_temp, current, template) = fixture();
    record_custom_baseline(&current, &template);
    write(&current, "app/build.gradle", b"unexpectedBuildChange()");
    let before = snapshot(&current);
    assert!(upgrade_runtime(&current, &template, "mod-build-conflict").is_err());
    assert_eq!(snapshot(&current), before);
    let (mut baseline, _) = customizations::load(&current).unwrap().unwrap();
    baseline.template_files.insert("app/src/main/cpp/../assets/user.xml".into(), "a".repeat(64));
    write(&current, customizations::BASELINE, &serde_json::to_vec(&baseline).unwrap());
    assert!(customizations::load(&current).is_err());
}

#[test]
#[ignore = "Set MOD_UPGRADE_PROJECT and MOD_UPGRADE_TEMPLATE; isolated runtime copies only"]
fn real_mod_template_upgrade_preserves_customizations_and_rejects_overlap() {
    let project = fs::canonicalize(std::env::var_os("MOD_UPGRADE_PROJECT").unwrap()).unwrap();
    let frozen = fs::canonicalize(std::env::var_os("MOD_UPGRADE_TEMPLATE").unwrap()).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    let current = root.join("mod");
    let template = root.join("template");
    for (source, target) in [(&project, &current), (&frozen, &template)] {
        for relative in runtime_inventory(source, true).unwrap().keys()
            .map(String::as_str).chain(BUILD_CONTRACT.iter().copied()).chain([MANIFEST])
            .chain(OPTIONAL_RUNTIME_ASSETS.iter().copied()) {
            write(target, relative, &fs::read(source.join(relative)).unwrap());
        }
    }
    let installed_baseline = project.join(customizations::BASELINE);
    if installed_baseline.exists() {
        write(&current, customizations::BASELINE, &fs::read(installed_baseline).unwrap());
    } else {
        record_custom_baseline(&current, &template);
    }
    write(&current, "app/src/main/assets/user-mod-proof.dat", b"preserve custom resources");
    let before = snapshot(&current);
    let template_before = snapshot(&template);
    upgrade_runtime(&current, &template, "real-mod-repeat").unwrap();
    for (path, bytes) in &before {
        if path != customizations::BASELINE && path != MANIFEST && path != "GAME_PROJECT_VERSION" {
            assert_eq!(fs::read(current.join(path)).unwrap(), *bytes, "lost MOD content: {path}");
        }
    }
    assert_eq!(fs::read(current.join("GAME_PROJECT_VERSION")).unwrap(), before["GAME_PROJECT_VERSION"]);
    let feature = "app/src/main/cpp/code/NextTemplateFeature.h";
    write(&template, feature, b"// isolated future-template probe\n");
    upgrade_runtime(&current, &template, "real-mod-new-feature").unwrap();
    assert_eq!(fs::read(current.join(feature)).unwrap(), b"// isolated future-template probe\n");
    let protected = "app/src/main/cpp/code/ModCustomMusic.cpp";
    assert!(current.join(protected).is_file());
    assert!(!template.join(protected).exists());
    write(&template, protected, b"conflicting incoming file");
    let after = snapshot(&current);
    assert!(upgrade_runtime(&current, &template, "real-mod-overlap").is_err());
    assert_eq!(snapshot(&current), after);
    for (path, bytes) in template_before {
        assert_eq!(fs::read(frozen.join(path)).unwrap(), bytes, "frozen template changed");
    }
    for (path, bytes) in &before {
        if path != customizations::BASELINE && path != "app/src/main/assets/user-mod-proof.dat" {
            assert_eq!(fs::read(project.join(path)).unwrap(), *bytes, "source MOD changed");
        }
    }
    println!("MOD upgrade verified: {} runtime/build entries checked; custom content and version preserved; new feature accepted; conflicting file atomically rejected", before.len());
}

#[test]
fn upgrade_preserves_every_non_runtime_file_and_unknown_extensions() {
    let (_temp, current, template) = fixture();
    let preserved = [
        "app/src/main/assets/main_hud.json", "app/src/main/assets/map.ini",
        "app/src/main/assets/custom/image.webp", "app/src/main/assets/save/custom.sav",
        "app/src/main/res/values/strings.xml", "app/src/main/res/drawable/custom.png",
        ".conquering-mod/identity.json", ".conquering-mod/signing/key.jks", "gradle.properties",
        "local.properties", "ids.txt", "ids-coexist.txt",
        "conquering-editor-workspace/checkpoints/session.json",
        "conquering-editor-workspace/resources/undeployed.webp",
        "conquering-editor-workspace/history/undo.json",
        "app/src/main/cpp/custom/config.json", "app/src/main/cpp/code/UserExtension.cpp",
        "app/libs/user-library.jar", OPTIONAL_RUNTIME_ASSETS[0],
        "app/src/main/assets/ui_slices/button_hosting_normal.png",
    ];
    for path in preserved { write(&current, path, format!("user content: {path}").as_bytes()); }
    write(&current, MANIFEST, br#"{"schemaVersion":1,"runtimeVersion":"old","custom":{"unknown":[1,2,3]},"futureTemplate":{"enabled":false}}"#);
    write(&template, "app/src/main/assets/template-map.ini", b"must not import");
    let before = snapshot(&current);
    let template_before = snapshot(&template);
    let result = upgrade_runtime(&current, &template, "preserve").unwrap();
    let after = snapshot(&current);
    for (path, bytes) in &before {
        if path != "app/src/main/cpp/code/Game.cpp" && path != MANIFEST {
            assert_eq!(after.get(path), Some(bytes), "changed {path}");
        }
    }
    assert_eq!(snapshot(&template), template_before);
    assert!(!current.join("app/src/main/assets/template-map.ini").exists());
    for path in OPTIONAL_RUNTIME_ASSETS {
        if !before.contains_key(*path) {
            assert_eq!(after.get(*path), template_before.get(*path), "missing runtime artwork: {path}");
        }
    }
    assert_eq!(fs::read(current.join("app/src/main/cpp/code/Game.cpp")).unwrap(), b"new logic");
    assert_eq!(fs::read(current.join("app/src/main/cpp/code/NewHeader.h")).unwrap(), b"new header");
    assert_eq!(fs::read(Path::new(&result.backup_path).join("app/src/main/cpp/code/Game.cpp")).unwrap(), b"old logic");
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(current.join(MANIFEST)).unwrap()).unwrap();
    assert_eq!(manifest["custom"]["unknown"], serde_json::json!([1,2,3]));
    assert_eq!(manifest["futureTemplate"]["enabled"], false);
    assert_eq!(manifest["runtimeVersion"], "2026.09.26.2");
    upgrade_runtime(&current, &template, "repeat").unwrap();
    assert_eq!(snapshot(&current), after);
}

#[test]
fn upgrade_accepts_saved_undeployed_session_and_preserves_service_state() {
    let (temp, current, template) = fixture();
    let mut service = WorkspaceService::new(temp.path().join("working"));
    service.root = Some(current.clone());
    service.summary = Some(ProjectSummary {
        revision: 27, name: "User".into(), root_path: native_path_string(&current), game_project_version: Some("0.0.1".into()),
        mode: domain::ProjectMode::Conquest, active_scenario: "custom".into(), active_map_id: 3,
        map_count: 3, area_count: 100, country_count: 5, army_count: 8, dirty: false,
        dirty_import_ids: vec![], pending_deployment_import_ids: vec!["saved-custom-layout".into()], can_undo: true, can_redo: true,
    });
    let before = serde_json::to_value(service.project_summary().unwrap()).unwrap();
    let result = service.migrate_project_data(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "service-upgrade".into(), expected_revision: Some(27),
        payload: MigrateProjectDataRequest { target_root: native_path_string(&template), mode: ProjectMigrationMode::Upgrade },
    }).unwrap();
    assert_eq!(result.revision, 27);
    assert_eq!(serde_json::to_value(service.project_summary().unwrap()).unwrap(), before);
}

#[test]
fn incompatible_build_and_invalid_manifest_leave_project_untouched() {
    let (_temp, current, template) = fixture();
    let before = snapshot(&current);
    write(&template, "build.gradle", b"incompatibleDependency()");
    assert!(upgrade_runtime(&current, &template, "reject-build").is_err());
    assert_eq!(snapshot(&current), before);
    write(&template, "build.gradle", b"// same build contract\n");
    write(&current, MANIFEST, b"broken original manifest");
    let before = snapshot(&current);
    assert!(upgrade_runtime(&current, &template, "reject-manifest").is_err());
    assert_eq!(snapshot(&current), before);
}

#[test]
fn unversioned_template_preserves_the_user_source_version() {
    let (_temp, current, template) = fixture();
    fs::remove_file(template.join(VERSION_MARKER)).unwrap();
    write(&current, "app/src/main/java/Custom.java", b"user code");
    upgrade_runtime(&current, &template, "unversioned").unwrap();
    assert_eq!(fs::read(current.join(VERSION_MARKER)).unwrap(), b"0.0.1\n");
    assert_eq!(fs::read(current.join("app/src/main/java/Custom.java")).unwrap(), b"user code");
}

fn simulate_interrupted_upgrade(current: &Path, template: &Path) -> PathBuf {
    let result = upgrade_runtime(current, template, "interrupted").unwrap();
    let transaction = Path::new(&result.backup_path).parent().unwrap().to_path_buf();
    let path = transaction.join("manifest.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["state"] = "prepared".into();
    fs::write(path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    
    fs::copy(transaction.join("backup/app/src/main/cpp/code/Game.cpp"), current.join("app/src/main/cpp/code/Game.cpp")).unwrap();
    transaction
}

#[test]
fn interrupted_upgrade_rolls_back_then_can_retry_without_losing_data() {
    let (_temp, current, template) = fixture();
    write(&current, "conquering-editor-workspace/draft", b"pending edit");
    let before = snapshot(&current);
    simulate_interrupted_upgrade(&current, &template);
    settle_runtime_upgrade_recovery(&current).unwrap();
    assert_eq!(snapshot(&current), before);
    upgrade_runtime(&current, &template, "retry").unwrap();
    assert_eq!(fs::read(current.join("app/src/main/cpp/code/Game.cpp")).unwrap(), b"new logic");
    assert_eq!(fs::read(current.join("conquering-editor-workspace/draft")).unwrap(), b"pending edit");
}

#[test]
fn interrupted_upgrade_never_overwrites_external_changes() {
    let (_temp, current, template) = fixture();
    let transaction = simulate_interrupted_upgrade(&current, &template);
    write(&current, "app/src/main/cpp/code/Game.cpp", b"external fix after interruption");
    let before = snapshot(&current);
    assert!(settle_runtime_upgrade_recovery(&current).is_err());
    assert_eq!(snapshot(&current), before);
    assert_eq!(fs::read(transaction.join("backup/app/src/main/cpp/code/Game.cpp")).unwrap(), b"old logic");
}

#[test]
#[ignore = "Set RUNTIME_UPGRADE_CURRENT and RUNTIME_UPGRADE_TEMPLATE; writes only to disposable copies"]
fn real_project_copy_preserves_files_pending_layout_and_undo_after_reopen() {
    let original = fs::canonicalize(std::env::var_os("RUNTIME_UPGRADE_CURRENT").unwrap()).unwrap();
    let template = fs::canonicalize(std::env::var_os("RUNTIME_UPGRADE_TEMPLATE").unwrap()).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let temporary_root = fs::canonicalize(temp.path()).unwrap();
    let current = temporary_root.join("old-project");
    fs::create_dir(&current).unwrap();
    let mut source_files = Vec::new();
    for relative in DIRECTORIES.iter().chain(FILES).chain(BUILD_CONTRACT).chain([
        "app/src/main/assets", "app/src/main/res", "gradle", ".conquering-mod", ".signing",
    ].iter()) {
        let path = original.join(relative);
        if path.exists() { collect_migration_files(&original, &path, &mut source_files).unwrap(); }
    }
    for entry in fs::read_dir(&original).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() { source_files.push(path); }
    }
    source_files.sort();
    source_files.dedup();
    let original_hashes: BTreeMap<_, _> = source_files.iter().map(|path| {
        let relative = path.strip_prefix(&original).unwrap();
        let bytes = read_migration_file(&original, path).unwrap();
        write(&current, &relative.to_string_lossy(), &bytes);
        (path.clone(), fingerprint(&bytes))
    }).collect();
    let code = "app/src/main/cpp/code/MainHudConfig.cpp";
    let mut old_code = fs::read(current.join(code)).unwrap();
    old_code.extend_from_slice(b"\n// disposable previous-code fixture\n");
    write(&current, code, &old_code);
    write(&current, "app/src/main/assets/custom-upgrade-proof.dat", b"custom user bytes and unknown fields");

    let working = temporary_root.join("workspace");
    let mut service = WorkspaceService::new(working.clone());
    let opened = service.open_project(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "open-copy".into(), expected_revision: None,
        payload: OpenProjectPayload { root_path: native_path_string(&current), fresh: false },
    }).unwrap();
    let mut layout = opened.main_hud.unwrap().layout;
    let original_layout = layout.clone();
    layout.elements.pause.visible = !layout.elements.pause.visible;
    service.execute_command(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "edit-pending-hud".into(), expected_revision: Some(service.project_summary().unwrap().revision),
        payload: EditorCommand::ReplaceMainHudLayout { import_id: MAIN_HUD_IMPORT_ID.into(), layout: Box::new(layout.clone()) },
    }).unwrap();
    let checkpoint = service.execute_command(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "save-pending-hud".into(), expected_revision: Some(service.project_summary().unwrap().revision),
        payload: EditorCommand::SaveCheckpoint,
    }).unwrap();
    assert!(!checkpoint.value.dirty);
    assert!(checkpoint.value.pending_deployment_import_ids.contains(&MAIN_HUD_IMPORT_ID.to_owned()));
    assert!(!checkpoint.warnings.iter().any(|issue| issue.code.contains("FAILED")), "{:?}", checkpoint.warnings);

    let hashes = |root: &Path| {
        let mut files = Vec::new();
        collect_migration_files(root, root, &mut files).unwrap();
        files.into_iter().filter(|path| path.file_name().and_then(|name| name.to_str()) != Some(".conquering-editor.lock"))
            .map(|path| (path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), fingerprint(&fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))))
            .collect::<BTreeMap<_, _>>()
    };
    let before = hashes(&current);
    let working_before = hashes(&working);
    let runtime = runtime_inventory(&template, true).unwrap();
    let upgraded = service.migrate_project_data(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "upgrade-copy".into(), expected_revision: Some(service.project_summary().unwrap().revision),
        payload: MigrateProjectDataRequest { target_root: native_path_string(&template), mode: ProjectMigrationMode::Upgrade },
    }).unwrap().value;
    let after = hashes(&current);
    let mut protected = 0;
    for (path, expected) in &before {
        if !runtime.contains_key(path) && path != MANIFEST {
            assert_eq!(after.get(path), Some(expected), "protected file changed: {path}");
            protected += 1;
        }
    }
    for (path, expected) in &runtime { assert_eq!(after.get(path), Some(expected), "runtime did not update: {path}"); }
    assert_eq!(hashes(&working), working_before, "upgrade changed the saved workspace");
    service.open_project(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "reopen-upgraded-copy".into(), expected_revision: None,
        payload: OpenProjectPayload { root_path: native_path_string(&current), fresh: false },
    }).unwrap();
    let resumed = service.restore_project_session(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "resume-upgraded-history".into(), expected_revision: Some(service.project_summary().unwrap().revision),
        payload: RestoreProjectSessionPayload { session_id: upgraded.resume_session_id.unwrap(), confirm_replace_current: true },
    }).unwrap().value;
    assert_eq!(resumed.main_hud.unwrap().layout, layout);
    assert!(resumed.summary.pending_deployment_import_ids.contains(&MAIN_HUD_IMPORT_ID.to_owned()));
    assert!(resumed.summary.can_undo, "saved undo history was lost");
    let undone = service.undo(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "undo-upgraded-edit".into(), expected_revision: Some(service.project_summary().unwrap().revision),
        payload: serde_json::json!({}),
    }).unwrap();
    assert_eq!(undone.value.main_hud_updates[0].project.layout, original_layout);
    let redone = service.redo(CommandEnvelope {
        api_version: domain::API_VERSION, operation_id: "redo-upgraded-edit".into(), expected_revision: Some(service.project_summary().unwrap().revision),
        payload: serde_json::json!({}),
    }).unwrap();
    assert_eq!(redone.value.main_hud_updates[0].project.layout, layout);
    for (path, expected) in original_hashes { assert_eq!(fingerprint(&fs::read(&path).unwrap()), expected, "original was modified: {}", path.display()); }
    println!("real upgrade: {protected} protected project files unchanged; {} runtime files verified; pending HUD and undo restored", runtime.len());
}
