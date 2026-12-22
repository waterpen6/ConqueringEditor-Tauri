use adapters::{
    encode_scenario_dialogues_state, encode_string_table_updates, inspect_string_tables,
    load_verified_scenario_xml_working_copy, refresh_scenario_xml_contract,
};
use domain::{
    CanonicalBattleDialogue, CommandError, CommandResult, StringTableValuePatch, ValidationIssue,
};
use storage::{prepare_derived_working_copy_batch, write_atomic};

use super::{
    change_set_with_updates, increment_revision, reserved_campaign_card_metadata_key,
    validate_battle_dialogues, validate_import_id, validate_scenario_id,
    verify_imported_string_tables, ChangeSet, ChangeSetUpdates, ImportedStringTables,
    ProjectSummary, RelatedStringTableEdit, ScenarioDialogueUpdate, SemanticEdit,
    SemanticEditTarget, WorkspaceService, STRING_TABLES_IMPORT_ID,
};

const SCENARIO_MEMBER: &str = "scenario-dialogues";
const STRING_TABLES_MEMBER: &str = "string-tables";

impl WorkspaceService {
    pub(super) fn replace_scenario_dialogues_and_localizations(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_id: String,
        dialogues: Vec<CanonicalBattleDialogue>,
        localization_updates: Vec<StringTableValuePatch>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        validate_scenario_id(&scenario_id)?;
        validate_battle_dialogues(&dialogues)?;
        if localization_updates
            .iter()
            .any(|update| reserved_campaign_card_metadata_key(&update.key))
        {
            return Err(CommandError::new(
                "STRING_TABLE_KEY_OWNED_BY_CAMPAIGN_CARDS",
                "战役卡标题、时间和文字模式键由战役卡组合模块独占；请在战役卡面板修改",
                false,
            )
            .field("localizationUpdates"));
        }

        let imported_scenario = self
            .imported_scenarios
            .get(&import_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        if imported_scenario.scenario.id != scenario_id {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO",
                "场景 ID 与导入工作副本不一致",
                false,
            )
            .field("scenarioId"));
        }

        let dialogue_changed = imported_scenario.scenario.dialogues != dialogues;
        if localization_updates.is_empty() {
            return self.replace_scenario_dialogues(
                operation_id,
                current,
                import_id,
                scenario_id,
                dialogues,
            );
        }

