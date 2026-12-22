use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

use domain::{
    CampaignCardSeries, CanonicalBattlePresentationProject, CanonicalConquestListProject,
    CanonicalScenarioMode, CommandError, ScenarioResourceDescriptor, ScenarioRuntimeIdentityEntry,
    ScenarioRuntimeIdentityEvidence, ScenarioRuntimeIdentityEvidenceKind,
    ScenarioRuntimeIdentityReport, ScenarioRuntimeIdentityStatus,
};

use crate::inspect_scenario_xml;

const REPORT_PROTOCOL: &str = "scenario-runtime-identity/v1";
const CMAKE_PATH: &str = "app/src/main/cpp/CMakeLists.txt";
const MAX_PROJECT_SOURCE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_COMPILED_SOURCE_PATHS: usize = 2_048;
const MAX_IDENTITY_ENTRIES: usize = 200_000;
const PRESENTATION_ONLY_BATTLE_SERIES: &str = "multiplay";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BattleSeriesKind {
    Runtime,
    PresentationOnly,
    Unknown,
}

#[derive(Debug)]
struct CompiledIdentityEvidence {
    conquest_offset: i32,
    source_path: String,
    detail: String,
}

pub fn inspect_scenario_runtime_identity(
    project_root: &Path,
    resources: &[ScenarioResourceDescriptor],
    conquest_list: &CanonicalConquestListProject,
    battle_list: &CanonicalBattlePresentationProject,
) -> Result<ScenarioRuntimeIdentityReport, CommandError> {
    if resources.len() > MAX_IDENTITY_ENTRIES {
        return Err(invalid(format!(
            "场景运行时身份资源数量超过 {MAX_IDENTITY_ENTRIES} 个安全上限"
        )));
    }
    let root = canonical_project_root(project_root)?;
    let compiled = inspect_compiled_identity(&root);
    let mut report = ScenarioRuntimeIdentityReport {
        protocol: REPORT_PROTOCOL.into(),
        lifecycle_ready: false,
        creation_ready: Some(false),
        creation_blockers: Vec::new(),
        conquest_resource_offset: compiled.as_ref().ok().map(|value| value.conquest_offset),
        compiled_source_path: compiled
            .as_ref()
            .ok()
            .map(|value| value.source_path.clone()),
        blockers: Vec::new(),
        entries: Vec::new(),
    };
    let compiled = match compiled {
        Ok(compiled) => Some(compiled),
        Err(message) => {
            report.blockers.push(message);
            None
        }
    };

    if conquest_list.opaque_entry_count > 0 {
        report.blockers.push(format!(
            "conquestlist.xml 包含 {} 个无法建立运行身份的不透明条目",
            conquest_list.opaque_entry_count
        ));
    }
    if battle_list.opaque_battle_count > 0 {
        report.blockers.push(format!(
            "battlelist.xml 包含 {} 个无法建立运行身份的不透明条目",
            battle_list.opaque_battle_count
        ));
    }

    let inventory = scenario_inventory(resources, &mut report.blockers);
    report.creation_blockers = report.blockers.clone();
    let mut claimed = BTreeSet::new();
    append_conquest_entries(
        &mut report,
        conquest_list,
        compiled.as_ref(),
        &inventory,
        &mut claimed,
    );
    append_battle_entries(
        &mut report,
        battle_list,
        compiled.as_ref(),
        &inventory,
        &mut claimed,
    );
    append_orphans(&mut report, &inventory, &claimed);
    let mut identities = BTreeSet::new();
    let duplicates = report.entries.iter().filter_map(|entry| {
        let name = entry.scenario_file_name.to_ascii_lowercase();
        (!identities.insert(name.clone())).then_some(name)
    }).collect::<BTreeSet<_>>();
    for name in duplicates {
        append_identity_blocker(&mut report, format!("场景 {name} 存在重复列表或资源身份"), true);
    }
    report.entries.sort_by(identity_entry_sort_key);
    report.blockers.sort();
    report.blockers.dedup();
    report.creation_blockers.sort();
    report.creation_blockers.dedup();
    report.creation_ready = Some(report.creation_blockers.is_empty());
    report.lifecycle_ready = report.blockers.is_empty()
        && report
            .entries
            .iter()
            .all(|entry| matches!(entry.status,
                ScenarioRuntimeIdentityStatus::Verified | ScenarioRuntimeIdentityStatus::Orphan
            ) && entry.blockers.is_empty());
    Ok(report)
}

