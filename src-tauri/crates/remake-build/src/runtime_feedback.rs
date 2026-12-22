use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};

use domain::CommandError;
use sha2::{Digest, Sha256};

use super::environment::canonical_project_file;

mod buildings;
mod army_inheritance;
mod country_research;
mod ai_strategy;
mod ai_turn_v1;
mod ai_total_war_v1;
mod map_flags;
mod map_object_tuning_v1;
mod army_sidebar_fit_v3;
mod army_sidebar_status_v4;
mod army_commanders_v1;
mod diplomacy_neutral_v1;
mod map_flag_tuning_v2;
mod army_placement;
mod interface_images;
mod country_select_visuals;
mod conquest_control_v1;
mod conquest_control_v2;
mod map_layout;
mod legacy_cards;
mod area_combat;
mod flag_visibility;
mod fixed_slots;
mod stationary_footprint;
mod group_translation;
mod counter_rules;
mod group_overflow;
mod primary_layout;
mod interior_layout_v1;
mod interior_layout_v2;
mod army_base_boundary_v1;
mod joint_packing_v1;
mod strict_object_interior_v1;
mod interior_coverage_v1;
mod map_dimensions_v1;
mod army_hud_scale_v1;
mod army_traits_v1;
mod damage_text_anchor_v1;
mod damage_text_close_v2;
mod damage_text_center_v3;
mod army_original_size_v1;
mod map_object_original_size_v2;
mod ai_planning_v1;
mod ai_operations_v2;
mod ai_victory_v3;
mod ai_ranged_safety_v4;
mod ai_local_incremental_v5;
mod llm_tactics_v5;
mod llm_protocol_v6;
mod ai_offensive_latency_v7;
mod ai_frontline_v8;
mod ai_campaign_v9;
mod ai_garrison_v10;
mod ai_garrison_v11;
mod ai_turn_latency_v12;
mod spectator_v1;
mod spectator_manual_v2;
mod spectator_camera_v3;
mod spectator_entry_v4;
mod spectator_card_fast_v5;
mod spectator_inspect_v6;
mod ai_large_map_v13;
mod ai_offensive_v14;
mod ai_defense_retreat_v15;
mod ai_recovery_concentration_v16;
mod ai_capture_frontline_v17;
mod ai_stability_defense_v18;
mod ai_global_strategy_v19;
mod ai_frontline_v20;
mod ai_idle_v21;
mod ai_defense_duty_v22;
mod ai_balanced_defense_v23;
mod ai_crash_v24;
mod ai_sea_card_v25;
mod ai_sea_assault_v26;
mod ai_coordination_v27;
mod ai_tempo_v28;
mod ai_economy_transit_v29;
mod ai_allied_occupation_v30;
mod player_allied_occupation_v31;
mod ai_approach_cache_v32;
mod ai_combat_cache_v33;
mod ai_ground_completion_v34;
mod ai_planning_reuse_v35;
mod ai_refresh_publication_v36;
mod trench_movement_v1;
mod llm_journal_visibility_v1;
mod llm_ndk_v1;
mod map_streaming_recovery_v1;
mod map_overview_v2;
mod map_loading_v3;
mod map_preview_v4;
mod map_render_v5;
mod ai_core_defense_v1;
mod ai_core_policy_cache_v37;
mod ai_dependency_hotpath_v38;
mod ai_forecast_lookup_v39;
mod ai_shared_reach_v40;
mod ai_campaign_hotpath_v41;
mod ai_structures_v43;
mod ai_movement_inputs_v44;
mod combat_advance_passage_v1;
mod ai_commander_coordination_v1;
mod ai_commander_recovery_v2;
mod ai_recruitment_v1;
mod annex_territory_v1;
mod territory_ownership_v2;
mod menu_artwork_preload_v1;
mod army_ui_anchor_v1;
mod lifecycle_reentry_v1;
mod game_sound_playback_v1;
mod game_sound_playback_v2;
mod source_reconciliation;
mod round_income_detail_v1;
mod conquest_entry_layout_v1;
mod map_entry_readiness_v2;
pub use source_reconciliation::merge_known_runtime_source;

#[derive(Clone, Copy)]
struct SourcePatch {
    path: &'static str,
    before: &'static [&'static str],
    after: &'static str,
}