        let imported_strings = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级字符串表工作副本不存在或已失效",
                    false,
                )
                .field("localizationUpdates")
            })?;
        let string_before = verify_imported_string_tables(&imported_strings)?;
        let encoded_strings = encode_string_table_updates(
            &imported_strings.working_copy_path,
            &string_before.contract,
            &localization_updates,
        )?;
        let string_changed = !encoded_strings.changed_files.is_empty();

        if !dialogue_changed {
            return self.mutate_string_tables(
                operation_id,
                current,
                STRING_TABLES_IMPORT_ID.into(),
                localization_updates,
            );
        }
        if !string_changed {
            return self.replace_scenario_dialogues(
                operation_id,
                current,
                import_id,
                scenario_id,
                dialogues,
            );
        }

        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let scenario_before = load_verified_scenario_xml_working_copy(
            &imported_scenario.working_copy_path,
            &imported_scenario.contract,
        )?;
        if scenario_before != imported_scenario.scenario {
            return Err(working_copy_error(
                "场景对话工作副本的磁盘内容与注册状态不一致",
            ));
        }

        let dialogue_state = encode_scenario_dialogues_state(
            &imported_scenario.working_copy_path,
            &imported_scenario.contract,
            &dialogues,
        )?;
        let sources = [
            (SCENARIO_MEMBER, imported_scenario.working_copy_path.as_path()),
            (
                STRING_TABLES_MEMBER,
                imported_strings.working_copy_path.as_path(),
            ),
        ];
        let transaction = prepare_derived_working_copy_batch(
            &sources,
            &working_copy_root.join("transactions"),
            &operation_id,
        )?;

        let scenario_staging = transaction.staging_member(SCENARIO_MEMBER)?;
        write_atomic(
            &scenario_staging.join(&dialogue_state.relative_path),
            &dialogue_state.bytes,
        )?;
        let scenario_after_contract =
            refresh_scenario_xml_contract(&scenario_staging, &imported_scenario.contract)?;
        let scenario_after =
            load_verified_scenario_xml_working_copy(&scenario_staging, &scenario_after_contract)?;
        let mut expected_scenario_after = scenario_before.clone();
        expected_scenario_after.dialogues.clone_from(&dialogues);
        if scenario_after != expected_scenario_after {
            return Err(working_copy_error(
                "对话与字符串表批事务修改了目标对话以外的场景状态",
            ));
        }

        let string_staging = transaction.staging_member(STRING_TABLES_MEMBER)?;
        for state in &encoded_strings.changed_files {
            write_atomic(&string_staging.join(&state.relative_path), &state.bytes)?;
        }
        let string_after = inspect_string_tables(&string_staging)?;
        if string_after != encoded_strings.inspection {
            return Err(working_copy_error(
                "对话与字符串表批事务的多语言结果与确定性改写状态不一致",
            ));
        }

        self.verify_dialogue_transaction_sources(
            &import_id,
            &imported_scenario,
            &scenario_before,
            &imported_strings,
            &string_before,
        )?;

        let next_revision = increment_revision(current.revision)?;
        let committed = transaction.commit()?;
        let scenario_after_path = committed.member(SCENARIO_MEMBER)?.to_path_buf();
        let string_after_path = committed.member(STRING_TABLES_MEMBER)?.to_path_buf();
        let related_string_tables = RelatedStringTableEdit {
            before_working_copy_path: imported_strings.working_copy_path.clone(),
            after_working_copy_path: string_after_path.clone(),
            before: Box::new(string_before),
            after: Box::new(string_after.clone()),
        };
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::ScenarioDialogues {
                scenario_id: scenario_id.clone(),
                before_contract: imported_scenario.contract,
                after_contract: scenario_after_contract.clone(),
                before: scenario_before.dialogues.into_boxed_slice(),
                after: dialogues.clone().into_boxed_slice(),
                related_string_tables: Some(Box::new(related_string_tables)),
            },
            before_working_copy_path: imported_scenario.working_copy_path,
            after_working_copy_path: scenario_after_path.clone(),
        };

        let imported = self
            .imported_scenarios
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("对话批事务提交时场景注册信息意外丢失"))?;
        imported.working_copy_path = scenario_after_path;
        imported.contract = scenario_after_contract;
        imported.scenario = scenario_after;
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("对话批事务提交时字符串表注册信息意外丢失"))?;
        imported.working_copy_path = string_after_path;
        imported.inspection = string_after;

        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = scenario_id.clone();
        self.summary = Some(next.clone());
        self.pending_batch_adoptions
            .insert(operation_id.clone(), committed);

        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    scenario_dialogue_updates: vec![ScenarioDialogueUpdate {
                        import_id,
                        scenario_id,
                        dialogues,
                    }],
                    string_table_updates: edit.string_table_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "SCENARIO_DIALOGUES_AND_LOCALIZATIONS_UPDATED",
                "场景对话与多语言文本已通过同一批事务写入受控工作副本",
            )],
        })
    }

    fn verify_dialogue_transaction_sources(
        &self,
        import_id: &str,
        expected_scenario: &super::ImportedScenario,
        expected_scenario_state: &domain::CanonicalScenario,
        expected_strings: &ImportedStringTables,
        expected_string_state: &adapters::StringTableInspection,
    ) -> Result<(), CommandError> {
        let registered_scenario = self.imported_scenarios.get(import_id).ok_or_else(|| {
            working_copy_error("对话批事务提交前场景工作副本已经失效")
        })?;
        let actual_scenario = load_verified_scenario_xml_working_copy(
            &registered_scenario.working_copy_path,
            &registered_scenario.contract,
        )?;
        if registered_scenario.working_copy_path != expected_scenario.working_copy_path
            || registered_scenario.contract != expected_scenario.contract
            || &actual_scenario != expected_scenario_state
        {
            return Err(working_copy_error(
                "对话批事务提交前场景来源已经变化",
            ));
        }

        let registered_strings = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .ok_or_else(|| working_copy_error("对话批事务提交前字符串表工作副本已经失效"))?;
        let actual_strings = verify_imported_string_tables(registered_strings)?;
        if registered_strings.working_copy_path != expected_strings.working_copy_path
            || &actual_strings != expected_string_state
        {
            return Err(working_copy_error(
                "对话批事务提交前字符串表来源已经变化",
            ));
        }
        Ok(())
    }
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}