fn append_identity_blocker(report: &mut ScenarioRuntimeIdentityReport, message: String, prevents_creation: bool) {
    if prevents_creation {
        report.creation_blockers.push(message.clone());
    }
    report.blockers.push(message);
}

fn append_conquest_entries(
    report: &mut ScenarioRuntimeIdentityReport,
    project: &CanonicalConquestListProject,
    compiled: Option<&CompiledIdentityEvidence>,
    inventory: &BTreeMap<String, Vec<&ScenarioResourceDescriptor>>,
    claimed: &mut BTreeSet<String>,
) {
    if !project.initialized {
        append_identity_blocker(report,
            "conquestlist.xml 未初始化，无法证明征服显示编号与物理资源编号".into(), true);
        return;
    }
    for item in &project.entries {
        let mut blockers = Vec::new();
        let mut evidence = vec![ScenarioRuntimeIdentityEvidence {
            kind: ScenarioRuntimeIdentityEvidenceKind::ListEntry,
            source_path: "app/src/main/assets/conquestlist.xml".into(),
            detail: format!(
                "条目 {} 声明显示编号 {}",
                item.name, item.display_index
            ),
        }];
        let resource_index = compiled.and_then(|compiled| {
            evidence.push(compiled_evidence(compiled));
            conquest_resource_index(item.display_index, compiled.conquest_offset)
        });
        if compiled.is_none() {
            blockers.push("缺少可验证的已编译 NewGame 征服资源偏移".into());
        }
        if compiled.is_some() && resource_index.is_none() {
            blockers.push("征服显示编号与已编译偏移组合后越出正 u32 范围".into());
        }
        let scenario_file_name = resource_index
            .map(|index| format!("conquest_{index}.xml"))
            .unwrap_or_else(|| format!("conquest_{}.xml", item.display_index));
        let missing_only = blockers.is_empty()
            && !inventory.contains_key(&scenario_file_name.to_ascii_lowercase());
        let resource = resolve_inventory_resource(
            inventory,
            &scenario_file_name,
            &mut blockers,
            &mut evidence,
        );
        let mut runtime_file_names = Vec::new();
        let resource_id = resource.map(|resource| resource.resource_id.clone());
        if let Some(resource) = resource {
            claimed.insert(resource.file_name.to_ascii_lowercase());
            inspect_runtime_files(
                resource,
                CanonicalScenarioMode::Conquest,
                resource_index,
                &mut runtime_file_names,
                &mut blockers,
                &mut evidence,
            );
        }
        if !blockers.is_empty() {
            append_identity_blocker(report, format!(
                "征服 {} 的运行时身份不完整：{}",
                item.display_index,
                blockers.join("；")
            ), !missing_only);
        }
        report.entries.push(ScenarioRuntimeIdentityEntry {
            mode: CanonicalScenarioMode::Conquest,
            display_name: item.name.clone(),
            display_index: Some(item.display_index),
            resource_index,
            series: None,
            level: None,
            scenario_file_name,
            runtime_file_names,
            resource_id,
            status: status_from_blockers(resource.is_some(), &blockers),
            blockers,
            evidence,
        });
    }
}

