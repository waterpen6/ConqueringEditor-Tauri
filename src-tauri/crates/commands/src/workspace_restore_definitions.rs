use super::*;

impl WorkspaceService {
    pub(super) fn restore_definition_edit_version(
        &mut self,
        edit: &SemanticEdit,
        direction: EditDirection,
    ) -> Result<(), CommandError> {
        match &edit.target {
            SemanticEditTarget::ArmyDefinitions {
                before_contracts,
                after_contracts,
                before,
                after,
                ..
            } => {
                let (
                    expected_current_path,
                    expected_current_contracts,
                    expected_current_catalog,
                    target_path,
                    target_contracts,
                    expected_target_catalog,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contracts,
                        after.as_ref(),
                        &edit.before_working_copy_path,
                        before_contracts,
                        before.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contracts,
                        before.as_ref(),
                        &edit.after_working_copy_path,
                        after_contracts,
                        after.as_ref(),
                    ),
                };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| {
                        history_conflict("历史记录对应的项目级兵种定义工作副本已失效")
                    })?;
                let actual_current_catalog = inspect_army_definition_catalog(imported)
                    .map_err(|_| history_conflict("当前兵种定义工作副本无法通过规范目录复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &imported.contracts != expected_current_contracts
                    || &actual_current_catalog != expected_current_catalog
                {
                    return Err(history_conflict("当前兵种定义工作副本与语义历史记录不一致"));
                }
                let actual_target_contracts = inspect_country_definition_contracts(target_path)
                    .map_err(|_| history_conflict("兵种定义历史版本无法通过 XML 合约复检"))?;
                let actual_target_catalog = inspect_army_definitions(target_path)
                    .map_err(|_| history_conflict("兵种定义历史版本无法通过规范目录复检"))?;
                if &actual_target_contracts != target_contracts
                    || &actual_target_catalog != expected_target_catalog
                {
                    return Err(history_conflict("兵种定义历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时项目级兵种定义工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contracts = actual_target_contracts;
                Ok(())
            }
            SemanticEditTarget::CardDefinitions {
                before_contracts,
                after_contracts,
                before,
                after,
                related_visuals,
                ..
            } => {
                let (
                    expected_current_path,
                    expected_current_contracts,
                    expected_current_catalog,
                    target_path,
                    target_contracts,
                    expected_target_catalog,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after_contracts,
                        after.as_ref(),
                        &edit.before_working_copy_path,
                        before_contracts,
                        before.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before_contracts,
                        before.as_ref(),
                        &edit.after_working_copy_path,
                        after_contracts,
                        after.as_ref(),
                    ),
                };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| {
                        history_conflict("历史记录对应的项目级卡片定义工作副本已失效")
                    })?;
                let actual_current_catalog = inspect_card_definition_catalog(imported)
                    .map_err(|_| history_conflict("当前卡片定义工作副本无法通过规范目录复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &imported.contracts != expected_current_contracts
                    || &actual_current_catalog != expected_current_catalog
                {
                    return Err(history_conflict("当前卡片定义工作副本与语义历史记录不一致"));
                }
                let actual_target_contracts = inspect_country_definition_contracts(target_path)
                    .map_err(|_| history_conflict("卡片定义历史版本无法通过 XML 合约复检"))?;
                let actual_target_catalog = adapters::inspect_card_definitions(target_path)
                    .map_err(|_| history_conflict("卡片定义历史版本无法通过规范目录复检"))?;
                if &actual_target_contracts != target_contracts
                    || &actual_target_catalog != expected_target_catalog
                {
                    return Err(history_conflict("卡片定义历史版本与语义反向差异不一致"));
                }
                let related_visual_restore = related_visuals
                    .as_deref()
                    .map(|related| {
                        let (
                            expected_current_path,
                            expected_current_contract,
                            target_path,
                            target_contract,
                        ) = match direction {
                            EditDirection::Undo => (
                                &related.after_working_copy_path,
                                &related.after_contract,
                                &related.before_working_copy_path,
                                &related.before_contract,
                            ),
                            EditDirection::Redo => (
                                &related.before_working_copy_path,
                                &related.before_contract,
                                &related.after_working_copy_path,
                                &related.after_contract,
                            ),
                        };
                        let imported = self
                            .managed_resources
                            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                            .ok_or_else(|| {
                                history_conflict("历史记录关联的卡牌视觉工作副本已失效")
                            })?;
                        if &imported.working_copy_path != expected_current_path
                            || &imported.contract != expected_current_contract
                            || verify_imported_country_visuals(imported).is_err()
                        {
                            return Err(history_conflict(
                                "当前卡牌视觉工作副本与卡片图片历史记录不一致",
                            ));
                        }
                        let actual_target = inspect_country_visual_resources(target_path)
                            .map_err(|_| history_conflict("卡牌视觉历史版本无法通过 Atlas 复检"))?;
                        if &actual_target != target_contract {
                            return Err(history_conflict(
                                "卡牌视觉历史版本与卡片图片反向差异不一致",
                            ));
                        }
                        Ok(PreparedRelatedCountryVisualRestore {
                            target_path: target_path.clone(),
                            target_contract: actual_target,
                        })
                    })
                    .transpose()?;
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时项目级卡片定义工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contracts = actual_target_contracts;
                if let Some(related) = related_visual_restore {
                    let imported = self
                        .managed_resources
                        .get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                        .expect("卡片图片历史复检后卡牌视觉工作副本必须仍存在");
                    imported.working_copy_path = related.target_path;
                    imported.contract = related.target_contract;
                }
                Ok(())
            }
            SemanticEditTarget::CardUi {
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
                    target_contract,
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
                    .get_typed::<ImportedCardUi>(CARD_UI_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的 Card UI 工作副本已失效"))?;
                let actual_current = verify_imported_card_ui(imported)
                    .map_err(|_| history_conflict("当前 Card UI 工作副本无法通过规范资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current.contract != expected_current_contract
                    || &actual_current.project != expected_current_project
                {
                    return Err(history_conflict(
                        "当前 Card UI 工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_card_ui_resource(target_path)
                    .map_err(|_| history_conflict("Card UI 历史版本无法通过规范资源复检"))?;
                if &actual_target.contract != target_contract
                    || &actual_target.project != expected_target_project
                {
                    return Err(history_conflict("Card UI 历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedCardUi>(CARD_UI_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时 Card UI 工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = actual_target.contract;
                imported.project = actual_target.project;
                Ok(())
            }
            SemanticEditTarget::MainHud {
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
                    target_contract,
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
                    .get_typed::<ImportedMainHud>(MAIN_HUD_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的主 HUD 工作副本已失效"))?;
                let actual_current = verify_imported_main_hud(imported)
                    .map_err(|_| history_conflict("当前主 HUD 工作副本无法通过规范资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current.contract != expected_current_contract
                    || &actual_current.project != expected_current_project
                {
                    return Err(history_conflict("当前主 HUD 工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_main_hud_resource(target_path)
                    .map_err(|_| history_conflict("主 HUD 历史版本无法通过规范资源复检"))?;
                if &actual_target.contract != target_contract
                    || &actual_target.project != expected_target_project
                {
                    return Err(history_conflict("主 HUD 历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedMainHud>(MAIN_HUD_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时主 HUD 工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = actual_target.contract;
                imported.project = actual_target.project;
                Ok(())
            }
            SemanticEditTarget::MainMenuBackgrounds { before, after } => {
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
                    .get_typed::<ImportedMainMenuBackgrounds>(MAIN_MENU_BACKGROUNDS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的主菜单背景工作副本已失效"))?;
                let actual_current = verify_imported_main_menu_backgrounds(imported)
                    .map_err(|_| history_conflict("当前主菜单背景工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前主菜单背景工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_main_menu_backgrounds(target_path)
                    .map_err(|_| history_conflict("主菜单背景历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("主菜单背景历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedMainMenuBackgrounds>(MAIN_MENU_BACKGROUNDS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时主菜单背景工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::AppBuildIdentity { before, after } => {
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
                    .get_typed::<ImportedAppBuildIdentity>(APP_BUILD_IDENTITY_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的应用构建身份工作副本已失效"))?;
                let actual_current = verify_imported_app_build_identity(imported)
                    .map_err(|_| history_conflict("当前应用构建身份工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前应用构建身份工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_app_build_identity(target_path)
                    .map_err(|_| history_conflict("应用构建身份历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("应用构建身份历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedAppBuildIdentity>(APP_BUILD_IDENTITY_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时应用构建身份工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::MainMenuTitleAtlases { before, after } => {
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
                    .get_typed::<ImportedMainMenuTitleAtlases>(MAIN_MENU_TITLE_ATLASES_IMPORT_ID)
                    .ok_or_else(|| {
                        history_conflict("历史记录对应的主菜单标题图集工作副本已失效")
                    })?;
                let actual_current = verify_imported_main_menu_title_atlases(imported)
                    .map_err(|_| history_conflict("当前主菜单标题图集工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict(
                        "当前主菜单标题图集工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = adapters::inspect_main_menu_title_atlases(target_path)
                    .map_err(|_| history_conflict("主菜单标题图集历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict(
                        "主菜单标题图集历史版本与语义反向差异不一致",
                    ));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedMainMenuTitleAtlases>(
                        MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
                    )
                    .ok_or_else(|| history_conflict("历史恢复时主菜单标题图集工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::GeneralPortraits { before, after } => {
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
                    .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的将领立绘工作副本已失效"))?;
                let actual_current = verify_imported_general_portraits(imported)
                    .map_err(|_| history_conflict("当前将领立绘工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前将领立绘工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_general_portraits(target_path)
                    .map_err(|_| history_conflict("将领立绘历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("将领立绘历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时将领立绘工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.inspection = actual_target;
                Ok(())
            }
            SemanticEditTarget::CountryVisuals {
                before,
                after,
                before_project,
                after_project,
            } => {
                let (
                    expected_current_path,
                    expected_current,
                    expected_current_project,
                    target_path,
                    expected_target,
                    expected_target_project,
                ) = match direction {
                    EditDirection::Undo => (
                        &edit.after_working_copy_path,
                        after.as_ref(),
                        after_project.as_ref(),
                        &edit.before_working_copy_path,
                        before.as_ref(),
                        before_project.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &edit.before_working_copy_path,
                        before.as_ref(),
                        before_project.as_ref(),
                        &edit.after_working_copy_path,
                        after.as_ref(),
                        after_project.as_ref(),
                    ),
                };
                let imported = self
                    .managed_resources
                    .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的国家视觉工作副本已失效"))?;
                verify_imported_country_visuals(imported)
                    .map_err(|_| history_conflict("当前国家视觉工作副本无法通过资源复检"))?;
                let actual_current_project = country_visual_project(imported)
                    .map_err(|_| history_conflict("当前国家视觉像素投影无法通过复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &imported.contract != expected_current
                    || &actual_current_project != expected_current_project
                {
                    return Err(history_conflict(
                        "当前国家视觉工作副本与语义历史记录不一致",
                    ));
                }
                let actual_target = inspect_country_visual_resources(target_path)
                    .map_err(|_| history_conflict("国家视觉历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict(
                        "国家视觉历史版本与语义反向差异不一致",
                    ));
                }
                let actual_target_project = adapters::canonical_country_visual_project(
                    target_path,
                    &actual_target,
                )
                .map_err(|_| history_conflict("国家视觉历史像素投影无法通过复检"))?;
                if &actual_target_project != expected_target_project {
                    return Err(history_conflict(
                        "国家视觉历史像素投影与语义反向差异不一致",
                    ));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时国家视觉工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.contract = actual_target;
                Ok(())
            }
            SemanticEditTarget::CommanderDefinitions { before, after } => {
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
                    .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的将领配置工作副本已失效"))?;
                let actual_current = verify_imported_commander_definitions(imported)
                    .map_err(|_| history_conflict("当前将领配置工作副本无法通过资源复检"))?;
                if &imported.working_copy_path != expected_current_path
                    || &actual_current != expected_current
                {
                    return Err(history_conflict("当前将领配置工作副本与语义历史记录不一致"));
                }
                let actual_target = adapters::inspect_commander_definitions(target_path)
                    .map_err(|_| history_conflict("将领配置历史版本无法通过资源复检"))?;
                if &actual_target != expected_target {
                    return Err(history_conflict("将领配置历史版本与语义反向差异不一致"));
                }
                let imported = self
                    .managed_resources
                    .get_typed_mut::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史恢复时将领配置工作副本意外丢失"))?;
                imported.working_copy_path = target_path.clone();
                imported.project = actual_target;
                Ok(())
            }
            SemanticEditTarget::CommanderIdentityRename {
                before,
                after,
                related_portrait,
                related_scenarios,
                related_tutorial,
                related_string_tables,
                ..
            } => {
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
                let definition_import = self
                    .managed_resources
                    .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("历史记录对应的将领配置工作副本已失效"))?;
                let actual_definition = verify_imported_commander_definitions(definition_import)
                    .map_err(|_| history_conflict("当前将领配置无法通过资源复检"))?;
                if &definition_import.working_copy_path != expected_current_path
                    || &actual_definition != expected_current
                {
                    return Err(history_conflict(
                        "当前将领配置与身份重命名历史记录不一致",
                    ));
                }
                let definition_target = adapters::inspect_commander_definitions(target_path)
                    .map_err(|_| history_conflict("将领配置重命名历史版本无法通过复检"))?;
                if &definition_target != expected_target {
                    return Err(history_conflict(
                        "将领配置重命名历史版本与反向差异不一致",
                    ));
                }

                let (
                    portrait_expected_current_path,
                    portrait_expected_current,
                    portrait_target_path,
                    portrait_expected_target,
                ) = match direction {
                    EditDirection::Undo => (
                        &related_portrait.after_working_copy_path,
                        related_portrait.after.as_ref(),
                        &related_portrait.before_working_copy_path,
                        related_portrait.before.as_ref(),
                    ),
                    EditDirection::Redo => (
                        &related_portrait.before_working_copy_path,
                        related_portrait.before.as_ref(),
                        &related_portrait.after_working_copy_path,
                        related_portrait.after.as_ref(),
                    ),
                };
                let portrait_import = self
                    .managed_resources
                    .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("重命名历史对应的将领立绘工作副本已失效"))?;
                let actual_portrait = verify_imported_general_portraits(portrait_import)
                    .map_err(|_| history_conflict("当前将领立绘无法通过资源复检"))?;
                if &portrait_import.working_copy_path != portrait_expected_current_path
                    || &actual_portrait != portrait_expected_current
                {
                    return Err(history_conflict(
                        "当前将领立绘与身份重命名历史记录不一致",
                    ));
                }
                let portrait_target = adapters::inspect_general_portraits(portrait_target_path)
                    .map_err(|_| history_conflict("将领立绘重命名历史版本无法通过复检"))?;
                if &portrait_target != portrait_expected_target {
                    return Err(history_conflict(
                        "将领立绘重命名历史版本与反向差异不一致",
                    ));
                }

                let mut scenario_targets = Vec::with_capacity(related_scenarios.len());
                for related in related_scenarios.iter() {
                    let (
                        scenario_expected_current_path,
                        scenario_expected_current_contract,
                        scenario_expected_current,
                        scenario_target_path,
                        scenario_target_contract,
                        scenario_expected_target,
                    ) = match direction {
                        EditDirection::Undo => (
                            &related.after_working_copy_path,
                            &related.after_contract,
                            related.after.as_ref(),
                            &related.before_working_copy_path,
                            &related.before_contract,
                            related.before.as_ref(),
                        ),
                        EditDirection::Redo => (
                            &related.before_working_copy_path,
                            &related.before_contract,
                            related.before.as_ref(),
                            &related.after_working_copy_path,
                            &related.after_contract,
                            related.after.as_ref(),
                        ),
                    };
                    let imported = self.imported_scenarios.get(&related.import_id).ok_or_else(|| {
                        history_conflict("重命名历史对应的场景工作副本已失效")
                    })?;
                    if &imported.working_copy_path != scenario_expected_current_path
                        || &imported.contract != scenario_expected_current_contract
                        || &imported.scenario != scenario_expected_current
                    {
                        return Err(history_conflict(
                            "当前场景与指挥官身份重命名历史记录不一致",
                        ));
                    }
                    let target_scenario = load_verified_scenario_xml_working_copy(
                        scenario_target_path,
                        scenario_target_contract,
                    )
                    .map_err(|_| history_conflict("场景重命名历史版本无法通过复检"))?;
                    if &target_scenario != scenario_expected_target {
                        return Err(history_conflict(
                            "场景重命名历史版本与反向差异不一致",
                        ));
                    }
                    scenario_targets.push((
                        related.import_id.clone(),
                        scenario_target_path.clone(),
                        scenario_target_contract.clone(),
                        target_scenario,
                    ));
                }

                let tutorial_target = related_tutorial
                    .as_ref()
                    .map(|related| {
                        let (
                            expected_current_path,
                            expected_current,
                            target_path,
                            expected_target,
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
                            .get_typed::<ImportedTutorialCommanderReferences>(
                                TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID,
                            )
                            .ok_or_else(|| history_conflict("重命名历史对应的教程资源已失效"))?;
                        let actual = verify_imported_tutorial_commander_references(imported)
                            .map_err(|_| history_conflict("当前教程资源无法通过复检"))?;
                        if &imported.working_copy_path != expected_current_path
                            || &actual != expected_current
                        {
                            return Err(history_conflict(
                                "当前教程资源与指挥官重命名历史记录不一致",
                            ));
                        }
                        let target = adapters::inspect_tutorial_commander_reference_document(
                            &target_path.join(adapters::TUTORIAL_SCENARIO_FILE),
                            tutorial_commander_references::RESOURCE_PATH,
                        )
                        .map_err(|_| history_conflict("教程重命名历史版本无法通过复检"))?;
                        if &target != expected_target {
                            return Err(history_conflict(
                                "教程重命名历史版本与反向差异不一致",
                            ));
                        }
                        Ok::<_, CommandError>((target_path.clone(), target))
                    })
                    .transpose()?;

                let string_target = related_string_tables
                    .as_ref()
                    .map(|related| {
                        let (
                            expected_current_path,
                            expected_current,
                            target_path,
                            expected_target,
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
                            .ok_or_else(|| history_conflict("重命名历史对应的字符串表已失效"))?;
                        let actual = verify_imported_string_tables(imported)
                            .map_err(|_| history_conflict("当前字符串表无法通过复检"))?;
                        if &imported.working_copy_path != expected_current_path
                            || &actual != expected_current
                        {
                            return Err(history_conflict(
                                "当前字符串表与指挥官重命名历史记录不一致",
                            ));
                        }
                        let target = adapters::inspect_string_tables(target_path)
                            .map_err(|_| history_conflict("字符串表重命名历史版本无法通过复检"))?;
                        if &target != expected_target {
                            return Err(history_conflict(
                                "字符串表重命名历史版本与反向差异不一致",
                            ));
                        }
                        Ok::<_, CommandError>((target_path.clone(), target))
                    })
                    .transpose()?;

                let definition_import = self
                    .managed_resources
                    .get_typed_mut::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("恢复重命名时将领配置资源意外丢失"))?;
                definition_import.working_copy_path = target_path.clone();
                definition_import.project = definition_target;
                let portrait_import = self
                    .managed_resources
                    .get_typed_mut::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
                    .ok_or_else(|| history_conflict("恢复重命名时将领立绘资源意外丢失"))?;
                portrait_import.working_copy_path = portrait_target_path.clone();
                portrait_import.inspection = portrait_target;
                for (import_id, path, contract, scenario) in scenario_targets {
                    let imported = self.imported_scenarios.get_mut(&import_id).ok_or_else(|| {
                        history_conflict("恢复重命名时场景资源意外丢失")
                    })?;
                    imported.working_copy_path = path;
                    imported.contract = contract;
                    imported.scenario = scenario;
                }
                if let Some((path, inspection)) = tutorial_target {
                    let imported = self
                        .managed_resources
                        .get_typed_mut::<ImportedTutorialCommanderReferences>(
                            TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID,
                        )
                        .ok_or_else(|| history_conflict("恢复重命名时教程资源意外丢失"))?;
                    imported.working_copy_path = path;
                    imported.inspection = inspection;
                }
                if let Some((path, inspection)) = string_target {
                    let imported = self
                        .managed_resources
                        .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                        .ok_or_else(|| history_conflict("恢复重命名时字符串表资源意外丢失"))?;
                    imported.working_copy_path = path;
                    imported.inspection = inspection;
                }
                Ok(())
            }
            _ => Err(CommandError::internal("历史恢复分派与语义编辑类型不一致")),
        }
    }
}
