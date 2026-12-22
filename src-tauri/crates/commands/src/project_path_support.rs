use super::*;

pub(super) fn ensure_scenario_control_runtime(root: &Path, scenario: &CanonicalScenario) -> Result<(), CommandError> {
    if scenario.mode != domain::CanonicalScenarioMode::Conquest
        || !scenario.countries.iter().any(|country| country.control_mode == "fixed") {
        return Ok(());
    }
    let source = fs::read_to_string(root.join("app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp"))
        .map_err(|error| CommandError::new("COUNTRY_CONTROL_RUNTIME_UNSUPPORTED",
            format!("无法检查国家固定控制方支持：{error}"), false))?;
    if !source.contains("\"controlMode\"") || !source.contains("fixedControl") {
        return Err(CommandError::new("COUNTRY_CONTROL_RUNTIME_UNSUPPORTED",
            "征服剧本使用了固定控制方，当前游戏源码尚未支持。请升级游戏工程后部署；沿用游戏规则的旧剧本不需要升级。", false));
    }
    Ok(())
}

pub(super) fn ensure_army_production_runtime(
    root: &Path,
    catalog: &domain::CanonicalArmyDefinitionCatalog,
) -> Result<(), CommandError> {
    if !catalog.groups.iter().flat_map(|group| &group.definitions).any(|definition| {
        definition.attributes.get("productionrule").is_some_and(|value| !value.trim().is_empty())
    }) {
        return Ok(());
    }
    for (relative, markers) in [
        ("app/src/main/cpp/code/basicElements/ArmyDefs.cpp", &["\"productionrule\"", "\"productioncitylevel\"", "\"productionindustrylevel\""][..]),
        ("app/src/main/cpp/code/basicElements/GameUseCard.cpp", &["productionArmy->productionRule", "productionArmy->productionCityLevel", "productionArmy->productionIndustryLevel"][..]),
    ] {
        let source = fs::read_to_string(root.join(relative)).map_err(|error| {
            CommandError::new("ARMY_PRODUCTION_RUNTIME_UNSUPPORTED", format!("无法检查兵种产出条件支持：{relative}：{error}"), false)
        })?;
        if !markers.iter().all(|marker| source.contains(marker)) {
            return Err(CommandError::new("ARMY_PRODUCTION_RUNTIME_UNSUPPORTED",
                "当前游戏工程尚未接入自定义兵种产出条件，请同步对应游戏源码后重试；保持游戏默认不需要升级工程。", false));
        }
        if relative.ends_with("ArmyDefs.cpp") {
            let compact: String = source.chars().filter(|ch| !ch.is_whitespace()).collect();
            for (attribute, legacy_max) in [("productioncitylevel", 4), ("productionindustrylevel", 3)] {
                let uses_extended_level = catalog.groups.iter().flat_map(|group| &group.definitions)
                    .any(|definition| definition.attributes.get("productionrule").is_some_and(|rule| {
                        let rule = rule.trim().to_ascii_lowercase();
                        matches!(rule.as_str(), "either" | "both")
                            || (attribute == "productioncitylevel" && rule == "city")
                            || (attribute == "productionindustrylevel" && rule == "industry")
                    })
                        && definition.attributes.get(attribute).and_then(|value| value.parse::<u32>().ok())
                            .is_some_and(|level| level > legacy_max));
                if uses_extended_level && !compact.contains(&format!("QueryArmyAbilityInt(element,\"{attribute}\",1,1,10)")) {
                    return Err(CommandError::new("ARMY_PRODUCTION_RUNTIME_UNSUPPORTED",
                        "兵种使用了扩展建筑等级的招募条件，当前运行源码仍会截断等级；请升级游戏工程后部署。旧等级条件不受影响。", false));
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
#[path = "project_path_support_tests.rs"]
mod tests;

pub(super) fn canonical_directory(value: &str) -> Result<PathBuf, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CommandError::new("UNSAFE_PATH", "工程路径不能为空", false).field("rootPath"));
    }
    let path = fs::canonicalize(trimmed).map_err(|error| {
        CommandError::new("UNSAFE_PATH", format!("无法读取工程目录：{error}"), false)
            .field("rootPath")
    })?;
    if !path.is_dir() {
        return Err(CommandError::new("UNSAFE_PATH", "工程路径不是目录", false).field("rootPath"));
    }
    Ok(path)
}

pub(super) fn native_path_string(path: &Path) -> String {
    let serialized = path.to_string_lossy().into_owned();
    let folded = serialized.to_ascii_uppercase();
    if folded.starts_with(r"\\?\UNC\") {
        return format!(r"\\{}", &serialized[r"\\?\UNC\".len()..]);
    }
    if let Some(stripped) = serialized.strip_prefix(r"\\?\") {
        return stripped.to_owned();
    }
    if folded.starts_with("//?/UNC/") {
        return format!("//{}", &serialized["//?/UNC/".len()..]);
    }
    if let Some(stripped) = serialized.strip_prefix("//?/") {
        return stripped.to_owned();
    }
    serialized
}

pub(super) fn resolve_remake_project_root(value: &str) -> Result<PathBuf, CommandError> {
    const MAX_PROJECT_SEARCH_DIRECTORIES: usize = 12_000;
    const MAX_PROJECT_SEARCH_DEPTH: usize = 8;
    const SKIPPED_DIRECTORY_NAMES: &[&str] = &[
        ".git",
        ".gradle",
        ".idea",
        "build",
        "caches",
        "node_modules",
        "target",
        "tmp",
    ];

    let selected_root = canonical_directory(value)?;
    if detect_artifact(&selected_root) == ArtifactKind::RemakeProject {
        return Ok(selected_root);
    }

    let mut queue = VecDeque::from([(selected_root, 0usize)]);
    let mut candidates = BTreeSet::new();
    let mut scanned = 0usize;
    while let Some((directory, depth)) = queue.pop_front() {
        scanned = scanned.saturating_add(1);
        if scanned > MAX_PROJECT_SEARCH_DIRECTORIES {
            return Err(CommandError::new(
                "PROJECT_SEARCH_LIMIT",
                "所选目录包含超过 12000 个子目录；请选择更接近 WC2 的目录",
                false,
            )
            .field("rootPath"));
        }
        if depth >= MAX_PROJECT_SEARCH_DEPTH {
            continue;
        }
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        let mut children = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                if file_type.is_symlink() || !file_type.is_dir() {
                    return None;
                }
                let normalized = entry.file_name().to_string_lossy().to_ascii_lowercase();
                (!SKIPPED_DIRECTORY_NAMES.contains(&normalized.as_str())).then(|| entry.path())
            })
            .collect::<Vec<_>>();
        children.sort();
        for child in children {
            if detect_artifact(&child) == ArtifactKind::RemakeProject {
                let canonical = fs::canonicalize(&child).map_err(|error| {
                    CommandError::new(
                        "UNSAFE_PATH",
                        format!("无法解析发现的 WC2 工程目录：{error}"),
                        false,
                    )
                    .field("rootPath")
                })?;
                candidates.insert(canonical);
            } else {
                queue.push_back((child, depth + 1));
            }
        }
    }

    match candidates.len() {
        0 => Err(CommandError::new(
            "INVALID_REMAKE_PROJECT",
            "所选目录及其八层子目录内没有有效的 WC2 工程",
            false,
        )
        .field("rootPath")),
        1 => candidates
            .into_iter()
            .next()
            .ok_or_else(|| CommandError::internal("WC2 工程候选集合状态无效")),
        count => Err(CommandError::new(
            "AMBIGUOUS_REMAKE_PROJECT",
            format!("所选目录内发现 {count} 个 WC2 工程；请选择要打开的精确工程根目录"),
            false,
        )
        .field("rootPath")),
    }
}

pub(super) fn ensure_valid_remake_root(root: &Path) -> Result<Vec<ValidationIssue>, CommandError> {
    let issues = validation::validate_remake_root(root);
    if issues
        .iter()
        .any(|issue| matches!(issue.level, domain::IssueLevel::Error))
    {
        return Err(CommandError::new(
            "VALIDATION_FAILED",
            issues
                .iter()
                .map(|issue| issue.message.as_str())
                .collect::<Vec<_>>()
                .join("；"),
            false,
        ));
    }
    Ok(issues)
}

pub(super) fn canonical_file(value: &str) -> Result<PathBuf, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(
            CommandError::new("UNSAFE_PATH", "导入路径不能为空", false).field("artifactPath")
        );
    }
    let metadata = fs::symlink_metadata(trimmed).map_err(|error| {
        CommandError::new("UNSAFE_PATH", format!("无法读取导入文件：{error}"), false)
            .field("artifactPath")
    })?;
    if source_entry_is_link_like(&metadata) || !metadata.is_file() {
        return Err(
            CommandError::new("UNSAFE_PATH", "导入路径必须是非符号链接的普通文件", false)
                .field("artifactPath"),
        );
    }
    let path = fs::canonicalize(trimmed).map_err(|error| {
        CommandError::new("UNSAFE_PATH", format!("无法解析导入文件：{error}"), false)
            .field("artifactPath")
    })?;
    Ok(path)
}