fn append_battle_entries(
    report: &mut ScenarioRuntimeIdentityReport,
    project: &CanonicalBattlePresentationProject,
    compiled: Option<&CompiledIdentityEvidence>,
    inventory: &BTreeMap<String, Vec<&ScenarioResourceDescriptor>>,
    claimed: &mut BTreeSet<String>,
) {
    if !project.initialized {
        append_identity_blocker(report,
            "battlelist.xml 未初始化，无法证明战役条目与物理资源身份".into(), true);
        return;
    }
    for item in &project.battles {
        let series_kind = classify_battle_series(&item.series);
        if series_kind == BattleSeriesKind::PresentationOnly {
            continue;
        }
        let scenario_file_name = format!("battle_{}{}.xml", item.series, item.level);
        let mut blockers = Vec::new();
        let mut evidence = vec![ScenarioRuntimeIdentityEvidence {
            kind: ScenarioRuntimeIdentityEvidenceKind::ListEntry,
            source_path: "app/src/main/assets/battlelist.xml".into(),
            detail: format!("条目 {} 映射系列 {}、关卡 {}", item.name, item.series, item.level),
        }];
        if series_kind == BattleSeriesKind::Unknown {
            blockers.push(format!(
                "系列 {} 不是 WC2 已验证的单人战役运行系列",
                item.series
            ));
        }
        if let Some(compiled) = compiled {
            evidence.push(compiled_evidence(compiled));
        } else {
            blockers.push("缺少可验证的已编译 NewGame 文件名调用入口".into());
        }
        let missing_only = blockers.is_empty()
            && !inventory.contains_key(&scenario_file_name.to_ascii_lowercase());
        let resource = resolve_inventory_resource(
            inventory,
            &scenario_file_name,
            &mut blockers,
            &mut evidence,
        );
        let mut runtime_file_names = Vec::new();
        let resource_id = resource.map(|resource| resource.resource_id.clone());
        if let Some(resource) = resource {
            claimed.insert(resource.file_name.to_ascii_lowercase());
            inspect_runtime_files(
                resource,
                CanonicalScenarioMode::Battle,
                None,
                &mut runtime_file_names,
                &mut blockers,
                &mut evidence,
            );
        }
        if !blockers.is_empty() {
            append_identity_blocker(report, format!(
                "战役 {} {} 的运行时身份不完整：{}",
                item.series,
                item.level,
                blockers.join("；")
            ), !missing_only);
        }
        report.entries.push(ScenarioRuntimeIdentityEntry {
            mode: CanonicalScenarioMode::Battle,
            display_name: item.name.clone(),
            display_index: None,
            resource_index: None,
            series: Some(item.series.clone()),
            level: Some(item.level),
            scenario_file_name,
            runtime_file_names,
            resource_id,
            status: status_from_blockers(resource.is_some(), &blockers),
            blockers,
            evidence,
        });
    }
}

fn classify_battle_series(value: &str) -> BattleSeriesKind {
    if CampaignCardSeries::from_runtime_id(value).is_some() {
        BattleSeriesKind::Runtime
    } else if value == PRESENTATION_ONLY_BATTLE_SERIES {
        BattleSeriesKind::PresentationOnly
    } else {
        BattleSeriesKind::Unknown
    }
}

fn append_orphans(
    report: &mut ScenarioRuntimeIdentityReport,
    inventory: &BTreeMap<String, Vec<&ScenarioResourceDescriptor>>,
    claimed: &BTreeSet<String>,
) {
    for resources in inventory.values() {
        for resource in resources {
            if claimed.contains(&resource.file_name.to_ascii_lowercase()) {
                continue;
            }
            let mut blockers = Vec::new();
            let mut runtime_file_names = Vec::new();
            let mut evidence = vec![ScenarioRuntimeIdentityEvidence {
                kind: ScenarioRuntimeIdentityEvidenceKind::AssetInventory,
                source_path: resource.relative_path.clone(),
                detail: "未列入关卡入口的保留资源；不自动添加入口或删除文件".into(),
            }];
            inspect_runtime_files(resource, resource.mode, None,
                &mut runtime_file_names, &mut blockers, &mut evidence);
            if report.entries.iter().any(|entry| entry.runtime_file_names.iter().any(|name|
                runtime_file_names.iter().any(|other| other.eq_ignore_ascii_case(name)))) {
                blockers.push("保留场景与其它场景共用运行 BIN，涉及文件删除或恢复的操作需要独立资源身份".into());
            }
            if !blockers.is_empty() {
                append_identity_blocker(report, format!("保留场景 {} 的资源检查失败：{}",
                    resource.file_name, blockers.join("；")), true);
            }
            report.entries.push(ScenarioRuntimeIdentityEntry {
                mode: resource.mode,
                display_name: resource.file_name.clone(),
                display_index: None,
                resource_index: parse_conquest_file_index(&resource.file_name),
                series: parse_battle_file_identity(&resource.file_name)
                    .map(|(series, _)| series),
                level: parse_battle_file_identity(&resource.file_name).map(|(_, level)| level),
                scenario_file_name: resource.file_name.clone(),
                runtime_file_names,
                resource_id: Some(resource.resource_id.clone()),
                status: ScenarioRuntimeIdentityStatus::Orphan,
                blockers,
                evidence,
            });
        }
    }
}

