use super::*;

#[derive(Debug, Clone, Default)]
pub(super) struct RelatedMapReplacement {
    pub files: BTreeMap<String, Vec<u8>>,
    pub map_overrides: BTreeMap<String, Vec<u8>>,
    pub migration_reports: Vec<domain::MapMigrationReport>,
    pub consumed_drafts: BTreeSet<String>,
    pub conflicts: RelatedConflictInventory,
    pub notices: Vec<String>,
}

pub(super) fn prepare_map_related_replacement(
    assets: &Path,
    inventory: &MapReplacementInventory,
    maps: &[NativePackageMapManifestV3],
    reset_scenarios: bool,
    disable_events: bool,
) -> Result<RelatedMapReplacement, CommandError> {
    let mut result = RelatedMapReplacement::default();
    let area_counts = maps
        .iter()
        .map(|map| (map.map_id, map.area_count))
        .collect::<BTreeMap<_, _>>();
    let mut scenario_maps = BTreeMap::new();
    let mut enable_owners = BTreeMap::<String, BTreeSet<String>>::new();
    let mut scenarios = Vec::new();
    let mut legacy = Vec::new();
    for name in &inventory.scenario_files {
        if is_scenario_xml_file_name(name) {
            let (inspection, extensions) =
                inspect_scenario_xml_for_map_compatibility(&assets.join(name))?;
            scenario_maps.insert(name.clone(), inspection.scenario.map_id);
            if let Some(file) = &inspection.scenario.areas_enable {
                enable_owners
                    .entry(file.to_ascii_lowercase())
                    .or_default()
                    .insert(name.clone());
            }
            scenarios.push((name, inspection, extensions));
        } else if is_legacy_map_scenario_file_name(name) {
            let inspection = inspect_legacy_map_scenario_xml(&assets.join(name))?;
            scenario_maps.insert(name.clone(), inspection.map_id);
            if let Some(file) = &inspection.areas_enable {
                enable_owners
                    .entry(file.to_ascii_lowercase())
                    .or_default()
                    .insert(name.clone());
            }
            legacy.push(inspection);
        }
    }
    let mut reset_count = 0;
    for (name, inspection, extensions) in &scenarios {
        let scenario = &inspection.scenario;
        let Some(&area_count) = area_counts.get(&scenario.map_id) else {
            continue;
        };
        if reset_scenarios {
            let file = match reset_enable_file(
                assets,
                name,
                scenario.areas_enable.as_deref(),
                &enable_owners,
            ) {
                Ok(file) => file,
                Err(error) => {
                    result.conflicts.push_scenario(error.message);
                    continue;
                }
            };
            match adapters::encode_scenario_map_reset(
                assets,
                &inspection.contract,
                area_count,
                &file,
            ) {
                Ok(files) => {
                    for file in files {
                        result.files.insert(file.relative_path, file.bytes);
                    }
                    reset_count += 1;
                }
                Err(error) => result
                    .conflicts
                    .push_scenario(format!("{name} 无法安全解耦：{}", error.message)),
            }
        } else if *extensions
            || (scenario.world_wrap && !inspection.world_wrap_eligibility.eligible)
            || scenario
                .areas
                .keys()
                .chain(scenario.tax_rules.overrides.keys())
                .any(|id| *id >= area_count)
            || inspection
                .area_enable_state
                .as_ref()
                .is_none_or(|state| state.area_count != area_count)
        {
            result.conflicts.push_scenario(format!(
                "{name} 与替换地图 #{} 的地块范围不兼容，请解耦该地图的地块数据或手动修正",
                scenario.map_id
            ));
        }
    }
    for inspection in legacy {
        let Some(&area_count) = area_counts.get(&inspection.map_id) else {
            continue;
        };
        if reset_scenarios {
            let file = match reset_enable_file(
                assets,
                &inspection.file_name,
                inspection.areas_enable.as_deref(),
                &enable_owners,
            ) {
                Ok(file) => file,
                Err(error) => {
                    result.conflicts.push_scenario(error.message);
                    continue;
                }
            };
            match adapters::encode_legacy_scenario_map_reset(assets, &inspection, area_count, &file)
            {
                Ok(files) => {
                    for file in files {
                        result.files.insert(file.relative_path, file.bytes);
                    }
                    reset_count += 1;
                }
                Err(error) => result.conflicts.push_scenario(error.message),
            }
        } else if inspection
            .referenced_area_ids
            .iter()
            .any(|id| *id >= area_count)
            || inspection
                .area_enable_state
                .as_ref()
                .is_some_and(|state| state.area_count != area_count)
        {
            result.conflicts.push_scenario(format!(
                "旧式剧本 {} 与新地图不兼容，已保留全部数据；请先手动调整旧式剧本",
                inspection.file_name
            ));
        }
        if inspection.file_name.eq_ignore_ascii_case("tutorails.xml") {
            for name in inventory
                .related_files
                .iter()
                .filter(|name| is_legacy_tutorial_script_file_name(name))
            {
                if reset_scenarios {
                    let file = adapters::encode_detached_tutorial_commands(assets, name)?;
                    result.files.insert(file.relative_path, file.bytes);
                } else if inspect_legacy_tutorial_script_xml(&assets.join(name))?
                    .iter()
                    .any(|id| *id >= area_count)
                {
                    result.conflicts.push_scenario(format!(
                        "教程脚本 {name} 引用了新地图以外的地块，已保留并阻止替换"
                    ));
                }
            }
        }
    }
    if reset_count > 0 {
        result.notices.push(format!("仅解耦 {reset_count} 个关联剧本的地块归属、驻军、建筑、启用表与收入覆盖；保留剧本、国家属性、外交、对话和列表"));
    }
    let affected_names = scenario_maps
        .iter()
        .filter(|(_, id)| area_counts.contains_key(id))
        .map(|(name, _)| name.clone())
        .collect::<BTreeSet<_>>();
    if !affected_names.is_empty()
        && inventory
            .event_files
            .iter()
            .any(|name| name == "conquest_events.xml")
    {
        result.conflicts.push_event(
            "旧式 conquest_events.xml 无法证明地图引用范围，已保留原文件；请先手动迁移或调整"
                .into(),
        );
    }
    if !affected_names.is_empty()
        && inventory
            .event_files
            .iter()
            .any(|name| name == "scenario_events.xml")
    {
        let inspection = inspect_scenario_events_xml(&assets.join("scenario_events.xml"))?;
        if inspection.root_extensions_present {
            result.conflicts.push_event(
                "事件文档根层包含无法确认地图归属的扩展，已保留原文；请先手动确认".into(),
            );
        }
        let mut disabled = BTreeMap::<u32, BTreeSet<u32>>::new();
        for binding in &inspection.document.scenarios {
            let matched = scenario_maps
                .keys()
                .filter(|name| event_binding_matches_scenario_file(binding, name))
                .collect::<Vec<_>>();
            if !matched.iter().any(|name| affected_names.contains(*name)) {
                continue;
            }
            if matched.len() != 1
                || !map_event_binding_supported(binding)
            {
                result.conflicts.push_event(format!(
                    "事件绑定 {} 无法唯一确定目标剧本，已保留并阻止修改",
                    binding.display_key()
                ));
                continue;
            }
            let area_count = area_counts[&scenario_maps[matched[0]]];
            if disable_events {
                let indexes = map_dependent_event_indexes(binding);
                for event in &binding.events {
                    if !event_uses_map_state(event) && !map_event_disabled(event) {
                        let probe = CanonicalEventScenario {
                            source_index: binding.source_index,
                            attributes: BTreeMap::new(),
                            events: vec![event.clone()],
                            extensions_present: false,
                        };
                        if let Some((id, detail)) = first_event_area_conflict(&probe, area_count) {
                            result.conflicts.push_event(format!(
                                "事件 {id} {detail}，已保留；请先手动确认地图引用"
                            ));
                        }
                    }
                }
                if !indexes.is_empty() {
                    disabled.insert(binding.source_index, indexes);
                }
            } else if reset_scenarios
                && binding
                    .events
                    .iter()
                    .any(|event| !map_event_disabled(event) && event_uses_map_state(event))
            {
                result.conflicts.push_event(format!(
                    "重置剧本地块前须同时停用关联事件：{}",
                    binding.display_key()
                ));
            } else if let Some((id, detail)) = first_event_area_conflict(binding, area_count) {
                result.conflicts.push_event(format!(
                    "事件 {id} {detail}；请停用目标地图相关事件或手动调整"
                ));
            }
        }
        if !disabled.is_empty() {
            let count: usize = disabled.values().map(BTreeSet::len).sum();
            let file =
                adapters::encode_disabled_map_events(assets, &inspection.contract, &disabled)?;
            result.files.insert(file.relative_path, file.bytes);
            result.notices.push(format!("停用 {count} 个旧地图相关事件，保留全部事件内容、图片、音频和弹窗布局，等待手动调整"));
        }
    }
    for name in ["battlelist.xml", "conquestlist.xml"] {
        if inventory.scenario_files.is_empty() && !assets.join(name).exists() {
            result
                .files
                .insert(name.to_owned(), b"<battlelist>\n</battlelist>\n".to_vec());
        }
    }
    Ok(result)
}