pub(super) fn managed_preview_resource_id<'a>(
    value: &'a str,
    kind: &str,
) -> Result<&'a str, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed != value {
        return Err(CommandError::new(
            "INVALID_MANAGED_RESOURCE_PREVIEW",
            format!("受管{kind}预览 resourceId 不能为空或包含首尾空白"),
            false,
        )
        .field("resourceId"));
    }
    Ok(trimmed)
}

pub(super) fn canonical_artifact_directory(value: &str) -> Result<PathBuf, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed != value {
        return Err(
            CommandError::new("UNSAFE_PATH", "制品目录不能为空或包含首尾空白", false)
                .field("artifactPath"),
        );
    }
    let metadata = fs::symlink_metadata(trimmed).map_err(|error| {
        CommandError::new("UNSAFE_PATH", format!("无法读取制品目录：{error}"), false)
            .field("artifactPath")
    })?;
    if source_entry_is_link_like(&metadata) || !metadata.is_dir() {
        return Err(
            CommandError::new("UNSAFE_PATH", "制品目录必须是非符号链接目录", false)
                .field("artifactPath"),
        );
    }
    fs::canonicalize(trimmed).map_err(|error| {
        CommandError::new("UNSAFE_PATH", format!("无法规范化制品目录：{error}"), false)
            .field("artifactPath")
    })
}

pub(super) fn canonical_native_source(value: &str) -> Result<PathBuf, CommandError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(
            CommandError::new("UNSAFE_PATH", "原生资源路径不能为空", false).field("artifactPath"),
        );
    }
    let metadata = fs::symlink_metadata(trimmed).map_err(|error| {
        CommandError::new(
            "UNSAFE_PATH",
            format!("无法读取原生资源入口：{error}"),
            false,
        )
        .field("artifactPath")
    })?;
    if source_entry_is_link_like(&metadata) || (!metadata.is_file() && !metadata.is_dir()) {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "原生资源入口必须是非符号链接的普通文件或目录",
            false,
        )
        .field("artifactPath"));
    }
    fs::canonicalize(trimmed).map_err(|error| {
        CommandError::new(
            "UNSAFE_PATH",
            format!("无法解析原生资源入口：{error}"),
            false,
        )
        .field("artifactPath")
    })
}

