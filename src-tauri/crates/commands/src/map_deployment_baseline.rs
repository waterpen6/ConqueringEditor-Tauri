use super::*;

fn map_files(map: &NativePackageMapManifestV3) -> BTreeSet<&str> {
    map.files
        .native
        .iter()
        .chain(&map.files.runtime)
        .chain(&map.files.metadata)
        .chain(&map.files.editor_assets)
        .chain(map.files.source.iter())
        .map(String::as_str)
        .collect()
}

pub(super) fn changed_map_ids(imported: &ImportedPackage) -> Result<BTreeSet<u32>, CommandError> {
    if imported.working_copy_path == imported.deployed_working_copy_path {
        return Ok(BTreeSet::new());
    }
    let (baseline, _) = adapters::inspect_project_artifact_working_copy(
        &imported.deployed_working_copy_path,
        &imported.contract.format_name(),
    )?;
    let Some(current) = imported.contract.native_contract() else {
        return Ok(imported.maps.keys().copied().collect());
    };
    let mut changed = BTreeSet::new();
    for map in current.maps() {
        let Some(previous) = baseline.native_map(map.map_id) else {
            return Err(CommandError::new(
                "DEPLOYMENT_BASELINE_INVALID",
                "地图部署基线缺少来源地图",
                false,
            ));
        };
        if previous != map {
            changed.insert(map.map_id);
            continue;
        }
        for path in map_files(map) {
            let before = read_working_copy_file(
                &imported.deployed_working_copy_path,
                &imported.deployed_working_copy_path.join(path),
            )?;
            let after = read_working_copy_file(
                &imported.working_copy_path,
                &imported.working_copy_path.join(path),
            )?;
            if before != after {
                changed.insert(map.map_id);
                break;
            }
        }
    }
    Ok(changed)
}



pub(super) fn prepare_map_deployment_baseline(
    imported: &ImportedPackage,
    source_map_id: u32,
    working_copy_root: &Path,
    import_id: &str,
    operation_id: &str,
) -> Result<PathBuf, CommandError> {
    let remaining = changed_map_ids(imported)?
        .into_iter()
        .filter(|id| *id != source_map_id)
        .collect::<BTreeSet<_>>();
    if remaining.is_empty() {
        return Ok(imported.working_copy_path.clone());
    }
    let (baseline, baseline_maps) = adapters::inspect_project_artifact_working_copy(
        &imported.deployed_working_copy_path,
        &imported.contract.format_name(),
    )?;
    let mut manifest = imported
        .contract
        .native_contract()
        .and_then(|contract| contract.v3_manifest())
        .cloned()
        .ok_or_else(|| {
            CommandError::new(
                "DEPLOYMENT_BASELINE_INVALID",
                "多地图部署需要严格的原生地图清单",
                false,
            )
        })?;
    for map in &mut manifest.maps {
        if remaining.contains(&map.map_id) {
            *map = baseline
                .native_map(map.map_id)
                .cloned()
                .ok_or_else(|| CommandError::internal("部署基线缺少已验证地图"))?;
        }
    }
    let transaction = prepare_working_copy(
        &working_copy_root.join("versions").join(import_id),
        &format!("{operation_id}-deployed"),
    )?;
    for map in &manifest.maps {
        let source = if remaining.contains(&map.map_id) {
            &imported.deployed_working_copy_path
        } else {
            &imported.working_copy_path
        };
        for path in map_files(map) {
            write_atomic(
                &transaction.staging_root().join(path),
                &read_working_copy_file(source, &source.join(path))?,
            )?;
        }
    }
    let bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| CommandError::internal(format!("无法编码地图部署基线：{error}")))?;
    write_atomic(&transaction.staging_root().join("manifest.json"), &bytes)?;
    write_atomic(
        &transaction.staging_root().join("maplist.xml"),
        &adapters::encode_native_map_list_for_manifests(&manifest.maps)?,
    )?;
    let (_, maps) = adapters::inspect_project_artifact_working_copy(
        transaction.staging_root(),
        &imported.contract.format_name(),
    )?;
    let mut expected = imported.maps.clone();
    for map in baseline_maps {
        if remaining.contains(&map.map_id) {
            expected.insert(map.map_id, map);
        }
    }
    if maps
        .into_iter()
        .map(|map| (map.map_id, map))
        .collect::<BTreeMap<_, _>>()
        != expected
    {
        return Err(CommandError::new(
            "DEPLOYMENT_BASELINE_INVALID",
            "逐图部署基线与已验证的地图状态不一致",
            false,
        ));
    }
    transaction.commit()
}