fn compatibility_groups() -> Vec<(&'static str, Vec<SourcePatch>)> {
    let layout = buildings::PATCHES.iter()
        .chain(army_placement::PATCHES).chain(map_layout::PATCHES).chain(fixed_slots::PATCHES)
        .chain(stationary_footprint::PATCHES).chain(group_translation::PATCHES).chain(group_overflow::PATCHES)
        .chain(primary_layout::PATCHES).chain(interior_layout_v1::PATCHES)
        .chain(interior_layout_v2::PATCHES).chain(army_base_boundary_v1::PATCHES)
        .chain(joint_packing_v1::PATCHES).chain(strict_object_interior_v1::PATCHES).copied().collect();
    let mut groups: Vec<_> = [("科研卡牌", RESEARCH), ("运输船行动力", TRANSPORT),
        ("兵种默认反击", COUNTER), ("部队属性继承与存档", army_inheritance::PATCHES),
        ("显式兵种反击设置", counter_rules::PATCHES), ("卡牌引擎字段布局", country_research::CARD_ABI),
        ("卡牌购买状态一致性", country_research::CARD_RULES), ("国家显示名同步", country_research::COUNTRY_NAMES),
        ("AI进攻协同与后方防守", ai_strategy::PATCHES), ("大地图AI回合计算 v1", ai_turn_v1::PATCHES),
        ("AI火力协同与休整 v1", ai_total_war_v1::PATCHES), ("地图旗杆与旗面比例", map_flags::PATCHES),
        ("旧版PNG界面贴图", interface_images::PATCHES), ("征服选国旗帜尺寸与原版选中效果", country_select_visuals::PATCHES),
        ("征服选国与额外玩家控制 v1", conquest_control_v1::PATCHES), ("征服多个玩家国家存续 v2", conquest_control_v2::PATCHES),
        ("自定义地图尺寸 v1", map_dimensions_v1::PATCHES), ("地图内陆接缝覆盖 v1", interior_coverage_v1::PATCHES)]
        .into_iter().map(|(name, patches)| (name, patches.to_vec())).collect();
    groups.push(("原尺寸地图对象避让", layout));
    groups.extend([("兵模与状态标记同比缩放 v1", army_hud_scale_v1::PATCHES),
        ("旧版平铺卡牌读取", legacy_cards::PATCHES), ("地块攻防增益", area_combat::PATCHES),
        ("驻军旗帜可见性", flag_visibility::PATCHES)].into_iter().map(|(name, patches)| (name, patches.to_vec())));
    groups.push(("可选兵种特性 v1", army_traits_v1::PATCHES.to_vec()));
    groups.push(("伤害数字兵模锚点 v1", damage_text_anchor_v1::PATCHES.to_vec()));
    groups.push(("伤害数字紧贴兵模 v2", damage_text_close_v2::PATCHES.to_vec()));
    groups.push(("伤害数字兵模中心 v3", damage_text_center_v3::PATCHES.to_vec()));
    groups.push(("兵模保持原始尺寸 v1", army_original_size_v1::PATCHES.to_vec()));
    groups.push(("地图对象保持原始尺寸 v2", map_object_original_size_v2::PATCHES.to_vec()));
    groups.push(("AI敌军预判与跨回合计划 v1", ai_planning_v1::PATCHES.iter()
        .filter(|patch| !patch.path.ends_with(".java")).copied().collect()));
    groups.push(("大模型防线与跨回合计划 v1", ai_planning_v1::PATCHES.iter()
        .filter(|patch| patch.path.ends_with(".java")).copied().collect()));
    groups.push(("AI协同突击与经济扩张 v2", ai_operations_v2::PATCHES.iter()
        .filter(|patch| !patch.path.ends_with(".java")).copied().collect()));
    groups.push(("大模型主动进攻与经济扩张 v2", ai_operations_v2::PATCHES.iter()
        .filter(|patch| patch.path.ends_with(".java")).copied().collect()));
    groups.push(("AI胜负目标与机动驻防 v3", ai_victory_v3::PATCHES.iter()
        .filter(|patch| !patch.path.ends_with(".java")).copied().collect()));
    groups.push(("大模型主力运用与胜负目标 v3", ai_victory_v3::PATCHES.iter()
        .filter(|patch| patch.path.ends_with(".java")).copied().collect()));
    groups.push(("地图细节加载与内存恢复 v1", map_streaming_recovery_v1::PATCHES.to_vec()));
    groups.push(("AI远程部队撤退与护卫 v4", ai_ranged_safety_v4::PATCHES.iter()
        .filter(|patch| !patch.path.ends_with(".java") && !patch.path.ends_with("LlmObservation.cpp") && !patch.path.ends_with("LlmCommander.cpp")).copied().collect()));
    groups.push(("大模型远程部队风险战报 v4", ai_ranged_safety_v4::PATCHES.iter()
        .filter(|patch| patch.path.ends_with(".java") || patch.path.ends_with("LlmObservation.cpp") || patch.path.ends_with("LlmCommander.cpp")).copied().collect()));
    groups.push(("大模型速胜与据点防务 v5", llm_tactics_v5::PATCHES.to_vec()));
    groups.push(("本地AI增量规划与战斗决策 v5", ai_local_incremental_v5::PATCHES.to_vec()));
    groups.push(("大模型战况接口旧NDK兼容 v1", llm_ndk_v1::PATCHES.to_vec()));
    groups.push(("大模型命令回执旧NDK兼容 v1", llm_ndk_v1::ORDER_RECEIPTS.to_vec()));
    groups.push(("大模型完整观测与增量协议 v6", llm_protocol_v6::PATCHES.to_vec()));
    groups.push(("AI主动进攻与军令响应 v7", ai_offensive_latency_v7::PATCHES.to_vec()));
    groups.push(("AI前线接防与远程火力保护 v8", ai_frontline_v8::PATCHES.to_vec()));
    groups.push(("AI长期战役与速胜计划 v9", ai_campaign_v9::PATCHES.to_vec()));
    groups.push(("AI价值据点比例驻防 v10", ai_garrison_v10::PATCHES.to_vec()));
    groups.push(("推演固定资源标识与驻防审计 v1", ai_garrison_v10::SIMULATION.to_vec()));
    groups.push(("AI前线优先与非即时驻防释放 v11", ai_garrison_v11::PATCHES.to_vec()));
    groups.push(("AI等价规划与回合提速 v12", ai_turn_latency_v12::PATCHES.to_vec()));
    groups.push(("剧本看海模式 v1", spectator_v1::PATCHES.to_vec()));
    groups.push(("看海手动回合与旁观国家 v2", spectator_manual_v2::PATCHES.to_vec()));
    groups.push(("看海地图拖动与缩放 v3", spectator_camera_v3::PATCHES.to_vec()));
    groups.push(("大地图AI增量规划 v13", ai_large_map_v13::PATCHES.to_vec()));
    groups.push(("AI主动进攻与兵模边界显示 v14", ai_offensive_v14::PATCHES.to_vec()));
    groups.push(("AI即时驻防与远程撤退 v15", ai_defense_retreat_v15::PATCHES.to_vec()));
    groups.push(("AI主动休整与重点合围 v16", ai_recovery_concentration_v16::PATCHES.to_vec()));
    groups.push(("AI空地抢占与前线推进 v17", ai_capture_frontline_v17::PATCHES.to_vec()));
    groups.push(("AI防守约束与大地图加载 v18", ai_stability_defense_v18::PATCHES.to_vec()));
    groups.push(("AI调度收敛与重要据点优先 v19", ai_global_strategy_v19::PATCHES.to_vec()));
    groups.push(("AI前线通路与实际行动费用 v20", ai_frontline_v20::PATCHES.to_vec()));
    groups.push(("AI剩余行动重新分配与驻防执行 v21", ai_idle_v21::PATCHES.to_vec()));
    groups.push(("AI占领威胁与最小守军调度 v22", ai_defense_duty_v22::PATCHES.to_vec()));
    groups.push(("AI多点分兵与提前增援 v23", ai_balanced_defense_v23::PATCHES.to_vec()));
    groups.push(("AI作战名单生命周期修复 v24", ai_crash_v24::PATCHES.to_vec()));
    groups.push(("海域自由通行与卡牌选地取消 v25", ai_sea_card_v25::PATCHES.to_vec()));
    groups.push(("AI海域目标与渡海采购 v26", ai_sea_assault_v26::PATCHES.to_vec()));
    groups.push(("AI目标集火与安全推进 v27", ai_coordination_v27::PATCHES.to_vec()));
    groups.push(("AI主动攻坚与回合效率 v28", ai_tempo_v28::PATCHES.to_vec()));
    groups.push(("AI空袭收益与盟军借道 v29", ai_economy_transit_v29::PATCHES.to_vec()));
    groups.push(("AI进攻占领盟军落点 v30", ai_allied_occupation_v30::PATCHES.to_vec()));
    groups.push(("玩家默认主动占领盟军空地 v31", player_allied_occupation_v31::PATCHES.to_vec()));
    groups.push(("中立国进攻与外交显示修复 v1", diplomacy_neutral_v1::PATCHES.to_vec()));
    groups.push(("AI推进距离缓存复用 v32", ai_approach_cache_v32::PATCHES.to_vec()));
    groups.push(("AI地面协同与精确预测缓存 v33", ai_combat_cache_v33::PATCHES.to_vec()));
    groups.push(("AI地面换防与精确缓存补全 v34", ai_ground_completion_v34::PATCHES.to_vec()));
    groups.push(("AI路线与兵种查询等价复用 v35", ai_planning_reuse_v35::PATCHES.to_vec()));
    groups.push(("AI导航输入与结果失效分离 v36", ai_refresh_publication_v36::PATCHES.to_vec()));
    groups.push(("战壕行动力结算修复 v1", trench_movement_v1::PATCHES.to_vec()));
    groups.push(("大模型回合详情按接管状态显示 v1", llm_journal_visibility_v1::PATCHES.to_vec()));
    groups.push(("全图预览与入场镜头加载 v2", map_overview_v2::PATCHES.to_vec()));
    groups.push(("大地图入场视野优先加载 v3", map_loading_v3::PATCHES.to_vec()));
    groups.push(("全图预览完整覆盖与当前视野高清 v4", map_preview_v4::PATCHES.to_vec()));
    groups.push(("地图原生轮廓与稳定高清缓存 v5", map_render_v5::PATCHES.to_vec()));
    groups.push(("最高价值据点应急回防与反击 v1", ai_core_defense_v1::PATCHES.to_vec()));
    groups.push(("核心防守策略与物理路线独立刷新 v37", ai_core_policy_cache_v37::PATCHES.to_vec()));
    groups.push(("AI依赖命中与嵌套读取复用 v38", ai_dependency_hotpath_v38::PATCHES.to_vec()));
    groups.push(("AI威胁预测索引与固定属性复用 v39", ai_forecast_lookup_v39::PATCHES.to_vec()));
    groups.push(("同格同类部队精确移动范围共享 v40", ai_shared_reach_v40::PATCHES.to_vec()));
    groups.push(("调兵容量校验与路线输入复用 v41", ai_campaign_hotpath_v41::PATCHES.to_vec()));
    groups.push(("AI路线队列与防守预测索引优化 v43", ai_structures_v43::PATCHES.to_vec()));
    groups.push(("AI移动缓存按本军输入失效 v44", ai_movement_inputs_v44::PATCHES.to_vec()));
    groups.push(("战后占领遵循启用地块与单向通行 v1", combat_advance_passage_v1::PATCHES.to_vec()));
    groups.push(("指挥官协同进攻与提前回城恢复 v1", ai_commander_coordination_v1::PATCHES.to_vec()));
    groups.push(("指挥官30%血量寻路返回最近城市 v2", ai_commander_recovery_v2::PATCHES.to_vec()));
    groups.push(("按实际资源选择主力与协同征兵 v1", ai_recruitment_v1::PATCHES.to_vec()));
    groups.push(("灭国吞并领土与经济征兵归属 v1", annex_territory_v1::PATCHES.to_vec()));
    groups.push(("领土归属与动画部队状态一致性 v2", territory_ownership_v2::PATCHES.to_vec()));
    groups.push(("主菜单素材在控件创建前加载 v1", menu_artwork_preload_v1::PATCHES.to_vec()));
    groups.push(("兵模列表参考点独立定位 v1", army_ui_anchor_v1::PATCHES.to_vec()));
    groups.push(("游戏音效原生播放 v1", game_sound_playback_v1::PATCHES.to_vec()));
    groups.push(("游戏操作音效与停止播放 v2", game_sound_playback_v2::PATCHES.to_vec()));
    groups.push(("战局清理历史补丁幂等修复 v1", lifecycle_reentry_v1::PATCHES.to_vec()));
    groups.push(("剧本入场选择正常或看海 v4", spectator_entry_v4::PATCHES.to_vec()));
    groups.push(("看海卡牌查看与快速过回合 v5", spectator_card_fast_v5::PATCHES.to_vec()));
    groups.push(("征服入场布局计算 v1", conquest_entry_layout_v1::PATCHES.to_vec()));
    groups.push(("地图完整预览与入场纹理缓存 v2", map_entry_readiness_v2::PATCHES.to_vec()));
    groups.push(("看海地块兵模查看与外交视角 v6", spectator_inspect_v6::PATCHES.to_vec()));
    groups.push(("地图对象位置微调 v1", map_object_tuning_v1::PATCHES.to_vec()));
    groups.push(("兵模侧栏预览界内适配 v3", army_sidebar_fit_v3::PATCHES.to_vec()));
    groups.push(("兵模侧栏血条独立适配 v4", army_sidebar_status_v4::PATCHES.to_vec()));
    groups.push(("部队多指挥官与独立头像 v1", army_commanders_v1::PATCHES.to_vec()));
    groups.push(("地图旗帜显式布局 v2", map_flag_tuning_v2::PATCHES.to_vec()));
    groups.push(("回合收入维护明细持续显示 v1", round_income_detail_v1::PATCHES.to_vec()));
    groups.push(("多地图剧本循环边界", vec![SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech/WorldWrap.h",
        before: &[
            "inline bool ShouldEnableForScenario(bool requested, int mapId) {\n    return requested && mapId == 1;\n}",
            "inline bool ShouldEnableForScenario(bool requested, int mapId, bool allAreasEnabled) {\n    return requested && mapId == 1 && allAreasEnabled;\n}",
        ],
        after: "inline bool ShouldEnableForScenario(bool requested, int mapId, bool = true) {\n    return requested && mapId > 0;\n}",
    }]));
    groups
}



