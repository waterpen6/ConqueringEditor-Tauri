use super::*;

impl WorkspaceService {
    pub(super) fn mutate_conquest_global_rules(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        rules: CanonicalScenarioGlobalRules,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.mutate_conquest_list(
            operation_id,
            current,
            import_id,
            "征服全局规则只能通过项目级征服列表资源修改",
            |working_copy_root, imported, operation_id| {
                materialize_conquest_global_rules_edit(
                    working_copy_root,
                    imported,
                    operation_id,
                    rules,
                )
            },
            "CONQUEST_GLOBAL_RULES_STORED",
            "征服全局维护费默认值已写入 conquestlist.xml",
        )
    }

    pub(super) fn mutate_conquest_display_order(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        display_index: u32,
        display_order: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.mutate_conquest_list(
            operation_id,
            current,
            import_id,
            "征服显示顺序只能通过项目级征服列表资源修改",
            |working_copy_root, imported, operation_id| {
                materialize_conquest_display_order_edit(
                    working_copy_root,
                    imported,
                    operation_id,
                    display_index,
                    display_order,
                )
            },
            "CONQUEST_DISPLAY_ORDER_STORED",
            "征服显示顺序已写入 conquestlist.xml，游戏入口将按该顺序解析",
        )
    }

    pub(super) fn mutate_conquest_country_select_style(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        display_index: u32,
        style: CanonicalConquestCountrySelectStyle,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        self.mutate_conquest_list(
            operation_id,
            current,
            import_id,
            "征服选国页面样式只能通过项目级征服列表资源修改",
            |working_copy_root, imported, operation_id| {
                materialize_conquest_country_select_style_edit(
                    working_copy_root,
                    imported,
                    operation_id,
                    display_index,
                    style,
                )
            },
            "CONQUEST_COUNTRY_SELECT_STYLE_STORED",
            "征服选国页面样式已写入 conquestlist.xml",
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn mutate_conquest_list<F>(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        invalid_import_message: &str,
        materialize: F,
        warning_code: &str,
        warning_message: &str,
    ) -> Result<CommandResult<ChangeSet>, CommandError>
    where
        F: FnOnce(
            &Path,
            &ImportedConquestList,
            &str,
        ) -> Result<crate::conquest_list::MaterializedConquestListEdit, CommandError>,
    {
        validate_import_id(&import_id)?;
        if import_id != CONQUEST_LIST_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                invalid_import_message,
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
            .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "征服列表工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let before = verify_imported_conquest_list(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize(working_copy_root, imported, &operation_id)?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        conquest_list_updates: vec![ConquestListProjectUpdate {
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
            target: SemanticEditTarget::ConquestList {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("征服列表提交时受管资源意外丢失"))?;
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
                    conquest_list_updates: edit.conquest_list_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                warning_code,
                warning_message,
            )],
        })
    }
}
