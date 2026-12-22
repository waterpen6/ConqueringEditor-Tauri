use super::*;

#[test]
#[ignore = "requires explicit APK fixtures and Android SDK; never mutates a game project"]
fn apk_verifier_matches_sdk_rejects_wrong_identity_and_repairs_its_tool_cache() {
    let configured = |name| PathBuf::from(env::var_os(name).expect(name));
    let root = fs::canonicalize(configured("APK_VERIFIER_FIXTURES")).unwrap();
    let state: Release = serde_json::from_slice(&fs::read(configured("APK_VERIFIER_RELEASE_RECORD")).unwrap()).unwrap();
    let version = env::var("APK_VERIFIER_VERSION_CODE").unwrap().parse::<u32>().unwrap();
    let environment = BTreeMap::from([
        ("JAVA_HOME".into(), configured("APK_VERIFIER_JAVA_HOME")),
        ("ANDROID_SDK_ROOT".into(), configured("APK_VERIFIER_SDK_ROOT")),
    ]);
    let cache_root = ensure_project_owned_directory(&root, &root.join("tool-cache"), "fixture cache").unwrap();
    let release = ReleaseBuild { _lock: Arc::new(fs::File::create(root.join("verification.lock")).unwrap()), state: state.clone(), version_code: version };
    let mut plan = BuildPlan {
        working_directory: root.clone(), executable: PathBuf::new(), arguments: vec![],
        artifact_path: root.join("v1-v2.apk"), baseline_artifact_path: None,
        variant: BuildVariant::Coexist, target_abi: BuildTargetAbi::Universal,
        environment, gradle_bootstrap_notice: None,
        coexist: Some(CoexistBuildContext {
            application_id: format!("{}{}", state.base_package, state.suffix),
            application_id_suffix: state.suffix.clone(), version_code: version,
            artifact_root: root.join("unused-job"), init_script: PathBuf::new(),
            cache_reused: true, cache_root: cache_root.clone(), release,
        }),
    };
    verify_apk_identity(&plan, &state, version).unwrap();
    let export_directory = tempfile::tempdir().unwrap();
    let staged = apk_export::StagedApkExport::prepare(&plan.artifact_path, export_directory.path()).unwrap();
    let mut exported_plan = plan.clone();
    exported_plan.artifact_path = staged.path().to_owned();
    verify_apk_identity(&exported_plan, &state, version).unwrap();
    drop(staged);
    let damaged = apk_export::StagedApkExport::prepare(&root.join("v1-v2-deflated.apk"), export_directory.path()).unwrap();
    exported_plan.artifact_path = damaged.path().to_owned();
    assert!(verify_apk_identity(&exported_plan, &state, version).is_err());
    drop(damaged);
    assert_eq!(fs::read_dir(export_directory.path()).unwrap().count(), 0);
    let cached_jar = cache_root.join("apk-verifier/verifier.jar");
    let trusted_tool = fs::read(&cached_jar).unwrap();
    fs::write(&cached_jar, b"corrupt verifier cache").unwrap();
    verify_apk_identity(&plan, &state, version).unwrap();
    assert_eq!(fs::read(cached_jar).unwrap(), trusted_tool);

    let mut wrong = state.clone();
    wrong.signer.as_mut().unwrap().certificate_sha256 = "0".repeat(64);
    assert_eq!(verify_apk_identity(&plan, &wrong, version).unwrap_err().code, "APK_SIGNING_IDENTITY_MISMATCH");
    for name in ["v1-stored.apk", "v1-deflated.apk", "v1-local-header.apk", "v1-v2-stored.apk", "v1-v2-deflated.apk", "v1-v2-certificate-block.apk"] {
        plan.artifact_path = root.join(name);
        assert!(verify_apk_identity(&plan, &state, version).is_err(), "accepted damaged fixture {name}");
    }
    plan.artifact_path = root.join("v1-certificate-block.apk");
    assert_eq!(verify_apk_identity(&plan, &state, version).unwrap_err().code, "APK_SIGNING_IDENTITY_MISMATCH");
    plan.artifact_path = root.join("v1.apk");
    verify_apk_identity(&plan, &state, version).unwrap();
    plan.artifact_path = root.join("v1-v2-v3.apk");
    verify_apk_identity(&plan, &state, version).unwrap();

    plan.environment.insert("ANDROID_SDK_ROOT".into(), configured("APK_VERIFIER_ALTERNATE_SDK"));
    plan.artifact_path = root.join("v1-v2.apk");
    verify_apk_identity(&plan, &state, version).unwrap();
    assert!(verify_apk_identity(&plan, &state, version + 1).is_err());
}

