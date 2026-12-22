use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use adapters::{
    inspect_scenario_events_xml, load_verified_scenario_events_xml_inspection,
    read_verified_scenario_event_asset,
};
use domain::{CommandError, DeployTargetScope, EventDeployTargetBinding, IssueLevel};

use super::{
    deployment_relative_path, read_working_copy_file, validate_scenario_event_bundle,
    AssetsDeploymentStateFile, ImportedEventDocument,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct EventDeploymentInventory {
    pub(super) import_ids: Vec<String>,
    pub(super) state_files: Vec<AssetsDeploymentStateFile>,
    pub(super) removed_asset_files: Vec<String>,
    pub(super) file_names: Vec<String>,
    pub(super) external_target_paths: Vec<String>,
    pub(super) target_bindings: Vec<EventDeployTargetBinding>,
    pub(super) blockers: Vec<String>,
}

fn supports_random_spawn_runtime(assets: &Path, needs_ownership: bool) -> Result<bool, CommandError> {
    let main = assets.parent().ok_or_else(|| CommandError::new(
        "INVALID_REMAKE_PROJECT", "事件部署目标缺少 main 目录", false))?;
    let required: &[(&str, &[&str])] = &[
        ("Model.h", &["spawnPlanReady", "spawnPlan"]),
        ("Config.cpp", &["action.terrain =", "action.distribution =", "action.shortage =", "action.emptyOnly ="]),
        ("Validation.cpp", &["randomSpawnArmy", "action.spawnFlagsValid", "action.minConstructionLevel"]),
        ("Projection.cpp", &["ProjectConfiguredRandomSpawn(action, projectedAreas, projectedCountryAreas)", "action.spawnPlan.swap(plan)"]),
        ("Actions.cpp", &["randomSpawnArmy", "targetAreas.swap(action->spawnPlan)"]),
        ("World.h", &["TransferAreaToCountry"]),
        ("World.cpp", &["TransferAreaToCountry"]),
    ];
    for (name, tokens) in required {
        let path = main.join("cpp/code/scenario_events").join(name);
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法核验事件运行时 {name}：{error}"), true)),
            Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 2 * 1024 * 1024 => return Ok(false),
            Ok(_) => {}
        }
        let bytes = read_working_copy_file(main, &path)?;
        let source = String::from_utf8_lossy(&bytes);
        if !tokens.iter().all(|token| source.contains(token)) { return Ok(false); }
        if *name == "Model.h" &&
            !(source.contains("#define WC2_RANDOM_SPAWN_RUNTIME_VERSION 2") ||
              (!needs_ownership && source.contains("#define WC2_RANDOM_SPAWN_RUNTIME_VERSION 1"))) {
            return Ok(false);
        }
        if needs_ownership {
            let ownership_tokens: &[&str] = match *name {
                "Model.h" => &["candidateOwner", "candidateCountry", "spawnOwner", "spawnCountry"],
                "Config.cpp" => &["action.candidateOwner =", "action.candidateCountry =", "action.spawnOwner =", "action.spawnCountry ="],
                "Validation.cpp" => &["action.candidateOwner", "action.candidateCountry", "action.spawnOwner", "action.spawnCountry"],
                "Projection.cpp" => &["action.candidateOwner", "action.spawnOwner", "area.country = spawnCountry"],
                "Actions.cpp" => &["action->spawnOwner", "SetConfiguredAreaOwner(areaId, owner)"],
                "World.h" => &["SetConfiguredAreaOwner"],
                "World.cpp" => &["bool SetConfiguredAreaOwner", "g_Scene.SetAreaCountry(areaId, targetCountry)"],
                _ => &[],
            };
            if !ownership_tokens.iter().all(|token| source.contains(token)) { return Ok(false); }
        }
    }
    let cmake = read_working_copy_file(main, &main.join("cpp/CMakeLists.txt"))?;
    let cmake = String::from_utf8_lossy(&cmake);
    Ok(required.iter().filter(|(name, _)| name.ends_with(".cpp"))
        .all(|(name, _)| cmake.contains(&format!("code/scenario_events/{name}"))))
}