pub(super) fn map_event_disabled(event: &domain::CanonicalEventDefinition) -> bool {
    event
        .attributes
        .get("enabled")
        .is_some_and(|value| matches!(value.trim(), "0" | "false" | "no" | "off"))
}

fn reset_enable_file(
    assets: &Path,
    name: &str,
    current: Option<&str>,
    owners: &BTreeMap<String, BTreeSet<String>>,
) -> Result<String, CommandError> {
    let stem = &name[..name.len() - 4];
    let own = format!("{stem}-map-reset.bin");
    let conventional = format!("{stem}.bin");
    let shared = current
        .and_then(|file| owners.get(&file.to_ascii_lowercase()))
        .is_some_and(|owners| owners.len() > 1);
    let file = current
        .filter(|file| !shared && (*file == own || *file == conventional))
        .unwrap_or(&own);
    if owners
        .get(&file.to_ascii_lowercase())
        .is_some_and(|owners| owners.iter().any(|owner| owner != name))
        || (Some(file) != current && assets.join(file).exists())
        || managed_map_file_id(file).is_some()
    {
        return Err(CommandError::new(
            "MAP_REPLACEMENT_RESOURCE_CONFLICT",
            format!("{name} 的启用表 {file} 被其它资源占用，已保留原文件"),
            false,
        ));
    }
    Ok(file.to_owned())
}

