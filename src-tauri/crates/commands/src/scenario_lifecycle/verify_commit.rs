use super::*;

impl WorkspaceService {
    pub(super) fn verify_lifecycle_sources_unchanged(
        &self,
        list: &ListMutation,
        strings: Option<&StringMutation>,
        events: Option<&EventRemoval>,
    ) -> Result<(), CommandError> {
        match list {
            ListMutation::Conquest { before, .. } => {
                if crate::conquest_list::verify_imported_conquest_list(
                    self.managed_resources
                        .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                        .ok_or_else(|| working_copy_error("征服列表在提交前意外丢失"))?,
                )? != before.project
                {
                    return Err(working_copy_error("征服列表在事务准备期间发生变化"));
                }
            }
            ListMutation::Battle { before, .. } => {
                if crate::battle_presentation::verify_imported_battle_presentation(
                    self.managed_resources
                        .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                        .ok_or_else(|| working_copy_error("战役列表在提交前意外丢失"))?,
                )? != before.project
                {
                    return Err(working_copy_error("战役列表在事务准备期间发生变化"));
                }
            }
        }
        if let Some(strings) = strings {
            if crate::string_tables::verify_imported_string_tables(
                self.managed_resources
                    .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                    .ok_or_else(|| working_copy_error("字符串表在提交前意外丢失"))?,
            )? != strings.before.inspection
            {
                return Err(working_copy_error("字符串表在事务准备期间发生变化"));
            }
        }
        if let Some(events) = events {
            let current = self
                .imported_event_documents
                .get(&events.import_id)
                .ok_or_else(|| working_copy_error("事件文档在提交前意外丢失"))?;
            let inspection = load_verified_scenario_events_xml_inspection(
                &current.working_copy_path,
                &current.contract,
            )?;
            if inspection.document != events.before.document
                || inspection.popup_layout != events.before.popup_layout
                || inspection.contract != events.before.contract
            {
                return Err(working_copy_error("事件文档在事务准备期间发生变化"));
            }
        }
        Ok(())
    }

    pub(super) fn verify_battle_entry_mutation_sources(
        &self,
        mutation: Option<&BattleEntryLifecycleMutation>,
    ) -> Result<(), CommandError> {
        let Some(mutation) = mutation else {
            return Ok(());
        };
        let before = mutation.before();
        let current = self
            .managed_resources
            .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
            .ok_or_else(|| working_copy_error("战役入口 Atlas 在提交前意外丢失"))?;
        if current.source_assets_root != before.source_assets_root
            || current.working_copy_path != before.working_copy_path
            || current.saved_working_copy_path != before.saved_working_copy_path
            || current.inspection != before.inspection
            || verify_imported_battle_entry_atlases(current)? != before.inspection
        {
            return Err(working_copy_error(
                "战役入口 Atlas 在场景生命周期事务准备期间发生变化",
            ));
        }
        if let Some(candidate_import_id) = mutation.candidate_import_id() {
            let candidates = self
                .imported_battle_entry_candidates
                .get(candidate_import_id)
                .ok_or_else(|| battle_entry_candidates_required("战役入口候选在提交前意外丢失"))?;
            verify_imported_candidates(candidates)?;
        }
        Ok(())
    }

    pub(super) fn verify_campaign_card_mutation_source_unchanged(
        &self,
        mutation: Option<&CampaignCardLifecycleMutation>,
    ) -> Result<(), CommandError> {
        let Some(mutation) = mutation else {
            return Ok(());
        };
        let current = self
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .ok_or_else(|| working_copy_error("征服入口 Atlas 在提交前意外丢失"))?;
        if current.source_assets_root != mutation.before.source_assets_root
            || current.working_copy_path != mutation.before.working_copy_path
            || current.saved_working_copy_path != mutation.before.saved_working_copy_path
            || current.inspection != mutation.before.inspection
            || crate::verify_imported_campaign_card_atlases(current)?
                != mutation.before.inspection
        {
            return Err(working_copy_error(
                "征服入口 Atlas 在场景生命周期事务准备期间发生变化",
            ));
        }
        Ok(())
    }

