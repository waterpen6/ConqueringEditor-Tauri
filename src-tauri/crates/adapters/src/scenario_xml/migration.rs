use super::*;

pub fn encode_migrated_scenario(
    root: &Path,
    contract: &ScenarioXmlContract,
    replacement: &CanonicalScenario,
    enabled: &[bool],
    enable_file: &str,
) -> Result<Vec<ScenarioXmlStateFile>, CommandError> {
    let before = load_verified_scenario_xml_working_copy(root, contract)?;
    let source = fs::read(root.join(&contract.file_name)).map_err(|error| invalid(error.to_string()))?;
    if scenario_source_extensions_present(&source)? {
        return Err(invalid("剧本含未建模的地图引用，原文件已保留，不能自动重写"));
    }
    if before.map_id != replacement.map_id || enabled.is_empty()
        || enabled.len() > MAX_NATIVE_AREA_COUNT as usize || !is_safe_owned_file_name(enable_file, ".bin") {
        return Err(invalid("地图迁移目标身份或启用表无效"));
    }
    let mut expected = replacement.clone();
    if !before.stable_army_ids && before.areas.values().flat_map(|area| &area.armies)
        .any(|army| army.source_attributes.get("editorInstanceId").is_some_and(|value| value != &army.instance_id)) {
        return Err(invalid("旧剧本存在同名的驻军身份扩展，不能覆盖原字段，已保留原件"));
    }
    expected.stable_army_ids = true;
    expected.areas_enable = Some(enable_file.into());
    let mut identities = BTreeSet::new();
    for area in expected.areas.values_mut() {
        if area.id as usize >= enabled.len() { return Err(invalid("迁移后剧本引用越界地块")); }
        for army in &mut area.armies {
            if !identities.insert(army.instance_id.clone()) { return Err(invalid("迁移后驻军实例身份重复")); }
            army.source_attributes.insert("editorInstanceId".into(), army.instance_id.clone());
        }
        normalize_scenario_area_for_xml(area);
        validate_scenario_area(area)?;
    }
    validate_scenario_tax_rules(&expected.tax_rules, Some(enabled.len() as u32))?;
    let removals = before.areas.keys().map(|id| (*id, None)).collect();
    let bytes = rewrite_scenario_areas(&source, &removals)?;
    let additions = expected.areas.iter().map(|(&id, value)| (id, Some(value.clone()))).collect();
    let bytes = rewrite_scenario_areas(&bytes, &additions)?;
    let bytes = rewrite_scenario_tax(&bytes, &expected.tax_rules)?;
    let bytes = if before.world_wrap != expected.world_wrap || before.rule_inheritance.world_wrap != expected.rule_inheritance.world_wrap {
        rewrite_scenario_world_wrap(&bytes, expected.world_wrap, expected.rule_inheritance.world_wrap)?
    } else { bytes };
    let bytes = rewrite_scenario_root_attributes(&bytes, &[RootAttributeReplacement {
        name: "areasenable", value: enable_file, insert_if_missing: true, remove: false,
    }, RootAttributeReplacement {
        name: "editorArmyIdentity", value: "stable-v1", insert_if_missing: true, remove: false,
    }], "地图自动迁移启用表")?;
    if parse_scenario_xml(&bytes, &contract.file_name)? != expected {
        return Err(invalid("地图迁移回读与预期不一致，原剧本未修改"));
    }
    let mut enable_bytes = (enabled.len() as i32).to_le_bytes().to_vec();
    enable_bytes.extend(enabled.iter().map(|value| u8::from(*value)));
    Ok(vec![ScenarioXmlStateFile { relative_path: contract.file_name.clone(), bytes },
        ScenarioXmlStateFile { relative_path: enable_file.into(), bytes: enable_bytes }])
}
