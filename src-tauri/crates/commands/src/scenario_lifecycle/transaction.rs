use super::*;

impl WorkspaceService {
    pub(super) fn prepare_lifecycle_history_baseline(
        &self,
        import_id: &str,
        tombstone: &ImportedScenarioTombstone,
    ) -> Result<storage::ProjectSessionResource, CommandError> {
        let working_copy_root = self.working_copy_root()?.to_path_buf();
        project_session_resource(
            &working_copy_root,
            ProjectSessionResourceInput {
                resource_id: import_id,
                resource_kind: ProjectSessionResourceKind::Scenario,
                format: SCENARIO_FORMAT.into(),
                source_path: Some(&tombstone.source_path),
                current_version: &tombstone.working_copy_path,
                saved_version: &tombstone.saved_working_copy_path,
                deployed_version: &tombstone.deployed_working_copy_path,
                source_baseline_sha256: tombstone.source_baseline_sha256.as_deref(),
                migration_report: None,
            },
        )
    }

    pub(super) fn ensure_lifecycle_import_id_available(
        &self,
        import_id: &str,
    ) -> Result<(), CommandError> {
        if self.imported_packages.contains_key(import_id)
            || self.imported_scenarios.contains_key(import_id)
            || self.scenario_tombstones.contains_key(import_id)
            || self.imported_event_documents.contains_key(import_id)
            || self
                .imported_battle_entry_candidates
                .contains_key(import_id)
            || self.managed_resources.contains(import_id)
            || self.semantic_history_resources.contains_key(import_id)
        {
            return Err(lifecycle_error("操作 ID 已被其它受控资源占用"));
        }
        Ok(())
    }

    pub(super) fn ensure_scenario_identity_available(
        &self,
        identity: &ScenarioLifecycleIdentity,
    ) -> Result<(), CommandError> {
        let collides = self
            .scenario_resources
            .iter()
            .any(|resource| resource.file_name.eq_ignore_ascii_case(&identity.file_name))
            || self.imported_scenarios.values().any(|scenario| {
                scenario.scenario.id == identity.scenario_id
                    || scenario
                        .scenario
                        .file_name
                        .eq_ignore_ascii_case(&identity.file_name)
            })
            || self.scenario_tombstones.values().any(|scenario| {
                scenario.identity.scenario_id == identity.scenario_id
                    || scenario
                        .identity
                        .file_name
                        .eq_ignore_ascii_case(&identity.file_name)
            });
        if collides {
            return Err(lifecycle_error(
                "目标场景身份已被场景库存或 tombstone 占用；请恢复原资源或选择新的编号",
            ));
        }
        Ok(())
    }

    pub(super) fn project_root(&self) -> Result<&Path, CommandError> {
        self.root
            .as_deref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))
    }

    pub(super) fn working_copy_root(&self) -> Result<&Path, CommandError> {
        self.working_copy_root
            .as_deref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))
    }

    pub(crate) fn fresh_scenario_identity_report(
        &self,
        project_root: &Path,
    ) -> Result<domain::ScenarioRuntimeIdentityReport, CommandError> {
        let conquest = self
            .managed_resources
            .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
            .ok_or_else(|| lifecycle_error("征服列表受管资源不存在或已失效"))?;
        let battle = self
            .managed_resources
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .ok_or_else(|| lifecycle_error("战役列表受管资源不存在或已失效"))?;
        let conquest = crate::conquest_list::verify_imported_conquest_list(conquest)?;
        let battle = crate::battle_presentation::verify_imported_battle_presentation(battle)?;
        inspect_scenario_runtime_identity(
            project_root,
            &self.scenario_resources,
            &conquest,
            &battle,
        )
    }

    pub(super) fn projected_scenario_identity_report(
        &self,
        project_root: &Path,
        resources: &[ScenarioResourceDescriptor],
        list_mutation: &ListMutation,
    ) -> Result<domain::ScenarioRuntimeIdentityReport, CommandError> {
        match list_mutation {
            ListMutation::Conquest { generated, .. } => {
                let battle = self
                    .managed_resources
                    .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
                    .ok_or_else(|| lifecycle_error("战役列表受管资源不存在或已失效"))?;
                let battle =
                    crate::battle_presentation::verify_imported_battle_presentation(battle)?;
                inspect_scenario_runtime_identity(
                    project_root,
                    resources,
                    &generated.project,
                    &battle,
                )
            }
            ListMutation::Battle { generated, .. } => {
                let conquest = self
                    .managed_resources
                    .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
                    .ok_or_else(|| lifecycle_error("征服列表受管资源不存在或已失效"))?;
                let conquest = crate::conquest_list::verify_imported_conquest_list(conquest)?;
                inspect_scenario_runtime_identity(
                    project_root,
                    resources,
                    &conquest,
                    &generated.project,
                )
            }
        }
    }

    pub(super) fn register_scenario_resource(
        &mut self,
        identity: &ScenarioLifecycleIdentity,
        working_copy_path: &Path,
    ) {
        self.scenario_resources
            .push(scenario_resource_descriptor(identity, working_copy_path));
        self.scenario_resources.sort_by(|left, right| {
            scenario_resource_sort_key(&left.file_name)
                .cmp(&scenario_resource_sort_key(&right.file_name))
        });
    }

    pub(crate) fn update_summary_after_scenario_delete(
        &self,
        summary: &mut ProjectSummary,
        deleted_scenario_id: &str,
    ) {
        if summary.active_scenario != deleted_scenario_id {
            return;
        }
        if let Some(imported) = self.imported_scenarios.values().next() {
            summary.active_scenario = imported.scenario.id.clone();
            summary.active_map_id = imported.scenario.map_id;
            summary.country_count = imported.scenario.countries.len();
            summary.army_count = imported.scenario.army_count();
        } else {
            summary.active_scenario = "WC2 工程已连接".into();
            summary.country_count = 0;
            summary.army_count = 0;
        }
    }
}
