use std::{collections::BTreeSet, fs, io::Cursor, path::Path};
use domain::{CommandError, GameplayRules, GAMEPLAY_RULES_FILE};
use sha2::{Digest, Sha256};

mod inactive_scenarios;
pub use inactive_scenarios::{inactive_gameplay_scenario_files, GameplayScenarioCatalog};

pub fn inspect_gameplay_rules(root: &Path) -> Result<GameplayRules, CommandError> {
    let path = root.join(GAMEPLAY_RULES_FILE);
    let bytes = match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(GameplayRules::default()),
        Err(e) => return Err(invalid(e.to_string())),
        Ok(m) if m.is_file() && !m.file_type().is_symlink() && m.len() <= 16 * 1024 * 1024 => fs::read(&path).map_err(|e| invalid(e.to_string()))?,
        Ok(_) => return Err(invalid("玩法规则文件类型或大小无效")),
    };
    decode_gameplay_rules(&bytes)
}

pub fn decode_gameplay_rules(bytes: &[u8]) -> Result<GameplayRules, CommandError> {
    if bytes.len() > 16 * 1024 * 1024 { return Err(invalid("玩法规则超过大小限制")); }
    let text = std::str::from_utf8(bytes).map_err(|e| invalid(e.to_string()))?;
    if text.to_ascii_lowercase().contains("<!doctype") || text.to_ascii_lowercase().contains("<!entity") { return Err(invalid("玩法规则不能包含实体声明")); }
    let rules: GameplayRules = quick_xml::de::from_str(text).map_err(|e| invalid(e.to_string()))?;
    rules.validate()?;
    Ok(rules)
}

pub fn encode_gameplay_rules(rules: &GameplayRules) -> Result<Vec<u8>, CommandError> {
    rules.validate()?;
    let bytes = quick_xml::se::to_string(rules).map_err(|e| invalid(e.to_string()))?.into_bytes();
    if decode_gameplay_rules(&bytes)? != *rules { return Err(invalid("玩法规则编码回读不一致")); }
    Ok(bytes)
}

pub fn gameplay_icon_names(rules: &GameplayRules) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = rules.resources.iter().map(|r| &r.icon).chain(rules.buildings.iter().map(|b| &b.icon)).chain(rules.buildings.iter().filter_map(|b| b.card_image.as_ref())).chain(rules.buildings.iter().flat_map(|b| b.levels.iter().filter_map(|level| level.icon.as_ref()))).filter(|s| !s.is_empty()).cloned().collect();
    if rules.buildings.iter().any(|b| b.icon.is_empty() && rules.resources.iter().find(|r| r.id == b.resource).is_some_and(|r| r.icon.is_empty())) {
        names.insert(default_building_icon_name());
    }
    names
}

const DEFAULT_BUILDING_ICON: &[u8] = include_bytes!("../../../../src/assets/resource-building-default.png");
fn default_building_icon_name() -> String { format!("resource-icon-{:x}.png", Sha256::digest(DEFAULT_BUILDING_ICON)) }

pub fn read_gameplay_icon(root: &Path, name: &str) -> Result<Vec<u8>, CommandError> {
    if !name.starts_with("resource-icon-") || !name.ends_with(".png") || name.contains(['/', '\\', ':']) { return Err(invalid("资源图标路径无效")); }
    let path = root.join(name);
    if !path.try_exists().map_err(|e| invalid(format!("图标 {name} 无法访问：{e}")))? && name == default_building_icon_name() {
        return Ok(DEFAULT_BUILDING_ICON.to_vec());
    }
    let metadata = fs::symlink_metadata(&path).map_err(|e| invalid(format!("图标 {name} 缺失：{e}")))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 2 * 1024 * 1024 { return Err(invalid("资源图标类型或大小无效")); }
    let bytes = fs::read(path).map_err(|e| invalid(e.to_string()))?;
    if format!("resource-icon-{:x}.png", Sha256::digest(&bytes)) != name { return Err(invalid("资源图标内容摘要不一致")); }
    let mut reader = image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default(); limits.max_image_width = Some(256); limits.max_image_height = Some(256); limits.max_alloc = Some(4 * 1024 * 1024); reader.limits(limits);
    let decoded = reader.decode().map_err(|e| invalid(format!("资源图标损坏：{e}")))?;
    if decoded.width() > 256 || decoded.height() > 256 { return Err(invalid("资源图标尺寸超出 256 像素")); }
    Ok(bytes)
}

