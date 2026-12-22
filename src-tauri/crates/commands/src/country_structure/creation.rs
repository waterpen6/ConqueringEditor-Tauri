use super::*;
use domain::{CanonicalCountryProfileProject, CountryCreationScenarioTarget};
use crate::{country_flag_sprite_mutations, RelatedCountryProfileEdit};
use crate::country_profiles::{verify_imported_country_profiles, ImportedCountryProfiles, COUNTRY_PROFILES_IMPORT_ID};
use crate::country_visuals::{country_visual_project, stage_country_visual_sprite_edits};


fn copied_sprite_name(country: &str, army: &str) -> Result<String, CommandError> {
    use sha2::{Digest, Sha256};
    let hex = |key: &str| key.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    let name = format!("ce_{}-{}.png", hex(country), hex(army));
    if name.len() <= 255 { return Ok(name); }
    let bytes = serde_json::to_vec(&[country, army])
        .map_err(|_| CommandError::internal("无法编码国家兵模资源名称"))?;
    Ok(format!("ce_sha256_{:x}.png", Sha256::digest(bytes)))
}

impl WorkspaceService {
    pub(crate) fn create_country(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        country_id: String,
        source_path: PathBuf,
        project: CanonicalCountryProfileProject,
        scenario_target: Option<CountryCreationScenarioTarget>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        if country_id.is_empty() || country_id.len() > 7
            || !country_id.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            return Err(CommandError::new("INVALID_COUNTRY_ID", "新增国家资源代号必须为1至7个ASCII字母或数字", false).field("countryId"));
        }
        let next_revision = increment_revision(current.revision)?;
        let profiles_before = self.managed_resources
            .get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .cloned().ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "国家通用档案工作副本不存在", false))?;
        let before_profile_project = verify_imported_country_profiles(&profiles_before)?;
        if before_profile_project.profiles.iter().any(|profile| profile.country.id.eq_ignore_ascii_case(&country_id)) {
            return Err(CommandError::new("DUPLICATE_COUNTRY_ID", "新增国家资源代号已经存在", false).field("countryId"));
        }
        let generated = adapters::generate_country_profiles(&project)?;
        let country = generated.project.profiles.iter()
            .find(|profile| profile.country.id == country_id)
            .map(|profile| profile.country.clone())
            .ok_or_else(|| CommandError::new("INVALID_COUNTRY_PROFILE", "创建请求不包含目标国家档案", false))?;
        if country.name != country_id {
            return Err(CommandError::new("INVALID_COUNTRY_PROFILE", "新国家的运行资源名称必须与资源代号一致", false));
        }
        validate_scenario_country(&country)?;
        let visuals_before = self.managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .cloned().ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "国家视觉工作副本不存在", false))?;
        verify_imported_country_visuals(&visuals_before)?;
        let before_visual_project = country_visual_project(&visuals_before)?;
        let flag_mutations = country_flag_sprite_mutations(&visuals_before.contract, &country_id, &source_path)?;
        let change = ScenarioCountryStructureChange::Add { country: Box::new(country) };
        let scenario_before = scenario_target.map(|target| {
            validate_import_id(&target.import_id)?;
            validate_scenario_id(&target.scenario_id)?;
            let imported = self.imported_scenarios.get(&target.import_id).cloned()
                .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "场景工作副本不存在或已失效", false))?;
            let scenario = verified_imported_scenario(&imported)?;
            if scenario.id != target.scenario_id {
                return Err(CommandError::new("UNKNOWN_SCENARIO", "工作副本不包含所选场景", false));
            }
            validate_change(&scenario, &change)?;
            Ok((target, imported))
        }).transpose()?;
        let mut aliases = Vec::new();
        let mut animations = Vec::new();
        let mut sprite_edits = Vec::new();
        let definition_mutation = if let Some((target, scenario)) = &scenario_before {
            let before = self.managed_resources
                .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                .cloned().ok_or_else(|| CommandError::new("COUNTRY_DEFINITION_WORKING_COPY_REQUIRED", "国家创建需要项目级兵种和卡片定义", false))?;
            verify_imported_country_definitions(&before)?;
            let inventory = inspect_country_resource_inventory_with_definitions(&before.working_copy_path, &visuals_before.working_copy_path)?;
            let (source, destination) = validate_change(&scenario.scenario, &change)?;
            let mut decisions = country_definition_decisions(&inventory, &change, source, destination);
            if let Some(id) = &target.copy_from {
                let origin = before_profile_project.profiles.iter()
                    .find(|profile| &profile.country.id == id)
                    .ok_or_else(|| CommandError::new("UNKNOWN_COUNTRY", "来源国家已不存在，请重新选择。", false))?;
                let dest = destination.ok_or_else(|| CommandError::internal("未找到新增国家"))?;
                let conflict = || CommandError::new("COUNTRY_COPY_CONFLICT",
                    "新代号已有关联资源，请换一个资源代号。", false);
                if inventory.army_definition_groups.iter().chain(&inventory.card_definition_groups)
                    .any(|key| key.eq_ignore_ascii_case(&country_id))
                    || !inventory.sprites_for("army_hd.xml", &format!("_{country_id}.png")).is_empty()
                    || !animation_visual_sets(&inventory, &country_id).is_empty()
                    || inspect_army_definitions(&before.working_copy_path)?.removed_country_ids
                        .iter().any(|key| key.eq_ignore_ascii_case(&country_id))
                {
                    return Err(conflict());
                }
                
                let mapping = ScenarioCountryStructureChange::Rename {
                    country_id: id.clone(), country: Box::new(dest.clone()),
                };
                let from = Some(&origin.country);
                for (slot, plan) in decisions.iter_mut().zip(
                    country_definition_decisions(&inventory, &mapping, from, destination)
                ) {
                    match &plan.decision {
                        CountryDefinitionGroupDecision::Clone { .. } => *slot = plan,
                        CountryDefinitionGroupDecision::None => {},
                        _ => return Err(conflict()),
                    }
                }
                for item in atlas_visual_migrations(&inventory, &mapping, from, destination) {
                    if item.atlas != "army_hd.xml" { continue; }
                    if item.target_exists { return Err(conflict()); }
                    aliases.push(CountryVisualAliasMutation {
                        descriptor_file: item.atlas.into(), source_sprite: item.source,
                        target_sprite: item.destination,
                    });
                }
                for item in animation_visual_migrations(&inventory, &mapping, from, destination) {
                    if !item.can_clone() {
                        return Err(CommandError::new("COUNTRY_COPY_ANIMATION_INCOMPLETE",
                            format!("无法完整复制动画 {}，请检查动画资源。", item.source_stem), false));
                    }
                    animations.push(CountryVisualAnimationCloneMutation {
                        source_stem: item.source_stem, target_stem: item.target_stem,
                    });
                }
                if let CountryDefinitionGroupDecision::Clone { source_key, .. } = &decisions[0].decision {
                    let catalog = inspect_army_definitions(&before.working_copy_path)?;
                    let group = catalog.groups.iter().find(|g| &g.country_id == source_key)
                        .ok_or_else(|| CommandError::internal("找不到来源兵种组"))?;
                    for def in &group.definitions {
                        let Some(sprite) = def.attributes.get("sprite").filter(|v| !v.is_empty()) else { continue };
                        let name = copied_sprite_name(&country_id, &def.army_type)?;
                        aliases.push(CountryVisualAliasMutation {
                            descriptor_file: "army_hd.xml".into(),
                            source_sprite: sprite.clone(), target_sprite: name.clone(),
                        });
                        let mut definition = def.clone();
                        definition.attributes.insert("sprite".into(), name);
                        sprite_edits.push(adapters::ArmyDefinitionMutation::Put {
                            original: Some(domain::ArmyDefinitionIdentity {
                                country_id: country_id.clone(), army_type: def.army_type.clone(),
                            }),
                            placement: domain::CanonicalArmyDefinitionPlacement {
                                country_id: country_id.clone(), definition,
                            },
                        });
                    }
                }
            }
            let state_files = encode_country_definition_decisions(&before, &decisions)?;
            (!state_files.is_empty()).then_some(PreparedCountryDefinitionMutation {
                before, decisions: decisions.to_vec(), state_files,
            })
        } else {
            None
        };
        let working_copy_root = self.working_copy_root.as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let transactions_root = working_copy_root.join("transactions");
        let mut sources = vec![
            ("country-profiles", profiles_before.working_copy_path.as_path()),
            ("country-visuals", visuals_before.working_copy_path.as_path()),
        ];
        if let Some((_, before)) = &scenario_before {
            sources.push(("scenario", before.working_copy_path.as_path()));
        }
        if let Some(definitions) = &definition_mutation {
            sources.push(("country-definitions", definitions.before.working_copy_path.as_path()));
        }
        let transaction = prepare_derived_working_copy_batch(&sources, &transactions_root, &operation_id)?;
        let profile_staging = transaction.staging_member("country-profiles")?;
        write_atomic(&profile_staging.join(adapters::COUNTRY_PROFILES_FILE), &generated.bytes)?;
        let profiles_after = adapters::inspect_country_profiles(&profile_staging)?;
        if profiles_after != generated.project {
            return Err(CommandError::new("WORKING_COPY_VERIFICATION_FAILED", "国家档案暂存回读与请求不一致", false));
        }
        let visual_staging = transaction.staging_member("country-visuals")?;
        let (mut visual_contract, mut visuals_changed) = stage_country_visual_sprite_edits(
            &visual_staging, &visuals_before, &before_visual_project, &flag_mutations,
        )?;
        if !aliases.is_empty() || !animations.is_empty() {
            let mut states = encode_country_visual_alias_mutations(&visuals_before, &aliases)?;
            states.extend(encode_country_visual_animation_clone_mutations(&visuals_before, &animations)?);
            for state in states {
                write_atomic(&visual_staging.join(&state.relative_path), &state.bytes)?;
            }
            let updated = inspect_country_visual_resources(&visual_staging)?;
            verify_country_visual_structure_contract(&visual_contract, &updated, &aliases, &animations)?;
            visual_contract = updated;
            visuals_changed = true;
        }
        let mut staged_visuals = visuals_before.clone();
        staged_visuals.working_copy_path = visual_staging;
        staged_visuals.contract = visual_contract.clone();

        
        let scenario_after = scenario_before.as_ref().map(|(target, before)| {
            let planned = self.plan_scenario_country_structure(
                format!("{operation_id}-preflight"), current.clone(), target.import_id.clone(),
                target.scenario_id.clone(), change.clone(), Some(&staged_visuals),
            )?;
            let plan = planned.value.country_structure_plans.into_iter().next()
                .ok_or_else(|| CommandError::internal("国家创建预检未返回计划"))?;
            if plan.blocked {
                return Err(CommandError::new("COUNTRY_STRUCTURE_PLAN_BLOCKED",
                    plan.issues.iter().filter(|issue| issue.level == IssueLevel::Error)
                        .map(|issue| issue.message.as_str()).collect::<Vec<_>>().join("; "), false));
            }
            let staging = transaction.staging_member("scenario")?;
            let state = encode_country_structure_scenario(before, &change)?;
            write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
            let contract = refresh_scenario_xml_contract(&staging, &before.contract)?;
            let scenario = load_scenario_xml_working_copy(&staging, &contract)?;
            verify_country_structure_scenario(&before.scenario, &scenario, &change)?;
            Ok((contract, scenario))
        }).transpose()?;
        let definition_contracts = definition_mutation.as_ref().map(|definitions| {
            let staging = transaction.staging_member("country-definitions")?;
            for state in &definitions.state_files {
                write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
            }
            for edit in &sprite_edits {
                let state = adapters::encode_army_definition_mutation(&staging, edit)?;
                write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
            }
            let contracts = inspect_country_definition_contracts(&staging)?;
            verify_definition_decisions(&definitions.before.contracts, &contracts, &definitions.decisions)?;
            Ok(contracts)
        }).transpose()?;
        verify_imported_country_profiles(&profiles_before)?;
        verify_imported_country_visuals(&visuals_before)?;
        if let Some((target, before)) = &scenario_before {
            verify_registered_scenario_unchanged(self, &target.import_id, before)?;
        }
        if let Some(definitions) = &definition_mutation {
            verify_imported_country_definitions(&definitions.before)?;
        }
        let committed = transaction.commit()?;
        let profile_path = committed.member("country-profiles")?.to_path_buf();
        let related_profile = RelatedCountryProfileEdit {
            before_working_copy_path: profiles_before.working_copy_path.clone(),
            after_working_copy_path: profile_path.clone(),
            before: Box::new(before_profile_project),
            after: Box::new(profiles_after.clone()),
        };
        let related_visual = if visuals_changed {
            let after_path = committed.member("country-visuals")?.to_path_buf();
            Some(Box::new(RelatedCountryVisualEdit {
                before_working_copy_path: visuals_before.working_copy_path.clone(),
                after_working_copy_path: after_path.clone(),
                before_contract: visuals_before.contract.clone(),
                after_contract: visual_contract.clone(),
                before_project: before_visual_project,
                after_project: adapters::canonical_country_visual_project(&after_path, &visual_contract)?,
            }))
        } else { None };
        let related_definitions = definition_mutation.as_ref().zip(definition_contracts.as_ref())
            .map(|(definitions, contracts)| {
                let after_path = committed.member("country-definitions")?.to_path_buf();
                Ok(Box::new(RelatedCountryDefinitionEdit {
                    before_working_copy_path: definitions.before.working_copy_path.clone(),
                    after_working_copy_path: after_path.clone(),
                    before_contracts: definitions.before.contracts.clone(),
                    after_contracts: contracts.clone(),
                    before_armies: inspect_army_definitions(&definitions.before.working_copy_path)?,
                    after_armies: inspect_army_definitions(&after_path)?,
                    before_cards: inspect_card_definitions(&definitions.before.working_copy_path)?,
                    after_cards: inspect_card_definitions(&after_path)?,
                }))
            }).transpose()?;
        let scenario_path = scenario_before.as_ref()
            .map(|_| committed.member("scenario").map(Path::to_path_buf)).transpose()?;
        let edit = if let Some(((target, before), (contract, after))) = scenario_before.as_ref().zip(scenario_after.as_ref()) {
            SemanticEdit {
                edit_id: operation_id.clone(), import_id: target.import_id.clone(),
                before_working_copy_path: before.working_copy_path.clone(),
                after_working_copy_path: scenario_path.as_ref().expect("已提交场景成员").clone(),
                target: SemanticEditTarget::ScenarioCountries {
                related_diplomacy: None,
                    related_gameplay: None,
                    scenario_id: target.scenario_id.clone(),
                    before_contract: before.contract.clone(), after_contract: contract.clone(),
                    before: before.scenario.countries.clone().into_boxed_slice(),
                    after: after.countries.clone().into_boxed_slice(),
                    before_areas: Box::new([]), after_areas: Box::new([]),
                    affected_country_ids: vec![country_id.clone()].into_boxed_slice(),
                    related_event: None, related_definitions, related_visuals: related_visual,
                    related_profiles: Some(Box::new(related_profile)),
                },
            }
        } else {
            SemanticEdit {
                edit_id: operation_id.clone(), import_id: COUNTRY_PROFILES_IMPORT_ID.into(),
                before_working_copy_path: profiles_before.working_copy_path.clone(),
                after_working_copy_path: profile_path.clone(),
                target: SemanticEditTarget::CountryProfiles {
                    preserve_scenario_alliances: true,
                    before: related_profile.before, after: related_profile.after,
                    related_visuals: related_visual,
                    related_scenarios: Box::new([]),
                },
            }
        };

        
        let profiles = self.managed_resources.get_typed_mut::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .expect("国家事务提交前已复检档案资源");
        profiles.working_copy_path = profile_path;
        profiles.project = profiles_after;
        if visuals_changed {
            let visuals = self.managed_resources.get_typed_mut::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
                .expect("国家事务提交前已复检视觉资源");
            visuals.working_copy_path = committed.member("country-visuals").expect("已提交视觉成员").to_path_buf();
            visuals.contract = visual_contract;
        }
        if let Some(contracts) = definition_contracts {
            let definitions = self.managed_resources.get_typed_mut::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
                .expect("国家事务提交前已复检国家定义资源");
            definitions.working_copy_path = committed.member("country-definitions").expect("已提交定义成员").to_path_buf();
            definitions.contracts = contracts;
        }
        if let Some(((target, _), (contract, scenario))) = scenario_before.as_ref().zip(scenario_after.as_ref()) {
            let imported = self.imported_scenarios.get_mut(&target.import_id).expect("国家事务提交前已复检场景资源");
            imported.working_copy_path = scenario_path.expect("已提交场景成员");
            imported.contract = contract.clone();
            imported.scenario = scenario.clone();
        }
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, next_revision);
        if let Some((_, scenario)) = &scenario_after {
            next.active_scenario = scenario.id.clone();
            next.active_map_id = scenario.map_id;
            next.country_count = scenario.countries.len();
            next.army_count = scenario.army_count();
        }
        self.summary = Some(next.clone());
        self.pending_batch_adoptions.insert(operation_id.clone(), committed);
        Ok(CommandResult {
            operation_id, revision: next.revision,
            value: change_set_with_updates(&next, edit.affected_entities(), Vec::new(), ChangeSetUpdates {
                country_profile_updates: edit.country_profile_update(true),
                country_visual_updates: edit.country_visual_update(true),
                scenario_country_updates: edit.scenario_country_update(true),
                army_definition_updates: edit.army_definition_update(true),
                card_definition_updates: edit.card_definition_update(true),
                ..ChangeSetUpdates::default()
            }),
            warnings: vec![ValidationIssue::info("COUNTRY_CREATED", "国家、国旗及所选剧本关联资源已在同一事务中创建")],
        })
    }
}
