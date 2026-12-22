use super::*;

impl WorkspaceService {
    pub(super) fn restore_presentation_edit_version(
        &mut self,
        edit: &SemanticEdit,
        direction: EditDirection,
    ) -> Result<(), CommandError> {
        match &edit.target {
            SemanticEditTarget::CampaignCardAtlases {
                before,
                after,
                before_metadata,
                after_metadata,
                related_string_tables,
            } => {
                let (
                    expected_current_path,
                    expected_current,
                    expected_current_metadata,
                    target_path,
                    expected_target,
                    expected_target_metadata,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after.as_ref(),
                        after_metadata,
                        &edit.before_working_copy_path,
                        before.as_ref(),
                        before_metadata,
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before.as_ref(),
                        before_metadata,
                        &edit.after_working_copy_path,
                        after.as_ref(),
                        after_metadata,
                    ),
                };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的四大战役卡片工作副本已失效"))?;
                let actual_current = verify_imported_campaign_card_atlases(imported)
                    .map_err(|_| history_conflict("当前四大战役卡片工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前四大战役卡片工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_campaign_card_atlases(target_path)
                    .map_err(|_| history_conflict("四大战役卡片历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("四大战役卡片历史版本与语义反向差异不一致"));
                }
                let current_string_project = self
                    .managed_resources
                    .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                    .map(|resource| resource.inspection.project.clone());
                if metadata_state_from_project(
                    &actual_current.project,
                    current_string_project.as_ref(),
                ) != *expected_current_metadata
                {
                    return Err(history_conflict("当前战役卡文字元数据与语义历史记录不一致"));
                }
                let restored_string_tables = related_string_tables
                    .as_ref()
                    .map(|related| {
                        let (
                            expected_string_current_path,
                            expected_string_current,
                            string_target_path,
                            expected_string_target,
                        ) = match direction {
                            EditDirection::Undo => (
                                &related.after_working_copy_path,
                                related.after.as_ref(),
                                &related.before_working_copy_path,
                                related.before.as_ref(),
                            ),
                            EditDirection::Redo => (
                                &related.before_working_copy_path,
                                related.before.as_ref(),
                                &related.after_working_copy_path,
                                related.after.as_ref(),
                            ),
                        };
                        let imported = self
                            .managed_resources
                            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                            .ok_or_else(|| {
                                history_conflict("历史记录对应的战役卡字符串表工作副本已失效")
                            })?;
                        let actual_current =
                            verify_imported_string_tables(imported).map_err(|_| {
                                history_conflict("当前战役卡字符串表工作副本无法通过资源复检")
                            })?;
                        if &imported.working_copy_path != expected_string_current_path
                            || &actual_current != expected_string_current
                        {
                            return Err(history_conflict("当前战役卡字符串表与语义历史记录不一致"));
                        }
                        let actual_target = adapters::inspect_string_tables(string_target_path)
                            .map_err(|_| {
                                history_conflict("战役卡字符串表历史版本无法通过资源复检")
                            })?;
                        if &actual_target != expected_string_target {
                            return Err(history_conflict(
                                "战役卡字符串表历史版本与语义反向差异不一致",
                            ));
                        }
                        Ok((string_target_path.clone(), actual_target))
                    })
                    .transpose()?;
                let target_string_project = restored_string_tables
                    .as_ref()
                    .map(|(_, inspection)| &inspection.project)
                    .or(current_string_project.as_ref());
                if metadata_state_from_project(&actual_target.project, target_string_project)
                    != *expected_target_metadata
                {
                    return Err(history_conflict(
                        "战役卡历史目标的文字元数据与语义反向差异不一致",
                    ));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时四大战役卡片工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                if let Some((string_target_path, actual_target)) = restored_string_tables {
                    let imported = self
                        .managed_resources
                        .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                        .ok_or_else(|| {
                            history_conflict("历史恢复时战役卡字符串表工作副本意外丢失")
                        })?;
                    imported.working_copy_path = string_target_path;
                    imported.inspection = actual_target;
                }
                Ok(())
            }
            SemanticEditTarget::BattleEntryAtlases { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
                    .ok_or_else(|| {
                        history_conflict("历史记录对应的战役入口 Atlas 工作副本已失效")
                    })?;
                let actual_current = verify_imported_battle_entry_atlases(imported)
                    .map_err(|_| history_conflict("当前战役入口 Atlas 工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前战役入口 Atlas 工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_battle_entry_atlases(target_path)
                    .map_err(|_| history_conflict("战役入口 Atlas 历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict(
                        "战役入口 Atlas 历史版本与语义反向差异不一致",
                    ));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时战役入口 Atlas 工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::BattlePresentation { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的战役呈现工作副本已失效"))?;
                let actual_current = verify_imported_battle_presentation(imported)
                    .map_err(|_| history_conflict("当前战役呈现工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前战役呈现工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_battle_presentation(target_path)
                    .map_err(|_| history_conflict("战役呈现历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("战役呈现历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时战役呈现工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.project = actual_target;
                Ok(())
            }
            SemanticEditTarget::ConquestList { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的征服列表工作副本已失效"))?;
                let actual_current = verify_imported_conquest_list(imported)
                    .map_err(|_| history_conflict("当前征服列表工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前征服列表工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_conquest_list(target_path)
                    .map_err(|_| history_conflict("征服列表历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("征服列表历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时征服列表工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.project = actual_target;
                Ok(())
            }
            SemanticEditTarget::SoundEffects { before, after } => self.restore_sound_effect_edit(edit, direction, before, after),
            SemanticEditTarget::BattleMusic { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的战斗音乐工作副本已失效"))?;
                let actual_current = verify_imported_battle_music(imported)
                    .map_err(|_| history_conflict("当前战斗音乐工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前战斗音乐工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_battle_music(target_path)
                    .map_err(|_| history_conflict("战斗音乐历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("战斗音乐历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时战斗音乐工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::MapDisplay { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedMapDisplay>(MAP_DISPLAY_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的地图显示配置工作副本已失效"))?;
                let actual_current = verify_imported_map_display(imported)
                    .map_err(|_| history_conflict("当前地图显示配置工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前地图显示配置工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_map_display(target_path)
                    .map_err(|_| history_conflict("地图显示配置历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict(
                        "地图显示配置历史版本与语义反向差异不一致",
                    ));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedMapDisplay>(MAP_DISPLAY_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时地图显示配置工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.project = actual_target;
                Ok(())
            }
            SemanticEditTarget::GameplayRules { before, after } => {
                let (current_path, current, target_path, target) = match direction {
                    EditDirection::Undo => (&edit.after_working_copy_path, after.as_ref(), &edit.before_working_copy_path, before.as_ref()),
                    EditDirection::Redo => (&edit.before_working_copy_path, before.as_ref(), &edit.after_working_copy_path, after.as_ref()),
                };
                let imported = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).ok_or_else(|| history_conflict("玩法规则工作副本已失效"))?;
                if &imported.working_copy_path != current_path || imported.verify()? != *current || adapters::inspect_gameplay_rules(target_path)? != *target { return Err(history_conflict("玩法规则历史内容不一致")); }
                for icon in adapters::gameplay_icon_names(target) { adapters::read_gameplay_icon(target_path, &icon)?; }
                let imported = self.managed_resources.get_typed_mut::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).ok_or_else(|| history_conflict("玩法规则资源丢失"))?;
                imported.working_copy_path = target_path.clone(); imported.project = target.clone();
                Ok(())
            }
            SemanticEditTarget::CountryProfiles { before, after, related_visuals, related_scenarios, .. } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的国家通用档案工作副本已失效"))?;
                let actual_current = verify_imported_country_profiles(imported)
                    .map_err(|_| history_conflict("当前国家通用档案工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前国家通用档案工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_country_profiles(target_path)
                    .map_err(|_| history_conflict("国家通用档案历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict(
                        "国家通用档案历史版本与语义反向差异不一致",
                    ));
                }
                let visual_restore = related_visuals.as_deref()
                    .map(|related| self.prepare_country_visual_history_restore(related, direction))
                    .transpose()?;
                let scenario_targets = related_scenarios.iter()
                    .map(|related| self.prepare_country_profile_scenario_restore(related, direction))
                    .collect::<Result<Vec<_>, _>>()?;
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时国家通用档案工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.project = actual_target;
                for (id, path, contract, scenario) in scenario_targets {
                    let imported = self.imported_scenarios.get_mut(&id)
                        .expect("国家档案历史提交前已经复检关联剧本");
                    imported.working_copy_path = path;
                    imported.contract = contract;
                    imported.scenario = scenario;
                }
                if let Some(related) = visual_restore {
                    let imported = self.managed_resources
                        .get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                        .expect("国家档案历史提交前已经复检关联视觉资源");
                    imported.working_copy_path = related.target_path;
                    imported.contract = related.target_contract;
                }
                Ok(())
            }
            SemanticEditTarget::MapObjectScale { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID)
                    .ok_or_else(|| {
                        history_conflict("历史记录对应的地图对象缩放工作副本已失效")
                    })?;
                let actual_current = verify_imported_map_object_scale(imported)
                    .map_err(|_| history_conflict("当前地图对象缩放工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前地图对象缩放工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_map_object_scale(target_path)
                    .map_err(|_| history_conflict("地图对象缩放历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict(
                        "地图对象缩放历史版本与语义反向差异不一致",
                    ));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID)
                    .ok_or_else(|| {
                        history_conflict("历史恢复时地图对象缩放工作副本意外丢失")
                    })?;
                imported.working_copy_path = target_path.clone();
                imported.project = actual_target;
                Ok(())
            }
            SemanticEditTarget::AssetLibrary { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的统一素材库工作副本已失效"))?;
                let actual_current = verify_imported_asset_library(imported)
                    .map_err(|_| history_conflict("当前统一素材库工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前统一素材库工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_asset_library(target_path)
                    .map_err(|_| history_conflict("统一素材库历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("统一素材库历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时统一素材库工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::AppIcons { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedAppIcons>(APP_ICONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的应用图标工作副本已失效"))?;
                let actual_current = verify_imported_app_icons(imported)
                    .map_err(|_| history_conflict("当前应用图标工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前应用图标工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_app_icons(target_path)
                    .map_err(|_| history_conflict("应用图标历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("应用图标历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedAppIcons>(APP_ICONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时应用图标工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::AppNames { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedAppNames>(APP_NAMES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的应用名称工作副本已失效"))?;
                let actual_current = verify_imported_app_names(imported)
                    .map_err(|_| history_conflict("当前应用名称工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前应用名称工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_app_names(target_path)
                    .map_err(|_| history_conflict("应用名称历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("应用名称历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedAppNames>(APP_NAMES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时应用名称工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::MedalRules { before, after } => {
                let (expected_current_path, expected_current, target_path, expected_target) =
                    match direction {
                        EditDirection::Undo => (
                            &edit.after_working_copy_path,
                            after.as_ref(),
                            &edit.before_working_copy_path,
                            before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &edit.before_working_copy_path,
                            before.as_ref(),
                            &edit.after_working_copy_path,
                            after.as_ref(),
                        ),
                    };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedMedalRules>(MEDAL_RULES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的勋章规则工作副本已失效"))?;
                let actual_current = verify_imported_medal_rules(imported)
                    .map_err(|_| history_conflict("当前勋章规则工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前勋章规则工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_medal_rules(target_path)
                    .map_err(|_| history_conflict("勋章规则历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("勋章规则历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedMedalRules>(MEDAL_RULES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时勋章规则工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.project = actual_target;
                Ok(())
            }
            SemanticEditTarget::StringTables {
                before_contract,
                after_contract,
                before,
                after,
            } => {
                let (
                    expected_current_path,
                    expected_current_contract,
                    expected_current_project,
                    target_path,
                    expected_target_contract,
                    expected_target_project,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contract,
                        before.as_ref(),
                        &edit.after_working_copy_path,
                        after_contract,
                        after.as_ref(),
                    ),
                };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的字符串表工作副本已失效"))?;
                let actual_current = verify_imported_string_tables(imported)
                    .map_err(|_| history_conflict("当前字符串表工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current.contract != expected_current_contract
                    || &actual_current.project != expected_current_project
                {
                    return Err(history_conflict("当前字符串表工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_string_tables(target_path)
                    .map_err(|_| history_conflict("字符串表历史版本无法通过资源复检"))?;
                if &actual_target.contract != expected_target_contract
                    || &actual_target.project != expected_target_project
                {
                    return Err(history_conflict("字符串表历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时字符串表工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            _ => Err(CommandError::internal("历史恢复分派与语义编辑类型不一致")),
        }
    }
}
