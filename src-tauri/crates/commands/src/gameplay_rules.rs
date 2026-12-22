use super::*;
use domain::{GameplayRules, ManagedProjectResourceDescriptor, GAMEPLAY_RULES_FILE};
use crate::managed_resources::*;
#[path = "gameplay_army_targets.rs"]
mod army_targets;
mod deployment;
pub(super) use army_targets::{batch_army_target_mapping, remap_army_targets};

pub(super) const GAMEPLAY_RULES_IMPORT_ID: &str = "project-gameplay-rules";
#[derive(Debug, Clone)]
pub(super) struct ImportedGameplayRules {
    pub source_assets_root: PathBuf,
    pub working_copy_path: PathBuf,
    pub saved_working_copy_path: PathBuf,
    pub project: GameplayRules,
}

#[derive(Debug, Clone)]
pub(super) struct RelatedGameplayEdit {
    pub before: ImportedGameplayRules,
    pub after: ImportedGameplayRules,
}

pub(super) fn stage_related_gameplay(transaction: &storage::WorkingCopyBatchTransaction, change: Option<&RelatedGameplayEdit>) -> Result<(), CommandError> {
    if let Some(change) = change {
        change.before.verify()?;
        let path = transaction.staging_member("gameplay-rules")?;
        storage::write_atomic(&path.join(GAMEPLAY_RULES_FILE), &adapters::encode_gameplay_rules(&change.after.project)?)?;
        if adapters::inspect_gameplay_rules(&path)? != change.after.project { return Err(CommandError::internal("关联玩法规则回读不一致")); }
    }
    Ok(())
}

pub(super) fn validate_gameplay_card_catalog(project: &GameplayRules, catalog: &domain::CanonicalCardDefinitionCatalog) -> Result<(), CommandError> {
    let invalid = |message| CommandError::new("INVALID_GAMEPLAY_RULES", message, false);
    for building in &project.buildings {
        if catalog.groups.iter().any(|g| g.definitions.iter().any(|c| c.id.parse::<u8>().ok() == Some(building.card_id))) { return Err(invalid(format!("建筑卡编号 {} 已被普通卡牌占用", building.card_id))); }
    }
    for fee in &project.card_costs {
        if !catalog.groups.iter().filter(|g| g.country_id == fee.country || g.country_id == "others").any(|g| g.definitions.iter().any(|c| c.id.parse::<u8>().ok() == Some(fee.card_id))) {
            return Err(invalid(format!("{} 的资源费用引用不存在的卡牌 {}，请先清除费用或恢复卡牌", fee.country, fee.card_id)));
        }
    }
    Ok(())
}

pub(super) fn provider_registration() -> ManagedResourceProviderRegistration {
    ManagedResourceProviderRegistration { resource_id: GAMEPLAY_RULES_IMPORT_ID, source_root: ManagedResourceSourceRoot::Assets, prepare, restore }
}

pub(super) fn prepare(root: &Path, assets: &Path, operation: &str) -> Result<ManagedResourcePreparation, CommandError> {
    let project = adapters::inspect_gameplay_rules(assets)?;
    let transaction = storage::prepare_working_copy(&root.join("project-resources").join(GAMEPLAY_RULES_IMPORT_ID), operation)?;
    if assets.join(GAMEPLAY_RULES_FILE).exists() {
        storage::write_atomic(&transaction.staging_root().join(GAMEPLAY_RULES_FILE), &adapters::encode_gameplay_rules(&project)?)?;
        for icon in adapters::gameplay_icon_names(&project) {
            storage::write_atomic(&transaction.staging_root().join(&icon), &adapters::read_gameplay_icon(assets, &icon)?)?;
        }
    }
    let working_copy_path = transaction.commit()?;
    Ok(ManagedResourcePreparation { resource: Some(Box::new(ImportedGameplayRules { source_assets_root: assets.to_path_buf(), saved_working_copy_path: working_copy_path.clone(), working_copy_path, project })), capabilities: vec![CapabilityEntry { capability: "gameplay-rules-v1".into(), status: CapabilityStatus::Supported, message: "自定义资源、建筑和组合胜利条件".into() }], warnings: vec![] })
}