pub(super) fn source_entry_is_link_like(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

pub(super) fn read_game_project_version(root: &Path) -> Option<String> {
    let path = root.join("GAME_PROJECT_VERSION");
    let result = (|| -> Result<String, String> {
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if source_entry_is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 128 {
            return Err("版本标记必须为不超过 128 字节的普通文本文件".into());
        }
        let content = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let version = content.trim().trim_start_matches('\u{feff}');
        let parts: Vec<_> = version.split('.').collect();
        if parts.len() != 3 || parts.iter().any(|part| part.is_empty()
            || part.len() > 9 || !part.bytes().all(|byte| byte.is_ascii_digit())) {
            return Err("版本格式必须为 X.Y.Z".into());
        }
        Ok(version.to_owned())
    })();
    match result {
        Ok(version) => Some(version),
        Err(error) => {
            eprintln!("[game-project-version] path={} unavailable={error}", path.display());
            None
        }
    }
}

pub(super) fn inspect_remake_project(
    root: &Path,
    revision: u64,
) -> Result<ProjectSummary, CommandError> {
    let assets = root.join("app/src/main/assets");
    let mut map_ids = Vec::new();
    for entry in fs::read_dir(&assets).map_err(|error| {
        CommandError::new("READ_FAILED", format!("无法读取 assets：{error}"), true)
    })? {
        let entry = entry.map_err(|error| {
            CommandError::new("READ_FAILED", format!("无法读取资源项：{error}"), true)
        })?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(id) = name
            .strip_prefix("area")
            .and_then(|suffix| suffix.strip_suffix(".bin"))
            .and_then(|id| id.parse::<u32>().ok())
        {
            map_ids.push(id);
        }
    }
    map_ids.sort_unstable();
    map_ids.dedup();
    let active_map_id = runtime_map_id(&assets, &map_ids);
    let area_count = read_area_count(&assets.join(format!("area{active_map_id}.bin")))?;
    let country_count = count_xml_elements(&assets.join("countrydef.xml"), "<country").unwrap_or(0);
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("WC2")
        .to_owned();
    Ok(ProjectSummary {
        revision,
        name,
        root_path: native_path_string(root),
        game_project_version: read_game_project_version(root),
        mode: ProjectMode::Conquest,
        active_scenario: "WC2 工程已连接".into(),
        active_map_id,
        map_count: map_ids.len(),
        area_count,
        country_count,
        army_count: 0,
        dirty: false,
        dirty_import_ids: Vec::new(),
        pending_deployment_import_ids: Vec::new(),
        can_undo: false,
        can_redo: false,
    })
}

struct MapResourceMetadataStamp {
    relative_path: String,
    kind: u8,
    length: u64,
    modified_nanos: u128,
    created_nanos: u128,
}

pub(super) fn inspect_project_map_resource_state(
    root: &Path,
) -> Result<ProjectMapResourceState, CommandError> {
    if storage::working_copy_root_is_locked(&root.join(".conquering-map-exchange"))? {
        return Err(CommandError::new("MAP_RESOURCES_CHANGED", "地图编辑器正在提交资源，请等待事务完成", true));
    }
    inspect_map_resources_during_exchange(root)
}

pub(super) fn inspect_map_resources_during_exchange(root: &Path) -> Result<ProjectMapResourceState, CommandError> {
    const MAX_MONITORED_MAP_RESOURCE_ENTRIES: usize = 50_000;

    let assets = root.join("app/src/main/assets");
    let assets_metadata = match fs::symlink_metadata(&assets) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(build_project_map_resource_state(
                root,
                Vec::new(),
                Some("地图资源目录 app/src/main/assets 不存在".into()),
            ));
        }
        Err(error) => {
            return Err(CommandError::new(
                "MAP_RESOURCE_INSPECTION_FAILED",
                format!("无法检查地图资源目录 {}：{error}", assets.display()),
                true,
            )
            .field("rootPath"));
        }
    };
    if source_entry_is_link_like(&assets_metadata) || !assets_metadata.is_dir() {
        return Ok(build_project_map_resource_state(
            root,
            Vec::new(),
            Some("地图资源路径 app/src/main/assets 必须是非链接目录".into()),
        ));
    }

    let mut stamps = Vec::new();
    let mut issues = Vec::new();
    let entries = fs::read_dir(&assets).map_err(|error| {
        CommandError::new(
            "MAP_RESOURCE_INSPECTION_FAILED",
            format!("无法枚举地图资源目录 {}：{error}", assets.display()),
            true,
        )
        .field("rootPath")
    })?;
    'assets: for entry in entries {
        let entry = entry.map_err(|error| {
            CommandError::new(
                "MAP_RESOURCE_INSPECTION_FAILED",
                format!("无法读取地图资源目录项：{error}"),
                true,
            )
            .field("rootPath")
        })?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !is_monitored_map_root_file(&name) && !is_area_mask_directory_name(&name) {
            continue;
        }
        
        
        let metadata = entry.metadata().map_err(|error| {
            CommandError::new(
                "MAP_RESOURCE_INSPECTION_FAILED",
                format!("无法检查地图资源 {name}：{error}"),
                true,
            )
            .field("rootPath")
        })?;

        if is_monitored_map_root_file(&name) {
            push_map_resource_stamp(&mut stamps, &mut issues, name, &metadata, false);
            if stamps.len() > MAX_MONITORED_MAP_RESOURCE_ENTRIES {
                issues.push("地图受管资源条目超过 50000 个安全上限".into());
                break;
            }
            continue;
        }

        if !is_area_mask_directory_name(&name) {
            continue;
        }
        push_map_resource_stamp(
            &mut stamps,
            &mut issues,
            name.clone(),
            &metadata,
            true,
        );
        if stamps.len() > MAX_MONITORED_MAP_RESOURCE_ENTRIES {
            issues.push("地图受管资源条目超过 50000 个安全上限".into());
            break;
        }
        if source_entry_is_link_like(&metadata) || !metadata.is_dir() {
            continue;
        }
        let children = fs::read_dir(entry.path()).map_err(|error| {
            CommandError::new(
                "MAP_RESOURCE_INSPECTION_FAILED",
                format!("无法枚举地图分区遮罩目录 {name}：{error}"),
                true,
            )
            .field("rootPath")
        })?;
        for child in children {
            let child = child.map_err(|error| {
                CommandError::new(
                    "MAP_RESOURCE_INSPECTION_FAILED",
                    format!("无法读取地图分区遮罩目录项：{error}"),
                    true,
                )
                .field("rootPath")
            })?;
            let Some(child_name) = child.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let relative_path = format!("{name}/{child_name}");
            if managed_map_file_id(&relative_path).is_none() {
                continue;
            }
            let metadata = child.metadata().map_err(|error| {
                CommandError::new(
                    "MAP_RESOURCE_INSPECTION_FAILED",
                    format!("无法检查地图资源 {relative_path}：{error}"),
                    true,
                )
                .field("rootPath")
            })?;
            push_map_resource_stamp(
                &mut stamps,
                &mut issues,
                relative_path,
                &metadata,
                false,
            );
            if stamps.len() > MAX_MONITORED_MAP_RESOURCE_ENTRIES {
                issues.push("地图受管资源条目超过 50000 个安全上限".into());
                break 'assets;
            }
        }
    }

    stamps.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    issues.sort();
    issues.dedup();
    let issue = (!issues.is_empty()).then(|| issues.join("；"));
    Ok(build_project_map_resource_state(root, stamps, issue))
}

fn is_monitored_map_root_file(name: &str) -> bool {
    matches!(name, "map.ini" | "maplist.xml") || managed_map_file_id(name).is_some()
}

fn is_area_mask_directory_name(name: &str) -> bool {
    let Some(value) = name.strip_prefix("map") else {
        return false;
    };
    value
        .parse::<u32>()
        .ok()
        .is_some_and(|map_id| format!("map{map_id}") == name)
}

fn push_map_resource_stamp(
    stamps: &mut Vec<MapResourceMetadataStamp>,
    issues: &mut Vec<String>,
    relative_path: String,
    metadata: &fs::Metadata,
    expect_directory: bool,
) {
    let link_like = source_entry_is_link_like(metadata);
    let valid_kind = if expect_directory {
        metadata.is_dir()
    } else {
        metadata.is_file()
    };
    if link_like || !valid_kind {
        issues.push(format!(
            "地图资源 {relative_path} 必须是非链接{}",
            if expect_directory { "目录" } else { "普通文件" }
        ));
    }
    stamps.push(MapResourceMetadataStamp {
        relative_path,
        kind: if link_like || !valid_kind {
            b'!'
        } else if expect_directory {
            b'd'
        } else {
            b'f'
        },
        length: metadata.len(),
        modified_nanos: metadata_timestamp_nanos(metadata.modified()),
        created_nanos: metadata_timestamp_nanos(metadata.created()),
    });
}

fn metadata_timestamp_nanos(
    value: Result<std::time::SystemTime, std::io::Error>,
) -> u128 {
    value
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}

fn build_project_map_resource_state(
    root: &Path,
    stamps: Vec<MapResourceMetadataStamp>,
    issue: Option<String>,
) -> ProjectMapResourceState {
    let mut hasher = Sha256::new();
    hasher.update(b"wc2-project-map-resource-state-v2\0");
    let mut file_count = 0usize;
    let mut total_bytes = 0u64;
    for stamp in &stamps {
        hasher.update([stamp.kind]);
        hasher.update(stamp.relative_path.as_bytes());
        hasher.update([0]);
        if stamp.kind == b'f' {
            
            
            hasher.update(stamp.length.to_le_bytes());
            hasher.update(stamp.modified_nanos.to_le_bytes());
            hasher.update(stamp.created_nanos.to_le_bytes());
            file_count = file_count.saturating_add(1);
            total_bytes = total_bytes.saturating_add(stamp.length);
        }
    }
    if let Some(issue) = issue.as_deref() {
        hasher.update(b"issue\0");
        hasher.update(issue.as_bytes());
    }
    ProjectMapResourceState {
        root_path: native_path_string(root),
        fingerprint: format!("{:x}", hasher.finalize()),
        file_count,
        total_bytes,
        issue,
    }
}