fn resolve_inventory_resource<'a>(
    inventory: &'a BTreeMap<String, Vec<&'a ScenarioResourceDescriptor>>,
    file_name: &str,
    blockers: &mut Vec<String>,
    evidence: &mut Vec<ScenarioRuntimeIdentityEvidence>,
) -> Option<&'a ScenarioResourceDescriptor> {
    let Some(resources) = inventory.get(&file_name.to_ascii_lowercase()) else {
        blockers.push(format!("缺少物理场景文件 {file_name}"));
        return None;
    };
    if resources.len() != 1 {
        blockers.push(format!("物理场景文件 {file_name} 存在大小写冲突或重复身份"));
        return None;
    }
    let resource = resources[0];
    evidence.push(ScenarioRuntimeIdentityEvidence {
        kind: ScenarioRuntimeIdentityEvidenceKind::AssetInventory,
        source_path: resource.relative_path.clone(),
        detail: "列表推导文件名与 assets 库存唯一匹配".into(),
    });
    Some(resource)
}

fn inspect_runtime_files(
    resource: &ScenarioResourceDescriptor,
    expected_mode: CanonicalScenarioMode,
    _expected_resource_index: Option<u32>,
    runtime_file_names: &mut Vec<String>,
    blockers: &mut Vec<String>,
    evidence: &mut Vec<ScenarioRuntimeIdentityEvidence>,
) {
    let inspection = match inspect_scenario_xml(Path::new(&resource.artifact_path)) {
        Ok(inspection) => inspection,
        Err(error) => {
            blockers.push(format!("{} 未通过场景 XML 与运行资源检查：{}", resource.file_name, error.message));
            return;
        }
    };
    if inspection.scenario.mode != expected_mode {
        blockers.push(format!("{} 的场景模式与列表种类不一致", resource.file_name));
    }
    if inspection.contract.file_name != resource.file_name {
        blockers.push(format!("{} 的合同文件名与资源库存不一致", resource.file_name));
    }
    evidence.push(ScenarioRuntimeIdentityEvidence {
        kind: ScenarioRuntimeIdentityEvidenceKind::ScenarioXml,
        source_path: resource.relative_path.clone(),
        detail: format!(
            "场景 XML 已解析为 map={}、mode={:?}",
            inspection.scenario.map_id, inspection.scenario.mode
        ),
    });
    match (
        inspection.scenario.areas_enable.as_deref(),
        inspection.contract.runtime_evidence.areas_enable.as_ref(),
    ) {
        (Some(reference), Some(contract))
            if contract.file_name.eq_ignore_ascii_case(reference) =>
        {
            runtime_file_names.push(contract.file_name.clone());
            evidence.push(ScenarioRuntimeIdentityEvidence {
                kind: ScenarioRuntimeIdentityEvidenceKind::RuntimeFile,
                source_path: format!("app/src/main/assets/{}", contract.file_name),
                detail: format!(
                    "运行 BIN 已通过长度 {} 与 SHA-256 复检",
                    contract.byte_length
                ),
            });
        }
        (Some(reference), Some(contract)) => blockers.push(format!(
            "场景 areasenable={reference} 与已校验的运行文件 {} 不一致", contract.file_name
        )),
        (Some(reference), None) => blockers.push(format!(
            "场景 areasenable={reference}，但对应运行文件缺失或未通过检查"
        )),
        (None, _) => blockers.push("场景缺少 areasenable 运行资源引用".into()),
    }
}

fn scenario_inventory<'a>(
    resources: &'a [ScenarioResourceDescriptor],
    blockers: &mut Vec<String>,
) -> BTreeMap<String, Vec<&'a ScenarioResourceDescriptor>> {
    let mut inventory = BTreeMap::<String, Vec<&ScenarioResourceDescriptor>>::new();
    for resource in resources {
        inventory
            .entry(resource.file_name.to_ascii_lowercase())
            .or_default()
            .push(resource);
    }
    for (name, entries) in &inventory {
        if entries.len() > 1 {
            blockers.push(format!("场景资源库存包含重复或大小写冲突文件 {name}"));
        }
    }
    inventory
}

