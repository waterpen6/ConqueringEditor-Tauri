use std::{collections::{BTreeMap, BTreeSet}, fs, io::Write, path::{Component, Path, PathBuf}};
use domain::CommandError;
use serde_json::{json, Value};
use crate::{ProjectArtifactContract, native_package::map_entry_byte_limit};

pub const MAP_VISUAL_COMPATIBILITY_VERSION: u64 = 4;


pub fn same_authored_files_after_visual_compatibility(left: &Path, right: &Path, ids: &BTreeSet<u32>) -> Result<bool, CommandError> {
    let authored = |root: &Path| -> Result<BTreeSet<String>, CommandError> {
        Ok(crate::native_package::working_copy_inventory(root)?.into_iter().filter(|name|
            name != "manifest.json" && !compatibility_asset_path(name, ids)
                && !ids.iter().any(|id| runtime_name(name, *id))).collect())
    };
    let names = authored(left)?;
    if names != authored(right)? { return Ok(false); }
    for name in names { if read(left, &name)? != read(right, &name)? { return Ok(false); } }
    let normalize = |root: &Path| -> Result<Value, CommandError> {
        let mut manifest: Value = serde_json::from_slice(&read(root, "manifest.json")?).map_err(io)?;
        if let Some(maps) = manifest["maps"].as_array_mut() {
            for map in maps {
                let Some(id) = map_number(&map["mapId"]).and_then(|id| u32::try_from(id).ok()) else { continue; };
                if !ids.contains(&id) { continue; }
                
                
                for field in ["runtime", "metadata", "editorAssets"] {
                    if let Some(names) = map["files"][field].as_array_mut() {
                        names.retain(|name| !name.as_str().is_some_and(|name|
                            compatibility_asset_path(name, ids) || runtime_name(name, id)));
                        names.sort_by_key(Value::to_string);
                    }
                }
            }
        }
        Ok(manifest)
    };
    Ok(normalize(left)? == normalize(right)?)
}

pub(crate) fn compatibility_asset_path(name: &str, map_ids: &BTreeSet<u32>) -> bool {
    map_ids.iter().any(|id| name == format!("maps/{id}/native-visuals.json")
        || name.starts_with(&format!("maps/{id}/native-source/")))
}

pub fn map_visual_compatibility_versions(root: &Path, contract: &ProjectArtifactContract) -> Result<BTreeSet<u32>, CommandError> {
    let ids = match contract {
        ProjectArtifactContract::Native(native) => native.maps().iter().map(|map| map.map_id).collect::<Vec<_>>(),
        ProjectArtifactContract::Wc2(wc2) => wc2.maps().iter().map(|map| map.map_id).collect(),
    };
    let mut result = BTreeSet::new();
    for id in ids {
        
        
        if metadata(root, contract, id)?.is_some_and(|source| source["rendererVersion"].as_u64().is_some_and(|v| v >= 3)) {
            result.insert(id);
        }
    }
    Ok(result)
}