struct TestProject {
    _directory: tempfile::TempDir,
    root: PathBuf,
}

impl TestProject {
    fn path(&self) -> &Path { &self.root }
}

fn project() -> TestProject {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("ids-coexist.txt"),
        "com.example.game.coexist:string/name = 0x7f010001\n",
    )
    .unwrap();
    let root = fs::canonicalize(directory.path()).unwrap();
    TestProject { _directory: directory, root }
}

fn request(root: &Path, etag: &str, change: ReleaseAction) -> ReleaseRequest {
    ReleaseRequest {
        root_path: root.to_string_lossy().into_owned(),
        expected_etag: etag.into(),
        environment_root: None,
        change,
    }
}

#[test]
fn independent_projects_receive_different_permanent_ids() {
    let first = project();
    let second = project();
    let a = manage(
        first.path(),
        request(first.path(), "", ReleaseAction::Initialize),
    )
    .unwrap();
    let b = manage(
        second.path(),
        request(second.path(), "", ReleaseAction::Initialize),
    )
    .unwrap();
    assert_ne!(a.mod_id, b.mod_id);
    assert_ne!(a.application_id, b.application_id);
    assert_eq!(a.signing_status, "pending");
}

#[test]
fn first_build_persists_identity_before_signing_and_reuses_it_on_retry() {
    let root = project();
    let other = project();
    let environment = BTreeMap::new();
    
    assert!(prepare(root.path(), &environment).is_err());
    let first = load(root.path()).unwrap().0.unwrap();
    assert!(first.signer.is_none());
    assert_eq!(first.next_version_code, 1);
    assert!(prepare(root.path(), &environment).is_err());
    assert!(first == load(root.path()).unwrap().0.unwrap());
    assert!(prepare(other.path(), &environment).is_err());
    assert_ne!(first.mod_id, load(other.path()).unwrap().0.unwrap().mod_id);
}

#[test]
fn version_settings_can_be_saved_before_the_first_build() {
    let root = project();
    let saved = manage(
        root.path(),
        request(root.path(), "", ReleaseAction::Update {
            version_name: "2.3".into(), next_version_code: 7, reviewed_content: None,
        }),
    ).unwrap();
    assert!(saved.mod_id.is_some());
    assert_eq!(saved.version_name, "2.3");
    assert_eq!(saved.next_version_code, 7);
    assert_eq!(saved.signing_status, "pending");
    assert!(prepare(root.path(), &BTreeMap::new()).is_err());
    let retained = load(root.path()).unwrap().0.unwrap();
    assert_eq!(Some(retained.mod_id), saved.mod_id);
    assert_eq!(retained.next_version_code, 7);
}

#[test]
fn invalid_first_version_settings_do_not_create_an_identity() {
    let root = project();
    assert!(manage(root.path(), request(root.path(), "", ReleaseAction::Update {
        version_name: "".into(), next_version_code: 1, reviewed_content: None,
    })).is_err());
    assert!(load(root.path()).unwrap().0.is_none());
}

#[test]
fn automatic_first_build_never_overwrites_orphaned_keys_or_corrupt_metadata() {
    let root = project();
    fs::create_dir_all(root.path().join(DIRECTORY).join("keys")).unwrap();
    assert!(prepare(root.path(), &BTreeMap::new()).is_err());
    assert!(load(root.path()).unwrap().0.is_none());
    let damaged = project();
    let record = folder(damaged.path()).unwrap().join(STATE);
    fs::write(&record, b"{broken").unwrap();
    assert!(prepare(damaged.path(), &BTreeMap::new()).is_err());
    assert_eq!(fs::read(record).unwrap(), b"{broken");
}

#[test]
fn existing_signer_is_not_replaced_when_its_key_is_missing() {
    let root = project();
    let mut original = fresh(root.path()).unwrap();
    original.signer = Some(Signer {
        id: Uuid::new_v4().to_string(), password: "fixture-password".into(),
        certificate_sha256: "a".repeat(64), keystore_sha256: "b".repeat(64),
    });
    save(root.path(), &original).unwrap();
    assert!(prepare(root.path(), &BTreeMap::new()).is_err());
    assert!(original == load(root.path()).unwrap().0.unwrap());
    assert!(!root.path().join(DIRECTORY).join("keys").exists());
}

#[test]
fn automatic_initialization_respects_the_project_release_lock() {
    let root = project();
    let _held = lock(root.path()).unwrap();
    assert!(prepare(root.path(), &BTreeMap::new()).is_err());
    assert!(!root.path().join(DIRECTORY).join(STATE).exists());
}