    pub(super) fn verify_committed_lifecycle_batch(
        &self,
        committed: &WorkingCopyBatch,
        list: &ListMutation,
        strings: Option<&StringMutation>,
        events: Option<&EventRemoval>,
    ) -> Result<(), CommandError> {
        match list {
            ListMutation::Conquest { .. } => {
                committed.member("conquest-list")?;
                self.managed_resources
                    .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                    .ok_or_else(|| working_copy_error("征服列表提交时意外丢失"))?;
            }
            ListMutation::Battle { .. } => {
                committed.member("battle-presentation")?;
                self.managed_resources
                    .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .ok_or_else(|| working_copy_error("战役列表提交时意外丢失"))?;
            }
        }
        if strings.is_some() {
            committed.member("string-tables")?;
            self.managed_resources
                .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
                .ok_or_else(|| working_copy_error("字符串表提交时意外丢失"))?;
        }
        if let Some(events) = events {
            committed.member("events")?;
            self.imported_event_documents
                .get(&events.import_id)
                .ok_or_else(|| working_copy_error("事件文档提交时意外丢失"))?;
        }
        Ok(())
    }

    pub(super) fn verify_committed_battle_entry_mutation(
        &self,
        committed: &WorkingCopyBatch,
        mutation: Option<&BattleEntryLifecycleMutation>,
        after: Option<&BattleEntryAtlasInspection>,
    ) -> Result<(), CommandError> {
        match (mutation, after) {
            (None, None) => Ok(()),
            (Some(mutation), Some(after)) => {
                let before = mutation.before();
                let path = committed.member("battle-entry-atlases")?;
                if inspect_battle_entry_atlases(path)? != *after {
                    return Err(working_copy_error(
                        "已提交的战役入口 Atlas 与事务暂存复检结果不一致",
                    ));
                }
                let current = self
                    .managed_resources
                    .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
                    .ok_or_else(|| working_copy_error("战役入口 Atlas 提交时意外丢失"))?;
                if current.working_copy_path != before.working_copy_path
                    || current.inspection != before.inspection
                {
                    return Err(working_copy_error(
                        "战役入口 Atlas 注册状态在批事务提交期间发生变化",
                    ));
                }
                Ok(())
            }
            _ => Err(working_copy_error(
                "战役入口 Atlas 事务参与者与暂存复检结果不成对",
            )),
        }
    }

    #[allow(clippy::type_complexity)]
    pub(super) fn commit_list_mutation(
        &mut self,
        committed: &WorkingCopyBatch,
        mutation: ListMutation,
    ) -> Result<
        (
            Option<Box<RelatedConquestListLifecycleEdit>>,
            Option<Box<RelatedBattlePresentationLifecycleEdit>>,
        ),
        CommandError,
    > {
        match mutation {
            ListMutation::Conquest {
                before, generated, ..
            } => {
                let after_path = committed.member("conquest-list")?.to_path_buf();
                let after = ImportedConquestList {
                    source_assets_root: before.source_assets_root.clone(),
                    working_copy_path: after_path.clone(),
                    saved_working_copy_path: before.saved_working_copy_path.clone(),
                    project: generated.project,
                };
                let registered = self
                    .managed_resources
                    .get_typed_mut::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                    .ok_or_else(|| working_copy_error("征服列表提交时意外丢失"))?;
                registered.working_copy_path = after_path;
                registered.project = after.project.clone();
                Ok((
                    Some(Box::new(RelatedConquestListLifecycleEdit {
                        before: Box::new(before),
                        after: Box::new(after),
                    })),
                    None,
                ))
            }
            ListMutation::Battle {
                before, generated, ..
            } => {
                let after_path = committed.member("battle-presentation")?.to_path_buf();
                let after = ImportedBattlePresentation {
                    source_assets_root: before.source_assets_root.clone(),
                    working_copy_path: after_path.clone(),
                    saved_working_copy_path: before.saved_working_copy_path.clone(),
                    project: generated.project,
                };
                let registered = self
                    .managed_resources
                    .get_typed_mut::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .ok_or_else(|| working_copy_error("战役列表提交时意外丢失"))?;
                registered.working_copy_path = after_path;
                registered.project = after.project.clone();
                Ok((
                    None,
                    Some(Box::new(RelatedBattlePresentationLifecycleEdit {
                        before: Box::new(before),
                        after: Box::new(after),
                    })),
                ))
            }
        }
    }