fn supports_country_incident_runtime(assets: &Path) -> Result<bool, CommandError> {
    if !supports_random_spawn_runtime(assets, true)? { return Ok(false); }
    let main = assets.parent().ok_or_else(|| CommandError::new(
        "INVALID_REMAKE_PROJECT", "事件部署目标缺少 main 目录", false))?;
    let required: &[(&str, &[&str])] = &[
        ("code/scenario_events/Model.h", &["#define WC2_COUNTRY_INCIDENT_RUNTIME_VERSION 1", "incidentCountryId"]),
        ("code/scenario_events/Incidents.cpp", &["ChooseIncidentCountry", "ChooseIncidentCapital", "AverageIncome", "revivalKey"]),
        ("code/scenario_events/Config.cpp", &["action.defeatWait =", "action.reviveGap ="]),
        ("code/scenario_events/Validation.cpp", &["ValidateCountryIncidentParameters", "countryIncident"]),
        ("code/scenario_events/Projection.cpp", &["ChooseIncidentCountry(action)", "MakeIncidentSpawn"]),
        ("code/scenario_events/Actions.cpp", &["ApplyCountryIncident(context, eventDef, *action)"]),
        ("code/scenario_events/Effects.cpp", &["IncidentMatchesTemporaryEffect"]),
        ("code/scenario_events/History.cpp", &["CountryIncidentDetails"]),
        ("code/scenario_events/Persistence.cpp", &["entry.details", "EVENT_SAVE_LEGACY_VERSION_15"]),
        ("code/scenario_events/Signals.cpp", &["TrackIncidentDefeats();"]),
        ("code/scenario_events/Notices.cpp", &["CountryIncidentDetails", "beforeTurn"]),
        ("code/AndroidOverlayBridge.cpp", &["const bool beforeTurn", "!beforeTurn", "HasPendingBeforeTurnNotices"]),
        ("code/CGameState.cpp", &["HasPendingBeforeTurnNotices()", "CompleteBeforeTurnNotice(lifecycleEventId)", "g_deferredPlayerBegin"]),
        ("CMakeLists.txt", &["code/scenario_events/Incidents.cpp"]),
    ];
    for (name, tokens) in required {
        let path = main.join("cpp").join(name);
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法核验随机国家事件运行时 {name}：{error}"), true)),
            Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 2 * 1024 * 1024 => return Ok(false),
            Ok(_) => {}
        }
        let bytes = read_working_copy_file(main, &path)?;
        let source = String::from_utf8_lossy(&bytes);
        if !tokens.iter().all(|token| source.contains(token)) { return Ok(false); }
    }
    Ok(true)
}