pub fn prepare_gameplay_icon(path: &Path) -> Result<(String, Vec<u8>), CommandError> {
    let metadata = fs::symlink_metadata(path).map_err(|e| invalid(e.to_string()))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 16 * 1024 * 1024 { return Err(invalid("上传图标必须是 16 MiB 以内的普通图片")); }
    let mut reader = image::ImageReader::open(path).map_err(|e| invalid(e.to_string()))?.with_guessed_format().map_err(|e| invalid(e.to_string()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096); limits.max_image_height = Some(4096); limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| invalid(format!("无法解码图标：{e}")))?.thumbnail(128, 128);
    let mut output = Cursor::new(Vec::new());
    image.write_to(&mut output, image::ImageFormat::Png).map_err(|e| invalid(e.to_string()))?;
    let bytes = output.into_inner();
    let name = format!("resource-icon-{:x}.png", Sha256::digest(&bytes));
    Ok((name, bytes))
}

fn invalid(message: impl Into<String>) -> CommandError { CommandError::new("INVALID_GAMEPLAY_RULES", message, false) }

pub fn validate_gameplay_scenario_references(
    rules: &GameplayRules, configured: &domain::ScenarioGameplayRules, scenario: &domain::CanonicalScenario,
    enabled: Option<&domain::ScenarioAreaEnableState>, area_count: u32,
) -> Result<(), CommandError> {
    validate_gameplay_scenario_links(configured, scenario, enabled, area_count)?;
    rules.validate()
}


pub fn validate_gameplay_scenario_links(
    configured: &domain::ScenarioGameplayRules, scenario: &domain::CanonicalScenario,
    enabled: Option<&domain::ScenarioAreaEnableState>, area_count: u32,
) -> Result<(), CommandError> {
    if configured.map_id != scenario.map_id { return Err(invalid(format!("{} 的规则地图编号与剧本不一致", configured.file))); }
    for stock in &configured.stocks { if !scenario.countries.iter().any(|c| c.id == stock.country) { return Err(invalid(format!("{} 初始资源引用不存在的国家 {}", configured.file, stock.country))); } }
    let valid_area = |id: u32| id < area_count && enabled.is_none_or(|state| state.is_enabled(id) == Some(true));
    if configured.yields.iter().any(|a| !valid_area(a.area_id)) || configured.buildings.iter().any(|b| !valid_area(b.area_id)) { return Err(invalid(format!("{} 的资源收益或建筑引用不存在／关闭的地块", configured.file))); }
    if scenario.mode == domain::CanonicalScenarioMode::Conquest && configured.great_victory.is_some() { return Err(invalid("征服不使用重大胜利评级，请移除重大胜利配置")); }
    for group in [&configured.victory, &configured.great_victory].into_iter().flatten() {
        for condition in &group.conditions {
            if condition.scope == domain::ObjectiveAreaScope::Specified && condition.area_ids.iter().any(|id| !valid_area(*id)) { return Err(invalid(format!("{} 的胜利目标引用不存在／关闭的地块", configured.file))); }
            if condition.kind == domain::ObjectiveKind::DefeatArmy {
                for id in condition.target_army_ids() {
                    if !scenario.areas.values().any(|area| valid_area(area.id) && area.armies.iter().any(|a| a.instance_id == id)) { return Err(invalid(format!("{} 的胜利目标部队 {} 已不存在或所在区域未开放，请重新选择", configured.file, id))); }
                }
            }
            if condition.kind == domain::ObjectiveKind::Resources && condition.resources.iter().any(|a| a.resource == "tech" && a.amount > 5) { return Err(invalid("科技胜利门槛不能超过游戏最高科技等级 5")); }
        }
    }
    Ok(())
}

pub fn gameplay_map_area_count(root: &Path, map_id: u32) -> Result<u32, CommandError> {
    use std::io::Read;
    let path = root.join(format!("area{map_id}.bin"));
    let metadata = fs::symlink_metadata(&path).map_err(|e| invalid(format!("地图 {map_id} 不可读取：{e}")))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() { return Err(invalid("地图地块文件类型无效")); }
    let mut bytes = [0u8; 4]; fs::File::open(path).and_then(|mut f| f.read_exact(&mut bytes)).map_err(|e| invalid(e.to_string()))?;
    let count = i32::from_le_bytes(bytes);
    if !(1..=32767).contains(&count) { return Err(invalid("地图地块数量无效")); }
    Ok(count as u32)
}

pub fn gameplay_map_terrain(root: &Path, map_id: u32) -> Result<Vec<bool>, CommandError> {
    let evidence = crate::read_scenario_map_area_evidence(root, map_id)?;
    evidence.state_file.bytes[4..].chunks_exact(44).map(|area| {
        match i32::from_le_bytes(area[40..44].try_into().expect("固定地块记录")) {
            0 => Ok(false), 1 => Ok(true), _ => Err(invalid("地图地形值无效")),
        }
    }).collect()
}

