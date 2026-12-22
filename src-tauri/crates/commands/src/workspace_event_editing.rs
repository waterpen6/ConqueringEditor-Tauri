use super::*;

impl WorkspaceService {
    pub(super) fn create_event_document(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        states: Vec<EventScenarioState>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        if states.is_empty() || states.len() > 128 {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "首次创建事件文档时，剧本绑定数量必须在 1 到 128 之间",
                false,
            )
            .field("states"));
        }
        if !self.imported_event_documents.is_empty() {
            return Err(CommandError::new(
                "EVENT_DOCUMENT_ALREADY_REGISTERED",
                "当前工作区已经存在受控事件文档",
                false,
            ));
        }
        let next_revision = increment_revision(current.revision)?;

        let source_path = self
            .root
            .as_deref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?
            .join("app/src/main/assets/scenario_events.xml");
        match fs::symlink_metadata(&source_path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(CommandError::new(
                    "READ_FAILED",
                    format!("无法检查事件文档目标：{error}"),
                    true,
                ))
            }
            Ok(_) => {
                return Err(CommandError::new(
                    "EVENT_DOCUMENT_ALREADY_EXISTS",
                    "工程内已经存在 scenario_events.xml，请重新打开工程后编辑该文档",
                    true,
                ))
            }
        }

        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let import_id = operation_id.clone();
        let imports_root = working_copy_root.join("imports");
        let before_transaction = prepare_working_copy(&imports_root, &import_id)?;
        write_atomic(
            &before_transaction.staging_root().join("scenario_events.xml"),
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<scenarioEvents/>\n",
        )?;
        let before_inspection = inspect_scenario_events_xml(
            &before_transaction.staging_root().join("scenario_events.xml"),
        )?;
        let before_contract = before_inspection.contract;
        let before_document = before_inspection.document;
        let before_popup_layout = before_inspection.popup_layout;
        let before_path = before_transaction.commit()?;

        let replacements = states
            .into_iter()
            .enumerate()
            .map(|(index, state)| {
                let source_index = u32::try_from(index).map_err(|_| {
                    CommandError::new(
                        "LIMIT_EXCEEDED",
                        "事件场景绑定来源索引超过运行时安全上限",
                        false,
                    )
                })?;
                materialize_event_scenario(None, source_index, state)
            })
            .collect::<Result<Vec<_>, CommandError>>()?;
        let state_file =
            encode_event_scenario_append_batch(&before_path, &before_contract, &replacements)?;
        let versions_root = working_copy_root.join("versions").join(&import_id);
        let after_transaction =
            prepare_derived_working_copy(&before_path, &versions_root, &operation_id)?;
        write_atomic(
            &after_transaction
                .staging_root()
                .join(&state_file.relative_path),
            &state_file.bytes,
        )?;
        let after_contract = refresh_scenario_events_xml_contract(
            after_transaction.staging_root(),
            &before_contract,
        )?;
        let after_inspection = load_verified_scenario_events_xml_inspection(
            after_transaction.staging_root(),
            &after_contract,
        )?;
        let after_document = after_inspection.document;
        let after_popup_layout = after_inspection.popup_layout;
        if after_popup_layout != before_popup_layout
            || after_document.scenarios.len() != replacements.len()
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "首次创建事件文档后的派生状态与目标不一致",
                false,
            ));
        }
        for (index, expected) in replacements.iter().enumerate() {
            if !after_document
                .scenarios
                .get(index)
                .is_some_and(|actual| event_scenario_matches_state(actual, expected))
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "首次创建事件文档后的剧本绑定与目标状态不一致",
                    false,
                ));
            }
        }

        let semantic_issues = validate_scenario_event_bundle(
            &after_document,
            &after_contract,
            after_popup_layout.as_ref(),
        );
        let error_count = semantic_issues
            .iter()
            .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
            .count();
        let after_path = after_transaction.commit()?;
        self.imported_event_documents.insert(
            import_id.clone(),
            ImportedEventDocument {
                source_path: source_path.clone(),
                working_copy_path: before_path.clone(),
                saved_working_copy_path: before_path.clone(),
                deployed_working_copy_path: before_path.clone(),
                source_baseline_sha256: None,
                contract: before_contract.clone(),
                document: before_document.clone(),
                popup_layout: before_popup_layout.clone(),
            },
        );
        self.capture_imported_event_reset_baselines(&import_id);

        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::EventDocument {
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before_document),
                after: Box::new(after_document.clone()),
                before_popup_layout: before_popup_layout.map(Box::new),
                after_popup_layout: after_popup_layout.clone().map(Box::new),
                affected_asset: None,
                affected_trigger: None,
            },
            before_working_copy_path: before_path.clone(),
            after_working_copy_path: after_path.clone(),
        };
        let imported = self
            .imported_event_documents
            .get_mut(&import_id)
            .ok_or_else(|| CommandError::internal("首次创建事件文档时注册信息意外丢失"))?;
        imported.working_copy_path = after_path.clone();
        imported.contract = after_contract.clone();
        imported.document = after_document.clone();
        imported.popup_layout = after_popup_layout.clone();
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = replacements
            .last()
            .map(CanonicalEventScenario::display_key)
            .unwrap_or_else(|| "事件工作区".into());
        self.summary = Some(next.clone());
        let preview = ImportPreview {
            import_id: import_id.clone(),
            artifact_path: source_path.to_string_lossy().into_owned(),
            artifact_kind: "remake-scenario-events-xml".into(),
            working_copy_path: after_path.to_string_lossy().into_owned(),
            map_ids: Vec::new(),
            grid_sizes: Vec::new(),
            map_count: 0,
            maps: Vec::new(),
            scenario: None,
            scenario_world_wrap_eligibility: None,
            scenario_area_enable_state: None,
            scenario_events: Some(after_document),
            event_assets: after_contract.assets,
            event_popup_layout: after_popup_layout,
            migration_report: None,
            capabilities: event_capabilities(),
        };
        let warnings = if error_count == 0 {
            vec![ValidationIssue::info(
                "SCENARIO_EVENTS_DOCUMENT_CREATED",
                "已创建事件文档工作副本；部署后才会写入工程 assets 目录",
            )]
        } else {
            vec![ValidationIssue::warning(
                "SCENARIO_EVENTS_DRAFT_INVALID",
                format!(
                    "事件文档已创建，但仍有 {error_count} 项阻断错误；校验通过前禁止导出"
                ),
            )]
        };
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    event_artifact_updates: vec![preview],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings,
        })
    }

    pub(super) fn set_event_trigger(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_index: u32,
        event_index: u32,
        rules: CanonicalEventTriggerRules,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let (state, affected_trigger) = {
            let imported = self
                .imported_event_documents
                .get(&import_id)
                .ok_or_else(|| {
                    CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                        .field("importId")
                })?;
            let verified = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.document != imported.document
                || verified.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件工作副本的磁盘模型与内存模型不一致",
                    false,
                ));
            }
            let scenario = imported
                .document
                .scenarios
                .get(scenario_index as usize)
                .ok_or_else(|| {
                    CommandError::new(
                        "UNKNOWN_EVENT_SCENARIO",
                        format!("事件场景绑定 {scenario_index} 不存在或已经失效"),
                        false,
                    )
                    .field("scenarioIndex")
                })?;
            let event = scenario.events.get(event_index as usize).ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_EVENT",
                    format!("事件 {event_index} 不存在或已经失效"),
                    false,
                )
                .field("eventIndex")
            })?;
            if event.extension_locked {
                return Err(CommandError::new(
                    "EVENT_EXTENSION_LOCKED",
                    "该事件含有未建模 XML 扩展，必须通过扩展专用编辑器修改触发器",
                    false,
                )
                .field("eventIndex"));
            }
            let before_rules = parse_event_trigger_rules(
                &event.attributes,
                &event.trigger_attributes,
            )?;
            let next_trigger_attributes = encode_event_trigger_state(
                &event.attributes,
                &event.trigger_attributes,
                &rules,
            )?;
            let mut next_scenario = scenario.clone();
            let next_event = &mut next_scenario.events[event_index as usize];
            next_event.trigger_attributes = next_trigger_attributes;
            next_event.normalize_routing();
            let after_rules = parse_event_trigger_rules(
                &next_event.attributes,
                &next_event.trigger_attributes,
            )?;
            if after_rules != rules {
                return Err(CommandError::new(
                    "TRIGGER_NORMALIZATION_CONFLICT",
                    "目标规则与事件路由约束冲突，归一化后无法保持原语义",
                    false,
                )
                .field("rules"));
            }
            if before_rules == after_rules {
                return Ok(CommandResult {
                    operation_id,
                    revision: current.revision,
                    value: change_set(&current, Vec::new(), Vec::new()),
                    warnings: Vec::new(),
                });
            }
            let state = EventScenarioState {
                attributes: next_scenario.attributes,
                events: next_scenario.events,
            };
            let affected_trigger = EventTriggerEditIdentity {
                scenario_index,
                event_index,
                event_id: event.id().to_owned(),
                before: before_rules,
                after: after_rules,
            };
            (state, affected_trigger)
        };
        self.replace_event_scenario(
            operation_id,
            current,
            import_id,
            Some(scenario_index),
            Some(state),
            Some(affected_trigger),
        )
    }

    pub(super) fn replace_event_scenario(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        scenario_index: Option<u32>,
        state: Option<EventScenarioState>,
        affected_trigger: Option<EventTriggerEditIdentity>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if scenario_index.is_none() && state.is_none() {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "新增事件场景绑定时必须提供 state",
                false,
            )
            .field("state"));
        }
        let (before_path, before_contract, before_document, before_popup_layout) = {
            let imported = self
                .imported_event_documents
                .get(&import_id)
                .ok_or_else(|| {
                    CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                        .field("importId")
                })?;
            let verified = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.document != imported.document
                || verified.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件工作副本的磁盘模型与内存模型不一致",
                    false,
                ));
            }
            (
                imported.working_copy_path.clone(),
                imported.contract.clone(),
                imported.document.clone(),
                imported.popup_layout.clone(),
            )
        };
        let before_scenario = scenario_index
            .map(|index| {
                before_document
                    .scenarios
                    .get(index as usize)
                    .ok_or_else(|| {
                        CommandError::new(
                            "UNKNOWN_EVENT_SCENARIO",
                            format!("事件场景绑定 {index} 不存在或已经失效"),
                            false,
                        )
                        .field("scenarioIndex")
                    })
            })
            .transpose()?;
        let replacement = state
            .map(|state| {
                materialize_event_scenario(
                    before_scenario,
                    scenario_index.unwrap_or(before_document.scenarios.len() as u32),
                    state,
                )
            })
            .transpose()?;
        if before_scenario.is_some_and(|before| replacement.as_ref() == Some(before)) {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_event_scenario_state(
            &before_path,
            &before_contract,
            scenario_index,
            replacement.as_ref(),
        )?;
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(&import_id);
        let transaction =
            prepare_derived_working_copy(&before_path, &versions_root, &operation_id)?;
        write_atomic(
            &transaction.staging_root().join(&state_file.relative_path),
            &state_file.bytes,
        )?;
        let after_contract =
            refresh_scenario_events_xml_contract(transaction.staging_root(), &before_contract)?;
        let after_inspection = load_verified_scenario_events_xml_inspection(
            transaction.staging_root(),
            &after_contract,
        )?;
        let after_document = after_inspection.document;
        let after_popup_layout = after_inspection.popup_layout;
        if after_popup_layout != before_popup_layout {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件场景事务意外改变了弹窗布局语义",
                false,
            ));
        }
        match (scenario_index, replacement.as_ref()) {
            (Some(index), Some(expected)) => {
                if !after_document
                    .scenarios
                    .get(index as usize)
                    .is_some_and(|actual| event_scenario_matches_state(actual, expected))
                {
                    return Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "事件派生工作副本与目标场景状态不一致",
                        false,
                    ));
                }
            }
            (Some(_), None) => {
                if after_document.scenarios.len() + 1 != before_document.scenarios.len() {
                    return Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "事件场景绑定删除数量不一致",
                        false,
                    ));
                }
            }
            (None, Some(expected)) => {
                if !after_document
                    .scenarios
                    .last()
                    .is_some_and(|actual| event_scenario_matches_state(actual, expected))
                {
                    return Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "新增事件场景绑定的派生状态不一致",
                        false,
                    ));
                }
            }
            (None, None) => unreachable!("前面已经拒绝无目标的新增命令"),
        }

        let semantic_issues = validate_scenario_event_bundle(
            &after_document,
            &after_contract,
            after_popup_layout.as_ref(),
        );
        let error_count = semantic_issues
            .iter()
            .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
            .count();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::EventDocument {
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before_document),
                after: Box::new(after_document.clone()),
                before_popup_layout: before_popup_layout.map(Box::new),
                after_popup_layout: after_popup_layout.clone().map(Box::new),
                affected_asset: None,
                affected_trigger: affected_trigger.map(Box::new),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        {
            let imported = self
                .imported_event_documents
                .get_mut(&import_id)
                .ok_or_else(|| CommandError::internal("事件提交时工作副本注册信息意外丢失"))?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.document = after_document.clone();
            imported.popup_layout = after_popup_layout;
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = replacement
            .as_ref()
            .map(CanonicalEventScenario::display_key)
            .unwrap_or_else(|| "事件工作区".into());
        self.summary = Some(next.clone());
        let warnings = if error_count == 0 {
            vec![ValidationIssue::info(
                "SCENARIO_EVENTS_SEMANTICALLY_VALID",
                "事件场景修改已通过当前 WC2 运行时语义校验",
            )]
        } else {
            vec![ValidationIssue::warning(
                "SCENARIO_EVENTS_DRAFT_INVALID",
                format!(
                    "事件草稿已安全写入工作副本，但仍有 {error_count} 项阻断错误；校验通过前禁止导出"
                ),
            )]
        };
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    event_document_updates: vec![EventDocumentUpdate {
                        import_id,
                        document: after_document,
                    }],
                    event_trigger_updates: edit.event_trigger_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings,
        })
    }

    pub(super) fn append_event_scenarios(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        states: Vec<EventScenarioState>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if states.is_empty() || states.len() > 128 {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "批量新增事件场景绑定数量必须在 1 到 128 之间",
                false,
            )
            .field("states"));
        }
        let (before_path, before_contract, before_document, before_popup_layout) = {
            let imported = self
                .imported_event_documents
                .get(&import_id)
                .ok_or_else(|| {
                    CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                        .field("importId")
                })?;
            let verified = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.document != imported.document
                || verified.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件工作副本的磁盘模型与内存模型不一致",
                    false,
                ));
            }
            (
                imported.working_copy_path.clone(),
                imported.contract.clone(),
                imported.document.clone(),
                imported.popup_layout.clone(),
            )
        };
        let start_index = u32::try_from(before_document.scenarios.len()).map_err(|_| {
            CommandError::new(
                "LIMIT_EXCEEDED",
                "事件场景绑定数量超过运行时安全上限",
                false,
            )
        })?;
        let replacements = states
            .into_iter()
            .enumerate()
            .map(|(offset, state)| {
                let offset = u32::try_from(offset).map_err(|_| {
                    CommandError::new(
                        "LIMIT_EXCEEDED",
                        "事件场景绑定批次索引超过运行时安全上限",
                        false,
                    )
                })?;
                let source_index = start_index.checked_add(offset).ok_or_else(|| {
                    CommandError::new(
                        "LIMIT_EXCEEDED",
                        "事件场景绑定来源索引超过运行时安全上限",
                        false,
                    )
                })?;
                materialize_event_scenario(None, source_index, state)
            })
            .collect::<Result<Vec<_>, CommandError>>()?;

        let next_revision = increment_revision(current.revision)?;
        let state_file = encode_event_scenario_append_batch(
            &before_path,
            &before_contract,
            &replacements,
        )?;
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(&import_id);
        let transaction =
            prepare_derived_working_copy(&before_path, &versions_root, &operation_id)?;
        write_atomic(
            &transaction.staging_root().join(&state_file.relative_path),
            &state_file.bytes,
        )?;
        let after_contract =
            refresh_scenario_events_xml_contract(transaction.staging_root(), &before_contract)?;
        let after_inspection = load_verified_scenario_events_xml_inspection(
            transaction.staging_root(),
            &after_contract,
        )?;
        let after_document = after_inspection.document;
        let after_popup_layout = after_inspection.popup_layout;
        if after_popup_layout != before_popup_layout {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件场景批量事务意外改变了弹窗布局语义",
                false,
            ));
        }
        if after_document.scenarios.len() != before_document.scenarios.len() + replacements.len() {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件场景批量事务的新增数量不一致",
                false,
            ));
        }
        for (offset, expected) in replacements.iter().enumerate() {
            let index = before_document.scenarios.len() + offset;
            if !after_document
                .scenarios
                .get(index)
                .is_some_and(|actual| event_scenario_matches_state(actual, expected))
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件场景批量事务与目标状态不一致",
                    false,
                ));
            }
        }

        let semantic_issues = validate_scenario_event_bundle(
            &after_document,
            &after_contract,
            after_popup_layout.as_ref(),
        );
        let error_count = semantic_issues
            .iter()
            .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
            .count();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::EventDocument {
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before_document),
                after: Box::new(after_document.clone()),
                before_popup_layout: before_popup_layout.map(Box::new),
                after_popup_layout: after_popup_layout.clone().map(Box::new),
                affected_asset: None,
                affected_trigger: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        {
            let imported = self
                .imported_event_documents
                .get_mut(&import_id)
                .ok_or_else(|| CommandError::internal("事件批量提交时工作副本注册信息意外丢失"))?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.document = after_document.clone();
            imported.popup_layout = after_popup_layout;
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = replacements
            .last()
            .map(CanonicalEventScenario::display_key)
            .unwrap_or_else(|| "事件工作区".into());
        self.summary = Some(next.clone());
        let warnings = if error_count == 0 {
            vec![ValidationIssue::info(
                "SCENARIO_EVENTS_SEMANTICALLY_VALID",
                format!("{} 个事件场景绑定已通过当前 WC2 运行时语义校验", replacements.len()),
            )]
        } else {
            vec![ValidationIssue::warning(
                "SCENARIO_EVENTS_DRAFT_INVALID",
                format!(
                    "事件草稿已安全写入工作副本，但仍有 {error_count} 项阻断错误；校验通过前禁止导出"
                ),
            )]
        };
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    event_document_updates: vec![EventDocumentUpdate {
                        import_id,
                        document: after_document,
                    }],
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn put_event_asset(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        source_path: String,
        target_path: String,
        replace: bool,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if source_path.trim().is_empty() || source_path != source_path.trim() {
            return Err(CommandError::new(
                "INVALID_COMMAND",
                "事件资产源路径不能为空或包含首尾空白",
                false,
            )
            .field("sourcePath"));
        }
        let target_path =
            normalize_event_asset_path(&target_path).map_err(|error| error.field("targetPath"))?;
        if target_path == EVENT_POPUP_LAYOUT_PATH {
            return Err(CommandError::new(
                "DEDICATED_COMMAND_REQUIRED",
                "event_popup/layout.json 只能通过弹窗布局语义命令修改",
                false,
            )
            .field("targetPath"));
        }
        let (asset, bytes) =
            read_external_scenario_event_asset(Path::new(&source_path), &target_path)
                .map_err(|error| error.field("sourcePath"))?;
        let (before_path, before_contract, before_document, before_popup_layout) = {
            let imported = self
                .imported_event_documents
                .get(&import_id)
                .ok_or_else(|| {
                    CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                        .field("importId")
                })?;
            let verified = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.document != imported.document
                || verified.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件工作副本的磁盘模型与内存模型不一致",
                    false,
                ));
            }
            (
                imported.working_copy_path.clone(),
                imported.contract.clone(),
                imported.document.clone(),
                imported.popup_layout.clone(),
            )
        };
        if let Some(existing) = before_contract
            .assets
            .iter()
            .find(|candidate| candidate.relative_path == target_path)
        {
            if existing == &asset {
                return Ok(CommandResult {
                    operation_id,
                    revision: current.revision,
                    value: change_set(&current, Vec::new(), Vec::new()),
                    warnings: Vec::new(),
                });
            }
            if !replace {
                return Err(CommandError::new(
                    "EVENT_ASSET_EXISTS",
                    format!("事件资产已存在，必须显式确认替换：{target_path}"),
                    false,
                )
                .field("replace"));
            }
        }

        self.commit_event_asset_mutation(
            operation_id,
            current,
            import_id,
            target_path.clone(),
            before_path,
            before_contract,
            before_document,
            before_popup_layout,
            move |staging_root| {
                let target = event_asset_path(staging_root, &target_path)?;
                write_atomic(&target, &bytes)
            },
            "EVENT_ASSET_STORED",
            "事件资产已进入 SHA-256 锁定的受控工作副本",
        )
    }

    pub(super) fn remove_event_asset(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        target_path: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let target_path =
            normalize_event_asset_path(&target_path).map_err(|error| error.field("targetPath"))?;
        if target_path == EVENT_POPUP_LAYOUT_PATH {
            return Err(CommandError::new(
                "DEDICATED_COMMAND_REQUIRED",
                "event_popup/layout.json 不能通过通用资产命令删除",
                false,
            )
            .field("targetPath"));
        }
        let (before_path, before_contract, before_document, before_popup_layout) = {
            let imported = self
                .imported_event_documents
                .get(&import_id)
                .ok_or_else(|| {
                    CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                        .field("importId")
                })?;
            let verified = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.document != imported.document
                || verified.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件工作副本的磁盘模型与内存模型不一致",
                    false,
                ));
            }
            (
                imported.working_copy_path.clone(),
                imported.contract.clone(),
                imported.document.clone(),
                imported.popup_layout.clone(),
            )
        };
        if !before_contract
            .assets
            .iter()
            .any(|asset| asset.relative_path == target_path)
        {
            return Err(CommandError::new(
                "UNKNOWN_EVENT_ASSET",
                format!("事件资产不存在或已经失效：{target_path}"),
                false,
            )
            .field("targetPath"));
        }
        let references =
            referenced_event_asset_paths(&before_document, before_popup_layout.as_ref());
        if references.contains(&target_path) {
            return Err(CommandError::new(
                "EVENT_ASSET_REFERENCED",
                format!("事件资产仍被事件或弹窗布局引用，不能删除：{target_path}"),
                false,
            )
            .field("targetPath"));
        }

        self.commit_event_asset_mutation(
            operation_id,
            current,
            import_id,
            target_path.clone(),
            before_path,
            before_contract,
            before_document,
            before_popup_layout,
            move |staging_root| {
                let target = event_asset_path(staging_root, &target_path)?;
                fs::remove_file(&target).map_err(|error| {
                    CommandError::new(
                        "WRITE_FAILED",
                        format!("无法从派生工作副本删除事件资产：{error}"),
                        true,
                    )
                })
            },
            "EVENT_ASSET_REMOVED",
            "未被引用的事件资产已从受控工作副本删除",
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn commit_event_asset_mutation<F>(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        target_path: String,
        before_path: PathBuf,
        before_contract: ScenarioEventsXmlContract,
        before_document: CanonicalScenarioEvents,
        before_popup_layout: Option<CanonicalEventPopupLayout>,
        mutation: F,
        warning_code: &str,
        warning_message: &str,
    ) -> Result<CommandResult<ChangeSet>, CommandError>
    where
        F: FnOnce(&Path) -> Result<(), CommandError>,
    {
        let next_revision = increment_revision(current.revision)?;
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(&import_id);
        let transaction =
            prepare_derived_working_copy(&before_path, &versions_root, &operation_id)?;
        mutation(transaction.staging_root())?;
        let after_contract =
            refresh_scenario_events_xml_contract(transaction.staging_root(), &before_contract)?;
        let after_inspection = load_verified_scenario_events_xml_inspection(
            transaction.staging_root(),
            &after_contract,
        )?;
        let after_document = after_inspection.document;
        let after_popup_layout = after_inspection.popup_layout;
        if after_document != before_document {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件资产事务意外改变了 scenario_events.xml 语义",
                false,
            ));
        }
        if after_contract.assets == before_contract.assets {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件资产事务未产生预期库存变化",
                false,
            ));
        }
        if after_popup_layout != before_popup_layout {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "通用事件资产事务意外改变了弹窗布局语义",
                false,
            ));
        }
        let semantic_issues = validate_scenario_event_bundle(
            &after_document,
            &after_contract,
            after_popup_layout.as_ref(),
        );
        let remaining_errors = semantic_issues
            .iter()
            .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
            .count();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::EventDocument {
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before_document),
                after: Box::new(after_document.clone()),
                before_popup_layout: before_popup_layout.map(Box::new),
                after_popup_layout: after_popup_layout.clone().map(Box::new),
                affected_asset: Some(target_path.clone()),
                affected_trigger: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        {
            let imported = self
                .imported_event_documents
                .get_mut(&import_id)
                .ok_or_else(|| CommandError::internal("事件资产提交时工作副本注册信息意外丢失"))?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.document = after_document;
            imported.popup_layout = after_popup_layout;
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = format!("事件资产 {target_path}");
        self.summary = Some(next.clone());
        let mut warnings = vec![ValidationIssue::info(warning_code, warning_message)];
        if remaining_errors > 0 {
            warnings.push(ValidationIssue::warning(
                "SCENARIO_EVENTS_DRAFT_INVALID",
                format!("事件资产事务已提交，但事件工作副本仍有 {remaining_errors} 项阻断错误"),
            ));
        }
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    event_document_updates: edit.event_document_update(true),
                    event_asset_updates: edit.event_asset_update(true),
                    event_popup_layout_updates: edit.event_popup_layout_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings,
        })
    }

    pub(super) fn replace_event_popup_layout(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mut layout: CanonicalEventPopupLayout,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        let encoded = encode_event_popup_layout(&layout).map_err(|error| error.field("layout"))?;
        layout.migrated_from = None;
        let (before_path, before_contract, before_document, before_popup_layout) = {
            let imported = self
                .imported_event_documents
                .get(&import_id)
                .ok_or_else(|| {
                    CommandError::new("UNKNOWN_IMPORT", "事件工作副本不存在或已失效", false)
                        .field("importId")
                })?;
            let verified = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.document != imported.document
                || verified.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    "事件工作副本的磁盘模型与内存模型不一致",
                    false,
                ));
            }
            (
                imported.working_copy_path.clone(),
                imported.contract.clone(),
                imported.document.clone(),
                imported.popup_layout.clone(),
            )
        };
        if before_popup_layout.as_ref() == Some(&layout) {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let versions_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("versions")
            .join(&import_id);
        let transaction =
            prepare_derived_working_copy(&before_path, &versions_root, &operation_id)?;
        let target = event_asset_path(transaction.staging_root(), EVENT_POPUP_LAYOUT_PATH)?;
        write_atomic(&target, &encoded)?;
        let after_contract =
            refresh_scenario_events_xml_contract(transaction.staging_root(), &before_contract)?;
        let after_inspection = load_verified_scenario_events_xml_inspection(
            transaction.staging_root(),
            &after_contract,
        )?;
        if after_inspection.document != before_document
            || after_inspection.popup_layout.as_ref() != Some(&layout)
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "事件弹窗布局派生工作副本与目标规范状态不一致",
                false,
            ));
        }
        let after_document = after_inspection.document;
        let after_popup_layout = after_inspection.popup_layout;
        let semantic_issues = validate_scenario_event_bundle(
            &after_document,
            &after_contract,
            after_popup_layout.as_ref(),
        );
        let remaining_errors = semantic_issues
            .iter()
            .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
            .count();
        let after_path = transaction.commit()?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::EventDocument {
                before_contract,
                after_contract: after_contract.clone(),
                before: Box::new(before_document),
                after: Box::new(after_document.clone()),
                before_popup_layout: before_popup_layout.map(Box::new),
                after_popup_layout: after_popup_layout.clone().map(Box::new),
                affected_asset: Some(EVENT_POPUP_LAYOUT_PATH.into()),
                affected_trigger: None,
            },
            before_working_copy_path: before_path,
            after_working_copy_path: after_path.clone(),
        };
        {
            let imported = self
                .imported_event_documents
                .get_mut(&import_id)
                .ok_or_else(|| CommandError::internal("弹窗布局提交时注册信息意外丢失"))?;
            imported.working_copy_path = after_path;
            imported.contract = after_contract;
            imported.document = after_document;
            imported.popup_layout = after_popup_layout;
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let mut next = self.next_summary(current, next_revision);
        next.active_scenario = "事件弹窗布局".into();
        self.summary = Some(next.clone());
        let mut warnings = vec![ValidationIssue::info(
            "EVENT_POPUP_LAYOUT_STORED",
            "事件弹窗布局已按严格 v2 协议写入受控工作副本",
        )];
        if remaining_errors > 0 {
            warnings.push(ValidationIssue::warning(
                "SCENARIO_EVENTS_DRAFT_INVALID",
                format!("弹窗布局已提交，但事件工作副本仍有 {remaining_errors} 项阻断错误"),
            ));
        }
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    event_document_updates: edit.event_document_update(true),
                    event_asset_updates: edit.event_asset_update(true),
                    event_popup_layout_updates: edit.event_popup_layout_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings,
        })
    }

}