fn runtime_map_id(assets: &Path, map_ids: &[u32]) -> u32 {
    let fallback = map_ids.first().copied().unwrap_or(1);
    let path = assets.join("map.ini");
    let Ok(metadata) = fs::symlink_metadata(&path) else {
        return fallback;
    };
    if source_entry_is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 256 {
        return fallback;
    }
    fs::read_to_string(path)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|map_id| map_ids.contains(map_id))
        .unwrap_or(fallback)
}

pub(super) fn discover_scenario_resources(
    root: &Path,
) -> Result<Vec<ScenarioResourceDescriptor>, CommandError> {
    let assets = root.join("app/src/main/assets");
    let mut resources = Vec::new();
    for entry in fs::read_dir(&assets).map_err(|error| {
        CommandError::new(
            "READ_FAILED",
            format!("无法读取场景资源目录：{error}"),
            true,
        )
    })? {
        let entry = entry.map_err(|error| {
            CommandError::new("READ_FAILED", format!("无法读取场景资源项：{error}"), true)
        })?;
        let file_type = entry.file_type().map_err(|error| {
            CommandError::new(
                "READ_FAILED",
                format!("无法确认场景资源文件类型：{error}"),
                true,
            )
        })?;
        if !file_type.is_file() {
            continue;
        }
        let Some(file_name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !is_scenario_xml_file_name(&file_name) {
            continue;
        }
        let mode = if file_name.to_ascii_lowercase().starts_with("conquest_") {
            domain::CanonicalScenarioMode::Conquest
        } else {
            domain::CanonicalScenarioMode::Battle
        };
        let relative_path = format!("app/src/main/assets/{file_name}");
        resources.push(ScenarioResourceDescriptor {
            resource_id: relative_path.clone(),
            relative_path,
            artifact_path: native_path_string(&entry.path()),
            file_name,
            mode,
            countries: Vec::new(),
            catalog_preview: None,
        });
    }
    resources.sort_by(|left, right| {
        scenario_resource_sort_key(&left.file_name)
            .cmp(&scenario_resource_sort_key(&right.file_name))
    });
    Ok(resources)
}

pub(super) fn discover_scenario_events_resource(
    root: &Path,
) -> Result<Option<ScenarioEventsResourceDescriptor>, CommandError> {
    const FILE_NAME: &str = "scenario_events.xml";
    let path = root.join("app/src/main/assets").join(FILE_NAME);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(CommandError::new(
                "READ_FAILED",
                format!("无法读取事件资源文件：{error}"),
                true,
            ))
        }
    };
    if source_entry_is_link_like(&metadata) || !metadata.is_file() {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "WC2 工程内的 scenario_events.xml 必须是非链接普通文件",
            false,
        ));
    }
    let relative_path = format!("app/src/main/assets/{FILE_NAME}");
    Ok(Some(ScenarioEventsResourceDescriptor {
        resource_id: relative_path.clone(),
        relative_path,
        artifact_path: native_path_string(&path),
        file_name: FILE_NAME.into(),
    }))
}

pub(super) fn scenario_resource_sort_key(file_name: &str) -> (u8, String, u64, String) {
    let lower = file_name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".xml").unwrap_or(&lower);
    if let Some(index) = stem.strip_prefix("conquest_") {
        return (
            0,
            String::new(),
            index.parse::<u64>().unwrap_or(u64::MAX),
            lower,
        );
    }
    let suffix = stem.strip_prefix("battle_").unwrap_or(stem);
    let split = suffix
        .bytes()
        .position(|byte| byte.is_ascii_digit())
        .unwrap_or(suffix.len());
    let (series, index) = suffix.split_at(split);
    (
        1,
        series.to_owned(),
        index.parse::<u64>().unwrap_or(u64::MAX),
        lower,
    )
}

pub(super) fn read_area_count(path: &Path) -> Result<u32, CommandError> {
    if !path.is_file() {
        return Ok(0);
    }
    let mut file = fs::File::open(path).map_err(|error| {
        CommandError::new(
            "READ_FAILED",
            format!("无法读取 {}：{error}", path.display()),
            true,
        )
    })?;
    let mut header = [0u8; 4];
    file.read_exact(&mut header).map_err(|error| {
        CommandError::new("READ_FAILED", format!("地图文件头无效：{error}"), false)
    })?;
    let count = i32::from_le_bytes(header);
    if !(1..=MAX_NATIVE_AREA_COUNT as i32).contains(&count) {
        return Err(CommandError::new(
            "INVALID_MAP_DATA",
            format!("地块数量 {count} 超出安全范围"),
            false,
        ));
    }
    Ok(count as u32)
}

pub(super) fn count_xml_elements(path: &Path, needle: &str) -> Option<usize> {
    let source = fs::read_to_string(path).ok()?;
    Some(source.matches(needle).count())
}

pub(super) fn deploy_file_mappings(
    map: &NativePackageMapManifestV3,
    target_slot: u32,
) -> Result<Vec<DeployFileMapping>, CommandError> {
    let mut targets = BTreeSet::new();
    let mut mappings = Vec::new();
    let sidecar_path = adapters::editor_map_sidecar_name(target_slot);
    targets.insert(sidecar_path.clone());
    mappings.push(DeployFileMapping { source_path: "manifest.json".into(), target_path: sidecar_path });
    for source_path in map.files.native.iter().chain(&map.files.runtime) {
        let target_path =
            remap_deploy_file_name(source_path, map.map_id, target_slot).ok_or_else(|| {
                CommandError::new(
                    "INVALID_NATIVE_PACKAGE_MANIFEST",
                    format!("无法把文件 {source_path} 映射到目标地图槽"),
                    false,
                )
            })?;
        if !targets.insert(target_path.clone()) {
            return Err(CommandError::new(
                "INVALID_NATIVE_PACKAGE_MANIFEST",
                format!("多个源文件映射到同一目标文件 {target_path}"),
                false,
            ));
        }
        mappings.push(DeployFileMapping {
            source_path: source_path.clone(),
            target_path,
        });
    }
    let annotation_prefix = format!("maps/{}/assets/annotation-", map.map_id);
    for source_path in map
        .files
        .editor_assets
        .iter()
        .filter(|path| path.starts_with(&annotation_prefix))
    {
        let suffix = source_path.strip_prefix(&annotation_prefix).ok_or_else(|| {
            CommandError::internal("地图标注资源路径前缀校验失效")
        })?;
        if suffix.is_empty()
            || !matches!(
                Path::new(suffix)
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(|value| value.to_ascii_lowercase())
                    .as_deref(),
                Some("png" | "jpg" | "jpeg" | "webp")
            )
        {
            return Err(CommandError::new(
                "INVALID_NATIVE_PACKAGE_MANIFEST",
                format!("无法部署地图标注资源 {source_path}"),
                false,
            ));
        }
        let target_path = format!("mapicon-m{target_slot}-{suffix}");
        if !targets.insert(target_path.clone()) {
            return Err(CommandError::new(
                "INVALID_NATIVE_PACKAGE_MANIFEST",
                format!("多个源文件映射到同一目标文件 {target_path}"),
                false,
            ));
        }
        mappings.push(DeployFileMapping {
            source_path: source_path.clone(),
            target_path,
        });
    }
    let mut portable_targets = BTreeSet::new();
    for mapping in &mappings {
        if managed_map_file_id(&mapping.target_path) != Some(target_slot) {
            return Err(CommandError::new(
                "INVALID_NATIVE_PACKAGE_MANIFEST",
                format!("资源 {} 未映射到目标地图 {target_slot}", mapping.target_path),
                false,
            ));
        }
        if !portable_targets.insert(mapping.target_path.to_ascii_lowercase()) {
            return Err(CommandError::new(
                "INVALID_NATIVE_PACKAGE_MANIFEST",
                format!("目标地图内部存在大小写冲突的资源路径：{}", mapping.target_path),
                false,
            ));
        }
    }
    mappings.sort_by(|left, right| left.target_path.cmp(&right.target_path));
    Ok(mappings)
}