pub(crate) fn conquest_scenario_file_names(
    project_root: &Path,
    list: &CanonicalConquestListProject,
) -> Result<BTreeSet<String>, CommandError> {
    if !list.initialized || list.opaque_entry_count > 0 {
        return Err(invalid("征服入口尚不能完整解析，无法确定其引用的剧本文件"));
    }
    if list.entries.is_empty() { return Ok(BTreeSet::new()); }
    let compiled = inspect_compiled_identity(&canonical_project_root(project_root)?)
        .map_err(invalid)?;
    list.entries.iter().map(|entry| {
        conquest_resource_index(entry.display_index, compiled.conquest_offset)
            .map(|index| format!("conquest_{index}.xml"))
            .ok_or_else(|| invalid("征服显示编号与已编译偏移组合后越出正 u32 范围"))
    }).collect()
}

fn conquest_resource_index(display_index: u32, offset: i32) -> Option<u32> {
    u32::try_from(i64::from(display_index) + i64::from(offset)).ok().filter(|index| *index > 0)
}

fn inspect_compiled_identity(root: &Path) -> Result<CompiledIdentityEvidence, String> {
    let cmake = read_project_text(root, CMAKE_PATH, "CMake 工程清单")
        .map_err(|error| error.message)?;
    let candidates = compiled_new_game_sources(&cmake)?;
    if candidates.len() != 1 {
        return Err(format!(
            "CMake 工程必须且只能编译一个可识别的 GameBattleStartEnd.cpp，实际为 {} 个",
            candidates.len()
        ));
    }
    let source_path = format!("app/src/main/cpp/{}", candidates[0]);
    let source = read_project_text(root, &source_path, "已编译 NewGame 源码")
        .map_err(|error| error.message)?;
    let source = strip_cpp_comments(&source)?;
    let (parameters, body) = extract_single_new_game(&source)?;
    let parameter_parts = split_top_level(parameters, ',')?;
    if parameter_parts.len() < 4 {
        return Err("CGameManager::NewGame 参数数量不足，不能证明运行身份".into());
    }
    let game_mode = last_identifier(&parameter_parts[0])
        .ok_or_else(|| "无法识别 NewGame 的 GameMode 参数".to_owned())?;
    let map_id = last_identifier(&parameter_parts[1])
        .ok_or_else(|| "无法识别 NewGame 的 MapId 参数".to_owned())?;
    let calls = find_function_calls(body, "GetBattleFileName")?;
    if calls.len() != 1 {
        return Err(format!(
            "NewGame 必须且只能调用一次 GetBattleFileName，实际为 {} 次",
            calls.len()
        ));
    }
    let arguments = split_top_level(calls[0], ',')?;
    if arguments.len() < 5 || compact_expression(&arguments[0]) != game_mode {
        return Err("GetBattleFileName 的 GameMode 参数无法与 NewGame 入口建立身份".into());
    }
    let conquest_offset = affine_parameter_offset(&arguments[1], &map_id)
        .ok_or_else(|| "GetBattleFileName 的 MapId 参数不是受支持的常量仿射表达式".to_owned())?;
    if conquest_offset.unsigned_abs() > 1_000 {
        return Err("GetBattleFileName 的征服资源偏移超过 1000 安全上限".into());
    }
    Ok(CompiledIdentityEvidence {
        conquest_offset,
        source_path,
        detail: format!(
            "已编译 NewGame 将 {map_id} 以常量偏移 {conquest_offset:+} 传入 GetBattleFileName"
        ),
    })
}

fn compiled_new_game_sources(cmake: &str) -> Result<Vec<String>, String> {
    let mut paths = BTreeSet::new();
    for line in cmake.lines() {
        let line = line.split('#').next().unwrap_or_default();
        for token in line.split(|character: char| {
            character.is_whitespace() || matches!(character, '(' | ')' | '"' | '\'')
        }) {
            let normalized = token.trim().replace('\\', "/");
            if normalized.is_empty() || !normalized.to_ascii_lowercase().ends_with(".cpp") {
                continue;
            }
            if paths.len() >= MAX_COMPILED_SOURCE_PATHS {
                return Err("CMake 编译源码路径数量超过 2048 个安全上限".into());
            }
            let lower = normalized.to_ascii_lowercase();
            if lower.ends_with("gamebattlestartend.cpp") {
                validate_relative_project_path(&normalized).map_err(|error| error.message)?;
                paths.insert(normalized);
            }
        }
    }
    Ok(paths.into_iter().collect())
}

