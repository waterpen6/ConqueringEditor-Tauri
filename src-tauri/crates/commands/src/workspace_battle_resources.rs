use super::*;
use crate::battle_presentation::materialize_battle_global_rules_edit;

impl WorkspaceService {
    pub(super) fn rename_commander_identity(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        current_name: String,
        new_name: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != COMMANDER_DEFINITIONS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "将领身份只能通过项目级受管资源重命名",
                false,
            )
            .field("importId"));
        }
        if current_name == new_name {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }
        let reference_index = self.commander_reference_index.clone().ok_or_else(|| {
            CommandError::new(
                "COMMANDER_RENAME_BLOCKED",
                "全局指挥官引用索引不可用",
                false,
            )
            .localized("commander-definitions.rename.error.index-unavailable")
        })?;
        let identity = reference_index
            .identities
            .iter()
            .find(|identity| identity.name == current_name)
            .ok_or_else(|| {
                CommandError::new(
                    "COMMANDER_RENAME_BLOCKED",
                    format!("指挥官身份 {current_name} 不存在"),
                    false,
                )
                .localized("commander-definitions.rename.error.target-missing")
                .field("currentName")
            })?;
        let gate = identity
            .operation_gates
            .iter()
            .find(|gate| gate.operation == CommanderStructuralOperation::Rename)
            .ok_or_else(|| CommandError::internal("指挥官重命名操作门缺失"))?;
        if !gate.supported {
            let reasons = gate
                .blockers
                .iter()
                .map(|blocker| blocker.message.as_str())
                .collect::<Vec<_>>()
                .join("；");
            return Err(CommandError::new(
                "COMMANDER_RENAME_BLOCKED",
                format!("指挥官身份当前不能安全重命名：{reasons}"),
                false,
            )
            .localized("commander-definitions.rename.error.blocked")
            .field("currentName"));
        }
        if reference_index.identities.iter().any(|candidate| {
            candidate.name != current_name && candidate.name.to_lowercase() == new_name.to_lowercase()
        }) {
            return Err(CommandError::new(
                "COMMANDER_IDENTITY_CONFLICT",
                format!("指挥官身份 {new_name} 已存在"),
                false,
            )
            .localized("commander-definitions.rename.error.duplicate")
            .field("newName"));
        }

        let referenced_paths = reference_index
            .references
            .iter()
            .filter(|reference| {
                reference.identity == current_name
                    && matches!(
                        reference.kind,
                        CommanderReferenceKind::ScenarioCountry
                            | CommanderReferenceKind::ScenarioDialogue
                            | CommanderReferenceKind::ScenarioArmyPortrait
                    )
            })
            .map(|reference| reference.resource_path.clone())
            .collect::<BTreeSet<_>>();
        let expected_regular_reference_count = reference_index
            .references
            .iter()
            .filter(|reference| {
                reference.identity == current_name
                    && matches!(
                        reference.kind,
                        CommanderReferenceKind::ScenarioCountry
                            | CommanderReferenceKind::ScenarioDialogue
                            | CommanderReferenceKind::ScenarioArmyPortrait
                    )
            })
            .count();
        let mut scenario_imports = Vec::with_capacity(referenced_paths.len());
        for resource_path in &referenced_paths {
            let descriptor = self
                .scenario_resources
                .iter()
                .find(|descriptor| descriptor.relative_path == *resource_path)
                .ok_or_else(|| {
                    CommandError::new(
                        "COMMANDER_RENAME_BLOCKED",
                        format!("引用索引中的场景资源 {resource_path} 已失效"),
                        false,
                    )
                })?;
            let source_path = PathBuf::from(&descriptor.artifact_path);
            let (scenario_import_id, imported) = self
                .imported_scenarios
                .iter()
                .find(|(_, imported)| paths_refer_to_same_file(&imported.source_path, &source_path))
                .map(|(import_id, imported)| (import_id.clone(), imported.clone()))
                .ok_or_else(|| {
                    CommandError::new(
                        "COMMANDER_RENAME_PREPARATION_REQUIRED",
                        format!("场景 {} 尚未进入受控工作副本", descriptor.file_name),
                        true,
                    )
                    .localized("commander-definitions.rename.error.scenario-not-imported")
                    .message_param("fileName", &descriptor.file_name)
                })?;
            scenario_imports.push((scenario_import_id, imported));
        }

        let actual_regular_reference_count = scenario_imports
            .iter()
            .map(|(_, imported)| {
                imported
                    .scenario
                    .countries
                    .iter()
                    .filter(|country| country.commander == current_name)
                    .count()
                    .saturating_add(
                        imported
                            .scenario
                            .dialogues
                            .iter()
                            .filter(|dialogue| dialogue.commander == current_name)
                            .count(),
                    )
            })
            .sum::<usize>();
        if actual_regular_reference_count != expected_regular_reference_count {
            return Err(CommandError::new(
                "COMMANDER_RENAME_BLOCKED",
                "受控场景工作副本与全局指挥官引用索引不一致",
                false,
            ));
        }

        let mut key_renames = BTreeMap::new();
        for (_, imported) in &scenario_imports {
            for dialogue in imported
                .scenario
                .dialogues
                .iter()
                .filter(|dialogue| dialogue.commander == current_name)
            {
                let Some(current_key) =
                    battle_dialogue_string_key(&imported.scenario, dialogue)
                else {
                    continue;
                };
                let mut renamed_dialogue = dialogue.clone();
                renamed_dialogue.commander.clone_from(&new_name);
                let new_key = battle_dialogue_string_key(&imported.scenario, &renamed_dialogue)
                    .ok_or_else(|| CommandError::internal("重命名后的战役对话 key 无法生成"))?;
                if key_renames.insert(current_key.clone(), new_key.clone()).is_some() {
                    return Err(CommandError::new(
                        "COMMANDER_RENAME_BLOCKED",
                        format!("重复的战役对话本地化 key：{current_key}"),
                        false,
                    ));
                }
            }
        }

        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let definition_import = self
            .managed_resources
            .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .cloned()
            .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "将领配置工作副本已失效", false))?;
        let portrait_import = self
            .managed_resources
            .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .cloned()
            .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "将领立绘工作副本已失效", false))?;
        let tutorial_reference_count = reference_index
            .references
            .iter()
            .filter(|reference| {
                reference.identity == current_name
                    && matches!(
                        reference.kind,
                        CommanderReferenceKind::TutorialCountry
                            | CommanderReferenceKind::TutorialDialogue
                    )
            })
            .count();
        let tutorial_import = (tutorial_reference_count > 0)
            .then(|| {
                self.managed_resources
                    .get_typed::<ImportedTutorialCommanderReferences>(
                        TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID,
                    )
                    .cloned()
                    .ok_or_else(|| {
                        CommandError::new(
                            "COMMANDER_RENAME_BLOCKED",
                            "教程引用存在，但 tutorails.xml 受控工作副本不可用",
                            false,
                        )
                    })
            })
            .transpose()?;
        let string_import = (!key_renames.is_empty())
            .then(|| {
                self.managed_resources
                    .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                    .cloned()
                    .ok_or_else(|| {
                        CommandError::new(
                            "COMMANDER_RENAME_BLOCKED",
                            "战役对话需要迁移本地化 key，但字符串表工作副本不可用",
                            false,
                        )
                    })
            })
            .transpose()?;

        let definition_before = verify_imported_commander_definitions(&definition_import)?;
        let definition_before_path = definition_import.working_copy_path.clone();
        let definition_materialized = materialize_commander_definition_mutation(
            &working_copy_root,
            &definition_import,
            &operation_id,
            &CommanderDefinitionMutation::Rename {
                current_name: current_name.clone(),
                new_name: new_name.clone(),
            },
        )?;
        let portrait_before = verify_imported_general_portraits(&portrait_import)?;
        let portrait_before_path = portrait_import.working_copy_path.clone();
        let portrait_materialized = materialize_general_portrait_edit(
            &working_copy_root,
            &portrait_import,
            &operation_id,
            &GeneralPortraitMutation::Rename {
                current_name: current_name.clone(),
                new_name: new_name.clone(),
            },
        )?;
        if !definition_materialized.changed || !portrait_materialized.changed {
            return Err(CommandError::internal(
                "非同名指挥官身份重命名没有同时改变定义与立绘索引",
            ));
        }

        let related_tutorial = tutorial_import
            .as_ref()
            .map(|imported| {
                let before = verify_imported_tutorial_commander_references(imported)?;
                let before_path = imported.working_copy_path.clone();
                let materialized = materialize_tutorial_commander_identity_rename(
                    &working_copy_root,
                    imported,
                    &operation_id,
                    &current_name,
                    &new_name,
                )?;
                if !materialized.changed {
                    return Err(CommandError::internal(
                        "存在教程引用的身份重命名没有改变 tutorails.xml",
                    ));
                }
                Ok::<_, CommandError>((
                    RelatedTutorialCommanderRename {
                        before_working_copy_path: before_path,
                        after_working_copy_path: materialized.working_copy_path.clone(),
                        before: Box::new(before),
                        after: Box::new(materialized.inspection.clone()),
                    },
                    materialized,
                ))
            })
            .transpose()?;

        let related_string_tables = string_import
            .as_ref()
            .map(|imported| {
                let before = verify_imported_string_tables(imported)?;
                let before_path = imported.working_copy_path.clone();
                let materialized = materialize_string_table_key_renames(
                    &working_copy_root,
                    imported,
                    &operation_id,
                    &key_renames,
                )?;
                if !materialized.changed {
                    return Err(CommandError::internal(
                        "存在本地化 key 的身份重命名没有改变字符串表",
                    ));
                }
                Ok::<_, CommandError>((
                    RelatedStringTableEdit {
                        before_working_copy_path: before_path,
                        after_working_copy_path: materialized.working_copy_path.clone(),
                        before: Box::new(before),
                        after: Box::new(materialized.inspection.clone()),
                    },
                    materialized,
                ))
            })
            .transpose()?;

        let mut related_scenarios = Vec::with_capacity(scenario_imports.len());
        for (scenario_import_id, imported) in &scenario_imports {
            let before = load_verified_scenario_xml_working_copy(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if before != imported.scenario {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "指挥官重命名前场景磁盘状态与注册状态不一致",
                    false,
                ));
            }
            let state_file = encode_scenario_commander_identity_rename(
                &imported.working_copy_path,
                &imported.contract,
                &current_name,
                &new_name,
            )?;
            let versions_root = working_copy_root
                .join("versions")
                .join(scenario_import_id);
            let transaction = prepare_derived_working_copy(
                &imported.working_copy_path,
                &versions_root,
                &operation_id,
            )?;
            write_atomic(
                &transaction.staging_root().join(&state_file.relative_path),
                &state_file.bytes,
            )?;
            let after_contract =
                refresh_scenario_xml_contract(transaction.staging_root(), &imported.contract)?;
            let after = load_verified_scenario_xml_working_copy(
                transaction.staging_root(),
                &after_contract,
            )?;
            let after_path = transaction.commit()?;
            related_scenarios.push(RelatedCommanderScenarioRename {
                import_id: scenario_import_id.clone(),
                before_working_copy_path: imported.working_copy_path.clone(),
                after_working_copy_path: after_path,
                before_contract: imported.contract.clone(),
                after_contract,
                before: Box::new(before),
                after: Box::new(after),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let related_portrait = RelatedCommanderPortraitRename {
            before_working_copy_path: portrait_before_path,
            after_working_copy_path: portrait_materialized.working_copy_path.clone(),
            before: Box::new(portrait_before),
            after: Box::new(portrait_materialized.inspection.clone()),
        };
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CommanderIdentityRename {
                current_name: current_name.clone(),
                new_name: new_name.clone(),
                before: Box::new(definition_before),
                after: Box::new(definition_materialized.project.clone()),
                related_portrait: Box::new(related_portrait),
                related_scenarios: related_scenarios.clone().into_boxed_slice(),
                related_tutorial: related_tutorial
                    .as_ref()
                    .map(|(related, _)| Box::new(related.clone())),
                related_string_tables: related_string_tables
                    .as_ref()
                    .map(|(related, _)| Box::new(related.clone())),
            },
            before_working_copy_path: definition_before_path,
            after_working_copy_path: definition_materialized.working_copy_path.clone(),
        };

        let definition_resource = self
            .managed_resources
            .get_typed_mut::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("提交重命名时将领配置资源意外丢失"))?;
        definition_resource.working_copy_path = definition_materialized.working_copy_path;
        definition_resource.project = definition_materialized.project;
        let portrait_resource = self
            .managed_resources
            .get_typed_mut::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("提交重命名时将领立绘资源意外丢失"))?;
        portrait_resource.working_copy_path = portrait_materialized.working_copy_path;
        portrait_resource.inspection = portrait_materialized.inspection;
        if let Some((_, materialized)) = related_tutorial {
            let resource = self
                .managed_resources
                .get_typed_mut::<ImportedTutorialCommanderReferences>(
                    TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID,
                )
                .ok_or_else(|| CommandError::internal("提交重命名时教程资源意外丢失"))?;
            resource.working_copy_path = materialized.working_copy_path;
            resource.inspection = materialized.inspection;
        }
        if let Some((_, materialized)) = related_string_tables {
            let resource = self
                .managed_resources
                .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                .ok_or_else(|| CommandError::internal("提交重命名时字符串表资源意外丢失"))?;
            resource.working_copy_path = materialized.working_copy_path;
            resource.inspection = materialized.inspection;
        }
        for related in &related_scenarios {
            let imported = self
                .imported_scenarios
                .get_mut(&related.import_id)
                .ok_or_else(|| CommandError::internal("提交重命名时场景资源意外丢失"))?;
            imported.working_copy_path = related.after_working_copy_path.clone();
            imported.contract = related.after_contract.clone();
            imported.scenario = related.after.as_ref().clone();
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
                    scenario_country_updates: edit.scenario_country_update(true),
                    scenario_dialogue_updates: edit.scenario_dialogue_update(true),
                    general_portrait_updates: edit.general_portrait_update(true),
                    commander_definition_updates: edit.commander_definition_update(true),
                    string_table_updates: edit.string_table_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "COMMANDER_IDENTITY_RENAMED",
                format!(
                    "指挥官身份已从 {current_name} 重命名为 {new_name}，同步迁移 {} 个场景、{} 个教程引用与 {} 个本地化 key",
                    related_scenarios.len(),
                    tutorial_reference_count,
                    key_renames.len()
                ),
            )
            .localized("commander-definitions.rename.stored")
            .message_param("currentName", current_name)
            .message_param("newName", new_name)
            .message_param("scenarioCount", related_scenarios.len())
            .message_param("tutorialCount", tutorial_reference_count)
            .message_param("keyCount", key_renames.len())],
        })
    }

    pub(super) fn mutate_battle_entry_atlases(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        identity: BattlePresentationIdentity,
        mutation: BattleEntryAtlasMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_ENTRY_ATLASES_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "战役入口 Atlas 只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        if matches!(&mutation, BattleEntryAtlasMutation::RemoveOrphan) {
            self.ensure_battle_entry_orphan_cleanup_safe(&identity)?;
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级战役入口 Atlas 工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_battle_entry_atlases(imported)?;
        let replacement_target = match &mutation {
            BattleEntryAtlasMutation::Button { .. } => Some((domain::BattleEntryAtlasKind::Button, None)),
            BattleEntryAtlasMutation::Title { locale, .. } => Some((domain::BattleEntryAtlasKind::Title, Some(*locale))),
            _ => None,
        };
        if let Some((kind, locale)) = replacement_target {
            if !before.project.sprites.iter().any(|sprite| {
                sprite.identity == identity && sprite.kind == kind && sprite.locale == locale
            }) {
                let presentation = self.managed_resources
                    .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .ok_or_else(|| CommandError::new("BATTLE_PRESENTATION_NOT_FOUND", "无法确认待添加入口图片所属的战役", false))?;
                let presentation = verify_imported_battle_presentation(presentation)?;
                let count = presentation.battles.iter().filter(|battle| {
                    battle.series == identity.series && battle.level == identity.level
                }).count();
                if count != 1 {
                    return Err(CommandError::new("BATTLE_PRESENTATION_NOT_FOUND", "目标战役不存在或身份不唯一，原图集已保留", false).field("identity"));
                }
            }
        }
        if let BattleEntryAtlasMutation::GeneratedTitle {
            locale,
            source,
            title_text,
            expected_sprite,
            template_sprite,
            renderer_identity,
            ..
        } = &mutation
        {
            let presentation = self
                .managed_resources
                .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                .ok_or_else(|| {
                    CommandError::new(
                        "UNKNOWN_IMPORT",
                        "自动生成战役入口标题需要受管 battlelist.xml 工作副本",
                        false,
                    )
                    .field("importId")
                })?;
            let presentation = verify_imported_battle_presentation(presentation)?;
            validate_generated_battle_entry_title_request(
                &presentation,
                &before,
                &identity,
                *locale,
                *source,
                title_text,
                expected_sprite,
                template_sprite,
                renderer_identity,
            )?;
        }
        let before_path = imported.working_copy_path.clone();
        let materialized = match &mutation {
            BattleEntryAtlasMutation::Button { source_path } => {
                materialize_battle_entry_button_edit(
                    working_copy_root,
                    imported,
                    &operation_id,
                    &identity,
                    source_path,
                )?
            }
            BattleEntryAtlasMutation::Title {
                locale,
                source_path,
            } => materialize_battle_entry_title_edit(
                working_copy_root,
                imported,
                &operation_id,
                &identity,
                *locale,
                source_path,
            )?,
            BattleEntryAtlasMutation::GeneratedTitle {
                locale,
                expected_sprite,
                png_bytes,
                ..
            } => materialize_generated_battle_entry_title_edit(
                working_copy_root,
                imported,
                &operation_id,
                &identity,
                *locale,
                expected_sprite,
                png_bytes,
            )?,
            BattleEntryAtlasMutation::RemoveOrphan => materialize_battle_entry_orphan_removal(
                working_copy_root,
                imported,
                &operation_id,
                &identity,
            )?,
        };
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        battle_entry_atlas_updates: vec![BattleEntryAtlasProjectUpdate {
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
            target: SemanticEditTarget::BattleEntryAtlases {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("战役入口 Atlas 提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        let warning = match mutation {
            BattleEntryAtlasMutation::Button { .. } => ValidationIssue::info(
                "BATTLE_ENTRY_SPRITE_STORED",
                format!(
                    "{} {} 的入口按钮已保存，保留布局模板的 Alpha 轮廓和非目标像素",
                    identity.series, identity.level
                ),
            ),
            BattleEntryAtlasMutation::Title { locale, .. } => ValidationIssue::info(
                "BATTLE_ENTRY_SPRITE_STORED",
                format!(
                    "{} {} 的 {:?} 标题图片已保存，非目标像素保持不变",
                    identity.series, identity.level, locale
                ),
            ),
            BattleEntryAtlasMutation::GeneratedTitle { locale, .. } => ValidationIssue::info(
                "BATTLE_ENTRY_TITLE_GENERATED",
                format!(
                    "{} {} 的 {:?} 标题已由受信文本生成；XML、锚点与共享纹理已作为同一版本复检",
                    identity.series, identity.level, locale
                ),
            )
            .localized("campaign.entry-atlases.generation.completed")
            .message_param("series", &identity.series)
            .message_param("level", identity.level),
            BattleEntryAtlasMutation::RemoveOrphan => ValidationIssue::info(
                "BATTLE_ENTRY_ORPHAN_REMOVED",
                format!(
                    "孤立战役入口 {} {} 的按钮与六语言标题已从七份 Atlas 精确移除",
                    identity.series, identity.level
                ),
            )
            .localized("campaign.entry-atlases.cleanup.completed")
            .message_param("series", &identity.series)
            .message_param("level", identity.level),
        };
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    battle_entry_atlas_updates: edit.battle_entry_atlas_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![warning],
        })
    }

    pub(super) fn ensure_battle_entry_orphan_cleanup_safe(
        &self,
        identity: &BattlePresentationIdentity,
    ) -> Result<(), CommandError> {
        let battle = self
            .managed_resources
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| {
                battle_entry_orphan_error(
                    "BATTLE_ENTRY_ORPHAN_IDENTITY_UNVERIFIED",
                    "战役列表受管资源不存在，无法证明入口精灵已经孤立",
                    "campaign.entry-atlases.error.cleanup-identity-unverified",
                )
            })?;
        let battle = verify_imported_battle_presentation(battle)?;
        if !battle.initialized
            || battle.opaque_battle_count != 0
            || battle.source_extensions_present
        {
            return Err(battle_entry_orphan_error(
                "BATTLE_ENTRY_ORPHAN_IDENTITY_UNVERIFIED",
                "战役列表包含未建模条目或未知扩展，无法证明入口精灵没有隐藏引用",
                "campaign.entry-atlases.error.cleanup-identity-unverified",
            ));
        }
        if battle.battles.iter().any(|candidate| {
            candidate.series == identity.series && candidate.level == identity.level
        }) {
            return Err(battle_entry_orphan_error(
                "BATTLE_ENTRY_ORPHAN_BATTLELIST_REFERENCED",
                "目标入口精灵仍被当前 battlelist.xml 引用，不能作为孤立资源清理",
                "campaign.entry-atlases.error.cleanup-battlelist-reference",
            ));
        }

        let project_root = self
            .root
            .as_deref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let runtime = self.fresh_scenario_identity_report(project_root)?;
        if self.scenario_runtime_identity.as_ref() != Some(&runtime) {
            return Err(battle_entry_orphan_error(
                "BATTLE_ENTRY_ORPHAN_SOURCE_DRIFT",
                "场景运行身份库存已漂移，必须重新打开工程后再审计孤立入口",
                "campaign.entry-atlases.error.cleanup-source-drift",
            ));
        }
        if !runtime.lifecycle_ready || runtime.entries.iter().any(|entry|
            entry.status != domain::ScenarioRuntimeIdentityStatus::Verified) {
            return Err(battle_entry_orphan_error(
                "BATTLE_ENTRY_ORPHAN_IDENTITY_UNVERIFIED",
                "场景运行身份报告仍有阻断项，无法证明入口精灵没有运行时引用",
                "campaign.entry-atlases.error.cleanup-identity-unverified",
            ));
        }
        if runtime.entries.iter().any(|entry| {
            entry.mode == domain::CanonicalScenarioMode::Battle
                && entry.series.as_deref() == Some(identity.series.as_str())
                && entry.level == Some(identity.level)
        }) {
            return Err(battle_entry_orphan_error(
                "BATTLE_ENTRY_ORPHAN_RUNTIME_REFERENCED",
                "目标入口精灵仍被当前场景运行身份引用，不能作为孤立资源清理",
                "campaign.entry-atlases.error.cleanup-runtime-reference",
            ));
        }
        if self
            .history
            .entries()
            .any(|slot| slot.battle_entry_reference.references(identity))
        {
            return Err(battle_entry_orphan_error(
                "BATTLE_ENTRY_ORPHAN_HISTORY_REFERENCED",
                "活动 Undo/Redo 历史仍引用目标入口；请先建立保存点并重新打开工程再清理",
                "campaign.entry-atlases.error.cleanup-history-reference",
            ));
        }
        Ok(())
    }

    fn validate_battle_victory_targets(
        &self,
        battle: &CanonicalBattlePresentation,
    ) -> Result<(), CommandError> {
        let targeted = [
            (battle.victory_condition, battle.victory_target.as_deref(), "battle.victoryTarget"),
            (
                battle.great_victory_condition,
                battle.great_victory_target.as_deref(),
                "battle.greatVictoryTarget",
            ),
        ];
        if targeted.iter().all(|(kind, _, _)| !matches!(
            kind,
            domain::CanonicalBattleVictoryConditionType::OccupyArea
                | domain::CanonicalBattleVictoryConditionType::DefeatArmy
        )) {
            return Ok(());
        }
        let runtime = self
            .scenario_runtime_identity
            .as_ref()
            .and_then(|report| report.entries.iter().find(|entry| {
                entry.mode == domain::CanonicalScenarioMode::Battle
                    && entry.series.as_deref() == Some(battle.series.as_str())
                    && entry.level == Some(battle.level)
            }))
            .ok_or_else(|| CommandError::new(
                "BATTLE_VICTORY_TARGET_SCENARIO_MISSING",
                "无法定位该战役对应的运行时剧本，不能保存地块或兵模胜利目标",
                false,
            ).field("battle"))?;
        let resource_id = runtime.resource_id.as_deref().ok_or_else(|| CommandError::new(
            "BATTLE_VICTORY_TARGET_SCENARIO_MISSING",
            "战役运行时身份尚未绑定剧本资源",
            false,
        ).field("battle"))?;
        let descriptor = self
            .scenario_resources
            .iter()
            .find(|descriptor| descriptor.resource_id == resource_id)
            .ok_or_else(|| CommandError::new(
                "BATTLE_VICTORY_TARGET_SCENARIO_MISSING",
                "战役目标对应的剧本资源已经失效",
                false,
            ).field("battle"))?;
        let source_path = PathBuf::from(&descriptor.artifact_path);
        let scenario = self
            .imported_scenarios
            .values()
            .find(|imported| paths_refer_to_same_file(&imported.source_path, &source_path))
            .map(|imported| &imported.scenario)
            .ok_or_else(|| CommandError::new(
                "BATTLE_VICTORY_TARGET_SCENARIO_NOT_LOADED",
                format!("剧本 {} 尚未载入，不能复检胜利目标", descriptor.file_name),
                true,
            ).field("battle"))?;

        for (kind, target, field) in targeted {
            match kind {
                domain::CanonicalBattleVictoryConditionType::OccupyArea => {
                    let area_id = target
                        .and_then(|value| value.parse::<u32>().ok())
                        .ok_or_else(|| CommandError::new(
                            "INVALID_BATTLE_VICTORY_TARGET",
                            "占领目标缺少规范地块 ID",
                            false,
                        ).field(field))?;
                    if !scenario.areas.contains_key(&area_id) {
                        return Err(CommandError::new(
                            "INVALID_BATTLE_VICTORY_TARGET",
                            format!("地块 {area_id} 不在战役剧本 {} 中", scenario.file_name),
                            false,
                        ).field(field));
                    }
                }
                domain::CanonicalBattleVictoryConditionType::DefeatArmy => {
                    let target = target.ok_or_else(|| CommandError::new(
                        "INVALID_BATTLE_VICTORY_TARGET",
                        "击败兵模目标缺少实例 ID",
                        false,
                    ).field(field))?;
                    if !scenario.areas.values().any(|area| {
                        area.armies.iter().any(|army| army.instance_id == target)
                    }) {
                        return Err(CommandError::new(
                            "INVALID_BATTLE_VICTORY_TARGET",
                            format!("兵模 {target} 不在战役剧本 {} 中", scenario.file_name),
                            false,
                        ).field(field));
                    }
                }
                domain::CanonicalBattleVictoryConditionType::EliminateEnemies
                | domain::CanonicalBattleVictoryConditionType::TurnLimit => {}
            }
        }
        Ok(())
    }

    pub(super) fn mutate_battle_presentation(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        battle: CanonicalBattlePresentation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_PRESENTATION_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "战役呈现只能通过项目级受管资源修改",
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
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "战役呈现工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let before = verify_imported_battle_presentation(imported)?;
        self.validate_battle_victory_targets(&battle)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_battle_presentation_edit(
            working_copy_root,
            imported,
            &operation_id,
            &battle,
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
                        battle_presentation_updates: vec![BattlePresentationProjectUpdate {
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
            target: SemanticEditTarget::BattlePresentation {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("战役呈现提交时受管资源意外丢失"))?;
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
                    battle_presentation_updates: edit.battle_presentation_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "BATTLE_PRESENTATION_STORED",
                format!(
                    "{} {} 的 battlelist.xml 呈现字段与受管 marker 已写入受控工作副本；入口 Atlas 与跨资源新增仍按能力边界阻断",
                    battle.series, battle.level
                ),
            )],
        })
    }

    pub(super) fn mutate_battle_global_rules(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        rules: CanonicalBattleGlobalRules,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_PRESENTATION_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "战役全局规则只能通过项目级战役呈现资源修改",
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
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "战役呈现工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let before = verify_imported_battle_presentation(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_battle_global_rules_edit(
            working_copy_root,
            imported,
            &operation_id,
            rules,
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
                        battle_presentation_updates: vec![BattlePresentationProjectUpdate {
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
            target: SemanticEditTarget::BattlePresentation {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("战役全局规则提交时受管资源意外丢失"))?;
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
                    battle_presentation_updates: edit.battle_presentation_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "BATTLE_GLOBAL_RULES_STORED",
                "战役全局地图循环与维护费默认值已写入 battlelist.xml",
            )],
        })
    }

    pub(super) fn mutate_battle_panel_cover(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        identity: BattlePresentationIdentity,
        source_path: PathBuf,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_PRESENTATION_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "战役单图封面只能通过项目级战役呈现资源修改",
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
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "战役呈现工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let before = verify_imported_battle_presentation(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_battle_panel_cover_edit(
            working_copy_root,
            imported,
            &operation_id,
            &identity,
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
                        battle_presentation_updates: vec![BattlePresentationProjectUpdate {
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
            target: SemanticEditTarget::BattlePresentation {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("战役封面提交时受管资源意外丢失"))?;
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
                    battle_presentation_updates: edit.battle_presentation_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "BATTLE_PANEL_COVER_STORED",
                format!(
                    "战役 {} {} 的单图封面已生成 {}x{} WebP，并与 battlelist.xml 一起写入受控工作副本",
                    identity.series,
                    identity.level,
                    adapters::BATTLE_PANEL_COVER_WIDTH,
                    adapters::BATTLE_PANEL_COVER_HEIGHT
                ),
            )],
        })
    }

    pub(super) fn mutate_battle_music(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        slot: domain::BattleMusicSlot,
        source_path: PathBuf,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_MUSIC_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "战斗音乐只能通过项目级受管资源修改",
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
            .get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级战斗音乐工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_battle_music(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_battle_music_edit(
            working_copy_root,
            imported,
            &operation_id,
            slot,
            &source_path,
        )?;
        self.finish_battle_music_mutation(
            operation_id,
            current,
            import_id,
            before,
            before_path,
            materialized,
            ValidationIssue::info(
                "BATTLE_MUSIC_STORED",
                format!(
                    "战斗音乐槽 {} 已通过 MP3 帧结构复检并写入项目级受控工作副本",
                    slot.asset_id()
                ),
            ),
        )
    }

    pub(super) fn remove_battle_music(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        slot: Option<domain::BattleMusicSlot>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_MUSIC_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "全局背景音乐只能通过项目级受管资源修改",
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
            .get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级背景音乐工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_battle_music(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_battle_music_removal(
            working_copy_root,
            imported,
            &operation_id,
            slot,
        )?;
        let message = slot.map_or_else(
            || "四个全局背景音乐槽已全部关闭".to_owned(),
            |slot| format!("全局背景音乐槽 {} 已关闭", slot.asset_id()),
        );
        self.finish_battle_music_mutation(
            operation_id,
            current,
            import_id,
            before,
            before_path,
            materialized,
            ValidationIssue::info("BATTLE_MUSIC_DISABLED", message),
        )
    }

    pub(super) fn restore_battle_music(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_MUSIC_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "全局背景音乐只能通过项目级受管资源重置",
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
            .get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级背景音乐工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_battle_music(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_battle_music_restore(
            working_copy_root,
            imported,
            &operation_id,
        )?;
        self.finish_battle_music_mutation(
            operation_id,
            current,
            import_id,
            before,
            before_path,
            materialized,
            ValidationIssue::info(
                "BATTLE_MUSIC_RESTORED",
                "全局背景音乐已重置为打开工程时捕获的原始四首",
            ),
        )
    }

    pub(super) fn mutate_scoped_battle_music(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scope_kind: domain::BattleMusicScopeKind,
        scope_id: String,
        source_path: Option<PathBuf>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != BATTLE_MUSIC_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "独立 BGM 只能通过项目级受管资源修改",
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
            .get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级战斗音乐工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_battle_music(imported)?;
        let before_path = imported.working_copy_path.clone();
        let (materialized, warning) = if let Some(source_path) = source_path {
            (
                materialize_scoped_battle_music_edit(
                    working_copy_root,
                    imported,
                    &operation_id,
                    scope_kind,
                    &scope_id,
                    &source_path,
                )?,
                ValidationIssue::info(
                    "SCOPED_BATTLE_MUSIC_STORED",
                    format!(
                        "独立 BGM {}:{} 已通过 MP3 帧结构复检并写入受控工作副本",
                        scope_kind.asset_id(),
                        scope_id
                    ),
                ),
            )
        } else {
            (
                materialize_scoped_battle_music_removal(
                    working_copy_root,
                    imported,
                    &operation_id,
                    scope_kind,
                    &scope_id,
                )?,
                ValidationIssue::info(
                    "SCOPED_BATTLE_MUSIC_REMOVED",
                    format!(
                        "独立 BGM {}:{} 已移除，将按层级回退到上级或全局音乐",
                        scope_kind.asset_id(),
                        scope_id
                    ),
                ),
            )
        };
        self.finish_battle_music_mutation(
            operation_id,
            current,
            import_id,
            before,
            before_path,
            materialized,
            warning,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_battle_music_mutation(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        before: adapters::BattleMusicInspection,
        before_path: PathBuf,
        materialized: MaterializedBattleMusicEdit,
        warning: ValidationIssue,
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
                        battle_music_updates: vec![BattleMusicProjectUpdate {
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
            target: SemanticEditTarget::BattleMusic {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("战斗音乐提交时受管资源意外丢失"))?;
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
                    battle_music_updates: edit.battle_music_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![warning],
        })
    }

}