pub(super) fn preserve_project_map_name(
    root: &Path,
    source: &Path,
    map: &mut NativePackageMapManifestV3,
) -> Result<(), CommandError> {
    let assets = root.join("app/src/main/assets");
    if source == root || source == assets {
        if let Some(name) = adapters::read_native_map_names(&assets)?.remove(&map.map_id) {
            map.name = name;
        }
    }
    Ok(())
}

pub(super) fn read_map_deployment_file(
    root: &Path,
    map: &NativePackageMapManifestV3,
    target_slot: u32,
    mapping: &DeployFileMapping,
) -> Result<Vec<u8>, CommandError> {
    if mapping.source_path == "manifest.json" && mapping.target_path == adapters::editor_map_sidecar_name(target_slot) {
        return adapters::encode_editor_map_sidecar(root, map, target_slot);
    }
    let mut bytes = read_working_copy_file(root, &root.join(&mapping.source_path))?;
    if mapping.source_path == format!("areatax{}.xml", map.map_id) {
        if let Some(compatibility) = &map.compatibility {
            bytes = adapters::restore_native_area_type_tokens(&bytes, &compatibility.source_area_type_tokens)?;
        }
    }
    remap_runtime_xml(mapping, bytes, map.map_id, target_slot, map.area_count)
}

pub(super) fn project_supports_area_movement_costs(
    root: &Path,
    directional: bool,
) -> Result<bool, CommandError> {
    let root = fs::canonicalize(root).map_err(|error| CommandError::new(
        "AREA_MOVEMENT_COST_RUNTIME_REQUIRED", format!("无法核验游戏工程路径：{error}"), true))?;
    let cpp = root.join("app/src/main/cpp");
    let read = |relative: &str| -> Result<String, CommandError> {
        let path = cpp.join(relative);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
            Err(error) => return Err(CommandError::new("AREA_MOVEMENT_COST_RUNTIME_REQUIRED",
                format!("无法核验行动力支持（{relative}）：{error}"), true)),
        };
        if source_entry_is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 {
            return Ok(String::new());
        }
        let canonical = fs::canonicalize(&path).map_err(|error| CommandError::new(
            "AREA_MOVEMENT_COST_RUNTIME_REQUIRED", format!("无法解析行动力源码（{relative}）：{error}"), true))?;
        if !canonical.starts_with(&root) { return Ok(String::new()); }
        fs::read_to_string(canonical).map_err(|error| CommandError::new(
            "AREA_MOVEMENT_COST_RUNTIME_REQUIRED", format!("无法读取行动力源码（{relative}）：{error}"), true))
    };
    let cmake = read("CMakeLists.txt")?;
    let compiled = |relative: &str| cmake.lines().any(|line| line.trim() == relative);
    if !compiled("code/MapExtension.cpp") || !compiled("code/guiInteraction/CScene.cpp") { return Ok(false); }
    let loader = read("code/MapExtension.cpp")?;
    let scene = read("code/guiInteraction/CScene.cpp")?;
    let has_transition = loader.contains("GetAreaTransitionMovementCost");
    let has_army_transition = has_transition && loader.contains("GetArmyTransitionMovementCost");
    let uses_transition = |source: &str| source.contains("GetAreaTransitionMovementCost") && has_transition
        || source.contains("GetArmyTransitionMovementCost") && has_army_transition;
    if !loader.contains("GetAreaEntryMovementCost") || !loader.contains("\"movementCost\"")
        || !(uses_transition(&scene) || !directional && scene.contains("GetAreaEntryMovementCost(next)")) {
        return Ok(false);
    }
    if !directional { return Ok(true); }
    if !has_transition || !loader.contains("\"entryCosts\"")
        || !compiled("code/ai/CActionAssistTools.cpp") || !compiled("code/ai/CActionAssistUnits.cpp") {
        return Ok(false);
    }
    let tools = read("code/ai/CActionAssistTools.cpp")?;
    let units = read("code/ai/CActionAssistUnits.cpp")?;
    if !uses_transition(&units) { return Ok(false); }
    if uses_transition(&tools) { return Ok(true); }
    
    Ok(tools.contains("AIStrategy::PlanningRoutes(") && tools.contains("node.cost")
        && compiled("code/ai/AIPlanningCache.cpp")
        && uses_transition(&read("code/ai/AIPlanningCache.cpp")?))
}

pub(super) fn project_supports_map_migration_runtime(root: &Path) -> Result<bool, CommandError> {
    for (relative, tokens) in [
        ("app/src/main/cpp/CMakeLists.txt", &["code/MapSaveVersion.cpp"][..]),
        ("app/src/main/cpp/code/ToolBox.cpp", &["ResolveMapVersionResource", "Get2XPath"][..]),
        ("app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp", &["editorArmyIdentity", "editorInstanceId"][..]),
        ("app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", &["WriteMapVersionSaveFooter", "PrepareSavedMapVersion"][..]),
    ] {
        let path = root.join(relative);
        let metadata = match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(CommandError::internal(format!("无法检查游戏迁移能力：{error}"))),
            Ok(value) => value,
        };
        if source_entry_is_link_like(&metadata) || !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 { return Ok(false); }
        let bytes = fs::read(path).map_err(|error| CommandError::internal(error.to_string()))?;
        if tokens.iter().any(|token| !bytes.windows(token.len()).any(|value| value == token.as_bytes())) { return Ok(false); }
    }
    Ok(true)
}

