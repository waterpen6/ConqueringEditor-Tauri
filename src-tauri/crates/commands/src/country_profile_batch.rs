use super::*;
use crate::country_structure::verified_imported_scenario;
use storage::prepare_derived_working_copy_batch;

#[derive(Debug, Clone)]
pub(super) struct RelatedCountryProfileScenarioEdit {
    pub import_id: String,
    pub before_working_copy_path: PathBuf,
    pub after_working_copy_path: PathBuf,
    pub before_contract: ScenarioXmlContract,
    pub after_contract: ScenarioXmlContract,
    pub before: Box<CanonicalScenario>,
    pub after: Box<CanonicalScenario>,
}

impl WorkspaceService {
    pub(super) fn mutate_country_profiles_with_scenarios(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        project: CanonicalCountryProfileProject,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != COUNTRY_PROFILES_IMPORT_ID {
            return Err(CommandError::new("UNKNOWN_IMPORT", "国家通用档案只能通过项目级受管资源修改", false));
        }
        let profiles = self.managed_resources.get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .cloned().ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "国家通用档案工作副本不存在", false))?;
        let before = verify_imported_country_profiles(&profiles)?;
        let generated = adapters::generate_country_profiles(&project)?;
        let mut scenarios = Vec::new();
        for (id, imported) in &self.imported_scenarios {
            let countries: Vec<_> = imported.scenario.countries.iter()
                .map(|country| generated.project.country_after_profile_edit(&before, &imported.contract.file_name, country)).collect();
            if countries != imported.scenario.countries {
                verified_imported_scenario(imported)?;
                scenarios.push((id.clone(), imported.clone(), countries));
            }
        }
        scenarios.sort_by(|left, right| left.0.cmp(&right.0));
        if before == generated.project && scenarios.is_empty() {
            return self.mutate_country_profiles(operation_id, current, import_id, project);
        }
        let next_revision = increment_revision(current.revision)?;
        let transaction_root = self.working_copy_root.as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .join("transactions");
        let labels: Vec<_> = (0..scenarios.len()).map(|index| format!("scenario-{index}")).collect();
        let mut sources = vec![("country-profiles", profiles.working_copy_path.as_path())];
        for (label, (_, imported, _)) in labels.iter().zip(&scenarios) {
            sources.push((label.as_str(), imported.working_copy_path.as_path()));
        }
        let transaction = prepare_derived_working_copy_batch(&sources, &transaction_root, &operation_id)?;
        let profile_staging = transaction.staging_member("country-profiles")?;
        write_atomic(&profile_staging.join(adapters::COUNTRY_PROFILES_FILE), &generated.bytes)?;
        if adapters::inspect_country_profiles(&profile_staging)? != generated.project {
            return Err(CommandError::internal("国家档案批量事务独立回读不一致"));
        }
        let mut staged_scenarios = Vec::new();
        for (label, (id, imported, countries)) in labels.iter().zip(&scenarios) {
            let state = adapters::encode_scenario_countries_state(&imported.working_copy_path, &imported.contract, countries)?;
            let staging = transaction.staging_member(label)?;
            write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
            let contract = refresh_scenario_xml_contract(&staging, &imported.contract)?;
            let scenario = load_scenario_xml_working_copy(&staging, &contract)?;
            let mut expected = imported.scenario.clone();
            expected.countries.clone_from(countries);
            if scenario != expected {
                return Err(CommandError::new("WORKING_COPY_VERIFICATION_FAILED", "国家档案批量修改改变了关联剧本的其它内容", false));
            }
            staged_scenarios.push((id.clone(), contract, scenario));
        }
        verify_imported_country_profiles(&profiles)?;
        for (_, imported, _) in &scenarios { verified_imported_scenario(imported)?; }
        let committed = transaction.commit()?;
        let profile_path = committed.member("country-profiles")?.to_path_buf();
        let mut related_scenarios = Vec::new();
        for ((label, (id, before, _)), (_, contract, after)) in labels.iter().zip(&scenarios).zip(&staged_scenarios) {
            related_scenarios.push(RelatedCountryProfileScenarioEdit {
                import_id: id.clone(),
                before_working_copy_path: before.working_copy_path.clone(),
                after_working_copy_path: committed.member(label)?.to_path_buf(),
                before_contract: before.contract.clone(), after_contract: contract.clone(),
                before: Box::new(before.scenario.clone()), after: Box::new(after.clone()),
            });
        }
        let edit = SemanticEdit {
            edit_id: operation_id.clone(), import_id: import_id.clone(),
            before_working_copy_path: profiles.working_copy_path,
            after_working_copy_path: profile_path.clone(),
            target: SemanticEditTarget::CountryProfiles {
                preserve_scenario_alliances: true,
                before: Box::new(before), after: Box::new(generated.project.clone()),
                related_visuals: None, related_scenarios: related_scenarios.clone().into_boxed_slice(),
            },
        };
        let profiles = self.managed_resources.get_typed_mut::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .expect("国家档案事务提交前已经复检受管资源");
        profiles.working_copy_path = profile_path;
        profiles.project = generated.project;
        for related in related_scenarios {
            let imported = self.imported_scenarios.get_mut(&related.import_id)
                .expect("国家档案事务提交前已经复检关联剧本");
            imported.working_copy_path = related.after_working_copy_path;
            imported.contract = related.after_contract;
            imported.scenario = *related.after;
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        self.pending_batch_adoptions.insert(operation_id.clone(), committed);
        Ok(CommandResult {
            operation_id, revision: next.revision,
            value: change_set_with_updates(&next, edit.affected_entities(), Vec::new(), ChangeSetUpdates {
                country_profile_updates: edit.country_profile_update(true),
                scenario_country_updates: edit.scenario_country_update(true),
                ..ChangeSetUpdates::default()
            }),
            warnings: Vec::new(),
        })
    }

    pub(super) fn prepare_country_profile_scenario_restore(
        &self,
        related: &RelatedCountryProfileScenarioEdit,
        direction: EditDirection,
    ) -> Result<(String, PathBuf, ScenarioXmlContract, CanonicalScenario), CommandError> {
        let (current_path, current_contract, current, target_path, target_contract, target) = match direction {
            EditDirection::Undo => (&related.after_working_copy_path, &related.after_contract, &related.after,
                                    &related.before_working_copy_path, &related.before_contract, &related.before),
            EditDirection::Redo => (&related.before_working_copy_path, &related.before_contract, &related.before,
                                    &related.after_working_copy_path, &related.after_contract, &related.after),
        };
        let imported = self.imported_scenarios.get(&related.import_id)
            .ok_or_else(|| history_conflict("国家档案历史对应的关联剧本已失效"))?;
        if &imported.working_copy_path != current_path || &imported.contract != current_contract ||
            &verified_imported_scenario(imported)? != current.as_ref() {
            return Err(history_conflict("关联剧本与国家档案历史当前版本不一致"));
        }
        let actual = load_verified_scenario_xml_working_copy(target_path, target_contract)?;
        if &actual != target.as_ref() {
            return Err(history_conflict("国家档案历史的关联剧本目标版本不一致"));
        }
        Ok((related.import_id.clone(), target_path.clone(), target_contract.clone(), actual))
    }
}