fn extract_single_new_game(source: &str) -> Result<(&str, &str), String> {
    let needle = "CGameManager::NewGame";
    let mut matches = Vec::new();
    let mut cursor = 0usize;
    while let Some(relative) = source[cursor..].find(needle) {
        let start = cursor + relative;
        cursor = start + needle.len();
        if !identifier_boundary(source, start, needle.len()) {
            continue;
        }
        let open = skip_ascii_whitespace(source, cursor);
        if source.as_bytes().get(open) != Some(&b'(') {
            continue;
        }
        let close = matching_delimiter(source, open, b'(', b')')?;
        let body_open = skip_ascii_whitespace(source, close + 1);
        if source.as_bytes().get(body_open) != Some(&b'{') {
            continue;
        }
        let body_close = matching_delimiter(source, body_open, b'{', b'}')?;
        matches.push((&source[open + 1..close], &source[body_open + 1..body_close]));
    }
    if matches.len() != 1 {
        return Err(format!(
            "已编译源码必须且只能定义一个 CGameManager::NewGame，实际为 {} 个",
            matches.len()
        ));
    }
    Ok(matches.remove(0))
}

fn find_function_calls<'a>(source: &'a str, name: &str) -> Result<Vec<&'a str>, String> {
    let mut calls = Vec::new();
    let mut cursor = 0usize;
    while let Some(relative) = source[cursor..].find(name) {
        let start = cursor + relative;
        cursor = start + name.len();
        if !identifier_boundary(source, start, name.len()) {
            continue;
        }
        let open = skip_ascii_whitespace(source, cursor);
        if source.as_bytes().get(open) != Some(&b'(') {
            continue;
        }
        let close = matching_delimiter(source, open, b'(', b')')?;
        calls.push(&source[open + 1..close]);
        cursor = close + 1;
    }
    Ok(calls)
}

fn split_top_level(source: &str, separator: char) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    let mut start = 0usize;
    let mut round = 0u32;
    let mut square = 0u32;
    let mut brace = 0u32;
    let mut quote = None;
    let bytes = source.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if byte == b'\\' {
                index = index.saturating_add(2);
                continue;
            }
            if byte == active {
                quote = None;
            }
            index += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'(' => round = round.saturating_add(1),
            b')' => round = round.checked_sub(1).ok_or_else(|| "C++ 表达式圆括号不平衡".to_owned())?,
            b'[' => square = square.saturating_add(1),
            b']' => square = square.checked_sub(1).ok_or_else(|| "C++ 表达式方括号不平衡".to_owned())?,
            b'{' => brace = brace.saturating_add(1),
            b'}' => brace = brace.checked_sub(1).ok_or_else(|| "C++ 表达式花括号不平衡".to_owned())?,
            value if value == separator as u8 && round == 0 && square == 0 && brace == 0 => {
                result.push(source[start..index].trim().to_owned());
                start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    if quote.is_some() || round != 0 || square != 0 || brace != 0 {
        return Err("C++ 表达式引号或分隔符不平衡".into());
    }
    result.push(source[start..].trim().to_owned());
    Ok(result)
}

