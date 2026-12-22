use super::*;

pub(super) fn next_indices<'a>(
    live: impl Iterator<Item = u32>,
    reserved: impl Iterator<Item = &'a ScenarioLifecycleIdentity>,
    unlisted_physical: impl Iterator<Item = u32>,
    offset: i32,
) -> Result<(u32, u32, bool), CommandError> {
    let live = live.collect::<BTreeSet<_>>();
    let live_maximum = live.last().copied().unwrap_or(0);
    let mut maximum = live_maximum;
    for identity in reserved.filter(|identity| identity.mode == CanonicalScenarioMode::Conquest) {
        let physical = identity.file_name.strip_prefix("conquest_")
            .and_then(|name| name.strip_suffix(".xml"))
            .and_then(|name| name.parse::<u32>().ok())
            .filter(|index| *index > 0)
            .ok_or_else(|| lifecycle_error("保留的征服身份不是有效的物理资源编号"))?;
        let display = i64::from(physical) - i64::from(offset);
        let display = u32::try_from(display).ok().filter(|index| *index > 0)
            .ok_or_else(|| lifecycle_error("保留征服身份与当前运行时编号偏移不一致"))?;
        maximum = maximum.max(display);
    }
    for physical in unlisted_physical {
        let display = i64::from(physical) - i64::from(offset);
        if display > 0 {
            maximum = maximum.max(u32::try_from(display)
                .map_err(|_| lifecycle_error("保留征服资源编号越界"))?);
        }
    }
    let next = maximum.checked_add(1).filter(|next| *next <= i32::MAX as u32)
        .ok_or_else(|| lifecycle_error("征服显示编号已经达到游戏 32 位运行时边界").field("displayIndex"))?;
    let physical = i64::from(next) + i64::from(offset);
    if !(1..=i64::from(i32::MAX)).contains(&physical) {
        return Err(lifecycle_error("征服显示编号与运行时偏移组合后越出游戏 32 位运行时边界"));
    }
    let requires_sparse_runtime = u64::from(next) != live.len() as u64 + 1;
    Ok((next, physical as u32, requires_sparse_runtime))
}

pub(super) fn require_sparse_runtime(project_root: &Path) -> Result<(), CommandError> {
    let root = fs::canonicalize(project_root).map_err(|error| runtime_read_error(&error))?;
    let source = read_runtime_source(&root, "app/src/main/cpp/code/ConquestPaging.cpp")?;
    let cmake = read_runtime_source(&root, "app/src/main/cpp/CMakeLists.txt")?;
    if source.as_deref().zip(cmake.as_deref()).is_some_and(|(source, cmake)| sparse_sources_supported(source, cmake)) {
        return Ok(());
    }
    Err(CommandError::new("SCENARIO_SPARSE_INDEX_RUNTIME_REQUIRED",
        "旧征服编号仍由历史记录保留；目标工程缺少 sparse-conquest-v1 运行能力，请更新目标 Remake 后再创建。未删除历史或复用旧身份。", false))
}

fn runtime_read_error(error: &std::io::Error) -> CommandError {
    CommandError::new("TARGET_RUNTIME_CAPABILITY_CHECK_FAILED", format!("无法核验征服编号运行能力：{error}"), true)
}

fn read_runtime_source(root: &Path, relative: &str) -> Result<Option<String>, CommandError> {
    let file = root.join(relative);
    let metadata = match fs::symlink_metadata(&file) {
        Ok(value) => value,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(runtime_read_error(&error)),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 2 * 1024 * 1024 {
        return Ok(None);
    }
    let resolved = fs::canonicalize(file).map_err(|error| runtime_read_error(&error))?;
    if !resolved.starts_with(root) { return Ok(None); }
    fs::read_to_string(resolved).map(Some).map_err(|error| runtime_read_error(&error))
}

fn sparse_sources_supported(source: &str, cmake: &str) -> bool {
    let Some((_, function)) = source.split_once("int CountConquests() {") else { return false; };
    let Some((function, _)) = function.split_once("\nint PageCount(") else { return false; };
    source.lines().any(|line| line.trim() == "#define WC2_SPARSE_CONQUEST_INDEX_VERSION 1")
        && cmake.lines().any(|line| line.trim() == "code/ConquestPaging.cpp")
        && function.len() < 4096
        && function.contains("LoadConquestDisplayOrder();")
        && function.contains("g_conquestDisplayOrder.size()")
        && !function.contains("GetConquestDef")
}