impl ProjectArtifactContract {
    
    
    pub fn same_project_identity_after_visual_compatibility(&self, other: &Self, map_ids: &BTreeSet<u32>) -> bool {
        match (self, other) {
            (Self::Native(left), Self::Native(right)) => {
                let normalize = |contract: &crate::NativePackageContract| {
                    let mut contract = contract.clone();
                    let strip = |maps: &mut Vec<crate::NativePackageMapManifestV3>| {
                        for map in maps.iter_mut().filter(|map| map_ids.contains(&map.map_id)) {
                            map.files.runtime.retain(|name| !runtime_name(name, map.map_id));
                            map.files.metadata.retain(|name| !compatibility_asset_path(name, map_ids));
                            map.files.editor_assets.retain(|name| !compatibility_asset_path(name, map_ids));
                        }
                    };
                    match &mut contract {
                        crate::NativePackageContract::V3 { manifest, .. } => strip(&mut manifest.maps),
                        crate::NativePackageContract::Legacy { manifest, entry_names } => {
                            strip(&mut manifest.maps);
                            entry_names.retain(|name| !compatibility_asset_path(name, map_ids)
                                && !map_ids.iter().any(|id| runtime_name(name, *id)));
                            if let Some(maps) = manifest.raw["maps"].as_array_mut() {
                                for map in maps.iter_mut().filter(|map| map_number(&map["mapId"]).is_some_and(|id| map_ids.contains(&(id as u32)))) {
                                    if let Some(map) = map.as_object_mut() { map.remove("files"); }
                                }
                            }
                        }
                    }
                    contract
                };
                normalize(left).same_project_identity(&normalize(right))
            }
            (Self::Wc2(left), Self::Wc2(right)) => left.same_project_identity_after_visual_compatibility(right, map_ids),
            _ => false,
        }
    }
}
fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("MAP_VISUAL_COMPATIBILITY_INVALID", message, false)
}
fn io(error: impl std::fmt::Display) -> CommandError { invalid(error.to_string()) }
fn read(root: &Path, name: &str) -> Result<Vec<u8>, CommandError> {
    relative(name)?;
    let path = root.join(name);
    let metadata = fs::symlink_metadata(&path).map_err(io)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > map_entry_byte_limit(name)
        || !fs::canonicalize(&path).map_err(io)?.starts_with(fs::canonicalize(root).map_err(io)?) {
        return Err(invalid("地图兼容资源越界或超出格式限制"));
    }
    fs::read(path).map_err(io)
}
fn relative(name: &str) -> Result<(), CommandError> {
    if name.is_empty() || name.contains(['\\', ':']) || Path::new(name).components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(invalid("地图兼容资源路径无效"));
    }
    Ok(())
}
fn map_node(value: &Value, map_id: u32) -> Result<&Value, CommandError> {
    value.get("maps").and_then(Value::as_array).and_then(|maps| maps.iter().find(|map| map_number(&map["mapId"]) == Some(map_id.into())))
        .ok_or_else(|| invalid("地图兼容转换目标不存在"))
}
fn map_number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str().filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))?.parse().ok())
}
fn metadata(root: &Path, contract: &ProjectArtifactContract, map_id: u32) -> Result<Option<Value>, CommandError> {
    if let ProjectArtifactContract::Native(contract) = contract {
        let map = contract.maps().iter().find(|map| map.map_id == map_id).ok_or_else(|| invalid("地图不存在"))?;
        let path = format!("maps/{map_id}/native-visuals.json");
        if !map.files.metadata.contains(&path) { return Ok(None); }
        Ok(Some(serde_json::from_slice(&read(root, &path)?).map_err(io)?))
    } else {
        let project: Value = serde_json::from_slice(&read(root, "project.json")?).map_err(io)?;
        Ok(map_node(&project, map_id)?.get("nativeVisuals").filter(|value| !value.is_null()).cloned())
    }
}
pub fn map_visual_compatibility_needed(root: &Path, contract: &ProjectArtifactContract, map_id: u32) -> Result<bool, CommandError> {
    let Some(source) = metadata(root, contract, map_id)? else {
        if let ProjectArtifactContract::Native(native) = contract {
            let map = native.maps().iter().find(|map| map.map_id == map_id).ok_or_else(|| invalid("地图不存在"))?;
            let baseline = format!("maps/{map_id}/editor-project.json");
            if map.files.metadata.contains(&baseline) {
                let baseline: Value = serde_json::from_slice(&read(root, &baseline)?).map_err(io)?;
                return Ok(baseline["rendererVersion"].as_u64().is_some_and(|version| version < MAP_VISUAL_COMPATIBILITY_VERSION));
            }
            return Ok(false);
        }
        return Ok(false);
    };
    crate::native_visual_source::recovery_source(&source)?;
    Ok(source["artworkRepairVersion"].as_u64() == Some(1)
        || source["rendererVersion"].as_u64().is_some_and(|version| version < MAP_VISUAL_COMPATIBILITY_VERSION))
}


