use std::{
    fs,
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn directory_and_apk_share_compatibility_conversion() {
    use image::ImageEncoder;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("native-container-parity-{}-{stamp}", std::process::id()));
    let assets = root.join("project/app/src/main/assets");
    fs::create_dir_all(&assets).unwrap();
    let mut area = 1i32.to_le_bytes().to_vec();
    for value in [0i32, 0, 16, 8, 0, 0, 0, 0, 0, 0, 2] {
        area.extend_from_slice(&value.to_le_bytes());
    }
    let mut adjacency = 1i32.to_le_bytes().to_vec();
    adjacency.extend_from_slice(&0i32.to_le_bytes());
    for _ in 0..16 { adjacency.extend_from_slice(&(-1i32).to_le_bytes()); }
    let mut mark = 2i32.to_le_bytes().to_vec();
    mark.extend_from_slice(&1i32.to_le_bytes());
    mark.extend_from_slice(&[0; 4]);
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        image::RgbaImage::from_pixel(512, 512, image::Rgba([80, 100, 120, 255])).as_raw(),
        512, 512, image::ExtendedColorType::Rgba8,
    ).unwrap();
    let files = [
        ("area1.bin", area),
        ("adjion1.bin", adjacency),
        ("areamark1.raw", mark),
        ("map1_1.png", png),
        ("areatax1.xml", b"<areas><area id='0' type='normal' tax='7' industry='3'/></areas>".to_vec()),
        ("maplist.xml", b"<maps><map id='1' name='Fixture' width='99' height='99' areas='99'/><map id='2' name='Stale'/></maps>".to_vec()),
    ];
    let apk = root.join("fixture.apk");
    let mut archive = zip::ZipWriter::new(fs::File::create(&apk).unwrap());
    for (name, bytes) in &files {
        fs::write(assets.join(name), bytes).unwrap();
        archive.start_file(format!("assets/{name}"), zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap();
    
    let migrated = adapters::load_map_migration_source(&assets, 1, &root.join("migration-output"))
        .unwrap().unwrap();
    assert_eq!(migrated.areas[&0].tax, 7);
    assert_eq!(migrated.areas[&0].industry, 3);
    assert_eq!(migrated.areas[&0].movement_cost, 1);
    assert_eq!(migrated.areas[&0].unit_capacity, 4);
    let directory_output = root.join("directory-output");
    let apk_output = root.join("apk-output");
    fs::create_dir(&directory_output).unwrap();
    fs::create_dir(&apk_output).unwrap();
    let directory = adapters::extract_native_source(&root.join("project"), &directory_output).unwrap();
    let packed = adapters::extract_native_source(&apk, &apk_output).unwrap();
    assert_eq!(directory.contract, packed.contract);
    assert_eq!(packed.report.source_kind, "apk");
    assert_eq!(directory.report.source_kind, "directory");
    assert_eq!(packed.contract.maps().len(), 1);
    assert!(packed.contract.maps()[0].runtime_visuals_complete());
    assert_eq!(packed.contract.maps()[0].width, 16);
    for operation in ["repair-incompatible-area-records", "rebuild-area-visuals-from-verified-grid"] {
        assert!(packed.report.converted_files.iter().any(|entry| entry.operation == operation));
    }
    let (_, left) = adapters::inspect_project_artifact_working_copy(&directory_output, directory.contract.format_name()).unwrap();
    let (_, right) = adapters::inspect_project_artifact_working_copy(&apk_output, packed.contract.format_name()).unwrap();
    assert_eq!(left, right);
}

#[test]
#[ignore = "Set NATIVE_SOURCE_COMPAT_WORKING_COPY to measure real viewport rendering"]
fn cached_large_map_viewports_match_original_pixels() {
    let root = PathBuf::from(std::env::var_os("NATIVE_SOURCE_COMPAT_WORKING_COPY").unwrap());
    let (_, maps) = adapters::inspect_project_artifact_working_copy(&root, "native-v4").unwrap();
    for map in maps {
        let geometry = adapters::NativeMapVisualGeometry::from(&map);
        let key = format!("{}:benchmark:{}", root.display(), map.map_id);
        let started = std::time::Instant::now();
        adapters::prepare_native_map_area_mask_cache(&root, &geometry, &key).unwrap();
        eprintln!("map {} atlas metadata preparation: {:?}", map.map_id, started.elapsed());
        for (dx, step) in [(0, 1), (512, 1), (256, 2)] {
            let region = domain::MapVisualAreaMaskRegion {
                left: map.width / 2 + dx,
                top: map.height / 2,
                width: 2048,
                height: 1024,
                sample_step: step,
            };
            let baseline_start = std::time::Instant::now();
            let expected = adapters::render_native_map_visual_area_mask_region(&root, &geometry, &region).unwrap();
            let baseline_time = baseline_start.elapsed();
            
            let cold = adapters::render_cached_native_map_area_mask_region(&root, &geometry, &region, &key).unwrap();
            assert_eq!(cold, expected);
            let start = std::time::Instant::now();
            let actual = adapters::render_cached_native_map_area_mask_region(&root, &geometry, &region, &key).unwrap();
            let cached_time = start.elapsed();
            eprintln!("map {} pan={} step={} original={:?} cached={:?}", map.map_id, dx, step, baseline_time, cached_time);
            assert_eq!(actual, expected);
            assert!(cached_time < baseline_time / 2, "warm cache must avoid repeated atlas preparation");
        }
        if map.width == 32000 && map.areas.len() == 30000 {
            let region = domain::MapVisualAreaMaskRegion {
                left: 0, top: 0, width: map.width, height: map.height, sample_step: 16,
            };
            let original = std::time::Instant::now();
            let expected = adapters::render_native_map_visual_area_mask_region(&root, &geometry, &region).unwrap();
            let original_time = original.elapsed();
            assert_eq!(adapters::render_cached_native_map_area_mask_region(&root, &geometry, &region, &key).unwrap(), expected);
            let started = std::time::Instant::now();
            let actual = adapters::render_cached_native_map_area_mask_region(&root, &geometry, &region, &key).unwrap();
            eprintln!("map {} full overview original={:?} cached={:?}", map.map_id, original_time, started.elapsed());
            assert_eq!(actual, expected);
            assert!(started.elapsed() < original_time / 2, "overview must retain compressed atlases within its byte budget");
        }
    }
}

#[test]
#[ignore = "Set NATIVE_SOURCE_COMPAT_WORKING_COPY to a normalized native-v4 working copy"]
fn normalized_package_exports_and_imports_again() {
    let source = PathBuf::from(std::env::var_os("NATIVE_SOURCE_COMPAT_WORKING_COPY").unwrap());
    let (contract, before) =
        adapters::inspect_project_artifact_working_copy(&source, "native-v4").unwrap();
    let adapters::ProjectArtifactContract::Native(native) = contract else {
        panic!("expected native package")
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "native-source-roundtrip-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir(&root).unwrap();
    let archive = root.join("compatible-maps.zip");
    adapters::write_native_package_contract_archive(&source, &native, &archive).unwrap();
    let restored = root.join("restored");
    fs::create_dir(&restored).unwrap();
    let inspected = adapters::extract_native_package_archive_any(&archive, &restored).unwrap();
    assert_eq!(inspected.contract, native);
    let after = adapters::load_verified_native_package_contract_working_copy(
        &restored,
        &inspected.contract,
    )
    .unwrap();
    assert_eq!(before, after);
    for map in inspected.contract.maps() {
        assert!(map.runtime_visuals_complete());
        assert!(!map.uses_area_mask_visuals());
        assert_eq!(
            adapters::native_map_requires_scaled_visuals(&source, map).unwrap(),
            adapters::native_map_requires_scaled_visuals(&restored, map).unwrap()
        );
    }
    eprintln!("Verified importable package: {}", archive.display());
}

#[test]
#[ignore = "Set NATIVE_SOURCE_COMPAT_FIXTURE to an external project; source is read-only"]
fn external_project_extracts_runtime_atlases() {
    let source = PathBuf::from(
        std::env::var_os("NATIVE_SOURCE_COMPAT_FIXTURE")
            .expect("NATIVE_SOURCE_COMPAT_FIXTURE is required"),
    );
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let destination = std::env::temp_dir().join(format!(
        "native-source-compat-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir(&destination).unwrap();
    eprintln!("Compatibility output: {}", destination.display());
    let result =
        adapters::extract_native_source_with_progress(&source, &destination, &mut |progress| {
            if matches!(
                progress.phase,
                adapters::NativeSourceProgressPhase::NormalizingMapCore
                    | adapters::NativeSourceProgressPhase::ConvertingAreaVisuals
                    | adapters::NativeSourceProgressPhase::Verifying
            ) {
                eprintln!("{progress:?}");
            }
            Ok(())
        })
        .unwrap();
    for warning in &result.warnings {
        eprintln!("{warning:?}");
    }
    for map in result.contract.maps() {
        eprintln!(
            "map={} areas={} runtime={} area_png={}",
            map.map_id,
            map.area_count,
            map.runtime_visuals_complete(),
            map.uses_area_mask_visuals()
        );
        assert!(
            map.runtime_visuals_complete(),
            "map {} must have complete runtime visuals",
            map.map_id
        );
        assert!(
            !map.uses_area_mask_visuals(),
            "map {} must not require a PNG-only runtime",
            map.map_id
        );
        assert!(adapters::native_map_requires_scaled_visuals(&destination, map).is_ok());
    }
}