fn restore(r: ManagedResourceRestoreRequest) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    let project = adapters::inspect_gameplay_rules(&r.working_copy_path)?;
    if r.saved_working_copy_path != r.working_copy_path {
        adapters::inspect_gameplay_rules(&r.saved_working_copy_path)?;
    }
    let resource = ImportedGameplayRules { source_assets_root: r.source_path, working_copy_path: r.working_copy_path, saved_working_copy_path: r.saved_working_copy_path, project };
    resource.state_files()?;
    Ok(Box::new(resource))
}

impl ImportedGameplayRules {
    fn project_root(&self) -> Result<&Path, CommandError> {
        self.source_assets_root.ancestors().nth(4)
            .ok_or_else(|| CommandError::internal("玩法资源缺少原工程路径，不能确定运行时剧本编号"))
    }

    pub fn verify(&self) -> Result<GameplayRules, CommandError> {
        let value = adapters::inspect_gameplay_rules(&self.working_copy_path)?;
        if value != self.project { return Err(CommandError::new("WORKING_COPY_VERIFICATION_FAILED", "玩法规则工作副本发生外部变化", false)); }
        Ok(value)
    }
}

impl ManagedProjectResource for ImportedGameplayRules {
    fn descriptor(&self) -> ManagedProjectResourceDescriptor {
        let mut files = Vec::new();
        if self.working_copy_path.join(GAMEPLAY_RULES_FILE).exists() {
            files.push(GAMEPLAY_RULES_FILE.into()); files.extend(adapters::gameplay_icon_names(&self.project));
        }
        ManagedProjectResourceDescriptor { resource_id: GAMEPLAY_RULES_IMPORT_ID.into(), import_id: GAMEPLAY_RULES_IMPORT_ID.into(), kind: "gameplay-rules".into(), format: "gameplay-rules-v1".into(), file_names: files, exportable: true, export_blocked_reason: None, export_blocked_reason_key: None }
    }
    fn session_state(&self) -> ManagedResourceSessionState { ManagedResourceSessionState { descriptor: self.descriptor(), source_path: self.source_assets_root.clone(), working_copy_path: self.working_copy_path.clone(), saved_working_copy_path: self.saved_working_copy_path.clone() } }
    fn is_dirty(&self) -> bool { self.working_copy_path != self.saved_working_copy_path }
    fn checkpoint(&mut self) { self.saved_working_copy_path = self.working_copy_path.clone(); }
    fn validate(&self) -> Result<ValidationIssue, CommandError> { self.verify()?; self.state_files()?; Ok(ValidationIssue::info("GAMEPLAY_RULES_VALID", "资源与胜利规则已通过校验")) }
    fn deployment_blocker(&self) -> Option<String> {
        if self.project == GameplayRules::default() { return None; }
        let cpp = self.source_assets_root.parent()?.join("cpp/code/GameplayRules.h");
        let dormant = self.project.scenarios.iter().any(|scenario|
            scenario.stocks.iter().any(|stock| stock.values.iter().any(|v| !scenario.enabled_resources.contains(&v.resource)))
            || scenario.buildings.iter().any(|state| self.project.buildings.iter().any(|b|
                b.id == state.building && !scenario.enabled_resources.contains(&b.resource))));
        match fs::read_to_string(cpp) {
            Ok(source) if self.project.scenarios.iter().any(|scenario| scenario.spectator.is_some())
                && !source.contains("#define WC2_GAMEPLAY_SPECTATOR_VERSION 1") =>
                Some("目标游戏尚不支持看海模式，请先通过模板逻辑升级；当前剧本设置已保留".into()),
            Ok(source) if self.project.scenarios.iter().filter_map(|s| s.llm.as_ref()).any(|llm| llm.narrative_chars.is_some())
                && !source.contains("#define WC2_GAMEPLAY_LLM_NARRATIVE_VERSION 1") =>
                Some("目标游戏尚不支持设置回合详情字数，请先通过模板逻辑升级；当前设置已保留".into()),
            Ok(source) if self.project.scenarios.iter().filter_map(|s| s.llm.as_ref()).any(|llm| llm.allies_enabled.is_some())
                && !source.contains("#define WC2_GAMEPLAY_LLM_ALLIES_VERSION 1") =>
                Some("目标游戏尚不支持盟友单独选择大模型或本地 AI，请先通过模板逻辑升级；当前设置已保留".into()),
            Ok(source) if self.project.scenarios.iter().filter_map(|s| s.llm.as_ref()).any(|llm|
                llm.countries.iter().any(|c| !c.portrait.is_empty() || !c.commander_name.is_empty()))
                && !source.contains("#define WC2_GAMEPLAY_LLM_IDENTITY_VERSION 1") =>
                Some("目标游戏尚不支持剧本指挥官头像与姓名，请先通过模板逻辑升级；当前设置已保留".into()),
            Ok(source) if self.project.scenarios.iter().any(|scenario| scenario.llm.is_some())
                && !source.contains("#define WC2_GAMEPLAY_LLM_COMMANDER_VERSION 1") =>
                Some("目标游戏尚不支持大模型指挥规则，请通过模板逻辑升级后部署；剧本背景与人物设置已保留".into()),
            Ok(source) if self.project.resource_displays.iter().any(|display| display.row_height.is_some() || display.number_align.is_some())
                && !source.contains("#define WC2_GAMEPLAY_RESOURCE_COLUMNS_VERSION 1") =>
                Some("目标游戏尚不支持资源数字列对齐和固定行高，请同步新版游戏工程逻辑后部署；已有资源与布局设置已保留".into()),
            Ok(source) if !self.project.resource_displays.is_empty()
                && !source.contains("#define WC2_GAMEPLAY_RESOURCE_DISPLAY_VERSION 1") =>
                Some("目标游戏尚不支持资源显示布局，请同步新版游戏工程逻辑后部署".into()),
            Ok(source) if self.project.construction_rules.iter().any(|rule| rule.levels.len() > if rule.id == "city" { 4 } else { 3 })
                && !source.contains("#define WC2_GAMEPLAY_EXTENDED_CONSTRUCTION_VERSION 1") =>
                Some("目标游戏尚不支持扩展建筑等级，请同步新版游戏工程逻辑后部署；已有等级配置已保留".into()),
            Ok(source) if (!self.project.construction_rules.is_empty() || self.project.buildings.iter().any(|b| b.levels.iter().any(|level| level.icon.is_some())))
                && !source.contains("#define WC2_GAMEPLAY_BUILDING_LEVELS_VERSION 1") =>
                Some("目标游戏尚不支持逐级建筑图标和城市／工业收益费用，请同步新版游戏工程逻辑后部署".into()),
            Ok(source) if self.project.scenarios.iter().flat_map(|s| [&s.victory, &s.great_victory]).flatten().flat_map(|g| &g.conditions).any(|c| !c.army_ids.is_empty())
                && !source.contains("#define WC2_GAMEPLAY_MULTI_ARMY_VICTORY_VERSION 1") =>
                Some("目标游戏尚不支持多个指定部队的胜利条件，请同步新版游戏工程逻辑后部署".into()),
            Ok(source) if self.project.scenarios.iter().flat_map(|s| [&s.victory, &s.great_victory]).flatten().any(|g| g.display_text.is_some() || g.turn_mode.is_some())
                && !source.contains("#define WC2_GAMEPLAY_VICTORY_PRESENTATION_VERSION 1") =>
                Some("目标游戏尚不支持自定义胜利文案和坚持回合判定，请同步新版游戏工程逻辑后部署".into()),
            Ok(source) if self.project.buildings.iter().any(|b| b.intro.is_some() || b.round.is_some() || b.tech.is_some() || b.max_times.is_some() || b.card_image.is_some())
                && !source.contains("#define WC2_GAMEPLAY_BUILDING_CARDS_VERSION 1") =>
                Some("目标游戏尚不支持建筑卡属性和独立卡面，请同步新版游戏工程逻辑后部署".into()),
            Ok(source) if dormant && !source.contains("#define WC2_GAMEPLAY_DORMANT_RESOURCES_VERSION 1") =>
                Some("目标游戏尚不支持保留禁用资源的库存和建筑，请同步新版游戏工程逻辑后部署".into()),
            Ok(source) if source.contains("#define WC2_GAMEPLAY_RULES_VERSION 1") => None,
            _ => Some("目标游戏未具备自定义资源及组合胜利条件运行能力".into()),
        }
    }
    fn deployment_removals(&self) -> Result<Vec<String>, CommandError> {
        let previous = adapters::inspect_gameplay_rules(&self.source_assets_root)?;
        let current = adapters::gameplay_icon_names(&self.project);
        Ok(adapters::gameplay_icon_names(&previous).difference(&current).cloned().collect())
    }
    fn state_files(&self) -> Result<Vec<ManagedResourceStateFile>, CommandError> {
        self.verify()?;
        if !self.working_copy_path.join(GAMEPLAY_RULES_FILE).exists() { return Ok(vec![]); }
        let mut files = vec![ManagedResourceStateFile { relative_path: GAMEPLAY_RULES_FILE.into(), bytes: adapters::encode_gameplay_rules(&self.project)? }];
        for name in adapters::gameplay_icon_names(&self.project) { files.push(ManagedResourceStateFile { bytes: adapters::read_gameplay_icon(&self.working_copy_path, &name)?, relative_path: name }); }
        if files.iter().skip(1).map(|file| file.bytes.len()).sum::<usize>() > 8 * 1024 * 1024 {
            return Err(CommandError::new("INVALID_GAMEPLAY_RULES", "资源与建筑图标合计超过游戏存档的 8 MiB 上限，请压缩图片后导出或部署；原素材已保留", false));
        }
        Ok(files)
    }
    fn image_preview_png(&self, selector: &serde_json::Value) -> Result<Vec<u8>, CommandError> {
        let name = selector.get("icon").and_then(serde_json::Value::as_str).ok_or_else(|| CommandError::internal("图标选择无效"))?;
        if !adapters::gameplay_icon_names(&self.project).contains(name) { return Err(CommandError::new("INVALID_GAMEPLAY_RULES", "图标不属于当前资源", false)); }
        adapters::read_gameplay_icon(&self.working_copy_path, name)
    }
    fn verify_staged(&self, root: &Path) -> Result<(), CommandError> {
        if adapters::inspect_gameplay_rules(root)? != self.project { return Err(CommandError::new("DEPLOYMENT_VERIFICATION_FAILED", "玩法规则暂存内容不一致", false)); }
        for icon in adapters::gameplay_icon_names(&self.project) { if adapters::read_gameplay_icon(root, &icon)? != adapters::read_gameplay_icon(&self.working_copy_path, &icon)? { return Err(CommandError::internal("图标暂存内容不一致")); } }
        adapters::validate_gameplay_asset_references(root, &self.project, self.project_root()?)?;
        Ok(())
    }
    fn verify_staged_file_batch(&self, root: &Path, applied_files: &[String], removed_files: &[String]) -> Result<(), CommandError> {
        deployment::verify_file_batch(self, root, applied_files, removed_files)
    }
    fn export(&self, target: &Path, transaction_root: &Path, operation_id: &str) -> Result<ManagedResourceExportReceipt, CommandError> {
        export_managed_directory(ManagedDirectoryExportRequest { resource_label: "玩法规则", backup_issue_code: "GAMEPLAY_RULES_BACKUP_RETAINED", target, transaction_root, operation_id, protected_roots: &[&self.working_copy_path, &self.source_assets_root], state_files: self.state_files()? }, |root| {
            if adapters::inspect_gameplay_rules(root)? != self.project { return Err(CommandError::internal("玩法导出回读不一致")); }
            for name in adapters::gameplay_icon_names(&self.project) { if adapters::read_gameplay_icon(root, &name)? != adapters::read_gameplay_icon(&self.working_copy_path, &name)? { return Err(CommandError::internal("玩法图标导出回读不一致")); } }
            Ok(())
        })
    }
    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

impl WorkspaceService {
    pub(super) fn prepare_building_selection(&self, import_id: &str, area_id: u32, selection: &domain::ScenarioResourceBuildingSelection) -> Result<Option<RelatedGameplayEdit>, CommandError> {
        let source = self.imported_scenarios.get(import_id).ok_or_else(|| CommandError::internal("剧本未载入"))?;
        let Some(before) = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID) else {
            if selection.building.is_empty() && selection.level == 0 { return Ok(None); }
            return Err(CommandError::new("INVALID_GAMEPLAY_RULES", "资源建筑规则未载入", false));
        };
        let mut project = before.verify()?;
        if selection.building.is_empty() != (selection.level == 0) { return Err(CommandError::new("INVALID_GAMEPLAY_RULES", "建筑选择或等级无效", false)); }
        let configured = project.scenarios.iter_mut().find(|s| s.file == source.scenario.file_name);
        if let Some(configured) = configured {
            if !selection.building.is_empty() && !project.buildings.iter().any(|b| b.id == selection.building
                && configured.enabled_resources.contains(&b.resource) && usize::from(selection.level) <= b.levels.len()) {
                return Err(CommandError::new("INVALID_GAMEPLAY_RULES", "建筑不存在、资源未启用或等级越界", false));
            }
            configured.buildings.retain(|b| b.area_id != area_id);
            if !selection.building.is_empty() { configured.buildings.push(domain::ResourceBuildingState { area_id, building: selection.building.clone(), level: selection.level }); }
        } else if !selection.building.is_empty() { return Err(CommandError::new("INVALID_GAMEPLAY_RULES", "当前剧本未启用资源建筑", false)); }
        self.validate_gameplay_references(&project)?;
        if project == before.project { return Ok(None); }
        let mut after = before.clone(); after.project = project;
        Ok(Some(RelatedGameplayEdit { before: before.clone(), after }))
    }

