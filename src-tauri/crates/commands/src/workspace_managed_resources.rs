use super::*;

impl WorkspaceService {
    pub(super) fn mutate_army_definitions(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: ArmyDefinitionMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if matches!(&mutation, ArmyDefinitionMutation::SetCombatRules { .. }) {
            let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
            let definitions = fs::read_to_string(root.join("app/src/main/cpp/code/basicElements/ArmyDefs.cpp"))
                .map_err(|error| CommandError::new("ARMY_COMBAT_RUNTIME_UNSUPPORTED", format!("无法检查游戏全局伤害规则支持：{error}"), false))?;
            let fight = fs::read_to_string(root.join("app/src/main/cpp/code/fights/FightAssist.cpp"))
                .map_err(|error| CommandError::new("ARMY_COMBAT_RUNTIME_UNSUPPORTED", format!("无法检查游戏战斗代码：{error}"), false))?;
            if !definitions.contains("landattacknavyreceivedbonus") || !definitions.contains("navyagainstlandbonus")
                || !fight.contains("GetGlobalArmyCombatMultiplier(startArmy->basicAbilities, targetArmy->basicAbilities, false)")
                || !fight.contains("GetGlobalArmyCombatMultiplier(targetArmy->basicAbilities, startArmy->basicAbilities, true)") {
                return Err(CommandError::new("ARMY_COMBAT_RUNTIME_UNSUPPORTED", "当前游戏工程尚未接入全局海陆伤害规则，请先同步游戏源码", false));
            }
        }
        if import_id != COUNTRY_DEFINITIONS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "兵种定义只能通过项目级国家定义聚合资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级兵种定义工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = inspect_army_definition_catalog(imported)?;
        let before_path = imported.working_copy_path.clone();
        let before_contracts = imported.contracts.clone();
        let materialized = materialize_army_definition_edit(
            working_copy_root,
            imported,
            &operation_id,
            &mutation,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        army_definition_updates: vec![ArmyDefinitionUpdate {
                            import_id,
                            catalog: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let affected = army_mutation_identities(&before, &materialized.catalog);
        project_path_support::ensure_army_production_runtime(
            self.root.as_ref().ok_or_else(|| CommandError::internal("工程根目录不存在"))?,
            &materialized.catalog,
        )?;
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ArmyDefinitions {
                before_contracts,
                after_contracts: materialized.contracts.clone(),
                before: Box::new(before),
                after: Box::new(materialized.catalog.clone()),
                affected: affected.into_boxed_slice(),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("兵种定义提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.contracts = materialized.contracts;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    army_definition_updates: edit.army_definition_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "ARMY_DEFINITION_STORED",
                "兵种定义已写入项目级国家定义受控工作副本；未知扩展保持原样",
            )],
        })
    }

    pub(super) fn mutate_card_definitions(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: CardDefinitionMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != COUNTRY_DEFINITIONS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "卡片定义只能通过项目级国家定义聚合资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级卡片定义工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = inspect_card_definition_catalog(imported)?;
        let before_path = imported.working_copy_path.clone();
        let before_contracts = imported.contracts.clone();
        let materialized = materialize_card_definition_edit(
            working_copy_root,
            imported,
            &operation_id,
            &mutation,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        card_definition_updates: vec![CardDefinitionUpdate {
                            import_id,
                            catalog: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let affected = card_mutation_identities(&before, &materialized.catalog);
        if let Some(rules) = self.managed_resources.get_typed::<crate::gameplay_rules::ImportedGameplayRules>(crate::gameplay_rules::GAMEPLAY_RULES_IMPORT_ID) {
            crate::gameplay_rules::validate_gameplay_card_catalog(&rules.verify()?, &materialized.catalog)?;
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CardDefinitions {
                before_contracts,
                after_contracts: materialized.contracts.clone(),
                before: Box::new(before),
                after: Box::new(materialized.catalog.clone()),
                affected: affected.into_boxed_slice(),
                related_visuals: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("卡片定义提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.contracts = materialized.contracts;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    card_definition_updates: edit.card_definition_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "CARD_DEFINITION_STORED",
                "卡片定义已写入项目级国家定义受控工作副本；未知属性保持原样",
            )],
        })
    }

    pub(super) fn put_card_visual(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        card_identity: CardDefinitionIdentity,
        source_path: PathBuf,
        complete_card: bool,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != COUNTRY_DEFINITIONS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "卡牌图片只能通过项目级国家定义与共享卡牌 Atlas 联合修改",
                false,
            )
            .field("importId"));
        }
        if complete_card {
            let root = self.root.as_ref()
                .ok_or_else(|| CommandError::internal("工程根目录不存在"))?;
            for (file, marker) in [
                ("CardUiConfig.cpp", "ReadCardArtworkComposition"),
                ("GUICardRelated.cpp", "RenderCompleteCard"),
                ("basicElements/CardDefs.cpp", "ReadCardArtworkComposition"),
            ] {
                let supported = fs::read_to_string(root.join("app/src/main/cpp/code").join(file))
                    .map(|source| source.contains(marker)).unwrap_or(false);
                if !supported {
                    return Err(CommandError::new(
                        "CARD_COMPLETE_RUNTIME_UNSUPPORTED",
                        "当前游戏版本尚不支持完整卡面，请通过模板升级工程；原有的内部插图替换仍可使用。",
                        false,
                    ));
                }
            }
        }
        let working_copy_root = self
            .working_copy_root
            .clone()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;

        let definitions = self
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级卡片定义工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        verify_imported_country_definitions(definitions)?;
        let before_catalog = inspect_card_definition_catalog(definitions)?;
        let before_definition_path = definitions.working_copy_path.clone();
        let before_definition_contracts = definitions.contracts.clone();
        let (country_id, definition) = card_definition_by_identity(
            &before_catalog,
            &card_identity,
        )?;

        let visuals = self
            .managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "CARD_VISUAL_ATLAS_UNAVAILABLE",
                    "当前工程没有受管国家视觉聚合，不能安全写入 cardtex_hd Atlas",
                    false,
                )
                .field("cardIdentity")
            })?;
        verify_imported_country_visuals(visuals)?;
        let before_visual_path = visuals.working_copy_path.clone();
        let before_visual_contract = visuals.contract.clone();
        let before_visual_project = country_visual_project(visuals)?;
        let atlas = visuals
            .contract
            .atlases
            .get("cardtex_hd.xml")
            .ok_or_else(|| {
                CommandError::new(
                    "CARD_VISUAL_ATLAS_UNAVAILABLE",
                    "当前工程未提供完整 cardtex_hd.xml/.webp，卡牌图片编辑保持阻断",
                    false,
                )
                .field("cardIdentity")
            })?;
        let template_name = if complete_card {
            "card_common.png".to_owned()
        } else {
            card_visual_template_name(atlas, &definition)?
        };
        let sprite_name = card_visual_sprite_name(&country_id, &definition);
        let inner_sprite_name = card_visual_inner_sprite_name(&sprite_name);
        let template = atlas
            .sprites
            .get(&template_name)
            .ok_or_else(|| CommandError::new(
                "CARD_VISUAL_TEMPLATE_UNAVAILABLE", "卡牌图集缺少完整卡面尺寸依据", false,
            ))?;
        let inner_width = ((u64::from(template.width) * 88 + 50) / 100).max(1) as u32;
        let inner_height = ((u64::from(template.height) * 68 + 50) / 100).max(1) as u32;
        let visual_mutations = if complete_card {
            vec![CountryVisualSpriteMutation {
                descriptor_file: "cardtex_hd.xml".into(),
                sprite_name: sprite_name.clone(),
                template_sprite_name: Some(template_name),
                source_path,
                width: Some(template.width),
                height: Some(template.height),
                reference_x: Some(0),
                reference_y: Some(0),
                source_transform: adapters::CountryVisualSourceTransform::CardCompleteArtwork,
            }]
        } else { vec![
            CountryVisualSpriteMutation {
                descriptor_file: "cardtex_hd.xml".into(),
                sprite_name: sprite_name.clone(),
                template_sprite_name: Some(template_name.clone()),
                source_path: source_path.clone(),
                width: Some(template.width),
                height: Some(template.height),
                reference_x: Some(template.reference_x),
                reference_y: Some(template.reference_y),
                source_transform: adapters::CountryVisualSourceTransform::CopyTemplate,
            },
            CountryVisualSpriteMutation {
                descriptor_file: "cardtex_hd.xml".into(),
                sprite_name: inner_sprite_name,
                template_sprite_name: Some(template_name),
                source_path,
                width: Some(inner_width),
                height: Some(inner_height),
                reference_x: Some(0),
                reference_y: Some(0),
                source_transform: adapters::CountryVisualSourceTransform::CardInnerArtwork,
            },
        ] };
        let visual_materialized = materialize_country_visual_sprite_edits(
            &working_copy_root,
            visuals,
            &operation_id,
            &visual_mutations,
        )?;
        let after_visual_project = adapters::canonical_country_visual_project(
            &visual_materialized.working_copy_path,
            &visual_materialized.contract,
        )?;

        let mut next_definition = definition;
        if complete_card {
            next_definition.attributes.insert("composition".into(), "complete".into());
            next_definition.attributes.remove("compositionFrame");
        } else {
            next_definition.attributes.remove("composition");
            next_definition.attributes.remove("compositionFrame");
        }
        if next_definition.image.is_empty() && !next_definition.base_image.is_empty() {
            next_definition.base_image = sprite_name;
        } else {
            next_definition.image = sprite_name;
            next_definition.base_image.clear();
        }
        let mut definition_materialized = materialize_card_definition_edit(
            &working_copy_root,
            definitions,
            &operation_id,
            &CardDefinitionMutation::Put {
                original: Some(card_identity.clone()),
                placement: Box::new(domain::CanonicalCardDefinitionPlacement {
                    country_id,
                    definition: next_definition,
                }),
            },
        )?;
        if visual_materialized.changed && !definition_materialized.changed {
            let versions_root = working_copy_root
                .join("versions")
                .join(COUNTRY_DEFINITIONS_IMPORT_ID);
            let transaction = prepare_derived_working_copy(
                &definitions.working_copy_path,
                &versions_root,
                &operation_id,
            )?;
            definition_materialized.working_copy_path = transaction.commit()?;
            definition_materialized.changed = true;
        }

        if !visual_materialized.changed && !definition_materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        card_definition_updates: vec![CardDefinitionUpdate {
                            import_id,
                            catalog: before_catalog,
                        }],
                        country_visual_updates: vec![CountryVisualProjectUpdate {
                            import_id: COUNTRY_VISUALS_IMPORT_ID.into(),
                            project: before_visual_project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }

        let mut affected = card_mutation_identities(&before_catalog, &definition_materialized.catalog);
        if !affected.contains(&card_identity) {
            affected.push(card_identity);
        }
        let related_visuals = visual_materialized.changed.then(|| {
            Box::new(RelatedCountryVisualEdit {
                before_working_copy_path: before_visual_path,
                after_working_copy_path: visual_materialized.working_copy_path.clone(),
                before_contract: before_visual_contract,
                after_contract: visual_materialized.contract.clone(),
                before_project: before_visual_project,
                after_project: after_visual_project,
            })
        });
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CardDefinitions {
                before_contracts: before_definition_contracts,
                after_contracts: definition_materialized.contracts.clone(),
                before: Box::new(before_catalog),
                after: Box::new(definition_materialized.catalog.clone()),
                affected: affected.into_boxed_slice(),
                related_visuals,
            },
            before_working_copy_path: before_definition_path,
            after_working_copy_path: definition_materialized.working_copy_path.clone(),
        };

        let definitions = self
            .managed_resources
            .get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("卡牌图片提交时卡片定义资源意外丢失"))?;
        definitions.working_copy_path = definition_materialized.working_copy_path;
        definitions.contracts = definition_materialized.contracts;
        if visual_materialized.changed {
            let visuals = self
                .managed_resources
                .get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                .ok_or_else(|| CommandError::internal("卡牌图片提交时视觉资源意外丢失"))?;
            visuals.working_copy_path = visual_materialized.working_copy_path;
            visuals.contract = visual_materialized.contract;
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    card_definition_updates: edit.card_definition_update(true),
                    country_visual_updates: edit.country_visual_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "CARD_VISUAL_STORED",
                "卡牌外框、内图与 carddef.xml 图片引用已作为单个事务写入并完成像素复检",
            )],
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn generate_card_ui_title_assets(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        card_identity: CardDefinitionIdentity,
        source: CardUiTitleTextSource,
        title_text: String,
        style: CanonicalCardUiTitle,
        renderer_identity: String,
        text_png_bytes: Vec<u8>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != CARD_UI_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "Card UI 标题只能通过项目级受管资源生成",
                false,
            )
            .field("importId"));
        }
        let card_ui = self
            .managed_resources
            .get_typed::<ImportedCardUi>(CARD_UI_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级 Card UI 工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        verify_imported_card_ui(card_ui)?;
        let country_definitions = self
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "CARD_UI_TITLE_SOURCE_UNAVAILABLE",
                    "当前工程没有受管 carddef.xml，不能生成 Card UI 标题",
                    false,
                )
                .field("cardIdentity")
            })?;
        verify_imported_country_definitions(country_definitions)?;
        let card_definitions = inspect_card_definition_catalog(country_definitions)?;
        let string_tables = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(verify_imported_string_tables)
            .transpose()?;
        let card_id = validate_card_ui_title_generation(
            card_ui,
            &card_definitions,
            string_tables.as_ref().map(|inspection| &inspection.project),
            &card_identity,
            source,
            &title_text,
            &style,
            &renderer_identity,
        )?;
        self.mutate_card_ui(
            operation_id,
            current,
            import_id,
            CardUiMutation::GenerateTitleAssets {
                card_id,
                text_png_bytes,
            },
        )
    }

    pub(super) fn mutate_card_ui(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: CardUiMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != CARD_UI_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "Card UI 只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedCardUi>(CARD_UI_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级 Card UI 工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_card_ui(imported)?.project;
        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let materialized =
            materialize_card_ui_edit(working_copy_root, imported, &operation_id, mutation)?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        card_ui_updates: vec![CardUiProjectUpdate {
                            import_id,
                            project: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CardUi {
                before_contract,
                after_contract: materialized.contract.clone(),
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCardUi>(CARD_UI_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("Card UI 提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.contract = materialized.contract;
        imported.project = materialized.project;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    card_ui_updates: edit.card_ui_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "CARD_UI_STORED",
                "Card UI 布局与素材已写入项目级受控工作副本",
            )],
        })
    }

    pub(super) fn mutate_main_hud(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: MainHudMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != MAIN_HUD_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "主 HUD 只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedMainHud>(MAIN_HUD_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级主 HUD 工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_main_hud(imported)?.project;
        let before_path = imported.working_copy_path.clone();
        let before_contract = imported.contract.clone();
        let materialized =
            materialize_main_hud_edit(working_copy_root, imported, &operation_id, mutation)?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        main_hud_updates: vec![MainHudProjectUpdate {
                            import_id,
                            project: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::MainHud {
                before_contract,
                after_contract: materialized.contract.clone(),
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedMainHud>(MAIN_HUD_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("主 HUD 提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.contract = materialized.contract;
        imported.project = materialized.project;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    main_hud_updates: edit.main_hud_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "MAIN_HUD_STORED",
                "主 HUD 布局与素材已写入项目级受控工作副本",
            )],
        })
    }

    pub(super) fn mutate_main_menu_backgrounds(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        source_path: Option<PathBuf>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != MAIN_MENU_BACKGROUNDS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "主菜单背景只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedMainMenuBackgrounds>(MAIN_MENU_BACKGROUNDS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级主菜单背景工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_main_menu_backgrounds(imported)?;
        let before_path = imported.working_copy_path.clone();
        let restoring_original = source_path.is_none();
        let source_path = source_path.unwrap_or_else(|| {
            imported.source_assets_root.join("mainbg-568h@2x.webp")
        });
        let materialized = materialize_main_menu_background_edit(
            working_copy_root,
            imported,
            &operation_id,
            &source_path,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        main_menu_background_updates: vec![MainMenuBackgroundProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::MainMenuBackgrounds {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedMainMenuBackgrounds>(MAIN_MENU_BACKGROUNDS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("主菜单背景提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    main_menu_background_updates: edit.main_menu_background_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![if restoring_original {
                ValidationIssue::info(
                    "MAIN_MENU_BACKGROUNDS_RESTORED",
                    "主菜单背景已恢复游戏原始素材",
                )
            } else {
                ValidationIssue::info(
                    "MAIN_MENU_BACKGROUNDS_STORED",
                    "主菜单背景已生成四个固定尺寸 WebP 并写入项目级受控工作副本",
                )
            }],
        })
    }

    pub(super) fn mutate_main_menu_title_atlases(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: MainMenuTitleAtlasMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != MAIN_MENU_TITLE_ATLASES_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "主菜单标题图集只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedMainMenuTitleAtlases>(MAIN_MENU_TITLE_ATLASES_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级主菜单标题图集工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_main_menu_title_atlases(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_main_menu_title_atlas_edit(
            working_copy_root,
            imported,
            &operation_id,
            &mutation,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        main_menu_title_atlas_updates: vec![MainMenuTitleAtlasProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::MainMenuTitleAtlases {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedMainMenuTitleAtlases>(MAIN_MENU_TITLE_ATLASES_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("主菜单标题图集提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    main_menu_title_atlas_updates: edit.main_menu_title_atlas_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![match mutation {
                MainMenuTitleAtlasMutation::ReplaceImage(_) => ValidationIssue::info(
                    "MAIN_MENU_TITLE_ATLASES_STORED",
                    "主菜单标题已同步生成两张 989x204 PNG；既有 XML 原字节保持不变",
                ),
                MainMenuTitleAtlasMutation::RestoreImage => ValidationIssue::info(
                    "MAIN_MENU_TITLE_ATLASES_RESTORED",
                    "主菜单标题已恢复游戏原始素材并保留当前布局坐标",
                ),
                MainMenuTitleAtlasMutation::SetLayout(_) => ValidationIssue::info(
                    "MAIN_MENU_LAYOUT_STORED",
                    "主菜单元素布局已写入游戏运行时读取的 main_menu/layout.xml",
                ),
            }],
        })
    }

    pub(super) fn mutate_general_portraits(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: GeneralPortraitMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != GENERAL_PORTRAITS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "将领立绘只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级将领立绘工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_general_portraits(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_general_portrait_edit(
            working_copy_root,
            imported,
            &operation_id,
            &mutation,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        general_portrait_updates: vec![GeneralPortraitProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::GeneralPortraits {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("将领立绘提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    general_portrait_updates: edit.general_portrait_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![mutation.stored_issue()],
        })
    }

    pub(super) fn mutate_country_visual_sprite(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: CountryVisualSpriteMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.mutate_country_visual_sprites(
            operation_id,
            current,
            import_id,
            vec![mutation],
            "COUNTRY_VISUAL_SPRITE_STORED",
            "国家视觉 Sprite 已写入受控工作副本；非目标像素、Sprite 尺寸与锚点均已复检",
        )
    }

    pub(super) fn remove_country_visual_sprite(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        removal: CountryVisualSpriteRemoval,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let new_flag_code = removal
            .sprite_name
            .strip_prefix("newflag_")
            .and_then(|value| value.strip_suffix(".png"));
        if import_id != COUNTRY_VISUALS_IMPORT_ID
            || removal.descriptor_file != "selcountry_hd.xml"
            || new_flag_code.is_none_or(str::is_empty)
        {
            return Err(CommandError::new(
                "INVALID_COUNTRY_VISUAL_TARGET",
                "这里只允许删除欧三页面中已配置的 newflag_*.png 国旗",
                false,
            )
            .field("spriteName"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级国家视觉工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        verify_imported_country_visuals(imported)?;
        let before_contract = imported.contract.clone();
        let before_project = country_visual_project(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_country_visual_sprite_removal(
            working_copy_root,
            imported,
            &operation_id,
            &removal,
        )?;
        self.commit_country_visual_edit(
            operation_id,
            current,
            import_id,
            before_contract,
            before_project,
            before_path,
            materialized,
            "COUNTRY_VISUAL_SPRITE_REMOVED",
            "欧三页面国旗已删除；目标图集区域已清空，其他 Sprite 与文件均已复检",
        )
    }

    pub(super) fn mutate_country_flag_visual(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        country_id: String,
        source_path: PathBuf,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let country_id = country_id.trim();
        if country_id.is_empty()
            || country_id.len() > 128
            || country_id != country_id.trim()
            || country_id
                .chars()
                .any(|character| !character.is_ascii_alphanumeric() && character != '_' && character != '-')
        {
            return Err(CommandError::new(
                "INVALID_COUNTRY_ID",
                "国家旗帜资源 ID 只能包含 ASCII 字母、数字、下划线或连字符",
                false,
            )
            .field("countryId"));
        }
        let imported = self
            .managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级国家视觉工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        verify_imported_country_visuals(imported)?;
        let mutations = country_flag_sprite_mutations(&imported.contract, country_id, &source_path)?;
        self.mutate_country_visual_sprites(
            operation_id,
            current,
            import_id,
            mutations,
            "COUNTRY_FLAG_VISUAL_STORED",
            "国家旗帜已同步生成高清横旗、低清横旗、地图旗杆、国家选择按钮与小旗，并通过批事务复检",
        )
    }

    pub(super) fn mutate_country_visual_sprites(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutations: Vec<CountryVisualSpriteMutation>,
        stored_code: &'static str,
        stored_message: &'static str,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != COUNTRY_VISUALS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "国家视觉图片只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级国家视觉工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        verify_imported_country_visuals(imported)?;
        let before_contract = imported.contract.clone();
        let before_project = country_visual_project(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_country_visual_sprite_edits(
            working_copy_root,
            imported,
            &operation_id,
            &mutations,
        )?;
        self.commit_country_visual_edit(
            operation_id,
            current,
            import_id,
            before_contract,
            before_project,
            before_path,
            materialized,
            stored_code,
            stored_message,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_country_visual_edit(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        before_contract: adapters::CountryVisualResourceContract,
        before_project: CanonicalCountryVisualProject,
        before_path: PathBuf,
        materialized: MaterializedCountryVisualEdit,
        stored_code: &'static str,
        stored_message: &'static str,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        country_visual_updates: vec![CountryVisualProjectUpdate {
                            import_id,
                            project: before_project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let after_project = adapters::canonical_country_visual_project(
            &materialized.working_copy_path,
            &materialized.contract,
        )?;
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CountryVisuals {
                before: Box::new(before_contract),
                after: Box::new(materialized.contract.clone()),
                before_project: Box::new(before_project),
                after_project: Box::new(after_project),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("国家视觉图片提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.contract = materialized.contract;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    country_visual_updates: edit.country_visual_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(stored_code, stored_message)],
        })
    }

    pub(super) fn mutate_commander_definition(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: CommanderDefinitionMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != COMMANDER_DEFINITIONS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "将领配置只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级将领配置工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_commander_definitions(imported)?;
        if let CommanderDefinitionMutation::Add(definition) = &mutation {
            if definition.extensions_present || !definition.source_attributes.is_empty() {
                return Err(CommandError::new(
                    "COMMANDER_DEFINITION_ADD_BLOCKED",
                    "新增将领不能注入 XML 扩展或来源属性",
                    false,
                )
                .localized("commander-definitions.add.error.extensions")
                .field("definition.sourceAttributes"));
            }
            let portraits = self
                .managed_resources
                .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
                .ok_or_else(|| {
                    CommandError::new(
                        "COMMANDER_DEFINITION_ADD_BLOCKED",
                        "新增将领定义前必须先导入项目级将领立绘资源",
                        false,
                    )
                    .localized("commander-definitions.add.error.unsupported")
                    .field("definition.name")
                })?;
            let portrait_inventory = verify_imported_general_portraits(portraits)?;
            if !portrait_inventory.project.initialized || !portrait_inventory.project.complete {
                return Err(CommandError::new(
                    "COMMANDER_DEFINITION_ADD_BLOCKED",
                    "将领立绘库存不完整，不能为未验证身份创建定义",
                    false,
                )
                .localized("commander-definitions.add.error.unsupported")
                .field("definition.name"));
            }
            let portrait = portrait_inventory
                .project
                .portraits
                .iter()
                .find(|portrait| portrait.name == definition.name)
                .ok_or_else(|| {
                    CommandError::new(
                        "COMMANDER_DEFINITION_ADD_BLOCKED",
                        format!("将领 {} 没有精确同名的受管立绘身份", definition.name),
                        false,
                    )
                    .localized("commander-definitions.add.error.portrait-missing")
                    .field("definition.name")
                })?;
            if portrait.resolved_file_name.is_none()
                || portrait.byte_length.is_none()
                || portrait.sha256.is_none()
            {
                return Err(CommandError::new(
                    "COMMANDER_DEFINITION_ADD_BLOCKED",
                    format!("将领 {} 的立绘资产不完整", definition.name),
                    false,
                )
                .localized("commander-definitions.add.error.portrait-missing")
                .field("definition.name"));
            }
        }
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_commander_definition_mutation(
            working_copy_root,
            imported,
            &operation_id,
            &mutation,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        commander_definition_updates: vec![CommanderDefinitionProjectUpdate {
                            import_id,
                            project: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CommanderDefinitions {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("将领配置提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.project = materialized.project;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    commander_definition_updates: edit.commander_definition_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![mutation.stored_issue()],
        })
    }

}