pub fn is_known_runtime_compatibility_change(path: &str, before: &str, after: &str) -> bool {
    let mut source = before.replace("\r\n", "\n");
    let expected = after.replace("\r\n", "\n");
    for (_, patches) in compatibility_groups() {
        for patch in patches.iter().filter(|patch| patch.path == path) {
            if current_patch_present(patch, &source) || !current_patch_present(patch, &expected) { continue; }
            let candidates: Vec<_> = patch.before.iter().filter(|fragment| source.matches(**fragment).count() == 1).collect();
            if candidates.len() == 1 { source = source.replacen(*candidates[0], patch.after, 1); }
        }
    }
    source == expected
}

pub(super) fn prepare(root: &Path, assets: &Path) -> Result<Vec<String>, CommandError> {
    let report = prepare_report(root)?;
    army_traits_v1::verify_required(root, assets)?;
    Ok(report.messages)
}

pub fn prepare_legacy_project_compatibility(root: &Path) -> Result<Vec<String>, CommandError> {
    Ok(prepare_report(root)?.warnings)
}

pub fn prepare_map_layout_compatibility(root: &Path) -> Result<Vec<String>, CommandError> {
    let report = prepare_selected_report(root, Some(&[
        "原尺寸地图对象避让", "兵模与状态标记同比缩放 v1", "兵模保持原始尺寸 v1", "地图对象保持原始尺寸 v2",
        "兵模列表参考点独立定位 v1", "游戏音效原生播放 v1",
        "地图对象位置微调 v1",
        "兵模侧栏预览界内适配 v3", "兵模侧栏血条独立适配 v4",
        "部队多指挥官与独立头像 v1",
        "地图旗帜显式布局 v2",
        "征服入场布局计算 v1",
        "地图完整预览与入场纹理缓存 v2",
    ]))?;
    Ok(report.messages)
}

#[derive(Default)]
struct CompatibilityReport {
    messages: Vec<String>,
    warnings: Vec<String>,
}


fn prepare_report(root: &Path) -> Result<CompatibilityReport, CommandError> {
    prepare_selected_report(root, None)
}

