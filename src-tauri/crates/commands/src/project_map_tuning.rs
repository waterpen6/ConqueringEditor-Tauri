use super::*;

impl WorkspaceService {
    pub(super) fn prepare_map_management_tuning(&self, assets: &Path, removed: &BTreeSet<u32>,
        source: Option<&ImportedPackage>, additions: &[(NativePackageMapManifestV3, u32)])
        -> Result<BTreeMap<String, Vec<u8>>, CommandError> {
        if removed.is_empty() && additions.is_empty() { return Ok(BTreeMap::new()); }
        let resource = self.managed_resources.get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID);
        let root = resource.map_or(assets, |resource| resource.working_copy_path.as_path());
        let before = adapters::inspect_map_object_scale(root)?;
        let mut generated = adapters::generate_map_object_scale_with_visibility(before.army_scale_percent,
            before.building_scale_percent, before.construction_scale_percent.unwrap_or(before.building_scale_percent),
            before.flag_scale_percent, before.flags_only_with_armies)?;
        if let Some(original) = adapters::read_verified_map_object_scale_file(root, &before)? {
            generated = adapters::preserve_map_object_scale_extensions(&original, generated)?;
        }
        
        let retired = removed.iter().copied().chain(additions.iter().map(|(_, id)| *id)).collect::<BTreeSet<_>>();
        let patch = before.placements.keys().filter(|key| key.strip_prefix("area:")
            .and_then(|rest| rest.split(':').next()).and_then(|id| id.parse::<u32>().ok()).is_some_and(|id| retired.contains(&id)))
            .map(|key| (key.clone(), None)).collect();
        generated = adapters::patch_map_object_placements(generated, &patch)?;
        let mut files = BTreeMap::new();
        if let Some(source) = source {
            for (descriptor, target_id) in additions {
                let map = source.maps.get(&descriptor.map_id).ok_or_else(|| CommandError::internal("追加地图缺少规范数据"))?;
                let Some(trace) = adapters::read_map_roundtrip(&source.working_copy_path, map)? else { continue; };
                let mut target = map.clone(); target.map_id = *target_id;
                let mut report = domain::MapMigrationReport { map_id: *target_id, new_area_count: target.area_count(), ..Default::default() };
                generated = adapters::import_map_object_placements(generated, &target, &trace, &mut report)?;
                if !report.preserved_objects.is_empty() {
                    let path = format!("mapmigration{target_id}.json");
                    let mut receipt: serde_json::Value = match fs::read(assets.join(&path)) {
                        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| CommandError::internal(format!("地图迁移回执无效：{error}")))?,
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
                        Err(error) => return Err(CommandError::internal(error.to_string())),
                    };
                    let entries = receipt.as_object_mut().ok_or_else(|| CommandError::internal("地图迁移回执必须为对象"))?
                        .entry("objectTuningImports").or_insert_with(|| serde_json::json!([]))
                        .as_array_mut().ok_or_else(|| CommandError::internal("地图微调回执格式无效"))?;
                    let value = serde_json::to_value(report).map_err(|error| CommandError::internal(error.to_string()))?;
                    if !entries.contains(&value) { entries.push(value); }
                    files.insert(path, serde_json::to_vec_pretty(&receipt).map_err(|error| CommandError::internal(error.to_string()))?);
                }
            }
        }
        if generated.project.placements != before.placements { files.insert(adapters::MAP_OBJECT_SCALE_FILE.into(), generated.bytes); }
        Ok(files)
    }
}
