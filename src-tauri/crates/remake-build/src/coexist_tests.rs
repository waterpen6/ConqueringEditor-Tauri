use super::*;

fn project() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    for (name, content) in [
        ("settings.gradle", "include ':app'"),
        ("app/build.gradle", "plugins { id 'com.android.application' }"),
        ("gradle/wrapper/gradle-wrapper.properties", "distributionUrl=file:///gradle.zip"),
        ("ids-coexist.txt", "com.example.game.coexist:string/name = 0x7f010001"),
    ] {
        let path = directory.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let root = fs::canonicalize(directory.path()).unwrap();
    (directory, root)
}

#[test]
fn identical_projects_at_different_locations_keep_native_caches_isolated() {
    let (_a, a) = project();
    let (_b, b) = project();
    let key = |root| coexist_cache_key(root, &BTreeMap::new(), ".modone", BuildTargetAbi::Universal).unwrap();
    assert_ne!(key(&a), key(&b));
    assert_eq!(key(&a), key(&a));
}

#[test]
fn changing_runtime_identity_abi_or_toolchain_does_not_reuse_foreign_outputs() {
    let (_directory, root) = project();
    let environment = BTreeMap::from([("JAVA_HOME".into(), root.join("jdk-a"))]);
    let base = coexist_cache_key(&root, &environment, ".modone", BuildTargetAbi::Universal).unwrap();
    assert_ne!(base, coexist_cache_key(&root, &environment, ".modtwo", BuildTargetAbi::Universal).unwrap());
    assert_ne!(base, coexist_cache_key(&root, &environment, ".modone", BuildTargetAbi::parse("x86").unwrap()).unwrap());
    let other = BTreeMap::from([("JAVA_HOME".into(), root.join("jdk-b"))]);
    assert_ne!(base, coexist_cache_key(&root, &other, ".modone", BuildTargetAbi::Universal).unwrap());
}

#[test]
fn changing_old_project_build_contract_invalidates_its_cache() {
    let (_directory, root) = project();
    let key = || coexist_cache_key(&root, &BTreeMap::new(), ".modone", BuildTargetAbi::Universal).unwrap();
    let original = key();
    fs::write(root.join("app/build.gradle"), "plugins { id 'com.android.application' }; android { minSdkVersion 19 }").unwrap();
    assert_ne!(original, key());
    let configured = key();
    fs::write(root.join("ids-coexist.txt"), "com.other.game.coexist:string/name = 0x7f010001").unwrap();
    assert_ne!(configured, key());
}