fn prepare_selected_report(root: &Path, selected: Option<&[&str]>) -> Result<CompatibilityReport, CommandError> {
    let canonical_root = fs::canonicalize(root).map_err(io_error)?;
    let root = canonical_root.as_path();
    let parent = canonical_root.parent().ok_or_else(|| io_error("工程没有父目录"))?;
    let transaction_root = parent.join(".conquering-editor-build-fixes")
        .join(format!("{:x}", Sha256::digest(canonical_root.to_string_lossy().as_bytes())));
    let recovery = storage::scan_file_batch_recovery(&canonical_root, &transaction_root)?;
    if recovery.requires_attention() {
        return Err(CommandError::new("RUNTIME_FIX_RECOVERY_REQUIRED",
            format!("游戏代码修复事务需要恢复，原件保留在 {}", transaction_root.display()), false));
    }
    let mut updates = BTreeMap::<String, (String, String)>::new();
    let mut additions = BTreeSet::new();
    let mut messages = Vec::new();
    let mut warnings = Vec::new();
    let mut applied = Vec::new();
    let mut ranged_safety_ready = false;
    let mut llm_tactics_ready = false;
    for (name, patches) in compatibility_groups() {
        if selected.is_some_and(|names| !names.contains(&name)) { continue; }
        if name == "推演固定资源标识与驻防审计 v1" &&
            !root.join("app/src/main/cpp/simulation/AndroidSimulationBridge.cpp").try_exists().map_err(io_error)? { continue; }
        if name == "大模型完整观测与增量协议 v6" && (!llm_tactics_ready ||
            !root.join("app/src/main/cpp/code/scenario_events/History.h").try_exists().map_err(io_error)? ||
            !root.join("app/src/main/cpp/code/FixedArmyMaintenance.h").try_exists().map_err(io_error)?) { continue; }
        if name == "大模型命令回执旧NDK兼容 v1" {
            let path = root.join("app/src/main/cpp/code/LlmCommander.cpp");
            if !path.try_exists().map_err(io_error)? || !fs::read_to_string(path).map_err(io_error)?.contains("struct CompletedOrder") { continue; }
        }
        if name == "大模型战况接口旧NDK兼容 v1" &&
            !root.join("app/src/main/cpp/code/LlmIntelligence.cpp").try_exists().map_err(io_error)? { continue; }
        if name == "大模型远程部队风险战报 v4" && !ranged_safety_ready { continue; }
        if name == "大模型速胜与据点防务 v5" && (!ranged_safety_ready ||
            !root.join("app/src/main/cpp/code/LlmObservation.cpp").try_exists().map_err(io_error)? ||
            !root.join("app/src/main/java/com/easytech/wc2/LlmCommander.java").try_exists().map_err(io_error)?) { continue; }
        let mut group = BTreeMap::<String, (String, String)>::new();
        let mut group_additions = BTreeSet::new();
        let mut recognized = true;
        let mut conflict = String::new();
        for (patch_index, patch) in patches.iter().enumerate() {
            
            if name == "AI地面协同与精确预测缓存 v33" && patch.before.is_empty()
                && (updates.contains_key(patch.path) || root.join(patch.path).try_exists().map_err(io_error)?) { continue; }
            if !updates.contains_key(patch.path) && !root.join(patch.path).try_exists().map_err(io_error)? {
                if (name == "地图对象位置微调 v1" && patch.before.is_empty()) ||
                    (name == "AI地面协同与精确预测缓存 v33" && patch.before.is_empty()) ||
                    (name == "可选兵种特性 v1" && army_traits_v1::is_addition(patch.path)) ||
                    ((name == "AI敌军预判与跨回合计划 v1" || name == "AI协同突击与经济扩张 v2" || name == "AI胜负目标与机动驻防 v3" || name == "AI远程部队撤退与护卫 v4" || name == "大模型速胜与据点防务 v5" || name == "本地AI增量规划与战斗决策 v5" || name == "大模型完整观测与增量协议 v6" || name == "AI主动进攻与军令响应 v7" || name == "AI长期战役与速胜计划 v9" || name == "AI价值据点比例驻防 v10" || name == "推演固定资源标识与驻防审计 v1") && patch.before.is_empty()) {
                    group.insert(patch.path.into(), (String::new(), patch.after.to_owned()));
                    group_additions.insert(patch.path.to_owned());
                    continue;
                }
                if name == "可选兵种特性 v1" && army_traits_v1::is_optional(patch.path) { continue; }
                if name == "大模型防线与跨回合计划 v1" || name == "大模型主动进攻与经济扩张 v2" || name == "大模型主力运用与胜负目标 v3" || name == "大模型远程部队风险战报 v4" { continue; }
                recognized = false;
                break;
            }
            if !group.contains_key(patch.path) {
                let entry = if let Some((original, source)) = updates.get(patch.path) {
                    (original.clone(), source.replace("\r\n", "\n"))
                } else {
                    let path = canonical_project_file(root, patch.path, "游戏反馈修复源码")?;
                    let original = fs::read_to_string(path).map_err(io_error)?;
                    let normalized = original.replace("\r\n", "\n");
                    (original, normalized)
                };
                group.insert(patch.path.into(), entry);
            }
            let (_, source) = group.get_mut(patch.path).expect("已读取修复源码");
            if source.contains(patch.after) { continue; }
            if name == "可选兵种特性 v1" && army_traits_v1::template_source_present(patch.path, source) {
                continue;
            }
            if name == "可选兵种特性 v1" && army_traits_v1::has_conflicting_extension(patch, source) {
                recognized = false;
                break;
            }
            if area_combat::would_duplicate_customized_state(patch, source) {
                recognized = false;
                break;
            }
            if current_patch_present(patch, source) { continue; }
            if map_layout::PATCHES.iter().chain(legacy_cards::PATCHES).chain(fixed_slots::PATCHES).any(|latest|
                latest.path == patch.path && latest.before.iter().any(|before| before.contains(patch.after))
                    && current_patch_present(latest, source)) { continue; }
            let candidates = patch.before.iter().copied()
                .filter(|before| source.matches(*before).count() == 1).collect::<Vec<_>>();
            if candidates.is_empty() && patch.path == "app/src/main/cpp/code/MapObjectAnchors.cpp" {
                
                
                let normalized = group_translation::normalize_known_indentation(source);
                let matches: BTreeSet<_> = patch.before.iter()
                    .map(|before| group_translation::normalize_known_indentation(before))
                    .filter(|before| normalized.matches(before.as_str()).count() == 1).collect();
                if matches.len() == 1 {
                    *source = normalized.replacen(matches.iter().next().unwrap(), patch.after, 1);
                    continue;
                }
            }
            if candidates.len() != 1 {
                recognized = false;
                conflict = format!("（{} 的第 {} 个历史片段无法唯一匹配）", patch.path, patch_index + 1);
                break;
            }
            *source = source.replacen(candidates[0], patch.after, 1);
        }
        if !recognized {
            if name == "可选兵种特性 v1" { continue; }
            let warning = format!("{name}兼容升级未自动应用：源码缺失或使用不同实现{conflict}，已保留原代码；可使用新版模板的逻辑升级功能");
            messages.push(warning.clone());
            warnings.push(warning);
            continue;
        }
        let mut changed = false;
        if name == "AI远程部队撤退与护卫 v4" { ranged_safety_ready = true; }
        if name == "大模型速胜与据点防务 v5" { llm_tactics_ready = true; }
        additions.extend(group_additions);
        for (path, (original, source)) in group {
            if source == original.replace("\r\n", "\n") { continue; }
            let source = if original.contains("\r\n") { source.replace('\n', "\r\n") } else { source };
            if source != original { updates.insert(path, (original, source)); changed = true; }
        }
        if changed { applied.push(name); }
    }
    if updates.is_empty() { return Ok(CompatibilityReport { messages, warnings }); }
    advance_template_baseline(root, &mut updates, &additions)?;
    let mut transaction = storage::prepare_file_batch_exchange(
        &canonical_root, &transaction_root, &format!("feedback-v1-{}", uuid::Uuid::new_v4()))?;
    for (path, (original, source)) in &updates {
        transaction.stage_file(Path::new(path), source.as_bytes())?;
        let expected = (!additions.contains(path)).then(|| format!("{:x}", Sha256::digest(original.as_bytes())));
        transaction.expect_target_sha256(Path::new(path), expected.as_deref())?;
    }
    let result = transaction.commit()?;
    messages.push(format!("已应用{}兼容修复，原代码备份：{}", applied.join("、"), result.backup_path.display()));
    Ok(CompatibilityReport { messages, warnings })
}

