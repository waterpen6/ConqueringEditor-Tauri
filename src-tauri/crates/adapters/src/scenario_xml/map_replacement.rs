use super::*;

pub fn encode_scenario_map_switch(
    root: &Path,
    contract: &ScenarioXmlContract,
    assets: &Path,
    map_id: u32,
) -> Result<Vec<ScenarioXmlStateFile>, CommandError> {
    let original = load_verified_scenario_xml_working_copy(root, contract)?;
    let enable = original.areas_enable.as_deref()
        .ok_or_else(|| invalid("剧本缺少独立的地块启用表"))?;
    let evidence = read_scenario_map_area_evidence(assets, map_id)?;
    let mut files = encode_scenario_map_reset(root, contract, evidence.area_count, enable)?;
    let xml = files.iter_mut().find(|file| file.relative_path == contract.file_name)
        .ok_or_else(|| invalid("换图事务缺少剧本 XML"))?;
    let mut expected = parse_scenario_xml(&xml.bytes, &contract.file_name)?;
    
    for country in &expected.countries {
        xml.bytes = rewrite_scenario_country(&xml.bytes, ScenarioCountryMutation::Remove {
            country_id: &country.id,
            clear_owned_areas: false,
        })?;
    }
    expected.countries.clear();
    xml.bytes = rewrite_scenario_diplomacy(&xml.bytes, None)?;
    expected.diplomacy = None;
    xml.bytes = rewrite_scenario_dialogues(&xml.bytes, &[])?;
    expected.dialogues.clear();
    expected.tax_rules = CanonicalScenarioTaxRules::default();
    xml.bytes = rewrite_scenario_tax(&xml.bytes, &expected.tax_rules)?;
    let map = map_id.to_string();
    xml.bytes = rewrite_scenario_root_attributes(&xml.bytes, &[RootAttributeReplacement {
        name: "map", value: &map, insert_if_missing: true, remove: false,
    }], "剧本地图资源")?;
    expected.map_id = map_id;
    if parse_scenario_xml(&xml.bytes, &contract.file_name)? != expected {
        return Err(invalid("换图清理结果与预期剧本状态不一致"));
    }
    files.push(ScenarioXmlStateFile {
        relative_path: evidence.state_file.relative_path,
        bytes: evidence.state_file.bytes,
    });
    Ok(files)
}

pub fn encode_scenario_map_reset(
    root: &Path,
    contract: &ScenarioXmlContract,
    area_count: u32,
    areas_enable: &str,
) -> Result<Vec<ScenarioXmlStateFile>, CommandError> {
    if area_count == 0
        || area_count > MAX_NATIVE_AREA_COUNT
        || !is_safe_owned_file_name(areas_enable, ".bin")
    {
        return Err(invalid("地图解耦的地块数量或启用表文件名无效"));
    }
    let mut expected = load_verified_scenario_xml_working_copy(root, contract)?;
    let source = fs::read(root.join(&contract.file_name))
        .map_err(|error| invalid(format!("无法读取待解耦的场景：{error}")))?;
    if scenario_source_extensions_present(&source)? {
        return Err(invalid(
            "场景包含无法识别的地图引用，已保留原文件；请先处理扩展字段",
        ));
    }
    let replacements = expected.areas.keys().map(|id| (*id, None)).collect();
    let mut bytes = if expected.areas.is_empty() {
        source
    } else {
        rewrite_scenario_areas(&source, &replacements)?
    };
    expected.areas.clear();
    if !expected.tax_rules.overrides.is_empty() {
        expected.tax_rules.overrides.clear();
        bytes = rewrite_scenario_tax(&bytes, &expected.tax_rules)?;
    }
    
    bytes = rewrite_scenario_world_wrap(&bytes, false, false)?;
    expected.world_wrap = false;
    expected.rule_inheritance.world_wrap = false;
    if expected.areas_enable.as_deref() != Some(areas_enable) {
        bytes = rewrite_scenario_root_attributes(
            &bytes,
            &[RootAttributeReplacement {
                name: "areasenable",
                value: areas_enable,
                insert_if_missing: true,
                remove: false,
            }],
            "地图解耦启用表",
        )?;
        expected.areas_enable = Some(areas_enable.to_owned());
    }
    if parse_scenario_xml(&bytes, &contract.file_name)? != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "地图解耦改变了地块以外的场景数据，已拒绝写入",
            false,
        ));
    }
    let mut enabled = (area_count as i32).to_le_bytes().to_vec();
    enabled.resize(4 + area_count as usize, 0);
    Ok(vec![
        ScenarioXmlStateFile {
            relative_path: contract.file_name.clone(),
            bytes,
        },
        ScenarioXmlStateFile {
            relative_path: areas_enable.to_owned(),
            bytes: enabled,
        },
    ])
}