pub fn validate_gameplay_terrain(rules: &GameplayRules, configured: &domain::ScenarioGameplayRules, scenario: &domain::CanonicalScenario, enabled: Option<&domain::ScenarioAreaEnableState>, sea: &[bool]) -> Result<(), CommandError> {
    use domain::{ObjectiveTerrain as T, ObjectiveKind as K, ObjectiveAreaScope as S};
    let matches = |id: u32, terrain: T| sea.get(id as usize).is_some_and(|is_sea| terrain == T::Any || *is_sea == (terrain == T::Sea));
    for state in &configured.buildings {
        let building = rules.buildings.iter().find(|b| b.id == state.building).ok_or_else(|| invalid("建筑定义不存在"))?;
        if !matches(state.area_id, building.terrain) { return Err(invalid(format!("{} 地块 {} 的建筑 {} 与当前海陆属性冲突，请调整建筑或地形；原配置仍保留", configured.file, state.area_id, building.name))); }
    }
    let players: Vec<_> = scenario.countries.iter().filter(|c| c.ai == "0").collect();
    let player = (players.len() == 1).then(|| players[0]);
    for group in [&configured.victory, &configured.great_victory].into_iter().flatten() {
        for c in group.conditions.iter().filter(|c| matches!(c.kind, K::OccupyAreas | K::HoldAreas)) {
            let targets: Vec<_> = if c.scope == S::Specified { c.area_ids.clone() } else {
                (0..sea.len() as u32).filter(|id| matches(*id, c.terrain) && enabled.is_none_or(|e| e.is_enabled(*id) == Some(true)) &&
                    (c.scope != S::Initial || player.is_none_or(|p| scenario.areas.get(id).is_some_and(|a| a.country_id == p.id)))).collect()
            };
            if targets.is_empty() || targets.iter().any(|id| !matches(*id, c.terrain)) { return Err(invalid(format!("{} 的目标 {} 在当前海陆范围内为空或包含不匹配地块", configured.file, c.id))); }
            if c.kind == K::HoldAreas { if let Some(player) = player {
                for id in targets { let owner = scenario.areas.get(&id).and_then(|a| scenario.countries.iter().find(|v| v.id == a.country_id));
                    if !owner.is_some_and(|o| o.id == player.id
                        || (o.alliance == player.alliance && !["", "-1"].contains(&o.alliance.as_str()))
                        || scenario.diplomacy.as_ref().is_some_and(|d| d.enabled && d.relations.iter().any(|r| r.state == domain::CanonicalDiplomacyRelationState::Alliance && ((r.from == o.alliance && r.to == player.alliance) || (r.to == o.alliance && r.from == player.alliance))))) {
                        return Err(invalid(format!("{} 守点目标 {} 开局不属于玩家阵营", configured.file, id)));
                    }
                }
            }}
        }
    }
    Ok(())
}

pub fn validate_gameplay_asset_references(root: &Path, rules: &GameplayRules, project_root: &Path) -> Result<(), CommandError> {
    rules.validate()?;
    let inactive = inactive_gameplay_scenario_files(root, rules, GameplayScenarioCatalog::new(project_root))?;
    validate_gameplay_icon_budget(root, rules)?;
    let portrait_names: BTreeSet<_> = rules.scenarios.iter().filter(|s| !inactive.contains(&s.file)).filter_map(|s| s.llm.as_ref())
        .flat_map(|llm| &llm.countries).map(|country| country.portrait.as_str()).filter(|name| !name.is_empty()).collect();
    crate::general_portraits::validate_general_portrait_references(root, &portrait_names)?;
    let mut counts = std::collections::BTreeMap::new();
    let mut terrains = std::collections::BTreeMap::new();
    for id in rules.maps.iter().map(|m| m.map_id).chain(rules.scenarios.iter().filter(|s| !inactive.contains(&s.file)).map(|s| s.map_id)) { if !counts.contains_key(&id) { counts.insert(id, gameplay_map_area_count(root, id)?); } }
    for map in &rules.maps { if map.areas.iter().any(|a| a.area_id >= counts[&map.map_id]) { return Err(invalid(format!("地图 {} 的资源收益引用未知地块", map.map_id))); } }
    for configured in rules.scenarios.iter().filter(|s| !inactive.contains(&s.file)) {
        let source = crate::inspect_scenario_xml(&root.join(&configured.file))?;
        validate_gameplay_scenario_links(configured, &source.scenario, source.area_enable_state.as_ref(), counts[&configured.map_id])?;
        let terrain = match terrains.entry(configured.map_id) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => entry.insert(gameplay_map_terrain(root, configured.map_id)?),
        };
        validate_gameplay_terrain(rules, configured, &source.scenario, source.area_enable_state.as_ref(), terrain)?;
    }
    Ok(())
}

pub fn validate_gameplay_icon_budget(root: &Path, rules: &GameplayRules) -> Result<(), CommandError> {
    let mut total = 0usize;
    for name in gameplay_icon_names(rules) {
        total += read_gameplay_icon(root, &name)?.len();
        if total > 8 * 1024 * 1024 {
            return Err(invalid("资源与建筑图标合计超过游戏存档的 8 MiB 上限，请压缩图片或移除未使用图标；原设置与图片已保留"));
        }
    }
    Ok(())
}