pub fn write_map_visual_compatibility_input(root: &Path, contract: &ProjectArtifactContract, map_id: u32,
    target: &Path) -> Result<(), CommandError> {
    let (header, mut document, mut names, list) = match contract {
        ProjectArtifactContract::Native(native) => {
            let map = native.maps().iter().find(|map| map.map_id == map_id).ok_or_else(|| invalid("地图不存在"))?;
            let document: Value = serde_json::from_slice(&read(root, "manifest.json")?).map_err(io)?;
            let names = if native.is_legacy() {
                native.entry_names().iter().filter(|name| crate::native_package_legacy::legacy_file_map_id(name) == Some(map_id)).cloned().collect()
            } else {
                map.files.native.iter().chain(&map.files.runtime).chain(&map.files.metadata)
                    .chain(&map.files.editor_assets).chain(map.files.source.iter()).cloned().collect::<BTreeSet<_>>()
            };
            ("manifest.json", document, names, Some(crate::encode_native_map_list_for_manifests(&[map.clone()])?))
        }
        ProjectArtifactContract::Wc2(wc2) => {
            let document: Value = serde_json::from_slice(&read(root, "project.json")?).map_err(io)?;
            let prefix = format!("maps/{map_id}/");
            let names = wc2.entry_names().into_iter().filter(|name| !name.starts_with("maps/") || name.starts_with(&prefix)).collect();
            ("project.json", document, names, None)
        }
    };
    let map = map_node(&document, map_id)?.clone();
    document["maps"] = json!([map]);
    if contract.is_native() { document["mapIds"] = json!([map_id]); }
    else { document["activeMapId"] = json!(map_id); }
    names.remove(header); names.remove("maplist.xml");
    let output = fs::OpenOptions::new().create_new(true).write(true).open(target).map_err(io)?;
    let mut zip = zip::ZipWriter::new(output);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file(header, options).map_err(io)?;
    zip.write_all(&serde_json::to_vec(&document).map_err(io)?).map_err(io)?;
    if let Some(bytes) = list { zip.start_file("maplist.xml", options).map_err(io)?; zip.write_all(&bytes).map_err(io)?; }
    for name in names {
        zip.start_file(&name, options).map_err(io)?;
        zip.write_all(&read(root, &name)?).map_err(io)?;
    }
    zip.finish().map_err(io)?.sync_all().map_err(io)
}

pub enum MapVisualUpgradeFile { Bytes(Vec<u8>), Source(PathBuf) }
pub struct MapVisualUpgradeFiles {
    pub writes: BTreeMap<String, MapVisualUpgradeFile>,
    pub removals: BTreeSet<String>,
}
fn source_entries(source: &Value, result: &mut BTreeSet<String>) -> Result<(), CommandError> {
    let grid = source["areaIdsFile"].as_str().ok_or_else(|| invalid("兼容视觉源缺少网格"))?;
    relative(grid)?; result.insert(grid.into());
    for file in source["files"].as_array().ok_or_else(|| invalid("兼容视觉源缺少文件清单"))? {
        let name = file["file"].as_str().ok_or_else(|| invalid("兼容视觉源文件无效"))?;
        relative(name)?; result.insert(name.into());
    }
    if let Some(original) = crate::native_visual_source::recovery_source(source)? { source_entries(original, result)?; }
    Ok(())
}
fn runtime_name(name: &str, id: u32) -> bool {
    if name == format!("mapannotations{id}.xml") { return true; }
    let (stem, extension) = if let Some(stem) = name.strip_suffix(".pvr.ccz") { (stem, "pvr.ccz") }
        else if let Some(parts) = name.rsplit_once('.') { parts } else { return false; };
    let image = matches!(extension, "png" | "webp" | "pkm" | "pvr" | "pvr.ccz");
    let suffix = stem.strip_prefix(&format!("map{id}_")).filter(|_| image)
        .or_else(|| stem.strip_prefix(&format!("m{id}_zone")).filter(|_| image || extension == "xml"));
    suffix.is_some_and(|s| !s.is_empty() && s.trim_end_matches("@2x").bytes().all(|b| b.is_ascii_digit() || b == b'_'))
}