pub(super) fn project_supports_area_mask_visuals(
    project_root: &Path,
) -> Result<bool, CommandError> {
    for relative_path in [
        "app/src/main/cpp/code/MapExtension.cpp",
        "app/src/main/cpp/code/CScene.cpp",
    ] {
        let path = project_root.join(relative_path);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(CommandError::new(
                    "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED",
                    format!("无法读取目标工程地块遮罩能力文件 {relative_path}：{error}"),
                    true,
                ))
            }
        };
        if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 {
            continue;
        }
        let source = fs::read_to_string(&path).map_err(|error| {
            CommandError::new(
                "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED",
                format!("无法解析目标工程地块遮罩能力文件 {relative_path}：{error}"),
                true,
            )
        })?;
        let uses_padded_mask_path = source.contains("map%d/%04d.png")
            || (source.contains("map%d/000%d.png")
                && source.contains("map%d/00%d.png")
                && source.contains("map%d/0%d.png"));
        if uses_padded_mask_path && source.contains("InitAreaImage") {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn map_visual_scale_deployment_blocker(
    project_root: &Path,
    working_copy: &Path,
    map: &NativePackageMapManifestV3,
) -> Result<Option<String>, CommandError> {
    if !adapters::native_map_requires_scaled_visuals(working_copy, map)? {
        return Ok(None);
    }
    if project_supports_scaled_area_visuals(project_root)? { return Ok(None); }
    Ok(Some(format!("地图 #{} 的超大地块使用 Image scale 兼容图集，但目标运行端缺少可验证的缩放加载与绘制能力；请更新目标运行端后再导入", map.map_id)))
}

fn project_supports_scaled_area_visuals(project_root: &Path) -> Result<bool, CommandError> {
    let root = fs::canonicalize(project_root).map_err(|error| CommandError::new(
        "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法核验目标工程路径：{error}"), true))?;
    let required: &[(&str, &[&str])] = &[
        ("app/src/main/cpp/code/MapExtension.cpp", &[
            "image->Attribute(\"scale\")", "StreamedAreaScaleById[areaId] = renderScale",
            "float AreaImageRenderScale(int areaId)", "StreamedAreaScaleById[areaId]",
        ]),
        ("app/src/main/cpp/code/guiInteraction/CScene.cpp", &[
            "AreaImageRenderScale(SelectedAreaID)", "AreaImageRenderScale(i)",
            "AreaImageRenderScale(RenderArea->id)", "RenderEx",
        ]),
        ("app/src/main/cpp/code/FogOfWar.cpp", &["zoneScale * AreaImageRenderScale(areaId)"]),
    ];
    for (relative, tokens) in required {
        let path = root.join(relative);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法读取缩放能力文件 {relative}：{error}"), true)),
        };
        if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 2 * 1024 * 1024 { return Ok(false); }
        let resolved = fs::canonicalize(&path).map_err(|error| CommandError::new(
            "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法核验缩放能力文件 {relative}：{error}"), true))?;
        if !resolved.starts_with(&root) { return Ok(false); }
        let source = fs::read_to_string(resolved).map_err(|error| CommandError::new(
            "TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法解析缩放能力文件 {relative}：{error}"), true))?;
        if !tokens.iter().all(|token| source.contains(token)) { return Ok(false); }
    }
    Ok(true)
}

pub(super) fn map_economy_deployment_blocker(
    project_root: &Path,
    map: &domain::CanonicalMap,
) -> Result<Option<String>, CommandError> {
    if map.areas.values().any(|area| area.industry < 0) {
        return Ok(Some(format!("地图 #{} 包含负工业值；目标运行端没有声明该能力，禁止静默截断后部署", map.map_id)));
    }
    if map.areas.values().any(|area| area.tax < 0) && !project_supports_signed_tax(project_root)? {
        return Ok(Some(format!("地图 #{} 包含负税收；目标工程缺少可验证的 signed-tax-v1 加载与结算能力", map.map_id)));
    }
    Ok(None)
}

fn project_supports_signed_tax(project_root: &Path) -> Result<bool, CommandError> {
    let canonical_root = fs::canonicalize(project_root).map_err(|error| {
        CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法核验目标工程路径：{error}"), true)
    })?;
    let required: &[(&str, &[&str])] = &[
        ("app/src/main/cpp/code/SignedTaxIncome.h", &["#define WC2_SIGNED_TAX_RUNTIME_VERSION 1", "ClampSignedAreaTax", "ApplySignedTaxPercentage"]),
        ("app/src/main/cpp/code/MapExtension.cpp", &["#include \"SignedTaxIncome.h\"", "areaInfo.tax = ClampSignedAreaTax(Tax)", "info.tax = ClampSignedAreaTax(Tax)"]),
        ("app/src/main/cpp/code/basicElements/CCountry.cpp", &["#include \"../SignedTaxIncome.h\"", "ApplySignedTaxPercentage(base, percent)"]),
        ("app/src/main/cpp/code/scenario_events/Effects.cpp", &["#include \"../SignedTaxIncome.h\"", "ApplySignedTaxPercentage(income, percent)"]),
    ];
    for (relative, tokens) in required {
        let source_path = canonical_root.join(relative);
        let metadata = match fs::symlink_metadata(&source_path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法读取负税收能力文件 {relative}：{error}"), true)),
        };
        if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 2 * 1024 * 1024 {
            return Ok(false);
        }
        let resolved = fs::canonicalize(&source_path).map_err(|error| {
            CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法核验负税收能力文件 {relative}：{error}"), true)
        })?;
        if !resolved.starts_with(&canonical_root) { return Ok(false); }
        let source = fs::read_to_string(&resolved).map_err(|error| {
            CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法解析负税收能力文件 {relative}：{error}"), true)
        })?;
        if !tokens.iter().all(|token| source.contains(token)) { return Ok(false); }
        if relative.ends_with("SignedTaxIncome.h")
            && !source.lines().any(|line| line.trim() == "#define WC2_SIGNED_TAX_RUNTIME_VERSION 1")
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn validate_unique_deploy_paths(paths: &[String]) -> Result<(), CommandError> {
    let mut owners = BTreeMap::new();
    for path in paths {
        let key = normalized_deploy_path_key(path)?;
        if let Some(existing) = owners.insert(key, path) {
            return Err(CommandError::new(
                "MANAGED_RESOURCE_PATH_CONFLICT",
                format!("部署文件 {existing} 与 {path} 写入同一路径"),
                false,
            ));
        }
    }
    Ok(())
}

pub(super) fn normalized_deploy_path_key(path: &str) -> Result<String, CommandError> {
    let candidate = Path::new(path);
    if path.trim().is_empty() || candidate.is_absolute() {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            format!("部署文件路径不是安全相对路径：{path}"),
            false,
        ));
    }
    let mut components = Vec::new();
    for component in candidate.components() {
        match component {
            std::path::Component::Normal(value) => components.push(
                value
                    .to_str()
                    .ok_or_else(|| {
                        CommandError::new(
                            "UNSAFE_PATH",
                            format!("部署文件路径不是 UTF-8：{path}"),
                            false,
                        )
                    })?
                    .to_lowercase(),
            ),
            std::path::Component::CurDir
            | std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                return Err(CommandError::new(
                    "UNSAFE_PATH",
                    format!("部署文件路径包含越界组件：{path}"),
                    false,
                ));
            }
        }
    }
    if components.is_empty() {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            format!("部署文件路径为空：{path}"),
            false,
        ));
    }
    Ok(components.join("/"))
}