fn advance_template_baseline(root: &Path, updates: &mut BTreeMap<String, (String, String)>, additions: &BTreeSet<String>) -> Result<(), CommandError> {
    let relative = ".conquering-editor/runtime-template-baseline-v1.json";
    if !root.join(relative).try_exists().map_err(io_error)? { return Ok(()); }
    let path = canonical_project_file(root, relative, "模板升级基线")?;
    if fs::metadata(&path).map_err(io_error)?.len() > 2 * 1024 * 1024 { return Err(io_error("模板升级基线过大")); }
    let original = fs::read_to_string(path).map_err(io_error)?;
    let mut baseline: serde_json::Value = serde_json::from_str(&original).map_err(io_error)?;
    if baseline.get("schemaVersion").and_then(serde_json::Value::as_u64) != Some(1) {
        return Ok(());
    }
    let files = baseline.get_mut("templateFiles").and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| io_error("模板升级基线缺少文件清单"))?;
    let mut changed = false;
    for (path, (before, after)) in updates.iter() {
        let hash = format!("{:x}", Sha256::digest(before.as_bytes()));
        if files.get(path).and_then(serde_json::Value::as_str) == Some(hash.as_str())
            || (additions.contains(path) && !files.contains_key(path)) {
            files.insert(path.clone(), serde_json::Value::String(format!("{:x}", Sha256::digest(after.as_bytes()))));
            changed = true;
        }
    }
    if changed {
        let bytes = serde_json::to_string_pretty(&baseline).map_err(io_error)?;
        updates.insert(relative.into(), (original, bytes));
    }
    Ok(())
}

fn current_patch_present(patch: &SourcePatch, source: &str) -> bool {
    if source.contains(patch.after) || lifecycle_reentry_v1::contains_applied(patch, source) { return true; }
    
    
    let mut previous = source.to_owned();
    for successor in fixed_slots::PATCHES.iter().chain(stationary_footprint::PATCHES)
        .chain(group_translation::PATCHES).chain(group_overflow::PATCHES).chain(primary_layout::PATCHES)
        .chain(interior_layout_v1::PATCHES).chain(interior_layout_v2::PATCHES).chain(conquest_control_v2::PATCHES)
        .chain(ai_total_war_v1::PATCHES).chain(army_base_boundary_v1::PATCHES)
        .chain(joint_packing_v1::PATCHES).chain(strict_object_interior_v1::PATCHES)
        .chain(army_hud_scale_v1::PATCHES).chain(army_traits_v1::PATCHES)
        .chain(damage_text_anchor_v1::PATCHES)
        .chain(damage_text_close_v2::PATCHES).chain(damage_text_center_v3::PATCHES).chain(army_original_size_v1::PATCHES)
        .chain(ai_planning_v1::PATCHES).chain(ai_operations_v2::PATCHES).chain(ai_victory_v3::PATCHES)
        .chain(map_streaming_recovery_v1::PATCHES)
        .chain(ai_ranged_safety_v4::PATCHES)
        .chain(llm_tactics_v5::PATCHES)
        .chain(ai_local_incremental_v5::PATCHES)
        .chain(llm_ndk_v1::PATCHES)
        .chain(llm_ndk_v1::ORDER_RECEIPTS)
        .chain(llm_protocol_v6::PATCHES)
        .chain(ai_offensive_latency_v7::PATCHES)
        .chain(ai_frontline_v8::PATCHES)
        .chain(ai_campaign_v9::PATCHES)
        .chain(ai_garrison_v10::PATCHES).chain(ai_garrison_v10::SIMULATION)
        .chain(ai_garrison_v11::PATCHES)
        .chain(ai_turn_latency_v12::PATCHES)
        .chain(spectator_v1::PATCHES)
        .chain(spectator_manual_v2::PATCHES)
        .chain(spectator_camera_v3::PATCHES)
        .chain(ai_large_map_v13::PATCHES)
        .chain(ai_offensive_v14::PATCHES)
        .chain(ai_defense_retreat_v15::PATCHES)
        .chain(ai_recovery_concentration_v16::PATCHES)
        .chain(ai_capture_frontline_v17::PATCHES)
        .chain(ai_stability_defense_v18::PATCHES)
        .chain(ai_global_strategy_v19::PATCHES)
        .chain(ai_frontline_v20::PATCHES)
        .chain(ai_idle_v21::PATCHES)
        .chain(ai_defense_duty_v22::PATCHES)
        .chain(ai_balanced_defense_v23::PATCHES)
        .chain(ai_crash_v24::PATCHES)
        .chain(ai_sea_card_v25::PATCHES)
        .chain(ai_sea_assault_v26::PATCHES)
        .chain(ai_coordination_v27::PATCHES)
        .chain(ai_tempo_v28::PATCHES)
        .chain(ai_economy_transit_v29::PATCHES)
        .chain(ai_allied_occupation_v30::PATCHES)
        .chain(player_allied_occupation_v31::PATCHES)
        .chain(diplomacy_neutral_v1::PATCHES)
        .chain(ai_approach_cache_v32::PATCHES)
        .chain(ai_combat_cache_v33::PATCHES)
        .chain(ai_ground_completion_v34::PATCHES)
        .chain(ai_planning_reuse_v35::PATCHES)
        .chain(ai_refresh_publication_v36::PATCHES)
        .chain(llm_journal_visibility_v1::PATCHES)
        .chain(map_overview_v2::PATCHES)
        .chain(map_loading_v3::PATCHES)
        .chain(map_preview_v4::PATCHES)
        .chain(map_render_v5::PATCHES)
        .chain(ai_core_defense_v1::PATCHES)
        .chain(ai_core_policy_cache_v37::PATCHES)
        .chain(ai_dependency_hotpath_v38::PATCHES)
        .chain(ai_forecast_lookup_v39::PATCHES)
        .chain(ai_shared_reach_v40::PATCHES)
        .chain(ai_campaign_hotpath_v41::PATCHES)
        .chain(ai_structures_v43::PATCHES)
        .chain(ai_movement_inputs_v44::PATCHES)
        .chain(combat_advance_passage_v1::PATCHES)
        .chain(ai_commander_coordination_v1::PATCHES)
        .chain(ai_commander_recovery_v2::PATCHES)
        .chain(ai_recruitment_v1::PATCHES)
        .chain(annex_territory_v1::PATCHES)
        .chain(territory_ownership_v2::PATCHES)
        .chain(menu_artwork_preload_v1::PATCHES)
        .chain(army_ui_anchor_v1::PATCHES).chain(game_sound_playback_v1::PATCHES)
        .chain(game_sound_playback_v2::PATCHES)
        .chain(lifecycle_reentry_v1::PATCHES)
        .chain(spectator_entry_v4::PATCHES)
        .chain(spectator_card_fast_v5::PATCHES)
        .chain(spectator_inspect_v6::PATCHES)
        .chain(trench_movement_v1::PATCHES)
        .chain(map_object_tuning_v1::PATCHES)
        .chain(army_sidebar_fit_v3::PATCHES)
        .chain(army_sidebar_status_v4::PATCHES)
        .chain(army_commanders_v1::PATCHES)
        .chain(map_flag_tuning_v2::PATCHES)
        .chain(round_income_detail_v1::PATCHES)
        .chain(map_object_original_size_v2::PATCHES)
        .rev().filter(|p| p.path == patch.path && !p.before.is_empty()) {
        if patch.path == "app/src/main/cpp/code/MapObjectAnchors.cpp" {
            previous = group_translation::normalize_known_indentation(&previous);
        }
        if previous.matches(successor.after).count() == 1 {
            previous = previous.replacen(successor.after, successor.before[0], 1);
            if previous.contains(patch.after) { return true; }
        }
    }
    let source = previous.as_str();
    if source.contains(patch.after) { return true; }
    if ai_turn_v1::contains_predecessor(patch.path, source, patch.after) { return true; }
    let normalized;
    let source = if patch.path == "app/src/main/cpp/code/MapObjectAnchors.cpp" {
        normalized = group_translation::normalize_known_indentation(source);
        normalized.as_str()
    } else { source };
    if source.contains(patch.after) { return true; }
    let mut extended = patch.after.to_owned();
    let successors: Vec<_> = area_combat::PATCHES.iter().chain(flag_visibility::PATCHES)
        .chain(army_placement::PATCHES).chain(map_layout::PATCHES).chain(fixed_slots::PATCHES)
        .chain(counter_rules::PATCHES)
        .chain(stationary_footprint::PATCHES).chain(group_translation::PATCHES).chain(group_overflow::PATCHES)
        .chain(primary_layout::PATCHES)
        .chain(interior_layout_v1::PATCHES)
        .chain(ai_turn_v1::PATCHES)
        .chain(ai_total_war_v1::PATCHES)
        .chain(map_object_original_size_v2::PATCHES)
        .collect();
    let first = successors.iter().position(|known| known.path == patch.path && known.after == patch.after)
        .map_or(0, |index| index + 1);
    for latest in successors.into_iter().skip(first).filter(|latest| latest.path == patch.path) {
        for before in latest.before {
            if extended.contains(before) {
                extended = extended.replace(before, latest.after);
                
                
                if source.contains(&extended) || (patch.path == "app/src/main/cpp/code/MapObjectAnchors.cpp"
                    && source.contains(&group_translation::normalize_known_indentation(&extended))) {
                    return true;
                }
            }
        }
    }
    if extended == patch.after { return false; }
    source.contains(&extended) || (patch.path == "app/src/main/cpp/code/MapObjectAnchors.cpp"
        && source.contains(&group_translation::normalize_known_indentation(&extended)))
}