    pub(super) fn prepare_country_gameplay_change(&self, scenario: &CanonicalScenario, change: &domain::ScenarioCountryStructureChange) -> Result<Option<RelatedGameplayEdit>, CommandError> {
        use domain::ScenarioCountryStructureChange as C;
        let Some(before) = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID) else { return Ok(None); };
        let mut project = before.verify()?;
        let (from, to) = match change {
            C::Add { .. } => return Ok(None),
            C::Rename { country_id, country } => (country_id, Some(country.id.as_str())),
            C::Remove { country_id, .. } => (country_id, None),
            C::RemoveAndReassign { country_id, replacement_country_id } => (country_id, Some(replacement_country_id.as_str())),
        };
        if let Some(s) = project.scenarios.iter_mut().find(|s| s.file == scenario.file_name) {
            if let C::Remove { country_id, clear_owned_areas } = change {
                if let Some(llm) = &mut s.llm { llm.countries.retain(|role| role.country != *country_id); }
                if *clear_owned_areas {
                    let areas = scenario.areas.values().filter(|area| area.country_id == *country_id).collect::<Vec<_>>();
                    s.yields.retain(|value| !areas.iter().any(|area| area.id == value.area_id));
                    s.buildings.retain(|value| !areas.iter().any(|area| area.id == value.area_id));
                    let armies = areas.iter().flat_map(|area| &area.armies).map(|army| army.instance_id.as_str()).collect::<std::collections::BTreeSet<_>>();
                    for group in [&mut s.victory, &mut s.great_victory] {
                        if let Some(value) = group {
                            value.conditions.retain_mut(|condition| {
                                if condition.kind != domain::ObjectiveKind::DefeatArmy { return true; }
                                if condition.army_ids.is_empty() { return !armies.contains(condition.army.as_str()); }
                                condition.army_ids.retain(|id| !armies.contains(id.as_str()));
                                if armies.contains(condition.army.as_str()) {
                                    condition.army = condition.army_ids.first().cloned().unwrap_or_default();
                                }
                                !condition.army_ids.is_empty()
                            });
                            if value.conditions.is_empty() { *group = None; }
                        }
                    }
                }
            }
            if let (Some(llm), C::Rename { country_id, country }) = (&mut s.llm, change) {
                if let Some(role) = llm.countries.iter_mut().find(|c| c.country == *country_id) {
                    role.country = country.id.clone();
                }
            }
            if let Some(index) = s.stocks.iter().position(|c| c.country == *from) {
                let mut stock = s.stocks.remove(index);
                if let Some(to) = to {
                    if let Some(target) = s.stocks.iter_mut().find(|c| c.country == to) {
                        for value in stock.values {
                            if let Some(current) = target.values.iter_mut().find(|v| v.resource == value.resource) {
                                current.amount = current.amount.checked_add(value.amount).filter(|v| *v <= domain::MAX_RESOURCE_VALUE).ok_or_else(|| CommandError::new("INVALID_GAMEPLAY_RULES", "合并国家后的自定义资源超过上限，请先调整初始库存", false))?;
                            } else { target.values.push(value); }
                        }
                    } else { stock.country = to.into(); s.stocks.push(stock); }
                }
            }
        }
        if let C::Rename { country_id, country } = change {
            if let Some(old) = scenario.countries.iter().find(|c| c.id == *country_id) {
                let copied: Vec<_> = project.card_costs.iter().filter(|c| c.country == old.name && !project.card_costs.iter().any(|v| v.country == country.name && v.card_id == c.card_id)).cloned().collect();
                for mut cost in copied { cost.country = country.name.clone(); project.card_costs.push(cost); }
            }
        }
        if project == before.project { return Ok(None); }
        project.validate()?;
        let mut after = before.clone(); after.project = project;
        Ok(Some(RelatedGameplayEdit { before: before.clone(), after }))
    }
    pub(super) fn prepare_scenario_gameplay_change(&self, file: &str, replacement: Option<domain::ScenarioGameplayRules>) -> Result<Option<RelatedGameplayEdit>, CommandError> {
        let Some(before) = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID) else { return Ok(None); };
        let mut project = before.verify()?;
        project.scenarios.retain(|s| s.file != file);
        if let Some(value) = replacement { project.scenarios.push(value); }
        project.scenarios.sort_by(|a,b| a.file.cmp(&b.file));
        if project == before.project { return Ok(None); }
        project.validate()?;
        let mut after = before.clone(); after.project = project;
        Ok(Some(RelatedGameplayEdit { before: before.clone(), after }))
    }

    pub(super) fn commit_related_gameplay(&mut self, committed: &storage::WorkingCopyBatch, change: Option<RelatedGameplayEdit>) -> Result<Option<Box<RelatedGameplayEdit>>, CommandError> {
        let Some(mut change) = change else { return Ok(None); };
        change.after.working_copy_path = committed.member("gameplay-rules")?.to_path_buf();
        change.after.verify()?;
        let current = self.managed_resources.get_typed_mut::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).ok_or_else(|| CommandError::internal("玩法规则资源丢失"))?;
        if current.working_copy_path != change.before.working_copy_path || current.verify()? != change.before.project { return Err(CommandError::internal("关联玩法规则提交前发生变化")); }
        *current = change.after.clone();
        Ok(Some(Box::new(change)))
    }

    pub(super) fn verify_related_gameplay_restore(&self, related: Option<&RelatedGameplayEdit>, direction: EditDirection) -> Result<(), CommandError> {
        let Some(related) = related else { return Ok(()); };
        let (expected, target) = match direction { EditDirection::Undo => (&related.after, &related.before), EditDirection::Redo => (&related.before, &related.after) };
        let current = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).ok_or_else(|| CommandError::internal("玩法规则资源丢失"))?;
        if current.verify()? != expected.project { return Err(CommandError::new("HISTORY_CONFLICT", "玩法规则已有后续修改，请先撤销后续修改", false)); }
        target.state_files()?;
        Ok(())
    }

    pub(super) fn restore_related_gameplay(&mut self, related: Option<&RelatedGameplayEdit>, direction: EditDirection) {
        if let Some(related) = related {
            let target = match direction { EditDirection::Undo => &related.before, EditDirection::Redo => &related.after };
            if let Some(current) = self.managed_resources.get_typed_mut::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID) {
                current.project = target.project.clone(); current.working_copy_path = target.working_copy_path.clone();
            }
        }
    }
    pub(super) fn mutate_gameplay_rules(&mut self, operation_id: String, current: ProjectSummary, mut project: GameplayRules, icon: Option<domain::GameplayIconUpload>) -> Result<CommandResult<ChangeSet>, CommandError> {
        let root = self.working_copy_root.as_ref().ok_or_else(|| CommandError::internal("工作区未初始化"))?;
        let imported = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "玩法规则未载入", false))?;
        let before = imported.verify()?;
        let new_resources: Vec<_> = project.resources.iter().filter(|resource|
            !before.resources.iter().any(|old| old.id == resource.id)
                && !project.buildings.iter().any(|building| building.resource == resource.id)).cloned().collect();
        if !new_resources.is_empty() {
            let catalog = match self.managed_resources.get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID) {
                Some(cards) => inspect_card_definition_catalog(cards)?,
                None => adapters::inspect_card_definitions(&imported.source_assets_root)?,
            };
            let mut used: BTreeSet<u8> = catalog.groups.iter().flat_map(|group| &group.definitions)
                .filter_map(|card| card.id.parse().ok()).chain(project.buildings.iter().map(|building| building.card_id)).collect();
            for resource in new_resources {
                let card_id = (32u8..=127).find(|id| !used.contains(id)).ok_or_else(||
                    CommandError::new("INVALID_GAMEPLAY_RULES", "没有可用的资源建筑卡编号（32–127），请先清理未使用的卡牌", false))?;
                used.insert(card_id);
                let digest = format!("{:x}", Sha256::digest(resource.id.as_bytes()));
                let mut name = resource.name.clone();
                while name.len() > 122 { name.pop(); }
                name.push_str("设施");
                project.buildings.push(domain::ResourceBuildingDefinition {
                    id: format!("b-{}", &digest[..32]), name, resource: resource.id, card_id,
                    terrain: domain::ObjectiveTerrain::Land, icon: String::new(),
                    intro: None, round: None, tech: None, max_times: None, card_image: None,
                    levels: [(3, 10, 5), (6, 20, 10), (10, 30, 15), (15, 40, 20)].into_iter().map(|(income, money, industry)|
                        domain::ResourceBuildingLevel { income, money, industry, costs: Vec::new(), icon: None }).collect(),
                });
            }
        }
        let mut uploaded = None;
        if let Some(icon) = icon {
            let prepared = adapters::prepare_gameplay_icon(Path::new(&icon.source_path))?;
            let target = match icon.kind.as_str() {
                "resource" => project.resources.iter_mut().find(|r| r.id == icon.id).map(|r| &mut r.icon),
                "building" => project.buildings.iter_mut().find(|b| b.id == icon.id).map(|b| &mut b.icon),
                "buildingCard" => project.buildings.iter_mut().find(|b| b.id == icon.id).map(|b| b.card_image.get_or_insert_with(String::new)),
                "buildingLevel" => project.buildings.iter_mut().find(|b| b.id == icon.id)
                    .and_then(|b| icon.level.and_then(|level| level.checked_sub(1)).and_then(|level| b.levels.get_mut(usize::from(level))))
                    .map(|level| level.icon.get_or_insert_with(String::new)),
                _ => None,
            }.ok_or_else(|| CommandError::new("INVALID_GAMEPLAY_RULES", "上传图标的目标已失效", false))?;
            *target = prepared.0.clone(); uploaded = Some(prepared);
        }
        let bytes = adapters::encode_gameplay_rules(&project)?;
        self.validate_gameplay_references(&project)?;
        let before_path = imported.working_copy_path.clone();
        let transaction = storage::prepare_working_copy(&root.join("versions").join(GAMEPLAY_RULES_IMPORT_ID), &operation_id)?;
        storage::write_atomic(&transaction.staging_root().join(GAMEPLAY_RULES_FILE), &bytes)?;
        for name in adapters::gameplay_icon_names(&project) {
            let bytes = if let Some((_, bytes)) = uploaded.as_ref().filter(|(n, _)| n == &name) { bytes.clone() } else { adapters::read_gameplay_icon(&before_path, &name)? };
            storage::write_atomic(&transaction.staging_root().join(&name), &bytes)?;
        }
        if adapters::inspect_gameplay_rules(transaction.staging_root())? != project { return Err(CommandError::internal("玩法规则回读不一致")); }
        adapters::validate_gameplay_icon_budget(transaction.staging_root(), &project)?;
        let after_path = transaction.commit()?;
        let edit = SemanticEdit { edit_id: operation_id.clone(), import_id: GAMEPLAY_RULES_IMPORT_ID.into(), target: SemanticEditTarget::GameplayRules { before: Box::new(before), after: Box::new(project.clone()) }, before_working_copy_path: before_path, after_working_copy_path: after_path.clone() };
        let imported = self.managed_resources.get_typed_mut::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).ok_or_else(|| CommandError::internal("玩法规则资源丢失"))?;
        imported.project = project; imported.working_copy_path = after_path;
        let revision = increment_revision(current.revision)?;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, revision); self.summary = Some(next.clone());
        Ok(CommandResult { operation_id, revision, value: change_set_with_updates(&next, edit.affected_entities(), vec![], ChangeSetUpdates { gameplay_rules_updates: edit.gameplay_rules_update(true), ..Default::default() }), warnings: vec![] })
    }

    pub(super) fn validate_gameplay_references(&self, project: &GameplayRules) -> Result<(), CommandError> {
        self.validate_gameplay_card_references(project)?;
        let root = self.root.as_ref().ok_or_else(|| CommandError::internal("工程尚未打开"))?;
        let assets = root.join("app/src/main/assets");
        let mut inactive = adapters::inactive_gameplay_scenario_files(&assets, project, adapters::GameplayScenarioCatalog {
            project_root: root,
            conquest_list: self.managed_resources.get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID).map(|resource| &resource.project),
            battle_list: self.managed_resources.get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID).map(|resource| &resource.project),
        })?;
        let previous = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID);
        for configured in &project.scenarios {
            if self.imported_scenarios.values().any(|source| source.contract.file_name == configured.file
                && source.source_path.parent() == Some(assets.as_path())) {
                inactive.remove(&configured.file);
            } else if inactive.contains(&configured.file)
                && !previous.is_some_and(|rules| rules.project.scenarios.contains(configured)) {
                return Err(CommandError::new("INVALID_GAMEPLAY_RULES",
                    format!("剧本 {} 尚不存在，不能新增或修改其玩法规则；原配置已保留", configured.file), false));
            }
        }
        let mut counts = BTreeMap::new();
        for id in project.maps.iter().map(|m| m.map_id).chain(project.scenarios.iter().filter(|s| !inactive.contains(&s.file)).map(|s| s.map_id)) {
            if counts.contains_key(&id) { continue; }
            let current = self.imported_packages.values().filter(|p| p.source_path == assets || &p.source_path == root).find_map(|p| p.maps.get(&id));
            counts.insert(id, match current { Some(map) => map.area_count(), None => adapters::gameplay_map_area_count(&assets, id)? });
        }
        for map in &project.maps { if map.areas.iter().any(|a| a.area_id >= counts[&map.map_id]) { return Err(CommandError::new("INVALID_GAMEPLAY_RULES", format!("地图 {} 的收益地块不存在", map.map_id), false)); } }
        let mut terrains = BTreeMap::new();
        for configured in project.scenarios.iter().filter(|s| !inactive.contains(&s.file)) {
            let terrain = match terrains.entry(configured.map_id) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    let current = self.imported_packages.values()
                        .filter(|p| p.source_path == assets || &p.source_path == root)
                        .find_map(|p| p.maps.get(&configured.map_id));
                    entry.insert(match current {
                        Some(map) => (0..map.area_count()).map(|id| map.areas.get(&id)
                            .is_some_and(|a| a.terrain == domain::CanonicalTerrain::Sea)).collect(),
                        None => adapters::gameplay_map_terrain(&assets, configured.map_id)?,
                    })
                }
            };
            if let Some(source) = self.imported_scenarios.values().find(|s| s.contract.file_name == configured.file && s.source_path.parent() == Some(assets.as_path())) {
                adapters::validate_gameplay_scenario_links(configured, &source.scenario, source.area_enable_state.as_ref(), counts[&configured.map_id])?;
                adapters::validate_gameplay_terrain(project, configured, &source.scenario, source.area_enable_state.as_ref(), terrain)?;
            } else {
                let source = adapters::inspect_scenario_xml(&assets.join(&configured.file))?;
                adapters::validate_gameplay_scenario_links(configured, &source.scenario, source.area_enable_state.as_ref(), counts[&configured.map_id])?;
                adapters::validate_gameplay_terrain(project, configured, &source.scenario, source.area_enable_state.as_ref(), terrain)?;
            }
        }
        Ok(())
    }

    pub(super) fn validate_gameplay_card_references(&self, project: &GameplayRules) -> Result<(), CommandError> {
        project.validate()?;
        if let Some(cards) = self.managed_resources.get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID) {
            let catalog = inspect_card_definition_catalog(cards)?;
            validate_gameplay_card_catalog(project, &catalog)?;
        }
        Ok(())
    }
}