pub fn encode_legacy_scenario_map_reset(
    root: &Path,
    expected: &LegacyMapScenarioInspection,
    area_count: u32,
    areas_enable: &str,
) -> Result<Vec<ScenarioXmlStateFile>, CommandError> {
    if area_count == 0
        || area_count > MAX_NATIVE_AREA_COUNT
        || !is_safe_owned_file_name(areas_enable, ".bin")
    {
        return Err(invalid("旧式地图解耦的地块范围或文件名无效"));
    }
    if inspect_legacy_map_scenario_xml(&root.join(&expected.file_name))? != *expected {
        return Err(invalid("旧式剧本在解耦前发生变化"));
    }
    let source = fs::read(root.join(&expected.file_name))
        .map_err(|error| invalid(format!("无法读取旧式剧本：{error}")))?;
    let mut bytes = comment_map_elements(&source, 2, |name, _| Ok(name == b"area"))?;
    bytes = rewrite_scenario_root_attributes(
        &bytes,
        &[RootAttributeReplacement {
            name: "areasenable",
            value: areas_enable,
            insert_if_missing: true,
            remove: false,
        }],
        "旧式地图启用表",
    )?;
    if expected.file_name.eq_ignore_ascii_case("tutorails.xml") {
        bytes = rewrite_scenario_world_wrap(&bytes, false, false)?;
        
        let mut tax = parse_scenario_xml(&bytes, "battle_tutorial1.xml")?.tax_rules;
        if !tax.overrides.is_empty() {
            tax.overrides.clear();
            bytes = rewrite_scenario_tax(&bytes, &tax)?;
        }
    }
    let (map_id, enable, area_ids) = parse_legacy_map_scenario_references(&bytes)?;
    if map_id != expected.map_id || enable.as_deref() != Some(areas_enable) || !area_ids.is_empty()
    {
        return Err(invalid("旧式剧本的地图解耦结果不一致"));
    }
    let mut enabled = (area_count as i32).to_le_bytes().to_vec();
    enabled.resize(4 + area_count as usize, 0);
    Ok(vec![
        ScenarioXmlStateFile {
            relative_path: expected.file_name.clone(),
            bytes,
        },
        ScenarioXmlStateFile {
            relative_path: areas_enable.to_owned(),
            bytes: enabled,
        },
    ])
}

pub fn encode_detached_tutorial_commands(
    root: &Path,
    file_name: &str,
) -> Result<ScenarioXmlStateFile, CommandError> {
    inspect_legacy_tutorial_script_xml(&root.join(file_name))?;
    let source = fs::read(root.join(file_name))
        .map_err(|error| invalid(format!("无法读取教程脚本：{error}")))?;
    let bytes = comment_map_elements(&source, 1, |name, values| {
        Ok(matches!(name, b"cmd" | b"cdm")
            && matches!(
                values.get("name").map(String::as_str),
                Some("moveto area" | "sel area")
            ))
    })?;
    Ok(ScenarioXmlStateFile {
        relative_path: file_name.to_owned(),
        bytes,
    })
}

fn comment_map_elements(
    source: &[u8],
    target_depth: usize,
    matches: impl Fn(&[u8], &BTreeMap<String, String>) -> Result<bool, CommandError>,
) -> Result<Vec<u8>, CommandError> {
    let text = std::str::from_utf8(source).map_err(|_| invalid("地图关联 XML 必须使用 UTF-8"))?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut depth = 0usize;
    let mut pending = None;
    let mut ranges = Vec::new();
    loop {
        let begin = reader.buffer_position() as usize;
        let event = reader
            .read_event()
            .map_err(|error| invalid(error.to_string()))?;
        let end = reader.buffer_position() as usize;
        match event {
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let empty = matches!(event, Event::Empty(_));
                let start = match event {
                    Event::Start(start) | Event::Empty(start) => start,
                    _ => unreachable!(),
                };
                if depth == target_depth
                    && matches(start.name().as_ref(), &attributes(&reader, &start)?)?
                {
                    if empty {
                        ranges.push(begin..end);
                    } else {
                        pending = Some(begin);
                    }
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(_) => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("地图关联 XML 标签不平衡"))?;
                if depth == target_depth {
                    if let Some(begin) = pending.take() {
                        ranges.push(begin..end);
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut bytes = source.to_vec();
    for range in ranges.into_iter().rev() {
        let original = &text[range.clone()];
        if original.contains("--") {
            return Err(invalid("地图关联节点含注释，无法安全停用；原文已保留"));
        }
        let comment = format!("<!-- map-detached: {original} -->");
        bytes.splice(range, comment.into_bytes());
    }
    Ok(bytes)
}
