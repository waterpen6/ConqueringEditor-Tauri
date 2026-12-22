use std::{collections::{BTreeMap, BTreeSet}, fs, path::PathBuf};
use adapters::*;
use domain::CanonicalDirectedEdge;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 3, "legacy-map-upgrade <source-assets> <new-output> <wrap-x:true|false|preserve>");
    let source = PathBuf::from(&args[0]);
    let output = PathBuf::from(&args[1]);
    let wrap_override = if args[2] == "preserve" { None }
        else { Some(args[2].parse::<bool>().expect("explicit wrap evidence required")) };
    assert!(!output.exists(), "refusing to replace prior migration");
    fs::create_dir_all(output.join("native")).unwrap();
    let native = fs::canonicalize(output.join("native")).unwrap();
    let imported = extract_native_source(&source, &native).unwrap();
    fs::write(output.join("import-warnings.json"), serde_json::to_vec_pretty(&imported.warnings).unwrap()).unwrap();
    for warning in &imported.warnings {
        eprintln!("{}: {}", warning.code, warning.message);
    }
    let mut manifest = imported.contract.v3_manifest().expect("versioned native package").clone();
    let originals = load_native_package_working_copy(&native, &manifest).unwrap();
    let mut expected = originals.clone();
    let mut receipts = Vec::new();
    for map in &mut expected {
        let runtime = map.adjacency.clone();
        let mut physical: BTreeMap<u32, BTreeSet<u32>> = runtime.iter()
            .map(|(&id, row)| (id, row.iter().copied().collect())).collect();
        let mut directions = Vec::new();
        for (&from, row) in &runtime {
            for &to in row {
                if !runtime[&to].contains(&from) {
                    physical.get_mut(&to).unwrap().insert(from);
                    directions.push(CanonicalDirectedEdge { from, to });
                }
            }
        }
        directions.sort_unstable();
        map.adjacency = physical.into_iter().map(|(id,row)| (id,row.into_iter().collect())).collect();
        map.one_way_edges = directions;
        if let Some(wrap) = wrap_override {
            map.wrap_x = Some(wrap);
        }
        let topology = encode_native_topology_state(map, &map.blocked_edges).unwrap();
        let forbidden: BTreeSet<_> = map.one_way_edges.iter().map(|edge| (edge.to, edge.from)).collect();
        for (&from, row) in &runtime {
            let effective: BTreeSet<_> = map.adjacency[&from].iter().copied()
                .filter(|to| !forbidden.contains(&(from,*to))).collect();
            assert_eq!(effective, row.iter().copied().collect(), "runtime passage rules must remain identical");
        }
        fs::write(native.join(topology.adjacency_relative_path), topology.adjacency_json).unwrap();
        let descriptor = manifest.maps.iter_mut().find(|m| m.map_id == map.map_id).unwrap();
        let compatibility = descriptor.compatibility.get_or_insert_with(|| NativePackageMapCompatibilityV4 {
            directed_adjacency: false, signed_economy: false, unmapped_area_ids: Vec::new(),
            source_area_type_tokens: BTreeMap::new(), runtime_visuals_mode: None,
            wrap_x: None, runtime_visuals_complete: true,
        });
        compatibility.directed_adjacency = false;
        compatibility.wrap_x = map.wrap_x;
        receipts.push(serde_json::json!({"mapId":map.map_id,"areaIdsPreserved":map.areas.len(),
            "directedLinksPreserved":map.one_way_edges.len(),"runtimeAdjacencyUnchanged":true,
            "wrapX":map.wrap_x,"unmappedAreaIds":descriptor.unmapped_area_ids()}));
    }
    fs::write(native.join("manifest.json"), serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    assert_eq!(load_verified_native_package_working_copy(&native, &manifest).unwrap(), expected);
    fs::create_dir(output.join("sidecars")).unwrap();
    for descriptor in &manifest.maps {
        let bytes = encode_editor_map_sidecar(&native, descriptor, descriptor.map_id).unwrap();
        fs::write(output.join("sidecars").join(editor_map_sidecar_name(descriptor.map_id)), bytes).unwrap();
    }
    fs::write(output.join("topology-receipt.json"), serde_json::to_vec_pretty(&serde_json::json!({
        "schemaVersion":1,"source":source,"independentReadback":true,"maps":receipts
    })).unwrap()).unwrap();
    println!("{}",output.display());
}