pub(super) fn planned_deploy_removals(
    target_scope: DeployTargetScope,
    obsolete_map_files: &[String],
    removed_event_assets: &[String],
    removed_managed_files: &[String],
    managed_files: &[String],
) -> Result<Vec<String>, CommandError> {
    let managed_keys = managed_files
        .iter()
        .map(|path| normalized_deploy_path_key(path))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let mut removals = obsolete_map_files
        .iter()
        .map(|path| deployment_relative_path(DeployTargetScope::Assets, target_scope, path))
        .collect::<Result<Vec<_>, _>>()?;
    for path in removed_event_assets {
        let scoped =
            deployment_relative_path(DeployTargetScope::Assets, target_scope, path.as_str())?;
        if !managed_keys.contains(&normalized_deploy_path_key(&scoped)?) {
            removals.push(scoped);
        }
    }
    for path in removed_managed_files {
        if !managed_keys.contains(&normalized_deploy_path_key(path)?) {
            removals.push(path.clone());
        }
    }
    validate_unique_deploy_paths(&removals)?;
    removals.sort();
    Ok(removals)
}

pub(super) fn remap_deploy_file_name(
    name: &str,
    source_map_id: u32,
    target_slot: u32,
) -> Option<String> {
    let native = [
        (
            format!("area{source_map_id}.bin"),
            format!("area{target_slot}.bin"),
        ),
        (
            format!("adjion{source_map_id}.bin"),
            format!("adjion{target_slot}.bin"),
        ),
        (
            format!("areamark{source_map_id}.raw"),
            format!("areamark{target_slot}.raw"),
        ),
        (
            format!("areatax{source_map_id}.xml"),
            format!("areatax{target_slot}.xml"),
        ),
        (
            format!("mapmeta{source_map_id}.xml"),
            format!("mapmeta{target_slot}.xml"),
        ),
        (
            format!("mapannotations{source_map_id}.xml"),
            format!("mapannotations{target_slot}.xml"),
        ),
    ];
    if let Some((_, target)) = native.iter().find(|(source, _)| source == name) {
        return Some(target.clone());
    }
    let background_prefix = format!("map{source_map_id}_");
    if let Some(suffix) = name.strip_prefix(&background_prefix) {
        return Some(format!("map{target_slot}_{suffix}"));
    }
    let zone_prefix = format!("m{source_map_id}_zone");
    if let Some(suffix) = name.strip_prefix(&zone_prefix) {
        return Some(format!("m{target_slot}_zone{suffix}"));
    }
    let area_mask_prefix = format!("map{source_map_id}/");
    let suffix = name.strip_prefix(&area_mask_prefix)?;
    valid_area_mask_file_name(suffix).then(|| format!("map{target_slot}/{suffix}"))
}

pub(super) fn find_obsolete_map_files(
    root: &Path,
    target_slot: u32,
) -> Result<Vec<String>, CommandError> {
    let mut obsolete = Vec::new();
    for entry in fs::read_dir(root).map_err(|error| {
        CommandError::new(
            "DEPLOY_TRANSACTION_FAILED",
            format!("无法读取部署地图文件库存：{error}"),
            true,
        )
    })? {
        let entry = entry.map_err(|error| {
            CommandError::new(
                "DEPLOY_TRANSACTION_FAILED",
                format!("无法读取部署影子副本项：{error}"),
                true,
            )
        })?;
        let file_type = entry.file_type().map_err(|error| {
            CommandError::new(
                "DEPLOY_TRANSACTION_FAILED",
                format!("无法读取部署影子副本文件类型：{error}"),
                true,
            )
        })?;
        let name = entry.file_name().to_string_lossy().into_owned();
        
        if name == format!("mapversions{target_slot}.xml")
            || name == format!("mapmigration{target_slot}.json")
        {
            continue;
        }
        if is_managed_map_file(&name, target_slot) {
            if file_type.is_symlink() || !file_type.is_file() {
                return Err(CommandError::new(
                    "DEPLOY_TRANSACTION_FAILED",
                    format!("目标地图受管路径不是普通文件：{name}"),
                    false,
                ));
            }
            obsolete.push(name);
        } else if name == format!("map{target_slot}") {
            if file_type.is_symlink() || !file_type.is_dir() {
                return Err(CommandError::new(
                    "DEPLOY_TRANSACTION_FAILED",
                    format!("目标地图遮罩路径不是普通目录：{name}"),
                    false,
                ));
            }
            let mut mask_entries = fs::read_dir(entry.path())
                .map_err(|error| {
                    CommandError::new(
                        "DEPLOY_TRANSACTION_FAILED",
                        format!("无法读取目标地图遮罩目录：{error}"),
                        true,
                    )
                })?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| {
                    CommandError::new(
                        "DEPLOY_TRANSACTION_FAILED",
                        format!("无法读取目标地图遮罩文件：{error}"),
                        true,
                    )
                })?;
            mask_entries.sort_by_key(|entry| entry.file_name());
            for mask_entry in mask_entries {
                let mask_name = mask_entry.file_name().into_string().map_err(|_| {
                    CommandError::new(
                        "DEPLOY_TRANSACTION_FAILED",
                        "目标地图遮罩目录包含非 UTF-8 文件名",
                        false,
                    )
                })?;
                if !valid_area_mask_file_name(&mask_name) {
                    continue;
                }
                let mask_type = mask_entry.file_type().map_err(|error| {
                    CommandError::new(
                        "DEPLOY_TRANSACTION_FAILED",
                        format!("无法读取目标地图遮罩类型：{error}"),
                        true,
                    )
                })?;
                if mask_type.is_symlink() || !mask_type.is_file() {
                    return Err(CommandError::new(
                        "DEPLOY_TRANSACTION_FAILED",
                        format!("目标地图遮罩不是普通文件：{name}/{mask_name}"),
                        false,
                    ));
                }
                obsolete.push(format!("{name}/{mask_name}"));
            }
        }
    }
    obsolete.sort();
    Ok(obsolete)
}

pub(super) fn is_managed_map_file(name: &str, target_slot: u32) -> bool {
    if area_mask_file_map_id(name) == Some(target_slot) {
        return true;
    }
    if annotation_asset_file_map_id(name) == Some(target_slot) {
        return true;
    }
    if [
        format!("area{target_slot}.bin"),
        format!("adjion{target_slot}.bin"),
        format!("adjoin{target_slot}.bin"),
        format!("areamark{target_slot}.raw"),
        format!("areatax{target_slot}.xml"),
        format!("mapmeta{target_slot}.xml"),
        format!("mapmigration{target_slot}.json"),
        format!("mapversions{target_slot}.xml"),
        adapters::editor_map_sidecar_name(target_slot),
        format!("mapannotations{target_slot}.xml"),
        format!("map{target_slot}_blank.bin"),
        format!("map{target_slot}_blank.xml"),
    ]
    .iter()
    .any(|expected| expected == name)
    {
        return true;
    }

    let background_prefix = format!("map{target_slot}_");
    if let Some(rest) = name.strip_prefix(&background_prefix) {
        let digit_count = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digit_count > 0 {
            let tail = &rest[digit_count..];
            let tail = tail.strip_prefix("@2x").unwrap_or(tail);
            if matches!(tail, ".webp" | ".png" | ".pkm" | ".pvr" | ".pvr.ccz") {
                return true;
            }
        }
    }

    let zone_prefix = format!("m{target_slot}_zone");
    if let Some(rest) = name.strip_prefix(&zone_prefix) {
        let digit_count = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digit_count == 0 {
            return false;
        }
        let mut tail = &rest[digit_count..];
        if let Some(page) = tail.strip_prefix('_') {
            let digits = page.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 || !page[..digits].parse::<u16>().is_ok_and(|page| (1..=255).contains(&page)) { return false; }
            tail = &page[digits..];
        }
        return matches!(tail, ".xml" | ".webp" | ".png" | ".pkm" | ".pvr" | ".pvr.ccz");
    }
    false
}