fn io_error(error: impl std::fmt::Display) -> CommandError {
    CommandError::new("RUNTIME_FIX_IO", format!("无法准备游戏反馈修复：{error}"), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_map_upgrade_is_atomic_idempotent_and_preserves_mods() {
        for conflict in [None, Some("dependency"), Some("attack"), Some("power"), Some("move"), Some("identity")] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("game");
            let mut files = BTreeMap::<&str, String>::new();
            for patch in ai_large_map_v13::PATCHES {
                files.entry(patch.path).or_default().push_str(&format!("{}\n", patch.before[0]));
            }
            for (path, source) in files.iter_mut() {
                source.push_str("// retained custom MOD\n");
                if conflict == Some("dependency") && path.ends_with("AIPlanningCache.h") {
                    *source = source.replace("std::uint64_t readId;", "std::uint64_t customReadId;");
                }
                if conflict == Some("identity") && path.ends_with("CArmy.cpp") {
                    let before = "std::string normalized = NormalizeArmyInstanceId(instanceId);";
                    assert!(source.contains(before), "missing identity MOD fixture");
                    *source = source.replace(before, "std::string normalized = CustomArmyInstanceId(instanceId);");
                }
                if path.ends_with("AIStrategy.cpp") {
                    let replacement = match conflict {
                        Some("attack") => Some(("auto targets=PlanningAttackRange(country,army,position);", "auto targets=PlanningAttackRange(country,army,position);\n    if (army->hp < 20) return {};")),
                        Some("power") => Some(("if (army->IsTransport()) return army->hp / 4;", "if (army->IsTransport()) return army->hp / 5;")),
                        Some("move") => Some(("int score = -30 - movementCost * 20", "int score = -40 - movementCost * 20")),
                        _ => None,
                    };
                    if let Some((before, after)) = replacement {
                        assert!(source.contains(before), "missing MOD fixture: {before}");
                        *source = source.replace(before, after);
                    }
                }
                let target = root.join(path);
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(target, source.as_bytes()).unwrap();
            }
            fs::write(root.join("GAME_PROJECT_VERSION"), "user-version\n").unwrap();
            fs::write(root.join("user-save.bin"), [0, 255, 17, 33]).unwrap();
            let selected = Some(&["大地图AI增量规划 v13"][..]);
            let report = prepare_selected_report(&root, selected).unwrap();
            if conflict.is_some() {
                assert!(!report.warnings.is_empty());
                for (path, source) in files { assert_eq!(fs::read_to_string(root.join(path)).unwrap(), source); }
            } else {
                assert!(report.warnings.is_empty(), "{:?}", report.warnings);
                for patch in ai_large_map_v13::PATCHES {
                    let source = fs::read_to_string(root.join(patch.path)).unwrap();
                    assert!(current_patch_present(patch, &source), "{}", patch.path);
                    assert!(source.contains("// retained custom MOD"));
                }
                let installed: BTreeMap<_, _> = files.keys().map(|p| (*p, fs::read(root.join(p)).unwrap())).collect();
                assert!(prepare_selected_report(&root, selected).unwrap().warnings.is_empty());
                for (path, bytes) in installed { assert_eq!(fs::read(root.join(path)).unwrap(), bytes); }
            }
            assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(), "user-version\n");
            assert_eq!(fs::read(root.join("user-save.bin")).unwrap(), [0, 255, 17, 33]);
        }
    }

    #[test]
    fn latency_upgrade_is_atomic_idempotent_and_preserves_mods() {
        for conflict in [false,true] {
            let temp=tempfile::tempdir().unwrap();
            let root=temp.path().join("game");
            let mut files=BTreeMap::<&str,String>::new();
            for patch in ai_turn_latency_v12::PATCHES {
                files.entry(patch.path).or_default().push_str(&format!("{}\n",patch.before[0]));
            }
            for (path,source) in files.iter_mut() {
                source.push_str("// retained custom MOD\n");
                if conflict && path.ends_with("AIPlanningCache.h") {
                    *source=source.replace("std::set<int> keys;","std::set<int> customKeys;");
                }
                let target=root.join(path);
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(target,source.as_bytes()).unwrap();
            }
            fs::write(root.join("GAME_PROJECT_VERSION"),"user-version\n").unwrap();
            fs::write(root.join("user-save.bin"),[0,255,17,33]).unwrap();
            let selected=Some(&["AI等价规划与回合提速 v12"][..]);
            let report=prepare_selected_report(&root,selected).unwrap();
            if conflict {
                assert!(!report.warnings.is_empty());
                for(path,source)in files{assert_eq!(fs::read_to_string(root.join(path)).unwrap(),source);}
            } else {
                assert!(report.warnings.is_empty(),"{:?}",report.warnings);
                for patch in ai_turn_latency_v12::PATCHES {
                    let source=fs::read_to_string(root.join(patch.path)).unwrap();
                    assert!(current_patch_present(patch,&source),"{}",patch.path);
                    assert!(source.contains("// retained custom MOD"));
                }
                let installed:BTreeMap<_,_>=files.keys().map(|p|(*p,fs::read(root.join(p)).unwrap())).collect();
                assert!(prepare_selected_report(&root,selected).unwrap().warnings.is_empty());
                for(path,bytes)in installed{assert_eq!(fs::read(root.join(path)).unwrap(),bytes);}
            }
            assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(),"user-version\n");
            assert_eq!(fs::read(root.join("user-save.bin")).unwrap(),[0,255,17,33]);
        }
    }

    #[test]
    fn garrison_upgrade_is_atomic_idempotent_and_preserves_mods() {
        for conflict in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("game");
            let mut files = BTreeMap::<&str, String>::new();
            for patch in ai_garrison_v10::PATCHES {
                if !patch.before.is_empty() { files.entry(patch.path).or_default().push_str(&format!("{}\n",patch.before[0])); }
            }
            let mut original = BTreeMap::new();
            for (path, mut source) in files {
                source.push_str("// retained custom MOD\n");
                if conflict && path.ends_with("AIPlans.cpp") {
                    source = source.replace("if (!threat.capture || importance < 80)", "if (customThreatRule())");
                }
                let target = root.join(path);
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(target, &source).unwrap(); original.insert(path,source);
            }
            fs::write(root.join("GAME_PROJECT_VERSION"),"user-version\n").unwrap();
            let report = prepare_report(&root).unwrap();
            if conflict {
                assert!(report.warnings.iter().any(|w|w.starts_with("AI价值据点比例驻防")));
                for (path,source) in original { assert_eq!(fs::read_to_string(root.join(path)).unwrap(),source); }
                assert!(!root.join("app/src/main/cpp/code/ai/AIGarrisonAllocation.h").exists());
            } else {
                assert!(!report.warnings.iter().any(|w|w.starts_with("AI价值据点比例驻防")),"{:?}",report.warnings);
                let installed: BTreeMap<_,_> = ai_garrison_v10::PATCHES.iter().map(|p|(p.path,fs::read(root.join(p.path)).unwrap())).collect();
                for patch in ai_garrison_v10::PATCHES {
                    let source = fs::read_to_string(root.join(patch.path)).unwrap();
                    assert!(current_patch_present(patch,&source));
                    if !patch.before.is_empty(){assert!(source.contains("// retained custom MOD"));}
                }
                prepare_report(&root).unwrap();
                for(path,bytes)in installed{assert_eq!(fs::read(root.join(path)).unwrap(),bytes);}
            }
            assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(),"user-version\n");
        }
    }

    #[test]
    fn frontline_upgrade_recognizes_exact_changes_and_preserves_mod_boundary() {
        for patch in ai_frontline_v8::PATCHES {
            let before = format!("// custom before\n{}\n// custom after\n", patch.before[0]);
            let after = format!("// custom before\n{}\n// custom after\n", patch.after);
            assert!(is_known_runtime_compatibility_change(patch.path, &before, &after), "{}", patch.path);
            assert!(is_known_runtime_compatibility_change(patch.path, &after, &after));
            assert!(!is_known_runtime_compatibility_change(patch.path, &before,
                &after.replace("// custom after", "// modified MOD behavior")), "{}", patch.path);
        }
    }

    fn ranged_safety_fixture(root: &Path, conflict: bool) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::<String, String>::new();
        for patch in ai_ranged_safety_v4::PATCHES {
            if patch.before.is_empty() { continue; }
            files.entry(patch.path.into()).or_default().push_str(&format!("{}\n", patch.before[0]));
        }
        let mut originals = BTreeMap::new();
        for (path, mut source) in files {
            source.push_str("// preserved custom MOD code\n");
            if conflict && path.ends_with("AIStrategy.cpp") {
                assert!(source.contains("int score = -30 - movementCost * 20 - DepartureRisk"));
                source = source.replace("int score = -30 - movementCost * 20 - DepartureRisk",
                    "int score = -31 - movementCost * 20 - DepartureRisk");
            }
            let target = root.join(&path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(&target, &source).unwrap();
            originals.insert(path, source.into_bytes());
        }
        fs::write(root.join("GAME_PROJECT_VERSION"), "0.0.9\n").unwrap();
        originals
    }

    #[test]
    fn ranged_safety_upgrade_preserves_mods_and_is_idempotent() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        ranged_safety_fixture(&root, false);
        let report = prepare_report(&root).unwrap();
        assert!(!report.warnings.iter().any(|w| w.contains("远程部队")), "{:?}", report.warnings);
        for patch in ai_ranged_safety_v4::PATCHES {
            let source = fs::read_to_string(root.join(patch.path)).unwrap();
            assert!(current_patch_present(patch, &source), "{}", patch.path);
            if !patch.before.is_empty() { assert!(source.contains("preserved custom MOD code")); }
        }
        let before: BTreeMap<_, _> = ai_ranged_safety_v4::PATCHES.iter()
            .map(|patch| (patch.path, fs::read(root.join(patch.path)).unwrap())).collect();
        prepare_report(&root).unwrap();
        for (path, bytes) in before { assert_eq!(fs::read(root.join(path)).unwrap(), bytes); }
        assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(), "0.0.9\n");
    }

    #[test]
    fn ranged_safety_conflict_never_installs_partial_core_or_llm_dependency() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        let before = ranged_safety_fixture(&root, true);
        let report = prepare_report(&root).unwrap();
        assert!(report.warnings.iter().any(|w| w.starts_with("AI远程部队撤退与护卫")));
        for (path, bytes) in before { assert_eq!(fs::read(root.join(path)).unwrap(), bytes); }
        assert!(!root.join("app/src/main/cpp/code/ai/AIRangedSafety.cpp").exists());
        assert!(!root.join("app/src/main/cpp/code/ai/AIRangedSafety.h").exists());
    }

    #[test]
    fn customized_area_combat_upgrade_never_duplicates_existing_state() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let mut files = BTreeMap::<&str, String>::new();
        for patch in area_combat::PATCHES {
            files.entry(patch.path).or_default().push_str(&format!("{}\n", patch.after));
        }
        for (relative, mut source) in files {
            if relative.ends_with("MapExtension.cpp") {
                source = source.replace("int GetAreaDefenseBonus", "// preserved MOD extension\nint GetAreaDefenseBonus");
            }
            let path = root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        fs::write(root.join("GAME_PROJECT_VERSION"), "0.0.12\n").unwrap();
        let path = root.join("app/src/main/cpp/code/MapExtension.cpp");
        let before = fs::read(&path).unwrap();
        for _ in 0..2 {
            let report = prepare_report(&root).unwrap();
            assert!(report.warnings.iter().any(|warning| warning.starts_with("地块攻防增益")));
            assert_eq!(fs::read(&path).unwrap(), before);
            assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(), "0.0.12\n");
        }
    }

    fn legacy_army_fixture(root: &Path, variant: usize, unknown: bool) {
        let mut files = BTreeMap::<&str, String>::new();
        for patch in map_layout::PATCHES {
            files.entry(patch.path).or_default().push_str(&format!("{}\n", patch.before[0]));
        }
        for patch in buildings::PATCHES.iter().chain(army_placement::PATCHES) {
            let source = files.entry(patch.path).or_default();
            if !source.contains(patch.after) { source.push_str(&format!("{}\n", patch.after)); }
        }
        if variant < 2 {
            for patch in army_placement::PATCHES.iter().rev() {
                let source = files.get_mut(patch.path).unwrap();
                *source = source.replacen(patch.after, patch.before.get(variant).unwrap_or(&patch.before[0]), 1);
            }
        }
        for (path, mut source) in files {
            source.push_str("// preserved user customization\n");
            if unknown && path.ends_with("AreaArmy.cpp") {
                source = source.replace("PlaceMapArmyBase", "CustomArmyPlacement");
            }
            let target = root.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, source).unwrap();
        }
        fs::write(root.join("GAME_PROJECT_VERSION"), "0.0.8\n").unwrap();
    }

    #[test]
    fn legacy_army_upgrade_is_atomic_and_idempotent() {
        for variant in 0..3 {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("project");
            legacy_army_fixture(&root, variant, false);
            let first = prepare_report(&root).unwrap();
            assert!(first.messages.iter().any(|message| message.starts_with("已应用原尺寸地图对象避让")));
            for patch in map_layout::PATCHES {
                let source = fs::read_to_string(root.join(patch.path)).unwrap();
                assert!(current_patch_present(patch, &source), "{}: {:?}", patch.path, patch.after.lines().take(6).collect::<Vec<_>>());
                assert!(source.contains("preserved user customization"));
            }
            assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(), "0.0.8\n");
            let second = prepare_report(&root).unwrap();
            assert!(!second.messages.iter().any(|message| message.starts_with("已应用")));
            assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(), "0.0.8\n");
        }
    }

    #[test]
    fn legacy_unknown_army_code_does_not_partially_upgrade() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        legacy_army_fixture(&root, 0, true);
        let before: BTreeMap<_, _> = map_layout::PATCHES.iter().chain(army_placement::PATCHES)
            .map(|patch| (patch.path, fs::read(root.join(patch.path)).unwrap())).collect();
        let report = prepare_report(&root).unwrap();
        assert!(report.warnings.iter().any(|message| message.starts_with("原尺寸地图对象避让")));
        for (path, bytes) in before { assert_eq!(fs::read(root.join(path)).unwrap(), bytes); }
        assert_eq!(fs::read_to_string(root.join("GAME_PROJECT_VERSION")).unwrap(), "0.0.8\n");
    }

    #[test]
    fn legacy_png_loader_upgrade_preserves_custom_code_and_is_idempotent() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let mut files = BTreeMap::<&str, String>::new();
        for patch in interface_images::PATCHES {
            files.entry(patch.path).or_default().push_str(&format!("{}\n", patch.before[0]));
        }
        for (path, source) in files {
            let target = root.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, format!("{source}\n// user artwork rules\n")).unwrap();
        }
        assert!(prepare_report(&root).unwrap().messages.iter().any(|message| message.starts_with("已应用旧版PNG")));
        for patch in interface_images::PATCHES {
            let source = fs::read_to_string(root.join(patch.path)).unwrap();
            assert!(source.contains(patch.after));
            assert!(source.contains("user artwork rules"));
        }
        assert!(!prepare_report(&root).unwrap().messages.iter().any(|message| message.starts_with("已应用")));
    }

    #[test]
    fn legacy_flat_cards_upgrade_is_atomic_and_idempotent() {
        for unknown in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("project");
            let target = root.join(legacy_cards::PATCHES[0].path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            let mut source = legacy_cards::PATCHES.iter().map(|p| p.before[0]).collect::<Vec<_>>().join("\n");
            source.push_str("\n// user extension\n");
            if unknown { source = source.replace("void CObjectDef::LoadCardDef()", "void CustomLoadCardDef()"); }
            fs::write(&target, &source).unwrap();
            let report = prepare_report(&root).unwrap();
            if unknown {
                assert_eq!(fs::read_to_string(&target).unwrap(), source);
                assert!(report.warnings.iter().any(|w| w.starts_with("旧版平铺卡牌读取")));
            } else {
                let saved = fs::read_to_string(&target).unwrap();
                for patch in legacy_cards::PATCHES { assert!(saved.contains(patch.after)); }
                assert!(saved.contains("// user extension"));
                assert!(!prepare_report(&root).unwrap().messages.iter().any(|m| m.starts_with("已应用")));
            }
        }
    }
}