pub(crate) fn map_event_binding_supported(binding: &CanonicalEventScenario) -> bool {
    !binding.extensions_present
        && first_unmodeled_event_attribute(&binding.attributes, &EVENT_SCENARIO_BINDING_ATTRIBUTES).is_none()
}

pub(crate) fn map_dependent_event_indexes(binding: &CanonicalEventScenario) -> BTreeSet<u32> {
    let mut indexes = binding.events.iter().enumerate()
        .filter(|(_, event)| event_uses_map_state(event))
        .map(|(index, _)| index as u32).collect::<BTreeSet<_>>();
    
    loop {
        let ids = indexes.iter().map(|index| binding.events[*index as usize].id()).collect::<BTreeSet<_>>();
        let additions = binding.events.iter().enumerate().filter(|(index, event)| {
            !indexes.contains(&(*index as u32))
                && (event.attributes.get("fallbackEventId").is_some_and(|id| ids.contains(id.as_str()))
                    || event.actions.iter().chain(event.choices.iter().flat_map(|choice| &choice.actions))
                        .any(|action| {
                            matches!(action.attributes.get("type").map(String::as_str),
                                Some("enableEvent" | "resetEvent" | "queueEvent"))
                                && ["eventId", "event"].iter().any(|key| {
                                    action.attributes.get(*key).is_some_and(|id| ids.contains(id.as_str()))
                                })
                        }))
        }).map(|(index, _)| index as u32).collect::<Vec<_>>();
        if additions.is_empty() { break; }
        indexes.extend(additions);
    }
    indexes.retain(|index| !map_event_disabled(&binding.events[*index as usize]));
    indexes
}

fn event_uses_map_state(event: &domain::CanonicalEventDefinition) -> bool {
    let spatial = |attributes: &BTreeMap<String, String>| {
        [
            "area",
            "areas",
            "targetArea",
            "originArea",
            "countryArea",
            "instanceId",
        ]
        .iter()
        .any(|key| {
            attributes
                .get(*key)
                .is_some_and(|value| !value.trim().is_empty())
        })
    };
    spatial(&event.trigger_attributes)
        || event
            .conditions
            .iter()
            .any(|condition| spatial(&condition.attributes))
        || event
            .actions
            .iter()
            .chain(event.choices.iter().flat_map(|choice| &choice.actions))
            .any(|action| {
                spatial(&action.attributes)
                    || matches!(
                        action.attributes.get("type").map(String::as_str),
                        Some(
                            "spawnArmy"
                                | "randomSpawnArmy"
                                | "removeArmy"
                                | "moveArmy"
                                | "armyState"
                                | "areaProperty"
                                | "transferArea"
                                | "construction"
                                | "areaMovementLock"
                        )
                    )
            })
}