pub(super) fn managed_map_file_id(name: &str) -> Option<u32> {
    if let Some(map_id) = area_mask_file_map_id(name) {
        return Some(map_id);
    }
    if let Some(map_id) = annotation_asset_file_map_id(name) {
        return Some(map_id);
    }
    let native_id = [
        ("area", ".bin"),
        ("adjion", ".bin"),
        ("adjoin", ".bin"),
        ("areamark", ".raw"),
        ("areatax", ".xml"),
        ("mapmeta", ".xml"),
        ("mapmigration", ".json"),
        ("mapversions", ".xml"),
        ("mapeditor", ".zip"),
        ("mapannotations", ".xml"),
    ]
    .into_iter()
    .find_map(|(prefix, suffix)| {
        name.strip_prefix(prefix)?
            .strip_suffix(suffix)?
            .parse::<u32>()
            .ok()
    });
    let map_id = native_id
        .or_else(|| {
            name.strip_prefix("map")?
                .split_once('_')?
                .0
                .parse::<u32>()
                .ok()
        })
        .or_else(|| {
            name.strip_prefix('m')?
                .split_once("_zone")?
                .0
                .parse::<u32>()
                .ok()
        })?;
    is_managed_map_file(name, map_id).then_some(map_id)
}

fn annotation_asset_file_map_id(name: &str) -> Option<u32> {
    let value = name.strip_prefix("mapicon-m")?;
    let (map_id, suffix) = value.split_once('-')?;
    if suffix.is_empty() || suffix.contains('/') || suffix.contains('\\') {
        return None;
    }
    let path = Path::new(suffix);
    let stem = path.file_stem()?.to_str()?;
    if stem.is_empty() {
        return None;
    }
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return None;
    }
    map_id.parse::<u32>().ok()
}

fn area_mask_file_map_id(path: &str) -> Option<u32> {
    let (directory, file_name) = path.split_once('/')?;
    if file_name.contains('/') || !valid_area_mask_file_name(file_name) {
        return None;
    }
    directory.strip_prefix("map")?.parse::<u32>().ok()
}

fn valid_area_mask_file_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".png") else {
        return false;
    };
    let Some(area_id) = stem
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| stem.parse::<u32>().ok())
        .flatten()
    else {
        return false;
    };
    format!("{area_id:04}") == stem
}

pub(super) fn read_working_copy_file(root: &Path, path: &Path) -> Result<Vec<u8>, CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        CommandError::new(
            "WORKING_COPY_FAILED",
            format!("无法读取工作副本文件 {}：{error}", path.display()),
            true,
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            format!("工作副本文件类型无效：{}", path.display()),
            false,
        ));
    }
    if metadata.len() > 64 * 1024 * 1024 {
        return Err(CommandError::new(
            "ARCHIVE_LIMIT_EXCEEDED",
            format!("工作副本文件超过 64 MB：{}", path.display()),
            false,
        ));
    }
    let canonical_root = fs::canonicalize(root).map_err(|error| {
        CommandError::new(
            "WORKING_COPY_FAILED",
            format!("无法解析工作副本根目录：{error}"),
            true,
        )
    })?;
    let canonical_path = fs::canonicalize(path).map_err(|error| {
        CommandError::new(
            "WORKING_COPY_FAILED",
            format!("无法解析工作副本文件：{error}"),
            true,
        )
    })?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(CommandError::new(
            "UNSAFE_PATH",
            "工作副本文件越过受控目录边界",
            false,
        ));
    }
    fs::read(canonical_path).map_err(|error| {
        CommandError::new(
            "WORKING_COPY_FAILED",
            format!("无法读取工作副本文件：{error}"),
            true,
        )
    })
}

pub(super) fn remap_runtime_xml(
    mapping: &DeployFileMapping,
    bytes: Vec<u8>,
    source_map_id: u32,
    target_map_id: u32,
    area_count: u32,
) -> Result<Vec<u8>, CommandError> {
    if mapping.source_path == format!("adjion{source_map_id}.bin")
        && mapping.target_path == format!("adjion{target_map_id}.bin")
    {
        return adapters::canonicalize_native_adjacency_padding(bytes, area_count);
    }
    if mapping.source_path == format!("mapmeta{source_map_id}.xml")
        && mapping.target_path == format!("mapmeta{target_map_id}.xml")
    {
        return remap_native_map_metadata(&bytes, source_map_id, target_map_id, area_count);
    }
    if mapping.source_path == format!("mapannotations{source_map_id}.xml")
        && mapping.target_path == format!("mapannotations{target_map_id}.xml")
    {
        return adapters::remap_native_map_annotations(&bytes, source_map_id, target_map_id);
    }
    if !mapping.source_path.starts_with('m')
        || !mapping.source_path.contains("_zone")
        || !mapping.source_path.ends_with(".xml")
    {
        return Ok(bytes);
    }
    let source_texture = mapping.source_path.strip_suffix(".xml").unwrap().to_owned() + ".webp";
    let target_texture = mapping.target_path.strip_suffix(".xml").unwrap().to_owned() + ".webp";
    adapters::remap_native_zone_atlas(&bytes, &source_texture, &target_texture)
}


pub(super) fn projected_map_count(root: &Path, target_slot: u32) -> Result<usize, CommandError> {
    let mut map_ids = BTreeSet::new();
    for entry in fs::read_dir(root).map_err(|error| {
        CommandError::new(
            "READ_FAILED",
            format!("无法统计部署后的地图数量：{error}"),
            true,
        )
    })? {
        let entry = entry.map_err(|error| {
            CommandError::new(
                "READ_FAILED",
                format!("无法读取部署前资源项：{error}"),
                true,
            )
        })?;
        let file_type = entry.file_type().map_err(|error| {
            CommandError::new(
                "READ_FAILED",
                format!("无法读取部署前资源类型：{error}"),
                true,
            )
        })?;
        if file_type.is_symlink() || !file_type.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(map_id) = name
            .strip_prefix("area")
            .and_then(|value| value.strip_suffix(".bin"))
            .and_then(|value| value.parse::<u32>().ok())
        {
            map_ids.insert(map_id);
        }
    }
    map_ids.insert(target_slot);
    Ok(map_ids.len())
}