pub(super) fn collect_event_deployment_inventory(
    imported_documents: &BTreeMap<String, ImportedEventDocument>,
    assets_root: &Path,
    target_scope: DeployTargetScope,
    target_bindings: &BTreeMap<String, EventDeployTargetBinding>,
) -> Result<EventDeploymentInventory, CommandError> {
    let canonical_assets = fs::canonicalize(assets_root).map_err(|error| {
        CommandError::new(
            "INVALID_REMAKE_PROJECT",
            format!("无法规范化 WC2 assets 目录：{error}"),
            false,
        )
    })?;
    let mut files = BTreeMap::<String, AssetsDeploymentStateFile>::new();
    let mut removals = BTreeMap::<String, String>::new();
    let mut used_bindings = BTreeSet::new();
    let mut inventory = EventDeploymentInventory::default();

    for (import_id, imported) in imported_documents {
        if imported.working_copy_path == imported.deployed_working_copy_path {
            continue;
        }
        inventory.import_ids.push(import_id.clone());
        let source_in_assets = imported.source_path.parent() == Some(canonical_assets.as_path())
            && imported.source_path.file_name()
                == Some(std::ffi::OsStr::new(&imported.contract.file_name));
        let external_binding = if source_in_assets {
            if target_bindings.contains_key(import_id) {
                used_bindings.insert(import_id.clone());
                inventory.blockers.push(format!(
                    "事件工作副本 {import_id} 已属于当前 WC2 assets，不需要外部部署目标绑定"
                ));
            }
            None
        } else {
            let Some(binding) = target_bindings.get(import_id) else {
                inventory.blockers.push(format!(
                    "事件工作副本 {import_id} 来自外部；必须显式确认部署到当前 WC2 的 {}",
                    imported.contract.file_name
                ));
                continue;
            };
            used_bindings.insert(import_id.clone());
            if binding.document_path != imported.contract.file_name {
                inventory.blockers.push(format!(
                    "事件工作副本 {import_id} 的显式目标必须是 {}，不能改写事件文档身份",
                    imported.contract.file_name
                ));
                continue;
            }
            Some(binding.clone())
        };

        let current = load_verified_scenario_events_xml_inspection(
            &imported.working_copy_path,
            &imported.contract,
        )?;
        if current.document != imported.document || current.popup_layout != imported.popup_layout {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                format!("事件工作副本 {import_id} 的部署状态与磁盘规范状态不一致"),
                false,
            ));
        }
        let blocking_issues = validate_scenario_event_bundle(
            &current.document,
            &current.contract,
            current.popup_layout.as_ref(),
        )
        .into_iter()
        .filter(|issue| matches!(issue.level, IssueLevel::Error))
        .collect::<Vec<_>>();
        if !blocking_issues.is_empty() {
            inventory.blockers.push(format!(
                "事件工作副本 {import_id} 仍有 {} 项阻断错误：{}",
                blocking_issues.len(),
                blocking_issues
                    .iter()
                    .take(3)
                    .map(|issue| issue.message.as_str())
                    .collect::<Vec<_>>()
                    .join("；")
            ));
            continue;
        }

        let needs_country_incident = current.document.scenarios.iter()
            .flat_map(|scenario| &scenario.events)
            .flat_map(|event| event.actions.iter().chain(event.choices.iter().flat_map(|choice| &choice.actions)))
            .any(|action| action.attributes.get("type").map(String::as_str) == Some("countryIncident"));
        if needs_country_incident && !supports_country_incident_runtime(&canonical_assets)? {
            inventory.blockers.push("目标游戏源码尚未完整支持随机国家事件、复国与结果记录，请同步对应运行时并重新编译后使用此效果".into());
            continue;
        }
        let needs_random_spawn = current.document.scenarios.iter()
            .flat_map(|scenario| &scenario.events)
            .flat_map(|event| event.actions.iter().chain(event.choices.iter().flat_map(|choice| &choice.actions)))
            .any(|action| action.attributes.get("type").map(String::as_str) == Some("randomSpawnArmy"));
        let needs_ownership = current.document.scenarios.iter()
            .flat_map(|scenario| &scenario.events)
            .flat_map(|event| event.actions.iter().chain(event.choices.iter().flat_map(|choice| &choice.actions)))
            .any(|action| action.attributes.get("type").map(String::as_str) == Some("randomSpawnArmy") &&
                (action.attributes.get("candidateOwner").map(String::as_str).unwrap_or("army") != "army" ||
                 action.attributes.get("spawnOwner").map(String::as_str).unwrap_or("keep") != "keep"));
        if needs_random_spawn && !supports_random_spawn_runtime(&canonical_assets, needs_ownership)? {
            inventory.blockers.push("目标游戏源码尚未完整支持随机生成部队，请同步事件运行时并重新编译游戏后使用此效果".into());
            continue;
        }

        let baseline = if external_binding.is_some() {
            let target_path = canonical_assets.join(&imported.contract.file_name);
            match fs::symlink_metadata(&target_path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => {
                    inventory.blockers.push(format!(
                        "事件工作副本 {import_id} 的显式目标无法读取：{error}"
                    ));
                    continue;
                }
                Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                    inventory.blockers.push(format!(
                        "事件工作副本 {import_id} 的显式目标必须是非符号链接普通文件，或尚不存在"
                    ));
                    continue;
                }
                Ok(_) => match inspect_scenario_events_xml(&target_path) {
                    Ok(target) => Some(target),
                    Err(error) => {
                        inventory.blockers.push(format!(
                            "事件工作副本 {import_id} 的显式 WC2 目标无法作为事件包接管：{}",
                            error.message
                        ));
                        continue;
                    }
                },
            }
        } else {
            let baseline = inspect_scenario_events_xml(
                &imported
                    .deployed_working_copy_path
                    .join(&imported.contract.file_name),
            )?;
            let source_path = canonical_assets.join(&imported.contract.file_name);
            match fs::symlink_metadata(&source_path) {
                Err(error)
                    if error.kind() == std::io::ErrorKind::NotFound
                        && imported.source_baseline_sha256.is_none() =>
                {
                    None
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    inventory.blockers.push(format!(
                        "事件工作副本 {import_id} 的 WC2 事件源已经丢失；请恢复源文件或重新导入"
                    ));
                    continue;
                }
                Err(error) => {
                    inventory.blockers.push(format!(
                        "事件工作副本 {import_id} 的 WC2 事件源无法读取：{error}"
                    ));
                    continue;
                }
                Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                    inventory.blockers.push(format!(
                        "事件工作副本 {import_id} 的 WC2 事件源必须是非符号链接普通文件，或在首次部署前尚不存在"
                    ));
                    continue;
                }
                Ok(_) => match inspect_scenario_events_xml(&source_path) {
                    Ok(source) if source == baseline || source == current => Some(source),
                    Ok(_) => {
                        inventory.blockers.push(format!(
                            "事件工作副本 {import_id} 导入后 WC2 事件源已被外部修改；请重新导入并合并差异"
                        ));
                        continue;
                    }
                    Err(error) => {
                        inventory.blockers.push(format!(
                            "事件工作副本 {import_id} 的 WC2 事件源无法复检：{}",
                            error.message
                        ));
                        continue;
                    }
                },
            }
        };

        let xml_path = imported
            .working_copy_path
            .join(&imported.contract.file_name);
        let mut states = vec![AssetsDeploymentStateFile {
            relative_path: imported.contract.file_name.clone(),
            bytes: read_working_copy_file(&imported.working_copy_path, &xml_path)?,
        }];
        for asset in &current.contract.assets {
            states.push(AssetsDeploymentStateFile {
                relative_path: asset.relative_path.clone(),
                bytes: read_verified_scenario_event_asset(&imported.working_copy_path, asset)?,
            });
        }
        let is_external = external_binding.is_some();
        if let Some(binding) = external_binding {
            inventory.target_bindings.push(binding);
            inventory
                .external_target_paths
                .extend(states.iter().map(|state| state.relative_path.clone()));
        }
        for state in states {
            let key = state.relative_path.to_ascii_lowercase();
            match files.get(&key) {
                Some(existing) if existing.bytes == state.bytes => {}
                Some(_) => inventory.blockers.push(format!(
                    "多个脏事件工作副本为同一部署路径提供了不同内容：{}",
                    state.relative_path
                )),
                None => {
                    files.insert(key, state);
                }
            }
        }

        let current_assets = current
            .contract
            .assets
            .iter()
            .map(|asset| asset.relative_path.to_ascii_lowercase())
            .collect::<BTreeSet<_>>();
        if let Some(baseline) = baseline {
            for asset in baseline.contract.assets {
                let key = asset.relative_path.to_ascii_lowercase();
                if !current_assets.contains(&key) {
                    if is_external {
                        inventory
                            .external_target_paths
                            .push(asset.relative_path.clone());
                    }
                    removals.entry(key).or_insert(asset.relative_path);
                }
            }
        }
    }

    for import_id in target_bindings.keys() {
        if !used_bindings.contains(import_id) {
            inventory.blockers.push(format!(
                "事件部署目标绑定引用了未知、未修改或已失效的工作副本 {import_id}"
            ));
        }
    }

    removals.retain(|key, _| !files.contains_key(key));
    inventory.import_ids.sort();
    inventory.blockers.sort();
    inventory.blockers.dedup();
    inventory.state_files = files.into_values().collect();
    inventory.removed_asset_files = removals.into_values().collect();
    inventory.external_target_paths.sort();
    inventory.external_target_paths.dedup();
    inventory.target_bindings.sort();
    inventory.file_names = inventory
        .state_files
        .iter()
        .map(|state| {
            deployment_relative_path(
                DeployTargetScope::Assets,
                target_scope,
                &state.relative_path,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    inventory.file_names.sort();
    inventory.removed_asset_files.sort();
    Ok(inventory)
}
