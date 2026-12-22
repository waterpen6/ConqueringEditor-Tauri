use super::*;

pub(super) fn verify_generated_project(
    before: &CanonicalBattlePresentationProject,
    replacement: &CanonicalBattlePresentation,
    after: &CanonicalBattlePresentationProject,
) -> Result<(), CommandError> {
    if !after.initialized
        || before.source_attributes != after.source_attributes
        || before.source_extensions_present != after.source_extensions_present
        || before.opaque_battle_count != after.opaque_battle_count
        || before.battles.len() != after.battles.len()
    {
        return Err(working_copy_error(
            "战役呈现写回意外改变了根来源扩展或条目清单",
        ));
    }
    let target_key = battle_key(replacement);
    for source in &before.battles {
        let generated = after
            .battles
            .iter()
            .find(|candidate| battle_key(candidate) == battle_key(source))
            .ok_or_else(|| working_copy_error("战役呈现写回后缺少原有战役"))?;
        if battle_key(source) == target_key {
            if normalized_battle(generated) != normalized_battle(replacement) {
                return Err(working_copy_error(
                    "战役呈现写回后重新解析的目标值与命令不一致",
                ));
            }
        } else if normalized_battle(generated) != normalized_battle(source) {
            return Err(working_copy_error(
                "战役呈现写回意外改变了非目标战役的领域投影",
            ));
        }
    }
    Ok(())
}

pub(super) fn verified_initialized_battle_list(
    root: &Path,
    expected: &CanonicalBattlePresentationProject,
) -> Result<Vec<u8>, CommandError> {
    if !expected.initialized {
        return Err(lifecycle_blocked(
            "当前工程没有 battlelist.xml；场景生命周期禁止隐式创建来源清单",
        ));
    }
    let current = inspect_battle_presentation(root)?;
    if &current != expected {
        return Err(working_copy_error(
            "battlelist.xml 工作副本与注册状态不一致，已拒绝生命周期修改",
        ));
    }
    read_verified_battle_presentation_file(root, expected)?
        .ok_or_else(|| working_copy_error("已初始化战役呈现缺少 battlelist.xml"))
}

pub(super) fn validate_lifecycle_addition(
    addition: &CanonicalBattlePresentation,
) -> Result<(), CommandError> {
    validate_battle_presentation(addition)?;
    if parse_battle_name(&addition.name) != Some(battle_key(addition)) {
        return Err(lifecycle_blocked(
            "新增战役的 name、series 与 level 必须表达同一运行时身份",
        ));
    }
    let marker_list_is_empty = |list: &CanonicalBattlePresentationMarkerList| {
        !list.source_present
            && list.markers.is_empty()
            && list.source_attributes.is_empty()
            && !list.source_extensions_present
            && list.editing_blocked_reason.is_none()
    };
    if !addition.source_attributes.is_empty()
        || addition.source_extensions_present
        || addition.button_image.is_some()
        || addition.title_image.is_some()
        || addition.background.is_some()
        || addition.cover_asset.is_some()
        || addition.panel_mode.is_some()
        || !marker_list_is_empty(&addition.flags)
        || !marker_list_is_empty(&addition.arrows)
    {
        return Err(lifecycle_blocked(
            "新增战役只能使用版本化基础字段；像素资产、未知扩展、旗帜和箭头必须在后续独立事务中配置",
        ));
    }
    Ok(())
}

pub(super) fn verify_battle_addition(
    before: &CanonicalBattlePresentationProject,
    addition: &CanonicalBattlePresentation,
    after: &CanonicalBattlePresentationProject,
) -> Result<(), CommandError> {
    verify_battle_project_boundary(before, after)?;
    if after.battles.len() != before.battles.len() + 1
        || before.battles.iter().any(|battle| {
            !after
                .battles
                .iter()
                .find(|candidate| battle_key(candidate) == battle_key(battle))
                .is_some_and(|candidate| normalized_battle(candidate) == normalized_battle(battle))
        })
    {
        return Err(working_copy_error(
            "新增战役时意外改变了其它 battlelist.xml 条目",
        ));
    }
    let generated = after
        .battles
        .iter()
        .find(|candidate| battle_key(candidate) == battle_key(addition))
        .ok_or_else(|| working_copy_error("新增后的 battlelist.xml 缺少目标战役"))?;
    if normalized_battle(generated) != normalized_battle(addition) {
        return Err(working_copy_error(
            "新增后的战役领域投影与版本化默认模板不一致",
        ));
    }
    Ok(())
}