pub fn prepare_map_visual_compatibility_files(root: &Path, contract: &ProjectArtifactContract, map_id: u32,
    source: Value, entries: &BTreeMap<String, PathBuf>) -> Result<MapVisualUpgradeFiles, CommandError> {
    if source["mapId"].as_u64() != Some(map_id.into()) || source["rendererVersion"].as_u64() != Some(MAP_VISUAL_COMPATIBILITY_VERSION) {
        return Err(invalid("兼容转换结果的目标或版本不一致"));
    }
    let mut expected = BTreeSet::new(); source_entries(&source, &mut expected)?;
    if expected != entries.keys().cloned().collect() || expected.iter().any(|name| !name.starts_with("native-source/")) {
        return Err(invalid("兼容转换结果的资源清单不一致"));
    }
    let prefix = format!("maps/{map_id}/");
    let mut writes = entries.iter().map(|(name, path)| (format!("{prefix}{name}"), MapVisualUpgradeFile::Source(path.clone()))).collect::<BTreeMap<_, _>>();
    let mut old = BTreeSet::new();
    if let Some(previous) = metadata(root, contract, map_id)? { source_entries(&previous, &mut old)?; }
    let mut removals = old.difference(&expected).map(|name| format!("{prefix}{name}")).collect::<BTreeSet<_>>();
    match contract {
        ProjectArtifactContract::Native(native) => {
            let original = native.maps().iter().find(|map| map.map_id == map_id).ok_or_else(|| invalid("地图不存在"))?;
            for (field, value) in [("width", original.width as u64), ("height", original.height as u64), ("gridSize", original.grid_size as u64)] {
                if source[field].as_u64() != Some(value) { return Err(invalid("兼容转换不能改变地图尺寸")); }
            }
            let grid = source["areaIdsFile"].as_str().unwrap();
            let mark = read(root, &format!("areamark{map_id}.raw"))?;
            if fs::read(&entries[grid]).map_err(io)? != mark[8..] { return Err(invalid("兼容转换不能改变地块归属网格")); }
            let metadata_path = format!("{prefix}native-visuals.json");
            let mut descriptor = original.clone();
            descriptor.files.editor_assets.retain(|name| !old.contains(name.strip_prefix(&prefix).unwrap_or(name)));
            descriptor.files.editor_assets.extend(expected.iter().map(|name| format!("{prefix}{name}")));
            if !descriptor.files.metadata.contains(&metadata_path) { descriptor.files.metadata.push(metadata_path.clone()); }
            let mut runtime = Vec::new();
            for file in source["files"].as_array().unwrap() {
                let name = file["name"].as_str().ok_or_else(|| invalid("兼容运行资源名称无效"))?;
                if !runtime_name(name, map_id) { return Err(invalid(format!("兼容转换包含非视觉运行文件：{name}"))); }
                if runtime.iter().any(|existing| existing == name) { return Err(invalid("兼容运行资源重复")); }
                runtime.push(name.to_owned());
                writes.insert(name.into(), MapVisualUpgradeFile::Source(entries[file["file"].as_str().unwrap()].clone()));
            }
            for name in &original.files.runtime {
                if runtime_name(name, map_id) && !runtime.contains(name) { removals.insert(name.clone()); }
                else if !runtime.contains(name) { runtime.push(name.clone()); }
            }
            descriptor.files.runtime = runtime;
            writes.insert(metadata_path, MapVisualUpgradeFile::Bytes(serde_json::to_vec(&source).map_err(io)?));
            let read_result = |name: &str| match writes.get(name) {
                Some(MapVisualUpgradeFile::Bytes(bytes)) => Ok(bytes.clone()),
                Some(MapVisualUpgradeFile::Source(path)) => fs::read(path).map_err(io),
                None => read(root, name),
            };
            crate::native_visual_source::validate_native_visual_source(&descriptor, read_result)?;
            let mut manifest: Value = serde_json::from_slice(&read(root, "manifest.json")?).map_err(io)?;
            let target = manifest["maps"].as_array_mut().unwrap().iter_mut().find(|map| map_number(&map["mapId"]) == Some(map_id.into())).unwrap();
            
            
            if !native.is_legacy() {
                let files = serde_json::to_value(descriptor.files).map_err(io)?;
                if !target["files"].is_object() { target["files"] = json!({}); }
                for (key, value) in files.as_object().unwrap() { target["files"][key] = value.clone(); }
            }
            writes.insert("manifest.json".into(), MapVisualUpgradeFile::Bytes(serde_json::to_vec(&manifest).map_err(io)?));
        }
        ProjectArtifactContract::Wc2(_) => {
            let mut project: Value = serde_json::from_slice(&read(root, "project.json")?).map_err(io)?;
            let map = project["maps"].as_array_mut().unwrap().iter_mut().find(|map| map["mapId"].as_u64() == Some(map_id.into())).ok_or_else(|| invalid("地图不存在"))?;
            let grid = map["areaIdsFile"].as_str().ok_or_else(|| invalid("源工程缺少地块网格"))?;
            if fs::read(&entries[source["areaIdsFile"].as_str().unwrap()]).map_err(io)? != read(root, grid)? {
                return Err(invalid("兼容转换不能改变地块归属网格"));
            }
            for field in ["width", "height", "gridSize"] {
                if source[field] != map[field] { return Err(invalid("兼容转换不能改变地图几何")); }
            }
            
            if source["wrapX"].as_bool() != Some(map["wrapX"] != Value::Bool(false)) {
                return Err(invalid("兼容转换不能改变地图循环方式"));
            }
            map["nativeVisuals"] = source;
            writes.insert("project.json".into(), MapVisualUpgradeFile::Bytes(serde_json::to_vec(&project).map_err(io)?));
        }
    }
    Ok(MapVisualUpgradeFiles { writes, removals })
}