    pub(super) fn commit_battle_entry_mutation(
        &mut self,
        committed: &WorkingCopyBatch,
        mutation: Option<BattleEntryLifecycleMutation>,
        inspection: Option<BattleEntryAtlasInspection>,
    ) -> Result<Option<Box<RelatedBattleEntryAtlasLifecycleEdit>>, CommandError> {
        let (mutation, inspection) = match (mutation, inspection) {
            (None, None) => return Ok(None),
            (Some(mutation), Some(inspection)) => (mutation, inspection),
            _ => {
                return Err(working_copy_error(
                    "战役入口 Atlas 提交状态缺少事务参与者或复检结果",
                ))
            }
        };
        let before = mutation.into_before();
        let after_path = committed.member("battle-entry-atlases")?.to_path_buf();
        let after = ImportedBattleEntryAtlases {
            source_assets_root: before.source_assets_root.clone(),
            working_copy_path: after_path.clone(),
            saved_working_copy_path: before.saved_working_copy_path.clone(),
            inspection,
        };
        let registered = self
            .managed_resources
            .get_typed_mut::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
            .ok_or_else(|| working_copy_error("战役入口 Atlas 提交时意外丢失"))?;
        registered.working_copy_path = after_path;
        registered.inspection = after.inspection.clone();
        Ok(Some(Box::new(RelatedBattleEntryAtlasLifecycleEdit {
            before: Box::new(before),
            after: Box::new(after),
        })))
    }

    pub(super) fn commit_string_mutation(
        &mut self,
        committed: &WorkingCopyBatch,
        mutation: Option<StringMutation>,
    ) -> Result<Option<Box<RelatedStringTableLifecycleEdit>>, CommandError> {
        let Some(mutation) = mutation else {
            return Ok(None);
        };
        let after_path = committed.member("string-tables")?.to_path_buf();
        let after = ImportedStringTables {
            source_assets_root: mutation.before.source_assets_root.clone(),
            working_copy_path: after_path.clone(),
            saved_working_copy_path: mutation.before.saved_working_copy_path.clone(),
            inspection: mutation.encoded.inspection,
        };
        let registered = self
            .managed_resources
            .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .ok_or_else(|| working_copy_error("字符串表提交时意外丢失"))?;
        registered.working_copy_path = after_path;
        registered.inspection = after.inspection.clone();
        Ok(Some(Box::new(RelatedStringTableLifecycleEdit {
            before: Box::new(mutation.before),
            after: Box::new(after),
        })))
    }

    pub(super) fn commit_event_removal(
        &mut self,
        committed: &WorkingCopyBatch,
        removal: Option<EventRemoval>,
        inspection: Option<adapters::ScenarioEventsXmlInspection>,
    ) -> Result<Option<Box<RelatedScenarioEventLifecycleEdit>>, CommandError> {
        let (Some(removal), Some(inspection)) = (removal, inspection) else {
            return Ok(None);
        };
        let after_path = committed.member("events")?.to_path_buf();
        let after = ImportedEventDocument {
            source_path: removal.before.source_path.clone(),
            working_copy_path: after_path.clone(),
            saved_working_copy_path: removal.before.saved_working_copy_path.clone(),
            deployed_working_copy_path: removal.before.deployed_working_copy_path.clone(),
            source_baseline_sha256: removal.before.source_baseline_sha256.clone(),
            contract: inspection.contract,
            document: inspection.document,
            popup_layout: inspection.popup_layout,
        };
        let registered = self
            .imported_event_documents
            .get_mut(&removal.import_id)
            .ok_or_else(|| working_copy_error("事件文档提交时意外丢失"))?;
        registered.working_copy_path = after_path;
        registered.contract = after.contract.clone();
        registered.document = after.document.clone();
        registered.popup_layout = after.popup_layout.clone();
        Ok(Some(Box::new(RelatedScenarioEventLifecycleEdit {
            import_id: removal.import_id,
            before: Box::new(removal.before),
            after: Box::new(after),
        })))
    }
}