pub(super) fn verify_battle_removal(
    before: &CanonicalBattlePresentationProject,
    removed: &(String, u32),
    after: &CanonicalBattlePresentationProject,
) -> Result<(), CommandError> {
    verify_battle_project_boundary(before, after)?;
    if after.battles.len() + 1 != before.battles.len()
        || after
            .battles
            .iter()
            .any(|battle| battle.series.as_str() == removed.0.as_str() && battle.level == removed.1)
        || before
            .battles
            .iter()
            .filter(|battle| {
                battle.series.as_str() != removed.0.as_str() || battle.level != removed.1
            })
            .any(|battle| {
                !after
                    .battles
                    .iter()
                    .find(|candidate| battle_key(candidate) == battle_key(battle))
                    .is_some_and(|candidate| {
                        normalized_battle(candidate) == normalized_battle(battle)
                    })
            })
    {
        return Err(working_copy_error(
            "删除战役时意外改变了其它 battlelist.xml 条目",
        ));
    }
    Ok(())
}

pub(super) fn verify_battle_project_boundary(
    before: &CanonicalBattlePresentationProject,
    after: &CanonicalBattlePresentationProject,
) -> Result<(), CommandError> {
    if !before.initialized
        || !after.initialized
        || before.source_attributes != after.source_attributes
        || before.source_extensions_present != after.source_extensions_present
        || before.opaque_battle_count != after.opaque_battle_count
    {
        return Err(working_copy_error(
            "battlelist.xml 增删意外改变了根属性、不透明条目或扩展状态",
        ));
    }
    Ok(())
}

pub(super) fn detect_newline(bytes: &[u8]) -> &'static [u8] {
    if bytes.windows(2).any(|window| window == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    }
}

pub(super) fn closing_line_start(bytes: &[u8], closing_start: usize) -> usize {
    let line_start = bytes[..closing_start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    if bytes[line_start..closing_start]
        .iter()
        .all(|byte| matches!(*byte, b' ' | b'\t' | b'\r'))
    {
        line_start
    } else {
        closing_start
    }
}

pub(super) fn line_indent(bytes: &[u8], offset: usize) -> Vec<u8> {
    let line_start = bytes[..offset]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    bytes[line_start..offset]
        .iter()
        .copied()
        .take_while(|byte| matches!(*byte, b' ' | b'\t' | b'\r'))
        .filter(|byte| *byte != b'\r')
        .collect()
}

pub(super) fn normalized_battle(battle: &CanonicalBattlePresentation) -> CanonicalBattlePresentation {
    let mut battle = battle.clone();
    battle.cover_asset = None;
    
    battle.age.get_or_insert_with(String::new);
    for marker in battle
        .flags
        .markers
        .iter_mut()
        .chain(&mut battle.arrows.markers)
    {
        marker.source_ordinal = None;
    }
    battle
}

pub(super) fn project_without_cover_assets(
    project: &CanonicalBattlePresentationProject,
) -> CanonicalBattlePresentationProject {
    let mut project = project.clone();
    for battle in &mut project.battles {
        battle.cover_asset = None;
    }
    project
}

pub(super) fn parse_battle_name(value: &str) -> Option<(String, u32)> {
    let mut parts = value.split_whitespace();
    let series = parts.next()?;
    let level = parts.next()?;
    if parts.next().is_some()
        || series.is_empty()
        || !series
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || byte == b'-')
        || level.is_empty()
        || !level.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let level = level.parse::<u32>().ok()?;
    (level > 0).then(|| (series.to_ascii_lowercase(), level))
}

pub(super) fn battle_key(battle: &CanonicalBattlePresentation) -> (String, u32) {
    (battle.series.clone(), battle.level)
}

pub(super) fn battle_sort_key(battle: &CanonicalBattlePresentation) -> (u8, &str, u32) {
    let order = match battle.series.as_str() {
        "axis" => 1,
        "allies" => 2,
        "wto" => 3,
        "nato" => 4,
        "multiplay" => 5,
        _ => 99,
    };
    (order, battle.series.as_str(), battle.level)
}

pub(super) fn uninitialized_project() -> CanonicalBattlePresentationProject {
    CanonicalBattlePresentationProject {
        initialized: false,
        file: None,
        battles: Vec::new(),
        global_rules: CanonicalBattleGlobalRules::default(),
        source_attributes: BattlePresentationSourceAttributes::new(),
        source_extensions_present: false,
        opaque_battle_count: 0,
    }
}

pub(super) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn field_error(field: impl Into<String>, message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_BATTLE_PRESENTATION", message, false).field(field)
}

pub(super) fn read_only_error(field: impl Into<String>, message: impl Into<String>) -> CommandError {
    CommandError::new("BATTLE_PRESENTATION_READ_ONLY_BOUNDARY", message, false).field(field)
}

pub(super) fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

pub(super) fn lifecycle_blocked(message: impl Into<String>) -> CommandError {
    CommandError::new("BATTLE_LIST_LIFECYCLE_BLOCKED", message, false)
}

pub(super) fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_BATTLE_PRESENTATION", message, false)
}

pub(super) fn xml_write_error(error: std::io::Error) -> CommandError {
    invalid(format!("无法写回 battlelist.xml：{error}"))
}
