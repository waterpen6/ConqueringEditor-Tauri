use std::{path::PathBuf, time::Instant};

use commands::WorkspaceService;
use domain::{CommandEnvelope, ImportArtifactPayload, OpenProjectPayload, API_VERSION};

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert_eq!(args.len(), 2, "usage: map-load-benchmark <isolated-project> <isolated-working-copies>");
    let project = PathBuf::from(&args[0]);
    let working = PathBuf::from(&args[1]);
    assert!(project.join(".map-load-benchmark-fixture").is_file(), "benchmark requires an isolated fixture");
    let start = Instant::now();
    let mut service = WorkspaceService::new(working);
    let mut last_message = String::new();
    let mut progress = |update: commands::WorkspaceOperationProgressUpdate| {
        if last_message != update.message {
            eprintln!("{} ms: {}", start.elapsed().as_millis(), update.message);
            last_message = update.message.to_owned();
        }
    };
    let opened = service.open_project_with_control(CommandEnvelope {
        api_version: API_VERSION,
        operation_id: format!("benchmark-open-{}", std::process::id()),
        expected_revision: None,
        payload: OpenProjectPayload { root_path: args[0].clone(), fresh: false },
    }, &|| false, &|| true, &mut progress).expect("open project");
    let open_ms = start.elapsed().as_millis();
    for warning in &opened.warnings {
        eprintln!("open warning: {}", warning.message);
    }
    let maps = opened.cached_artifacts.iter().find(|artifact| !artifact.maps.is_empty()).cloned();
    let restored = maps.is_some();
    let maps = maps.unwrap_or_else(|| service.import_artifact_with_control(CommandEnvelope {
        api_version: API_VERSION,
        operation_id: format!("benchmark-import-{}", std::process::id()),
        expected_revision: Some(opened.summary.revision),
        payload: ImportArtifactPayload {
            artifact_path: project.join("app/src/main/assets").to_string_lossy().into_owned(),
            format_hint: Some("native-source".into()),
        },
    }, &|| false, &|| true, &mut progress).expect("load maps").value);
    let data_ms = start.elapsed().as_millis();
    let mut visuals = Vec::new();
    for map in &maps.maps {
        let visual_start = Instant::now();
        let metadata = adapters::NativeMapVisualMetadata {
            map_id: map.map_id, width: map.width, height: map.height, area_count: map.area_count,
        };
        let root = std::path::Path::new(&maps.working_copy_path);
        let manifest = adapters::inspect_native_map_visual_manifest(root, &metadata).expect("visual manifest");
        let overview_bytes = manifest.overview.as_ref().map(|overview|
            adapters::read_native_map_visual_asset(root, &metadata, &overview.asset_key).expect("overview").len());
        visuals.push(serde_json::json!({ "mapId": map.map_id, "elapsedMs": visual_start.elapsed().as_millis(), "overviewBytes": overview_bytes }));
    }
    println!("{}", serde_json::json!({
        "project": args[0], "workingCopyPath": maps.working_copy_path, "openMs": open_ms, "totalMs": data_ms,
        "withOverviewsMs": start.elapsed().as_millis(), "visuals": visuals,
        "restored": restored, "maps": maps.maps.iter().map(|map| serde_json::json!({
            "mapId": map.map_id, "width": map.width, "height": map.height, "areaCount": map.area_count,
        })).collect::<Vec<_>>(),
    }));
}
