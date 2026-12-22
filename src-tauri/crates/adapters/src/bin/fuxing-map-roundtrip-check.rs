use adapters::*;
use std::{collections::BTreeSet, fs, path::PathBuf};

fn main() {
    let work=PathBuf::from(std::env::args().nth(1).expect("task work directory"));
    let input=inspect_project_artifact_archive(&work.join("map-roundtrip-input.zip"),ArtifactKind::NativePackage).unwrap();
    let output=inspect_project_artifact_archive(&work.join("map-desktop-roundtrip.zip"),ArtifactKind::NativePackage).unwrap();
    assert!(!map_visual_compatibility_needed(&work.join("topology-upgrade/native"),&input.contract,1).unwrap());
    let fixture=work.join("mask-policy-fixture");
    assert!(!fixture.exists());
    fs::create_dir_all(fixture.join("maps/1")).unwrap();
    let ProjectArtifactContract::Native(NativePackageContract::V3 {manifest,..})=&output.contract else { panic!("v4 native map required") };
    let mut manifest=manifest.clone();
    let metadata="maps/1/native-visuals.json".to_owned();
    if !manifest.maps[0].files.metadata.contains(&metadata) {manifest.maps[0].files.metadata.push(metadata.clone());}
    let contract=ProjectArtifactContract::Native(NativePackageContract::V3 {manifest,entry_names:BTreeSet::new()});
    for (source,expected) in [(serde_json::json!({}),false),(serde_json::json!({"rendererVersion":1}),true),
        (serde_json::json!({"rendererVersion":2}),true),(serde_json::json!({"rendererVersion":3}),true),
        (serde_json::json!({"rendererVersion":4}),false),(serde_json::json!({"artworkRepairVersion":1}),true),
        (serde_json::json!({"artworkRepairVersion":2}),false)] {
        fs::write(fixture.join(&metadata),serde_json::to_vec(&source).unwrap()).unwrap();
        assert_eq!(map_visual_compatibility_needed(&fixture,&contract,1).unwrap(),expected,"{source}");
    }
    fs::write(fixture.join(&metadata),b"{\"rendererVersion\":0}").unwrap();
    assert!(map_visual_compatibility_needed(&fixture,&contract,1).is_err());
    println!("{}",serde_json::json!({"inputEntries":input.entry_count,"outputEntries":output.entry_count,
        "outputUncompressedBytes":output.total_uncompressed_bytes,"rustIndependentArchiveValidation":true,
        "originalAtlasBypass":true,"knownHistoricalRepairsRetained":true,"invalidVersionRejected":true}));
}
