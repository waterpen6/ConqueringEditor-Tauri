use super::*;


pub fn load_map_migration_source(
    assets: &Path,
    map_id: u32,
    scratch: &Path,
) -> Result<Option<CanonicalMap>, CommandError> {
    let area_name = format!("area{map_id}.bin");
    match fs::symlink_metadata(assets.join(&area_name)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid(format!("无法检查原地图：{error}"))),
        Ok(_) => {}
    }
    let mut core = inventory::CoreFiles::default();
    core.area = Some(area_name.clone());
    core.mark = Some(format!("areamark{map_id}.raw"));
    for (name, slot) in [
        (format!("adjion{map_id}.bin"), &mut core.adjacency),
        (format!("adjoin{map_id}.bin"), &mut core.adjacency_alias),
        (format!("areatax{map_id}.xml"), &mut core.tax),
    ] {
        match fs::symlink_metadata(assets.join(&name)) {
            Ok(_) => *slot = Some(name),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Err(error) => return Err(invalid(format!("无法检查地图资源 {name}：{error}"))),
        }
    }
    for name in core.area.iter().chain(&core.mark).chain(&core.adjacency)
        .chain(&core.adjacency_alias).chain(&core.tax) {
        let metadata = fs::symlink_metadata(assets.join(name))
            .map_err(|error| invalid(format!("无法读取地图资源 {name}：{error}")))?;
        #[cfg(windows)]
        let linked = { use std::os::windows::fs::MetadataExt; metadata.file_attributes() & 0x400 != 0 };
        #[cfg(not(windows))]
        let linked = false;
        if linked || metadata.file_type().is_symlink() || !metadata.is_file()
            || metadata.len() > crate::native_package::MAX_ENTRY_BYTES {
            return Err(invalid(format!("原地图资源不是受支持的普通文件：{name}")));
        }
    }
    let geometry = inspect_geometry(assets, map_id, &core)?;
    let adjacency = fs::read(assets.join(core.adjacency_source()?))
        .map_err(|error| invalid(format!("无法读取原地图邻接：{error}")))?;
    crate::native_adjacency::decode_native_adjacency(&adjacency, geometry.area_count, false)?;
    let tax = match &core.tax {
        Some(name) => core::normalize_source_area_tax(map_id, geometry.area_count,
            &fs::read(assets.join(name)).map_err(|error| invalid(error.to_string()))?)?.0,
        None => crate::canonical_map::encode_zero_native_area_tax(map_id, geometry.area_count)?,
    };
    fs::create_dir_all(scratch).map_err(|error| invalid(error.to_string()))?;
    for (name, bytes) in [
        (area_name, geometry.normalized_area),
        (format!("adjion{map_id}.bin"), adjacency),
        (format!("areamark{map_id}.raw"), fs::read(assets.join(core.mark.as_ref().unwrap()))
            .map_err(|error| invalid(error.to_string()))?),
        (format!("areatax{map_id}.xml"), tax),
    ] {
        support::write_new_file(&scratch.join(name), &bytes)?;
    }
    let descriptor = NativePackageMapManifestV3 {
        map_id, name: format!("地图 {map_id}"), width: geometry.width, height: geometry.height,
        grid_size: geometry.grid_size, area_count: geometry.area_count, source_map_included: false,
        compatibility: Some(NativePackageMapCompatibilityV4 {
            directed_adjacency: true, signed_economy: true,
            unmapped_area_ids: geometry.unmapped_area_ids,
            source_area_type_tokens: BTreeMap::new(), runtime_visuals_mode: None,
            wrap_x: geometry.wrap_x, runtime_visuals_complete: false,
        }),
        files: NativePackageFileInventoryV3 {
            native: Vec::new(), runtime: Vec::new(), metadata: Vec::new(),
            editor_assets: Vec::new(), source: None,
        },
    };
    
    let canonical_scratch = fs::canonicalize(scratch)
        .map_err(|error| invalid(format!("无法解析地图迁移临时目录：{error}")))?;
    load_runtime_canonical_map(&canonical_scratch, &descriptor).map(Some)
}