#[test]
fn copying_the_record_preserves_identity_at_another_path() {
    let first = project();
    let second = project();
    let a = manage(
        first.path(),
        request(first.path(), "", ReleaseAction::Initialize),
    )
    .unwrap();
    fs::create_dir(second.path().join(DIRECTORY)).unwrap();
    fs::copy(
        first.path().join(DIRECTORY).join(STATE),
        second.path().join(DIRECTORY).join(STATE),
    )
    .unwrap();
    let b = manage(
        second.path(),
        request(second.path(), "", ReleaseAction::Inspect),
    )
    .unwrap();
    assert_eq!(a.mod_id, b.mod_id);
    assert_eq!(a.application_id, b.application_id);
}

#[test]
fn rejects_stale_etags_and_version_rollback() {
    let root = project();
    let initial = manage(
        root.path(),
        request(root.path(), "", ReleaseAction::Initialize),
    )
    .unwrap();
    let change = || ReleaseAction::Update {
        version_name: "2.0".into(),
        next_version_code: 20,
        reviewed_content: None,
    };
    let updated = manage(root.path(), request(root.path(), &initial.etag, change())).unwrap();
    assert!(manage(root.path(), request(root.path(), &initial.etag, change())).is_err());
    assert!(manage(
        root.path(),
        request(
            root.path(),
            &updated.etag,
            ReleaseAction::Update {
                version_name: "1.0".into(),
                next_version_code: 1,
                reviewed_content: None,
            }
        )
    )
    .is_err());
}

#[test]
fn damaged_record_is_visible_but_cannot_be_reinitialized() {
    let root = project();
    manage(
        root.path(),
        request(root.path(), "", ReleaseAction::Initialize),
    )
    .unwrap();
    fs::write(root.path().join(DIRECTORY).join(STATE), b"{broken").unwrap();
    let damaged = manage(
        root.path(),
        request(root.path(), "", ReleaseAction::Inspect),
    )
    .unwrap();
    assert!(damaged.record_error.is_some());
    assert!(!damaged.etag.is_empty());
    assert!(manage(
        root.path(),
        request(root.path(), &damaged.etag, ReleaseAction::Initialize)
    )
    .is_err());
}

#[test]
fn branch_changes_identity_without_removing_previous_record() {
    let root = project();
    let initial = manage(
        root.path(),
        request(root.path(), "", ReleaseAction::Initialize),
    )
    .unwrap();
    let branch = manage(
        root.path(),
        request(root.path(), &initial.etag, ReleaseAction::Fork),
    )
    .unwrap();
    assert_ne!(initial.mod_id, branch.mod_id);
    assert!(fs::read_dir(root.path().join(DIRECTORY))
        .unwrap()
        .any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("previous-")));
}

#[test]
fn resource_changes_use_current_content_without_acknowledgement() {
    let root = project();
    let assets = root.path().join("app/src/main/assets");
    fs::create_dir_all(&assets).unwrap();
    let resource = assets.join("scenario.xml");
    fs::write(&resource, "<scenario id='1'/>").unwrap();
    let initial = manage(
        root.path(),
        request(root.path(), "", ReleaseAction::Initialize),
    )
    .unwrap();
    let (state, _) = load(root.path()).unwrap();
    let mut state = state.unwrap();
    state.last_content = Some(initial.content_fingerprint.clone());
    save(root.path(), &state).unwrap();
    fs::remove_file(resource).unwrap();
    let changed = view(root.path(), None).unwrap();
    assert_ne!(changed.content_fingerprint, initial.content_fingerprint);
    assert!(!changed.compatibility_review_required);
    let updated = manage(
        root.path(),
        request(
            root.path(),
            &changed.etag,
            ReleaseAction::Update {
                version_name: "1.1".into(),
                next_version_code: 2,
                reviewed_content: Some(initial.content_fingerprint),
            },
        ),
    )
    .unwrap();
    assert_eq!(updated.version_name, "1.1");
    assert!(!updated.compatibility_review_required);
    assert_eq!(updated.content_fingerprint, changed.content_fingerprint);
}

#[test]
fn validates_package_boundaries_and_android_version_limit() {
    let root = project();
    let mut release = fresh(root.path()).unwrap();
    release.suffix = ".mod../../other".into();
    assert!(validate(&release).is_err());
    release.suffix = "".into();
    assert!(validate(&release).is_ok());
    release.next_version_code = 2_100_000_002;
    assert!(validate(&release).is_err());
}