const RESEARCH: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r#"    CArea *StartArea = g_Scene.GetArea(this->action.startAreaId);
    CArea *TargetArea = g_Scene.GetArea(this->action.targetAreaId);"#],
        after: r#"    CArea *StartArea = this->action.startAreaId >= 0 && this->action.startAreaId < g_Scene.GetNumAreas()
                      ? g_Scene.GetArea(this->action.startAreaId) : nullptr;
    CArea *TargetArea = this->action.targetAreaId >= 0 && this->action.targetAreaId < g_Scene.GetNumAreas()
                       ? g_Scene.GetArea(this->action.targetAreaId) : nullptr;"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameState.cpp",
        before: &["    if (this->guiBuyCard->buttonOk == event->info.gui.ptr){\n"],
        after: r#"    if (this->guiBuyCard->buttonOk == event->info.gui.ptr){
        CardDef *selectedCard = this->guiBuyCard->GetSelCard();
        if (selectedCard != nullptr && selectedCard->id == RESEARCH_CARD
            && selectedCard->type == STRATEGY_TYPE_CARD) {
            CCountry *country = g_GameManager.GetPlayerCountry();
            this->guiBuyCard->ReleaseTarget();
            if (country != nullptr && country->CanBuyCard(selectedCard)) {
                CountryAction action = {CountryAction::CARD_ACTION, selectedCard->id, -1, -1, 0};
                country->Action(action);
            }
            this->buyingCard = false;
            if (this->guiSmallCard != nullptr) this->guiSmallCard->Hide();
            if (this->gameButtonCardRemove != nullptr) this->gameButtonCardRemove->Hide();
            if (this->gameButtonCard != nullptr) this->gameButtonCard->Show();
            this->guiBuyCard->ResetCardState();
            return true;
        }
