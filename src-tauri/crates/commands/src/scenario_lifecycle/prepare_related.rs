use super::*;

const MAX_RUNTIME_SCENARIO_INDEX: u32 = i32::MAX as u32;
const BATTLE_ENTRY_ATLAS_LEVEL_LIMIT: u32 = 999;

impl WorkspaceService {
    pub(super) fn prepare_conquest_creation(
        &self,
        report: &domain::ScenarioRuntimeIdentityReport,
        _assets_root: &Path,
        map_id: u32,
        title: &str,
    ) -> Result<
        (
            ScenarioLifecycleIdentity,
            ListMutation,
            Option<StringMutation>,
            u32,
        ),
        CommandError,
    > {
        let offset = report
            .conquest_resource_offset
            .ok_or_else(|| lifecycle_error("缺少已验证的征服显示编号到物理资源编号偏移"))?;
        let before = self
            .managed_resources
            .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("征服列表受管资源不存在或已失效"))?;
        let project = crate::conquest_list::verify_imported_conquest_list(&before)?;
        let (display_index, resource_index, requires_sparse_runtime) = conquest_allocation::next_indices(
            project.entries.iter().map(|entry| entry.display_index),
            self.scenario_tombstones.values().map(|scenario| &scenario.identity),
            report.entries.iter().filter(|entry| entry.mode == CanonicalScenarioMode::Conquest
                && entry.status == domain::ScenarioRuntimeIdentityStatus::Orphan)
                .filter_map(|entry| entry.resource_index),
            offset,
        )?;
        if requires_sparse_runtime {
            conquest_allocation::require_sparse_runtime(self.project_root()?)?;
        }
        let file_name = format!("conquest_{resource_index}.xml");
        let identity = ScenarioLifecycleIdentity {
            scenario_id: format!("conquest_{resource_index}"),
            file_name,
            mode: CanonicalScenarioMode::Conquest,
            map_id,
            areas_enable: format!("conquest_{resource_index}.bin"),
        };
        let generated =
            generate_conquest_list_addition(&before.working_copy_path, &project, display_index)?;
        let strings = self.prepare_conquest_title_addition(display_index, title)?;
        Ok((
            identity,
            ListMutation::Conquest { before, generated },
            Some(strings),
            display_index,
        ))
    }

    pub(super) fn prepare_conquest_button_creation(
        &self,
        source_path: &Path,
        display_index: u32,
    ) -> Result<Option<CampaignCardLifecycleMutation>, CommandError> {
        let before = self
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("新建征服需要可编辑的征服入口 Atlas"))?;
        let inspection = crate::verify_imported_campaign_card_atlases(&before)?;
        let generated = generate_conquest_button_visual_files(
            source_path,
            display_index,
            &before.working_copy_path,
            &inspection,
        )?;
        if generated.is_empty() {
            return Ok(None);
        }
        let strings = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(crate::string_tables::verify_imported_string_tables)
            .transpose()?;
        let metadata = metadata_state_from_project(
            &inspection.project,
            strings.as_ref().map(|inspection| &inspection.project),
        );
        Ok(Some(CampaignCardLifecycleMutation {
            before,
            generated,
            before_metadata: metadata.clone(),
            after_metadata: metadata,
        }))
    }

    pub(super) fn prepare_battle_creation(
        &self,
        report: &domain::ScenarioRuntimeIdentityReport,
        map_id: u32,
        title: &str,
        series: &str,
        candidate_import_id: Option<&str>,
    ) -> Result<
        (
            ScenarioLifecycleIdentity,
            ListMutation,
            Option<BattleEntryLifecycleMutation>,
        ),
        CommandError,
    > {
        let before = self
            .managed_resources
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("战役列表受管资源不存在或已失效"))?;
        let project = crate::battle_presentation::verify_imported_battle_presentation(&before)?;
        let project_levels = project
            .battles
            .iter()
            .filter(|battle| battle.series == series)
            .map(|battle| battle.level)
            .collect::<BTreeSet<_>>();
        let report_levels = report
            .entries
            .iter()
            .filter(|entry| {
                entry.mode == CanonicalScenarioMode::Battle
                    && entry.series.as_deref() == Some(series)
                    && entry.status != domain::ScenarioRuntimeIdentityStatus::Orphan
            })
            .filter_map(|entry| entry.level)
            .collect::<BTreeSet<_>>();
        if project_levels != report_levels {
            return Err(working_copy_error(
                "战役列表与运行时身份报告的系列关卡集合不一致",
            ));
        }
        let prefix = format!("battle_{series}");
        let reserved_levels = self.scenario_tombstones.values().filter_map(|item|
            item.identity.file_name.strip_prefix(&prefix)
                .and_then(|name| name.strip_suffix(".xml"))
                .and_then(|level| level.parse::<u32>().ok()));
        let level = report.entries.iter()
            .filter(|entry| entry.mode == CanonicalScenarioMode::Battle && entry.series.as_deref() == Some(series))
            .filter_map(|entry| entry.level)
            .chain(reserved_levels)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| lifecycle_error("目标战役系列的关卡编号已经溢出"))?;
        if level > MAX_RUNTIME_SCENARIO_INDEX {
            return Err(
                lifecycle_error("目标战役系列关卡编号超过游戏 32 位运行时边界").field("level"),
            );
        }
        if candidate_import_id.is_some() && level > BATTLE_ENTRY_ATLAS_LEVEL_LIMIT {
            return Err(lifecycle_error(
                "第 1000 关起不支持三位关卡号的专属入口 Atlas，请使用通用素材与动态标题",
            )
            .field("entryAssetImportId"));
        }
        let battle_identity = BattlePresentationIdentity::new(series, level);
        let stem = format!("battle_{series}{level}");
        let identity = ScenarioLifecycleIdentity {
            scenario_id: stem.clone(),
            file_name: format!("{stem}.xml"),
            mode: CanonicalScenarioMode::Battle,
            map_id,
            areas_enable: format!("{stem}.bin"),
        };
        let addition = CanonicalBattlePresentation {
            name: format!("{series} {level}"),
            series: series.into(),
            level,
            display_order: None,
            center_x: Some("0".into()),
            center_y: Some("0".into()),
            age: Some(String::new()),
            age_x: None,
            age_y: None,
            victory: Some("1000".into()),
            great_victory: Some("999".into()),
            victory_condition: domain::CanonicalBattleVictoryConditionType::EliminateEnemies,
            victory_target: None,
            great_victory_condition: domain::CanonicalBattleVictoryConditionType::TurnLimit,
            great_victory_target: None,
            title: Some(title.into()),
            title_visible: true,
            panel_mode: None,
            button_image: None,
            title_image: None,
            background: None,
            cover_asset: None,
            flags: empty_battle_marker_list(),
            arrows: empty_battle_marker_list(),
            source_attributes: Default::default(),
            source_extensions_present: false,
        };
        let generated =
            generate_battle_presentation_addition(&before.working_copy_path, &project, &addition)?;
        if u64::from(level) != project_levels.len() as u64 + 1 {
            let conquest = self.managed_resources
                .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                .ok_or_else(|| lifecycle_error("征服列表受管资源不存在或已失效"))?;
            let conquest = crate::conquest_list::verify_imported_conquest_list(conquest)?;
            crate::workspace_map_resources::ensure_sparse_selection_runtime(
                self.project_root()?, &conquest, &generated.project,
            ).map_err(|error| lifecycle_error(format!("新建剧本需保留已有编号并使用非连续入口：{}", error.message)))?;
        }

        let Some(candidate_import_id) = candidate_import_id else {
            return Ok((identity, ListMutation::Battle { before, generated }, None));
        };
        domain::validate_operation_id(candidate_import_id)
            .map_err(|error| battle_entry_candidates_required(error.message))?;

        let atlas_before = self
            .managed_resources
            .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("战役入口 Atlas 受管资源不存在或已失效"))?;
        let atlas_inspection = verify_imported_battle_entry_atlases(&atlas_before)?;
        if !atlas_inspection.project.complete {
            return Err(CommandError::new(
                "BATTLE_ENTRY_ATLASES_INCOMPLETE",
                "新建战役要求完整的按钮 Atlas 与六种语言标题 Atlas",
                false,
            ));
        }
        let candidates = self
            .imported_battle_entry_candidates
            .get(candidate_import_id)
            .ok_or_else(|| {
                battle_entry_candidates_required(
                    "入口候选资源导入 ID 不存在或已随会话恢复失效，请重新选择图片",
                )
            })?;
        let candidates = verify_imported_candidates(candidates)?;
        let generated_atlas_files = generate_battle_entry_atlas_addition_files(
            &candidates,
            &battle_identity,
            &atlas_before.working_copy_path,
            &atlas_inspection,
        )?;
        if generated_atlas_files.len() != BATTLE_ENTRY_ATLAS_FILES.len() {
            return Err(working_copy_error(
                "七套战役入口 Atlas 新增没有生成严格的 14 文件集合",
            ));
        }
        Ok((
            identity,
            ListMutation::Battle { before, generated },
            Some(BattleEntryLifecycleMutation::Addition {
                candidate_import_id: candidate_import_id.into(),
                identity: battle_identity,
                before: atlas_before,
                generated: generated_atlas_files,
            }),
        ))
    }

    pub(super) fn prepare_conquest_title_addition(
        &self,
        display_index: u32,
        title: &str,
    ) -> Result<StringMutation, CommandError> {
        let before = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("字符串表受管资源不存在或已失效"))?;
        let inspection = crate::string_tables::verify_imported_string_tables(&before)?;
        if !inspection.project.complete {
            return Err(lifecycle_error(
                "新增征服需要完整的 12 份字符串表，当前库存不完整",
            ));
        }
        let key = format!("conquest name {display_index}");
        
        
        let updates = STRING_TABLE_FILE_IDENTITIES
            .into_iter()
            .map(|identity| StringTableValuePatch {
                locale: identity.locale,
                device: identity.device,
                key: key.clone(),
                value: title.into(),
            })
            .collect::<Vec<_>>();
        let encoded =
            encode_string_table_updates(&before.working_copy_path, &inspection.contract, &updates)?;
        if encoded.inspection.project.documents.iter().any(|document| {
            !document.entries.iter().any(|entry| entry.key == key && entry.value == title)
        }) {
            return Err(working_copy_error(
                "征服标题没有在全部 12 份字符串表中形成一致结果",
            ));
        }
        Ok(StringMutation { before, encoded })
    }

    pub(super) fn prepare_scenario_deletion(
        &self,
        report: &domain::ScenarioRuntimeIdentityReport,
        identity: &ScenarioLifecycleIdentity,
    ) -> Result<
        (
            ListMutation,
            Option<StringMutation>,
            Option<BattleEntryLifecycleMutation>,
        ),
        CommandError,
    > {
        let runtime = report
            .entries
            .iter()
            .find(|entry| {
                entry
                    .scenario_file_name
                    .eq_ignore_ascii_case(&identity.file_name)
            })
            .ok_or_else(|| lifecycle_error("运行时身份报告不包含待删除场景"))?;
        match identity.mode {
            CanonicalScenarioMode::Conquest => {
                let display_index = runtime
                    .display_index
                    .ok_or_else(|| lifecycle_error("待删除征服缺少已验证的显示编号"))?;
                let before = self
                    .managed_resources
                    .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                    .cloned()
                    .ok_or_else(|| lifecycle_error("征服列表受管资源不存在或已失效"))?;
                let project = crate::conquest_list::verify_imported_conquest_list(&before)?;
                let last_display_index = project
                    .entries
                    .iter()
                    .map(|entry| entry.display_index)
                    .max()
                    .ok_or_else(|| lifecycle_error("征服列表没有可删除条目"))?;
                if display_index != last_display_index {
                    return Err(lifecycle_error(
                        "为保持游戏运行时编号连续，只能删除征服列表中的最后一个剧本",
                    ));
                }
                let generated = generate_conquest_list_removal(
                    &before.working_copy_path,
                    &project,
                    display_index,
                )?;
                let strings = self.prepare_conquest_title_removal(display_index)?;
                Ok((
                    ListMutation::Conquest { before, generated },
                    Some(strings),
                    None,
                ))
            }
            CanonicalScenarioMode::Battle => {
                let battle_identity = BattlePresentationIdentity {
                    series: runtime
                        .series
                        .clone()
                        .ok_or_else(|| lifecycle_error("待删除战役缺少已验证的系列"))?,
                    level: runtime
                        .level
                        .ok_or_else(|| lifecycle_error("待删除战役缺少已验证的关卡编号"))?,
                };
                let before = self
                    .managed_resources
                    .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .cloned()
                    .ok_or_else(|| lifecycle_error("战役列表受管资源不存在或已失效"))?;
                let project =
                    crate::battle_presentation::verify_imported_battle_presentation(&before)?;
                let last_level = project
                    .battles
                    .iter()
                    .filter(|battle| battle.series == battle_identity.series)
                    .map(|battle| battle.level)
                    .max()
                    .ok_or_else(|| lifecycle_error("目标战役系列没有可删除关卡"))?;
                if battle_identity.level != last_level {
                    return Err(lifecycle_error(
                        "为保持游戏运行时关卡编号连续，只能删除该战役系列的最后一关",
                    ));
                }
                let generated = generate_battle_presentation_removal(
                    &before.working_copy_path,
                    &project,
                    &battle_identity,
                )?;
                let battle_entry_mutation = self
                    .managed_resources
                    .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
                    .cloned()
                    .map(|atlas_before| -> Result<
                        Option<BattleEntryLifecycleMutation>,
                        CommandError,
                    > {
                        let atlas_inspection = verify_imported_battle_entry_atlases(&atlas_before)?;
                        let matching = atlas_inspection
                            .project
                            .sprites
                            .iter()
                            .filter(|sprite| sprite.identity == battle_identity)
                            .count();
                        if matching == 0 {
                            return Ok(None);
                        }
                        let generated_atlas_files = generate_battle_entry_atlas_removal_files(
                            &battle_identity,
                            &atlas_before.working_copy_path,
                            &atlas_inspection,
                        )?;
                        if generated_atlas_files.len() != BATTLE_ENTRY_ATLAS_FILES.len() {
                            return Err(working_copy_error(
                                "七套战役入口 Atlas 删除没有生成严格的 14 文件集合",
                            ));
                        }
                        Ok(Some(BattleEntryLifecycleMutation::Removal {
                            identity: battle_identity.clone(),
                            before: atlas_before,
                            generated: generated_atlas_files,
                        }))
                    })
                    .transpose()?
                    .flatten();
                Ok((
                    ListMutation::Battle { before, generated },
                    None,
                    battle_entry_mutation,
                ))
            }
        }
    }

    pub(super) fn prepare_conquest_title_removal(
        &self,
        display_index: u32,
    ) -> Result<StringMutation, CommandError> {
        let before = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .cloned()
            .ok_or_else(|| lifecycle_error("字符串表受管资源不存在或已失效"))?;
        let inspection = crate::string_tables::verify_imported_string_tables(&before)?;
        let key = format!("conquest name {display_index}");
        let affected_documents = inspection
            .project
            .documents
            .iter()
            .filter(|document| document.entries.iter().any(|entry| entry.key == key))
            .count();
        let encoded =
            encode_string_table_removals(&before.working_copy_path, &inspection.contract, std::slice::from_ref(&key))?;
        if encoded.changed_files.len() != affected_documents
            || encoded.inspection.project.documents.iter()
                .any(|document| document.entries.iter().any(|entry| entry.key == key)) {
            return Err(working_copy_error(
                "征服标题没有在现有字符串表中完成确定性删除",
            ));
        }
        Ok(StringMutation { before, encoded })
    }

    pub(super) fn prepare_event_removal(
        &self,
        assets_root: &Path,
        file_name: &str,
    ) -> Result<Option<EventRemoval>, CommandError> {
        let mut candidates = self
            .imported_event_documents
            .iter()
            .filter(|(_, imported)| event_source_matches_assets(assets_root, imported))
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| left.0.cmp(right.0));
        if candidates.len() > 1 {
            return Err(lifecycle_error(
                "当前 WC2 scenario_events.xml 被多个受控工作副本声明，无法选择唯一事务参与者",
            ));
        }
        if let Some((import_id, imported)) = candidates.into_iter().next() {
            let inspection = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if inspection.document != imported.document
                || inspection.popup_layout != imported.popup_layout
            {
                return Err(working_copy_error("事件工作副本的磁盘状态与注册状态不一致"));
            }
            let indexes = event_reference_indexes(&imported.document, file_name);
            return Ok((!indexes.is_empty()).then(|| EventRemoval {
                import_id: import_id.clone(),
                before: imported.clone(),
                indexes,
            }));
        }

        let event_path = assets_root.join(SCENARIO_EVENTS_FILE_NAME);
        match fs::symlink_metadata(&event_path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(lifecycle_error(format!("无法检查 WC2 事件文档：{error}"))),
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => Err(
                lifecycle_error("WC2 scenario_events.xml 必须是非链接普通文件"),
            ),
            Ok(_) => {
                let inspection = adapters::inspect_scenario_events_xml(&event_path)?;
                if event_reference_indexes(&inspection.document, file_name).is_empty() {
                    Ok(None)
                } else {
                    Err(lifecycle_error(
                        "scenario_events.xml 仍引用待删除场景；请先将当前 WC2 事件文档导入受控工作副本",
                    ))
                }
            }
        }
    }
}