fn matching_delimiter(source: &str, start: usize, open: u8, close: u8) -> Result<usize, String> {
    let bytes = source.as_bytes();
    let mut depth = 0u32;
    let mut quote = None;
    let mut index = start;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if byte == b'\\' {
                index = index.saturating_add(2);
                continue;
            }
            if byte == active {
                quote = None;
            }
            index += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            value if value == open => depth = depth.saturating_add(1),
            value if value == close => {
                depth = depth.checked_sub(1).ok_or_else(|| "C++ 分隔符不平衡".to_owned())?;
                if depth == 0 {
                    return Ok(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    Err("C++ 分隔符未闭合".into())
}

fn strip_cpp_comments(source: &str) -> Result<String, String> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Code,
        LineComment,
        BlockComment,
        String,
        Character,
    }
    let bytes = source.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut state = State::Code;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        let next = bytes.get(index + 1).copied();
        match state {
            State::Code if byte == b'/' && next == Some(b'/') => {
                output.extend_from_slice(b"  ");
                state = State::LineComment;
                index += 2;
            }
            State::Code if byte == b'/' && next == Some(b'*') => {
                output.extend_from_slice(b"  ");
                state = State::BlockComment;
                index += 2;
            }
            State::Code if byte == b'"' => {
                output.push(byte);
                state = State::String;
                index += 1;
            }
            State::Code if byte == b'\'' => {
                output.push(byte);
                state = State::Character;
                index += 1;
            }
            State::LineComment if byte == b'\n' => {
                output.push(byte);
                state = State::Code;
                index += 1;
            }
            State::LineComment => {
                output.push(b' ');
                index += 1;
            }
            State::BlockComment if byte == b'*' && next == Some(b'/') => {
                output.extend_from_slice(b"  ");
                state = State::Code;
                index += 2;
            }
            State::BlockComment => {
                output.push(if byte == b'\n' { b'\n' } else { b' ' });
                index += 1;
            }
            State::String | State::Character if byte == b'\\' => {
                output.push(byte);
                if let Some(next) = next {
                    output.push(next);
                }
                index = index.saturating_add(2);
            }
            State::String if byte == b'"' => {
                output.push(byte);
                state = State::Code;
                index += 1;
            }
            State::Character if byte == b'\'' => {
                output.push(byte);
                state = State::Code;
                index += 1;
            }
            _ => {
                output.push(byte);
                index += 1;
            }
        }
    }
    if matches!(state, State::BlockComment | State::String | State::Character) {
        return Err("已编译 NewGame 源码包含未闭合注释或字符串".into());
    }
    String::from_utf8(output).map_err(|_| "已编译 NewGame 源码不是 UTF-8".into())
}

fn affine_parameter_offset(expression: &str, parameter: &str) -> Option<i32> {
    let compact = strip_wrapping_parentheses(&compact_expression(expression));
    if compact == parameter {
        return Some(0);
    }
    if let Some(suffix) = compact.strip_prefix(parameter) {
        if let Some(value) = suffix.strip_prefix('+') {
            return value.parse::<i32>().ok();
        }
        if let Some(value) = suffix.strip_prefix('-') {
            return value.parse::<i32>().ok()?.checked_neg();
        }
    }
    let suffix = compact.strip_suffix(parameter)?;
    suffix.strip_suffix('+')?.parse::<i32>().ok()
}

fn strip_wrapping_parentheses(value: &str) -> String {
    let mut current = value;
    loop {
        if !current.starts_with('(') || !current.ends_with(')') {
            return current.to_owned();
        }
        let Ok(close) = matching_delimiter(current, 0, b'(', b')') else {
            return current.to_owned();
        };
        if close != current.len() - 1 {
            return current.to_owned();
        }
        current = &current[1..current.len() - 1];
    }
}

fn compact_expression(value: &str) -> String {
    value.chars().filter(|character| !character.is_whitespace()).collect()
}

fn last_identifier(value: &str) -> Option<String> {
    value
        .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .rfind(|part| {
            part.as_bytes()
                .first()
                .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        })
        .map(str::to_owned)
}

fn identifier_boundary(source: &str, start: usize, length: usize) -> bool {
    let bytes = source.as_bytes();
    let identifier = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    !start.checked_sub(1).and_then(|index| bytes.get(index)).is_some_and(|byte| identifier(*byte))
        && !bytes.get(start + length).is_some_and(|byte| identifier(*byte))
}

fn skip_ascii_whitespace(source: &str, mut index: usize) -> usize {
    while source
        .as_bytes()
        .get(index)
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        index += 1;
    }
    index
}

