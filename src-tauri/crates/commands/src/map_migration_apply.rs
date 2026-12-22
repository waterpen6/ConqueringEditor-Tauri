use super::*;
use adapters::{load_map_migration_source, read_map_roundtrip, plan_map_area_migration};

pub(super) fn prepare_auto_migration(
    service: &WorkspaceService,
    assets: &Path,
    inventory: &MapReplacementInventory,
    descriptors: &[NativePackageMapManifestV3],
    new_maps: &mut [CanonicalMap],
    source: &Path,
    disable_events: bool,
) -> Result<RelatedMapReplacement, CommandError> {
    let mut result = RelatedMapReplacement::default();
    let tuning_resource = service.managed_resources.get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID);
    if tuning_resource.is_some() && !service.map_operation_draft_is_saved(MAP_OBJECT_SCALE_IMPORT_ID) {
        return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", "地图微调后台保存尚未完成", true));
    }
    let tuning_root = tuning_resource.map_or(assets, |r| r.working_copy_path.as_path());
    let tuning_before = adapters::inspect_map_object_scale(tuning_root)?;
    let mut tuning = adapters::generate_map_object_scale_with_visibility(tuning_before.army_scale_percent,
        tuning_before.building_scale_percent, tuning_before.construction_scale_percent.unwrap_or(tuning_before.building_scale_percent),
        tuning_before.flag_scale_percent, tuning_before.flags_only_with_armies)?;
    if let Some(original) = adapters::read_verified_map_object_scale_file(tuning_root, &tuning_before)? {
        tuning = adapters::preserve_map_object_scale_extensions(&original, tuning)?;
    }
    let gameplay_resource = service.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID);
    if gameplay_resource.is_some() && !service.map_operation_draft_is_saved(GAMEPLAY_RULES_IMPORT_ID) {
        return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", "资源与胜利规则后台保存尚未完成", true));
    }
    let before_rules = match gameplay_resource { Some(resource) => resource.verify()?, None => adapters::inspect_gameplay_rules(assets)? };
    let source_sha256 = directory_tree_sha256(source, "迁移来源", "WORKING_COPY_VERIFICATION_FAILED")?;
    let scratch = tempfile::Builder::new().prefix("map-migration-").tempdir()
        .map_err(|error| CommandError::internal(error.to_string()))?;
    let mut migrations = BTreeMap::new();
    let mut scenario_maps = BTreeMap::new();
    let mut enable_owners = BTreeMap::<String, BTreeSet<String>>::new();
    let mut scenarios = Vec::new();
    let mut gameplay_scenario_states = BTreeMap::new();
    let mut construction_sources = BTreeMap::new();
    let mut scenario_names = inventory.scenario_files.iter().cloned().collect::<BTreeSet<_>>();
    for scenario in service.imported_scenarios.values() {
        if scenario.source_path.parent() == Some(assets) {
            scenario_names.insert(scenario.contract.file_name.clone());
        }
    }
    for name in &scenario_names {
        if is_scenario_xml_file_name(name) || name.eq_ignore_ascii_case("tutorails.xml") {
            let draft = service.imported_scenarios.iter().find(|(_, value)| value.source_path == assets.join(name));
            let current_root = draft.map_or_else(|| assets.to_path_buf(), |(_, value)| value.working_copy_path.clone());
            let (inspection, extensions) = inspect_scenario_xml_for_map_compatibility(&current_root.join(name))?;
            if let Some((id, draft)) = draft {
                if !service.map_operation_draft_is_saved(id) { return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", format!("{name} 的后台保存尚未完成"), true)); }
                let verified = load_verified_scenario_xml_inspection(&draft.working_copy_path, &draft.contract)?;
                if verified.scenario != inspection.scenario { return Err(CommandError::internal("地图迁移草稿回读不一致")); }
            }
            scenario_maps.insert(name.clone(), inspection.scenario.map_id);
            if let Some(file) = &inspection.scenario.areas_enable {
                enable_owners.entry(file.to_ascii_lowercase()).or_default().insert(name.clone());
            }
            scenarios.push((name, inspection, extensions, current_root, draft.map(|(id, _)| id.clone())));
        } else if is_legacy_map_scenario_file_name(name) {
            let legacy = inspect_legacy_map_scenario_xml(&assets.join(name))?;
            scenario_maps.insert(name.clone(), legacy.map_id);
            if let Some(file) = legacy.areas_enable { enable_owners.entry(file.to_ascii_lowercase()).or_default().insert(name.clone()); }
        }
    }
    for descriptor in descriptors {
        let new = new_maps.iter_mut().find(|map| map.map_id == descriptor.map_id)
            .ok_or_else(|| CommandError::internal("迁移来源地图不存在"))?;
        let saved_map = service.imported_packages.values().find(|package|
            (package.source_path == assets || service.root.as_ref() == Some(&package.source_path))
            && package.working_copy_path != package.deployed_working_copy_path
            && package.maps.contains_key(&new.map_id));
        let old = if let Some(package) = saved_map {
            if package.working_copy_path != package.saved_working_copy_path {
                return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", "原地图后台保存尚未完成", true));
            }
            load_verified_project_artifact_working_copy(&package.working_copy_path, &package.contract)?
                .into_iter().find(|map| map.map_id == new.map_id)
        } else { load_map_migration_source(assets, new.map_id, &scratch.path().join(new.map_id.to_string()))? };
        let Some(old) = old else { continue; };
        let planned = (|| {
            let receipt_path = assets.join(format!("mapmigration{}.json", new.map_id));
            let receipt = match fs::read(&receipt_path) {
                Ok(bytes) => Some(serde_json::from_slice::<MapMigrationReceipt>(&bytes)
                    .map_err(|error| CommandError::new("MAP_MIGRATION_CONFLICT", format!("地图迁移回执损坏：{error}"), false))?),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(CommandError::internal(format!("无法读取地图迁移回执：{error}"))),
            };
            if receipt.as_ref().is_some_and(|receipt| receipt.version == 1 && receipt.source_sha256 == source_sha256
                && receipt.geometry_sha256 == adapters::map_geometry_sha256(&old)
                && receipt.geometry_sha256 == adapters::map_geometry_sha256(new)) {
                for (&id, area) in &mut new.areas {
                    let old_area = &old.areas[&id];
                    area.tax = old_area.tax; area.industry = old_area.industry; area.area_type = old_area.area_type;
                }
                let state = adapters::encode_native_area_map_state(new)?.preserve_source_tax(source)?;
                result.map_overrides.insert(state.tax_relative_path, state.tax_xml);
                result.map_overrides.insert(adapters::editor_map_sidecar_name(new.map_id),
                    adapters::encode_editor_map_sidecar_with_areas(source, descriptor, new.map_id, Some(&state.areas_json))?);
                let identity = adapters::create_map_roundtrip(&old);
                let migration = plan_map_area_migration(&old, new, Some(&identity))?;
                let mut report = migration.report.clone();
                if let Some(receipt) = &receipt { report.preserved_objects = receipt.report.preserved_objects.clone(); }
                report.record("重复导回", Vec::new(), Vec::new(), "该来源版本已经应用，保留当前收益和对象状态，不重复迁移");
                return Ok((migration, report));
            }
            let trace = read_map_roundtrip(source, new)?;
            let mut migration = plan_map_area_migration(&old, new, trace.as_ref())?;
            super::migration_placement::inherit_removed_areas(&old, new, &mut migration);
            let mut report = migration.report.clone();
            if let Some(receipt) = &receipt { report.preserved_objects = receipt.report.preserved_objects.clone(); }
            tuning = adapters::migrate_map_object_placements(tuning.clone(), &old, new, &migration, &mut report)?;
            if let Some(trace) = &trace {
                tuning = adapters::import_map_object_placements(tuning.clone(), new, trace, &mut report)?;
            }
            let type_edits = trace.as_ref().and_then(|value| value.edits.as_ref()).into_iter().flat_map(|edits| edits.iter())
                .filter(|(_, fields)| fields.contains(&domain::MapEconomyField::Type)).map(|(&id, _)| id).collect();
            let changed = migration_economy::migrate_map_economy(&old, new, &migration, trace.as_ref(), &mut report)?;
            if changed {
                let state = adapters::encode_native_area_map_state(new)?.preserve_source_tax(source)?;
                result.map_overrides.insert(state.tax_relative_path, state.tax_xml);
                result.map_overrides.insert(adapters::editor_map_sidecar_name(new.map_id),
                    adapters::encode_editor_map_sidecar_with_areas(source, descriptor, new.map_id, Some(&state.areas_json))?);
            }
            for (name, inspection, extensions, current_root, draft_id) in &scenarios {
                if inspection.scenario.map_id != new.map_id { continue; }
                let has_changes = migration.report.split > 0 || migration.report.merged > 0 || migration.report.renumbered > 0
                    || migration.report.added > 0 || migration.report.removed > 0
                    || adapters::map_geometry_sha256(&old) != adapters::map_geometry_sha256(new)
                    || (inspection.scenario.world_wrap && new.wrap_x == Some(false))
                    || old.areas.iter().any(|(id, old)| new.areas.get(id).is_some_and(|new| old.terrain != new.terrain || old.unit_capacity != new.unit_capacity));
                if !has_changes { continue; }
                let migrated = (|| {
                    if *extensions { return Err(CommandError::new("MAP_MIGRATION_CONFLICT", format!("{name} 存在尚未建模的地图引用，已保留原文"), false)); }
                    let migrated = migration_scenario::migrate_scenario(&inspection.scenario,
                        inspection.area_enable_state.as_ref(), &old, new, &migration, &type_edits, &before_rules.construction_rules, &mut report)?;
                    for (&source, &target) in &migrated.building_targets {
                        construction_sources.insert(((*name).clone(), target), source);
                    }
                    let scenario = migrated.scenario;
                    let enabled = migrated.enabled;
                    gameplay_scenario_states.insert((*name).clone(), (scenario.clone(), domain::ScenarioAreaEnableState { file_name: scenario.areas_enable.clone().unwrap_or_default(), area_count: enabled.len() as u32, enabled_area_count: enabled.iter().filter(|v| **v).count() as u32, enabled_areas: enabled.clone() }));
                    let current = inspection.scenario.areas_enable.as_deref();
                    let shared = current.and_then(|file| enable_owners.get(&file.to_ascii_lowercase())).is_some_and(|owners| owners.len() > 1);
                    let identity = format!("{:x}", Sha256::digest(format!("{name}:{}", new.map_id).as_bytes()));
                    let derived = format!("map-m-{}.bin", &identity[..16]);
                    let enable_file = current.filter(|_| !shared).unwrap_or(&derived);
                    if Some(enable_file) != current && assets.join(enable_file).exists() {
                        return Err(CommandError::new("MAP_MIGRATION_CONFLICT", format!("{name} 的迁移启用表 {enable_file} 已被占用"), false));
                    }
                    adapters::encode_migrated_scenario(current_root, &inspection.contract, &scenario, &enabled, enable_file)
                })();
                match migrated {
                    Ok(files) => {
                        for file in files { result.files.insert(file.relative_path, file.bytes); }
                        if let Some(id) = draft_id { result.consumed_drafts.insert(id.clone()); }
                    },
                    Err(error) => { report.conflicts.push(error.message.clone()); result.conflicts.push_scenario(error.message); }
                }
            }
            for name in inventory.scenario_files.iter().filter(|name| name.eq_ignore_ascii_case("conquest.xml")) {
                if scenario_maps.get(name) == Some(&new.map_id) && (report.split + report.merged + report.renumbered + report.removed + report.added > 0) {
                    match adapters::encode_legacy_reference_migration(assets, name, &migration, &mut report) {
                        Ok(files) => { for file in files { result.files.insert(file.relative_path, file.bytes); } report.record(name, Vec::new(), Vec::new(), "旧式征服地块引用已更新，合并取舍见配置保留记录"); },
                        Err(error) => { report.conflicts.push(error.message.clone()); result.conflicts.push_scenario(error.message); }
                    }
                }
            }
            if scenario_maps.get("tutorails.xml") == Some(&new.map_id) {
                for name in inventory.related_files.iter().filter(|name| is_legacy_tutorial_script_file_name(name)) {
                    match adapters::encode_legacy_reference_migration(assets, name, &migration, &mut report) {
                        Ok(files) => { for file in files { result.files.insert(file.relative_path, file.bytes); } },
                        Err(error) => { report.conflicts.push(error.message.clone()); result.conflicts.push_scenario(error.message); }
                    }
                }
            }
            Ok::<_, CommandError>((migration, report))
        })();
        match planned {
            Ok((migration, report)) => { migrations.insert(new.map_id, migration); result.migration_reports.push(report); },
            Err(error) => {
                result.conflicts.push_scenario(format!("地图 #{}：{}", new.map_id, error.message));
                result.migration_reports.push(domain::MapMigrationReport { map_id: new.map_id,
                    old_area_count: old.area_count(), new_area_count: new.area_count(),
                    conflicts: vec![error.message], ..Default::default() });
            }
        }
    }
    if inventory.event_files.iter().any(|name| name == "scenario_events.xml")
        || service.imported_event_documents.values().any(|value| value.source_path == assets.join("scenario_events.xml")) {
        let draft = service.imported_event_documents.iter().find(|(_, value)| value.source_path == assets.join("scenario_events.xml"));
        let current_root = draft.map_or_else(|| assets.to_path_buf(), |(_, value)| value.working_copy_path.clone());
        let inspection = if let Some((id, draft)) = draft {
            if !service.map_operation_draft_is_saved(id) { return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", "事件后台保存尚未完成", true)); }
            load_verified_scenario_events_xml_inspection(&draft.working_copy_path, &draft.contract)?
        } else { inspect_scenario_events_xml(&current_root.join("scenario_events.xml"))? };
        let mut replacements = BTreeMap::new();
        for binding in &inspection.document.scenarios {
            let matched = scenario_maps.iter().filter(|(name, _)| event_binding_matches_scenario_file(binding, name))
                .collect::<Vec<_>>();
            if !matched.iter().any(|(_, id)| migrations.contains_key(id)) { continue; }
            if matched.len() != 1 || !map_event_binding_supported(binding) || inspection.root_extensions_present {
                result.conflicts.push_event(format!("事件绑定 {} 含无法唯一迁移的来源或扩展，已保留原事件", binding.display_key())); continue;
            }
            let map_id = *matched[0].1;
            let migration = &migrations[&map_id];
            if migration.report.split + migration.report.merged + migration.report.renumbered + migration.report.removed == 0 { continue; }
            let report = result.migration_reports.iter_mut().find(|report| report.map_id == map_id).unwrap();
            match migration_events::migrate_events(binding, migration, report) {
                Ok(binding) => { replacements.insert(binding.source_index, binding); },
                Err(error) => { report.conflicts.push(error.message.clone()); result.conflicts.push_event(error.message); }
            }
        }
        if !replacements.is_empty() {
            let file = adapters::encode_migrated_event_scenarios(&current_root, &inspection.contract, &replacements)?;
            result.files.insert(file.relative_path, file.bytes);
            for asset in &inspection.contract.assets {
                let bytes = adapters::read_verified_scenario_event_asset(&current_root, asset)?;
                result.files.insert(asset.relative_path.clone(), bytes);
            }
            if let Some((id, _)) = draft { result.consumed_drafts.insert(id.clone()); }
        }
    }
    let battle_resource = service.managed_resources.iter().find(|(id, _)| *id == "project-battle-presentation");
    let battle_files = match battle_resource {
        Some((id, resource)) => {
            if !service.map_operation_draft_is_saved(id) { return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", "战役条件后台保存尚未完成", true)); }
            resource.state_files()?
        },
        None => Vec::new(),
    };
    let battle_bytes = if let Some(file) = battle_files.iter().find(|file| file.relative_path == "battlelist.xml") {
        Some(file.bytes.clone())
    } else if assets.join("battlelist.xml").exists() {
        Some(read_working_copy_file(assets, &assets.join("battlelist.xml"))?)
    } else { None };
    if let Some(bytes) = battle_bytes {
        let bindings = scenario_maps.iter().filter_map(|(file, map_id)| {
            let key = file.strip_prefix("battle_")?.strip_suffix(".xml")?;
            migrations.contains_key(map_id).then_some((key.to_owned(), *map_id))
        }).collect();
        match adapters::migrate_battlelist_map_targets(&bytes, &bindings, &migrations) {
            Ok((bytes, changes)) if !changes.is_empty() => {
                for file in battle_files { result.files.insert(file.relative_path, file.bytes); }
                result.files.insert("battlelist.xml".into(), bytes);
                if let Some((id, _)) = battle_resource { result.consumed_drafts.insert(id.into()); }
                for (map_id, changes) in changes {
                    if let Some(report) = result.migration_reports.iter_mut().find(|report| report.map_id == map_id) {
                        report.updated_references += changes.len(); report.changes.extend(changes);
                    }
                }
            },
            Ok(_) => {},
            Err(error) => result.conflicts.push_scenario(error.message),
        }
    }
    let mut gameplay = before_rules.clone();
    for map in new_maps.iter().filter(|map| !migrations.contains_key(&map.map_id)) {
        if let Some(trace) = read_map_roundtrip(source, map)? {
            let mut report = domain::MapMigrationReport { map_id: map.map_id, new_area_count: map.area_count(), ..Default::default() };
            tuning = adapters::import_map_object_placements(tuning, map, &trace, &mut report)?;
            if !report.changes.is_empty() || !report.preserved_objects.is_empty() { result.migration_reports.push(report); }
        }
    }
    if tuning.project.placements != tuning_before.placements {
        result.files.insert(adapters::MAP_OBJECT_SCALE_FILE.into(), tuning.bytes);
        if tuning_resource.is_some() { result.consumed_drafts.insert(MAP_OBJECT_SCALE_IMPORT_ID.into()); }
    }
    let mut imported_icons = BTreeMap::new();
    for map in new_maps.iter() {
        if result.migration_reports.iter().any(|r| r.map_id == map.map_id && r.changes.iter().any(|c| c.scope == "重复导回")) { continue; }
        let trace = read_map_roundtrip(source, map)?;
        let mut exchange = trace.and_then(|t| t.resource_economy);
        if let Some(data) = &exchange { imported_icons.extend(data.icons.clone()); }
        let identity;
        let migration = if let Some(m) = migrations.get(&map.map_id) { m } else {
            if assets.join(format!("area{}.bin", map.map_id)).exists() { continue; }
            if let Some(data) = &mut exchange { data.baseline.clear(); data.edits = data.areas.iter().map(|a| (a.area_id, a.values.iter().map(|v| v.resource.clone()).collect())).collect(); }
            identity = plan_map_area_migration(map, map, None)?; &identity
        };
        let mut report = result.migration_reports.iter().find(|r| r.map_id == map.map_id).cloned().unwrap_or_else(|| domain::MapMigrationReport { map_id: map.map_id, new_area_count: map.area_count(), ..Default::default() });
        let mut placements = adapters::ResourceBuildingMigration::new();
        for configured in gameplay.scenarios.iter().filter(|s| s.map_id == map.map_id) {
            let old = scenarios.iter().find(|(name, ..)| **name == configured.file).map(|(_,inspection,..)| inspection);
            if let Some(old) = old {
                let (current, enabled) = gameplay_scenario_states.get(&configured.file).map(|(s,e)| (s,Some(e)))
                    .unwrap_or((&old.scenario, old.area_enable_state.as_ref()));
                placements.extend(super::migration_gameplay::building_placements(&gameplay, configured, &old.scenario,
                    current, enabled, map, migration, &construction_sources)?);
            }
        }
        let mut candidate = gameplay.clone();
        match adapters::migrate_gameplay_map(&mut candidate, map.map_id, migration, exchange.as_ref(), &placements, &mut report) {
            Ok(()) => {
                let sea: Vec<_> = (0..map.area_count()).map(|id| map.areas.get(&id).is_some_and(|a| a.terrain == domain::CanonicalTerrain::Sea)).collect();
                for configured in candidate.scenarios.iter_mut().filter(|s| s.map_id == map.map_id) {
                    let state = gameplay_scenario_states.get(&configured.file).map(|(s,e)| (s,Some(e))).or_else(|| scenarios.iter().find(|(name, ..)| **name == configured.file).map(|(_,i,..)| (&i.scenario,i.area_enable_state.as_ref())));
                    if let Some((scenario, enabled)) = state {
                        super::migration_gameplay::reconcile_objectives(configured, scenario, enabled, map, &mut report)?;
                    }
                }
                for configured in candidate.scenarios.iter().filter(|s| s.map_id == map.map_id) {
                    let state = gameplay_scenario_states.get(&configured.file).map(|(s,e)| (s,Some(e))).or_else(|| scenarios.iter().find(|(name, ..)| **name == configured.file).map(|(_,i,..)| (&i.scenario,i.area_enable_state.as_ref())));
                    if let Some((scenario, enabled)) = state {
                        let validated = adapters::validate_gameplay_scenario_references(&candidate, configured, scenario, enabled, map.area_count())
                            .and_then(|_| adapters::validate_gameplay_terrain(&candidate, configured, scenario, enabled, &sea));
                        if let Err(error) = validated {
                            result.conflicts.push_scenario(error.message.clone());report.conflicts.push(error.message);
                        }
                    }
                }
                gameplay = candidate;
            },
            Err(error) => { result.conflicts.push_scenario(error.message.clone()); report.conflicts.push(error.message); }
        }
        if let Some(existing) = result.migration_reports.iter_mut().find(|r| r.map_id == map.map_id) { *existing = report; } else { result.migration_reports.push(report); }
    }
    let deployed_rules = adapters::inspect_gameplay_rules(assets)?;
    if gameplay != before_rules || gameplay != deployed_rules {
        service.validate_gameplay_card_references(&gameplay)?;
        result.files.insert(domain::GAMEPLAY_RULES_FILE.into(), adapters::encode_gameplay_rules(&gameplay)?);
        let mut icon_bytes = 0usize;
        for name in adapters::gameplay_icon_names(&gameplay) {
            let current_root = gameplay_resource.map_or(assets, |r| r.working_copy_path.as_path());
            let bytes = if current_root.join(&name).exists() { adapters::read_gameplay_icon(current_root, &name)? }
                else { imported_icons.remove(&name).ok_or_else(|| CommandError::new("MAP_MIGRATION_CONFLICT", format!("导回资源图标 {name} 缺失"), false))? };
            let expected = format!("resource-icon-{:x}.png", Sha256::digest(&bytes));
            if name != expected { return Err(CommandError::new("MAP_MIGRATION_CONFLICT", "导回资源图标摘要不一致", false)); }
            let icon_root = scratch.path().join("icons"); fs::create_dir_all(&icon_root).map_err(|e| CommandError::internal(e.to_string()))?;
            fs::write(icon_root.join(&name), &bytes).map_err(|e| CommandError::internal(e.to_string()))?;
            adapters::read_gameplay_icon(&icon_root, &name)?;
            icon_bytes += bytes.len();
            if icon_bytes > 8 * 1024 * 1024 { return Err(CommandError::new("MAP_MIGRATION_CONFLICT", "导回后资源图标合计超过游戏存档的 8 MiB 上限，原工程未修改", false)); }
            result.files.insert(name, bytes);
        }
        if gameplay_resource.is_some() { result.consumed_drafts.insert(GAMEPLAY_RULES_IMPORT_ID.into()); }
    }
    if disable_events {
        
        let detached = prepare_map_related_replacement(assets, inventory, descriptors, false, true)?;
        for (name, bytes) in detached.files { if inventory.event_files.contains(&name) { result.files.insert(name, bytes); } }
    }
    if inventory.event_files.iter().any(|name| name == "conquest_events.xml")
        && migrations.values().any(|migration| migration.report.split + migration.report.merged + migration.report.renumbered + migration.report.removed > 0) {
        result.conflicts.push_event("旧式 conquest_events.xml 的地块表达式尚不能无损迁移，已保留原文件".into());
    }
    for report in &result.migration_reports {
        result.notices.push(format!("地图 #{} 自动迁移：保留 {}、重编号 {}、拆分 {}、合并 {}、新增 {}、删除 {}；关联剧本 {}、驻军 {}、建筑 {}、事件引用 {}",
            report.map_id, report.retained, report.renumbered, report.split, report.merged,
            report.added, report.removed, report.migrated_scenarios, report.migrated_armies,
            report.migrated_buildings, report.updated_references));
        if result.conflicts.scenario_count == 0 && result.conflicts.event_count == 0 {
            let map = new_maps.iter().find(|map| map.map_id == report.map_id).unwrap();
            let receipt = MapMigrationReceipt { version: 1, source_sha256: source_sha256.clone(),
                geometry_sha256: adapters::map_geometry_sha256(map), report: report.clone() };
            result.files.insert(format!("mapmigration{}.json", report.map_id),
                serde_json::to_vec_pretty(&receipt).map_err(|error| CommandError::internal(error.to_string()))?);
        }
    }
    Ok(result)
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapMigrationReceipt {
    version: u8,
    source_sha256: String,
    geometry_sha256: String,
    report: domain::MapMigrationReport,
}