"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r#"        case CountryAction::CARD_ACTION: {
            CardDef *Def = CObjectDef::Instance()->GetCardDef(action.cardId, this);
"#],
        after: r#"        case CountryAction::CARD_ACTION: {
            CardDef *Def = CObjectDef::Instance()->GetCardDef(action.cardId, this);
            if (Def != nullptr && Def->id == RESEARCH_CARD && Def->type == STRATEGY_TYPE_CARD) {
                if (this->CanBuyCard(Def)) this->UseCard(Def, -1, 0);
                return this->FinishAction();
            }
"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r#"        case CountryAction::MOVE_FRONT_ACTION:
        case CountryAction::CARD_ACTION:
            if (SimulationIsActive() || this->IsLocalPlayer())
"#],
        after: r#"        case CountryAction::MOVE_FRONT_ACTION:
        case CountryAction::CARD_ACTION:
            if (SimulationIsActive() || this->IsLocalPlayer()
                || (this->action.actionType == CountryAction::CARD_ACTION && this->action.cardId == RESEARCH_CARD))
"#,
    },
];

const TRANSPORT: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnBegin.cpp",
        before: &["            army_tmp->movement = std::min(1, army_tmp->movement);"],
        after: r#"            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, army_tmp->country != nullptr ? army_tmp->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
            if (army_tmp->active && army_tmp->movement > 0) {
                army_tmp->movement = transportMovement;
            }"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r#"        if (!targetArea->info.sea || pArmy->IsNavy()) {
            pArmy->movement -= moveCost;
            if (pArmy->movement < 0) pArmy->movement = 0;
        } else {
            pArmy->movement = 0;
        }"#],
        after: r#"        if (targetArea->info.sea && !this->info.sea && !pArmy->IsNavy()) {
            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, pArmy->country != nullptr ? pArmy->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
            pArmy->movement = std::min(pArmy->movement, transportMovement);
        }
        pArmy->movement = std::max(0, pArmy->movement - moveCost);"#,
    },
];

const COUNTER: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r###"    const char *attackClass = element->Attribute("attackclass");"###],
        after: r###"    const char *attackClass = element->Attribute("attackclass");
    const ARMY_ATTACK_CLASS defaultAttackClass = army->attackClass;"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r###"    army->counterMask = ParseArmyCounterMask(element->Attribute("counterclasses"), army->counterMask);"###],
        after: r###"    if (army->attackClass != defaultAttackClass) {
        switch (army->attackClass) {
            case ARMY_ATTACK_DIRECT: army->counterMask = ARMY_COUNTER_DIRECT; break;
            case ARMY_ATTACK_ARTILLERY: army->counterMask = ARMY_COUNTER_DIRECT | ARMY_COUNTER_ARTILLERY; break;
            case ARMY_ATTACK_ROCKET: army->counterMask = ARMY_COUNTER_ROCKET; break;
            case ARMY_ATTACK_AIR: army->counterMask = ARMY_COUNTER_AIR; break;
        }
    }
    army->counterMask = ParseArmyCounterMask(element->Attribute("counterclasses"), army->counterMask);"###,
    },
];