fn read_project_text(root: &Path, relative: &str, label: &str) -> Result<String, CommandError> {
    let relative_path = validate_relative_project_path(relative)?;
    let path = root.join(relative_path);
    let metadata = verify_non_link_project_path(root, &path, label)?;
    if !metadata.is_file() || metadata.len() > MAX_PROJECT_SOURCE_BYTES {
        return Err(invalid(format!(
            "{label}必须是非链接且不超过 4 MiB 的普通文件"
        )));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法解析{label}：{error}")))?;
    if !canonical.starts_with(root) || canonical == root {
        return Err(invalid(format!("{label}越出 WC2 工程根目录")));
    }
    let bytes = fs::read(&canonical)
        .map_err(|error| invalid(format!("无法读取{label}：{error}")))?;
    let final_metadata = verify_non_link_project_path(root, &path, label)?;
    let final_canonical = fs::canonicalize(&path)
        .map_err(|error| invalid(format!("无法复检{label}路径：{error}")))?;
    if !final_metadata.is_file()
        || final_metadata.len() != bytes.len() as u64
        || final_canonical != canonical
    {
        return Err(invalid(format!("{label}在读取过程中发生变化")));
    }
    String::from_utf8(bytes).map_err(|_| invalid(format!("{label}必须使用 UTF-8 编码")))
}

fn verify_non_link_project_path(
    root: &Path,
    path: &Path,
    label: &str,
) -> Result<fs::Metadata, CommandError> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| invalid(format!("{label}越出 WC2 工程根目录")))?;
    let mut current = root.to_path_buf();
    let mut final_metadata = None;
    for component in relative.components() {
        let Component::Normal(segment) = component else {
            return Err(invalid(format!("{label}包含不安全路径分量")));
        };
        current.push(segment);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|error| invalid(format!("无法读取{label}路径：{error}")))?;
        if is_link_like(&metadata) {
            return Err(invalid(format!("{label}路径包含链接或重解析点")));
        }
        if current != path && !metadata.is_dir() {
            return Err(invalid(format!("{label}路径中间分量不是目录")));
        }
        final_metadata = Some(metadata);
    }
    final_metadata.ok_or_else(|| invalid(format!("{label}路径不能为空")))
}

fn validate_relative_project_path(value: &str) -> Result<PathBuf, CommandError> {
    if value.is_empty() || value.len() > 512 || value.contains('\0') || value.contains(':') {
        return Err(invalid("WC2 工程相对源码路径无效"));
    }
    let normalized = value.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(invalid("WC2 工程相对源码路径包含不安全分量"));
    }
    Ok(path.to_path_buf())
}

fn canonical_project_root(root: &Path) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| invalid(format!("无法读取 WC2 工程根目录：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid("WC2 工程根必须是非链接目录"));
    }
    fs::canonicalize(root)
        .map_err(|error| invalid(format!("无法解析 WC2 工程根目录：{error}")))
}

fn compiled_evidence(compiled: &CompiledIdentityEvidence) -> ScenarioRuntimeIdentityEvidence {
    ScenarioRuntimeIdentityEvidence {
        kind: ScenarioRuntimeIdentityEvidenceKind::CompiledCallSite,
        source_path: compiled.source_path.clone(),
        detail: compiled.detail.clone(),
    }
}

fn status_from_blockers(
    resource_present: bool,
    blockers: &[String],
) -> ScenarioRuntimeIdentityStatus {
    if blockers.is_empty() {
        ScenarioRuntimeIdentityStatus::Verified
    } else if resource_present {
        ScenarioRuntimeIdentityStatus::Blocked
    } else {
        ScenarioRuntimeIdentityStatus::Missing
    }
}

fn parse_conquest_file_index(file_name: &str) -> Option<u32> {
    file_name
        .to_ascii_lowercase()
        .strip_prefix("conquest_")?
        .strip_suffix(".xml")?
        .parse::<u32>()
        .ok()
}

fn parse_battle_file_identity(file_name: &str) -> Option<(String, u32)> {
    let lower = file_name.to_ascii_lowercase();
    let suffix = lower.strip_prefix("battle_")?.strip_suffix(".xml")?;
    let split = suffix.bytes().position(|byte| byte.is_ascii_digit())?;
    if split == 0 || split == suffix.len() {
        return None;
    }
    Some((suffix[..split].into(), suffix[split..].parse().ok()?))
}

fn identity_entry_sort_key(
    left: &ScenarioRuntimeIdentityEntry,
    right: &ScenarioRuntimeIdentityEntry,
) -> std::cmp::Ordering {
    let key = |entry: &ScenarioRuntimeIdentityEntry| match entry.mode {
        CanonicalScenarioMode::Conquest => (
            0u8,
            String::new(),
            entry.resource_index.or(entry.display_index).unwrap_or(u32::MAX),
            entry.scenario_file_name.to_ascii_lowercase(),
        ),
        CanonicalScenarioMode::Battle => (
            1u8,
            entry.series.clone().unwrap_or_default(),
            entry.level.unwrap_or(u32::MAX),
            entry.scenario_file_name.to_ascii_lowercase(),
        ),
    };
    key(left).cmp(&key(right))
}

#[cfg(unix)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_SCENARIO_RUNTIME_IDENTITY", message, false)
}
