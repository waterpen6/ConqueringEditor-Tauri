use super::*;

impl WorkspaceService {
    pub(super) fn scenario_deployment_inventory(
        &self,
        assets_root: &Path,
        target_scope: DeployTargetScope,
        map_context: Option<MapDeploymentContext<'_>>,
        target_bindings: &BTreeMap<String, ScenarioDeployTargetBinding>,
    ) -> Result<ScenarioDeploymentInventory, CommandError> {
        let canonical_assets = fs::canonicalize(assets_root).map_err(|error| {
            CommandError::new(
                "INVALID_REMAKE_PROJECT",
                format!("无法规范化 WC2 assets 目录：{error}"),
                false,
            )
        })?;
        let mapping_targets = map_context
            .map(|context| context.mappings)
            .unwrap_or_default()
            .iter()
            .map(|mapping| mapping.target_path.to_ascii_lowercase())
            .collect::<BTreeSet<_>>();
        let mut files = BTreeMap::<String, AssetsDeploymentStateFile>::new();
        let mut used_bindings = BTreeSet::new();
        let mut inventory = ScenarioDeploymentInventory::default();

        for (import_id, imported) in &self.imported_scenarios {
            if imported.working_copy_path == imported.deployed_working_copy_path {
                continue;
            }
            inventory.import_ids.push(import_id.clone());
            let source_in_assets = imported.source_path.parent()
                == Some(canonical_assets.as_path())
                && imported.source_path.file_name()
                    == Some(std::ffi::OsStr::new(&imported.contract.file_name));
            let Some(areas_enable) = imported.scenario.areas_enable.as_deref() else {
                inventory.blockers.push(format!(
                    "场景 {} 缺少唯一地块启用 BIN 身份，不能自动部署",
                    imported.scenario.id
                ));
                continue;
            };
            let external_binding = if source_in_assets {
                if target_bindings.contains_key(import_id) {
                    used_bindings.insert(import_id.clone());
                    inventory.blockers.push(format!(
                        "场景 {} 已属于当前 WC2 assets，不需要外部部署目标绑定",
                        imported.scenario.id
                    ));
                }
                None
            } else {
                let Some(binding) = target_bindings.get(import_id) else {
                    inventory.blockers.push(format!(
                        "场景 {} 来自外部；必须显式确认部署到当前 WC2 的 {} 与 {}",
                        imported.scenario.id, imported.contract.file_name, areas_enable
                    ));
                    continue;
                };
                used_bindings.insert(import_id.clone());
                if binding.scenario_path != imported.contract.file_name
                    || binding.areas_enable_path != areas_enable
                {
                    inventory.blockers.push(format!(
                        "场景 {} 的显式目标必须保持 {} 与 {} 的运行身份，不能在部署时隐式改名",
                        imported.scenario.id, imported.contract.file_name, areas_enable
                    ));
                    continue;
                }
                Some(binding.clone())
            };
            if external_binding.is_none() {
                let expected_source_baseline = match &imported.source_baseline_sha256 {
                    Some(value) => Some(value.clone()),
                    None => crate::scenario_source_baseline::recover_legacy_baseline(
                        &canonical_assets, &imported.deployed_working_copy_path,
                        &imported.contract.file_name, areas_enable,
                    )?,
                };
                let Some(expected_source_baseline) = expected_source_baseline.as_deref()
                else {
                    inventory.blockers.push(format!(
                        "场景 {} 缺少可信 WC2 来源基线，不能自动部署",
                        imported.scenario.id
                    ));
                    continue;
                };
                let actual_source_baseline = scenario_owned_source_fingerprint(
                    &canonical_assets,
                    &imported.contract.file_name,
                    areas_enable,
                )?;
                
                
                if actual_source_baseline != expected_source_baseline
                    && actual_source_baseline != scenario_owned_source_fingerprint(
                        &imported.working_copy_path, &imported.contract.file_name, areas_enable,
                    )? {
                    inventory.blockers.push(format!(
                        "场景 {} 的 WC2 权威来源在载入或上次部署后发生变化，请重新载入工程",
                        imported.scenario.id
                    ));
                    continue;
                }
            }

            let inspection = load_verified_scenario_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if inspection.scenario != imported.scenario
                || inspection.world_wrap_eligibility != imported.world_wrap_eligibility
            {
                return Err(CommandError::new(
                    "WORKING_COPY_VERIFICATION_FAILED",
                    format!(
                        "场景 {} 的部署状态与受控工作副本不一致",
                        imported.scenario.id
                    ),
                    false,
                ));
            }
            if imported.scenario.world_wrap && !imported.world_wrap_eligibility.eligible {
                inventory.blockers.push(format!(
                    "场景 {} 已请求地图循环，但运行资格无效：{}",
                    imported.scenario.id,
                    world_wrap_blocked_message(&imported.world_wrap_eligibility)
                ));
            }

            inventory.blockers.extend(
                self.scenario_army_runtime_issues(import_id, &inspection.scenario, inspection.area_enable_state.as_ref())
                    .into_iter()
                    .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
                    .map(|issue| format!("场景 {}：{}", imported.scenario.id, issue.message)),
            );

            if let Err(error) = project_path_support::ensure_scenario_control_runtime(
                self.root.as_deref().ok_or_else(|| CommandError::internal("工程根目录不存在"))?,
                &inspection.scenario,
            ) {
                inventory.blockers.push(format!("场景 {}：{}", imported.scenario.id, error.message));
            }

            let xml_path = imported
                .working_copy_path
                .join(&imported.contract.file_name);
            let xml_bytes = read_working_copy_file(&imported.working_copy_path, &xml_path)?;
            let mut states = vec![AssetsDeploymentStateFile {
                relative_path: imported.contract.file_name.clone(),
                bytes: xml_bytes,
            }];
            states.extend(
                read_scenario_runtime_state_files(
                    &imported.working_copy_path,
                    &imported.contract.runtime_evidence,
                )?
                .into_iter()
                .map(|state| AssetsDeploymentStateFile {
                    relative_path: state.relative_path,
                    bytes: state.bytes,
                }),
            );

            let projected_map_area = imported
                .contract
                .runtime_evidence
                .map_areas
                .as_ref()
                .map(|contract| contract.file_name.to_ascii_lowercase());
            if external_binding.is_some() {
                inventory
                    .external_target_paths
                    .extend(states.iter().map(|state| state.relative_path.clone()));
            }
            for state in states {
                let key = state.relative_path.to_ascii_lowercase();
                if projected_map_area.as_deref() == Some(key.as_str())
                    && (external_binding.is_some() || !mapping_targets.contains(&key))
                {
                    
                    
                    inventory.external_target_paths.push(state.relative_path.clone());
                    match adapters::read_scenario_map_area_evidence(&canonical_assets, imported.scenario.map_id) {
                        Ok(target) if adapters::native_area_binaries_match_geometry(
                            &state.bytes, &target.state_file.bytes,
                        ) => {}
                        Ok(_) => inventory.blockers.push(format!(
                            "场景 {} 的地图证据 {} 与当前 WC2 地图空间身份不一致；请先导入并部署匹配地图",
                            imported.scenario.id, state.relative_path
                        )),
                        Err(error) => inventory.blockers.push(format!(
                            "场景 {} 的地图证据目标 {} 无法校验：{}",
                            imported.scenario.id, state.relative_path, error.message
                        )),
                    }
                    continue;
                }
                if mapping_targets.contains(&key) {
                    let map_context = map_context.expect(
                        "地图目标路径只会在提供地图部署上下文时存在",
                    );
                    if projected_map_area.as_deref() == Some(key.as_str())
                        && map_context.target_slot == imported.scenario.map_id
                    {
                        if imported.scenario.world_wrap
                            && imported.world_wrap_eligibility.area_count
                                != Some(map_context.deployed_area_count)
                        {
                            inventory.blockers.push(format!(
                                "场景 {} 的循环地块数与将部署到 Map #{} 的地图不一致",
                                imported.scenario.id, map_context.target_slot
                            ));
                        }
                        continue;
                    }
                    inventory.blockers.push(format!(
                        "场景 {} 的运行证据与地图部署目标路径冲突：{}",
                        imported.scenario.id, state.relative_path
                    ));
                    continue;
                }
                match files.get(&key) {
                    Some(existing) if existing.bytes == state.bytes => {}
                    Some(_) => inventory.blockers.push(format!(
                        "多个脏场景为同一部署路径提供了不同内容：{}",
                        state.relative_path
                    )),
                    None => {
                        files.insert(key, state);
                    }
                }
            }
            if let Some(binding) = external_binding {
                inventory.target_bindings.push(binding);
            }
        }

        for import_id in target_bindings.keys() {
            if !used_bindings.contains(import_id) {
                inventory.blockers.push(format!(
                    "场景部署目标绑定引用了未知、未修改或已失效的工作副本 {import_id}"
                ));
            }
        }

        let mut retained_enable_files = BTreeSet::new();
        if self.scenario_tombstones.values().any(|item| item.working_copy_path != item.deployed_working_copy_path) {
            for resource in &self.scenario_resources {
                let inspection = inspect_scenario_xml(Path::new(&resource.artifact_path))?;
                if let Some(file) = inspection.scenario.areas_enable {
                    retained_enable_files.insert(file.to_ascii_lowercase());
                }
            }
            for name in ["conquest.xml", "tutorails.xml"] {
                if canonical_assets.join(name).is_file() {
                    if let Some(file) = inspect_legacy_map_scenario_xml(&canonical_assets.join(name))?.areas_enable {
                        retained_enable_files.insert(file.to_ascii_lowercase());
                    }
                }
            }
        }
        for (import_id, tombstone) in &self.scenario_tombstones {
            if tombstone.working_copy_path == tombstone.deployed_working_copy_path {
                continue;
            }
            inventory.tombstone_import_ids.push(import_id.clone());
            let source_in_assets = tombstone.source_path.parent()
                == Some(canonical_assets.as_path())
                && tombstone.source_path.file_name()
                    == Some(std::ffi::OsStr::new(&tombstone.identity.file_name));
            if !source_in_assets {
                inventory.blockers.push(format!(
                    "场景 {} 的 tombstone 不属于当前 WC2 assets 根目录，不能自动删除来源文件",
                    tombstone.identity.scenario_id
                ));
                continue;
            }
            if let Err(error) = scenario_lifecycle::verify_absent_lifecycle_version(
                import_id,
                tombstone,
            ) {
                inventory.blockers.push(format!(
                    "场景 {} 的 tombstone 无法通过复检：{}",
                    tombstone.identity.scenario_id, error.message
                ));
                continue;
            }
            let Some(expected_source_baseline) = tombstone.source_baseline_sha256.as_deref()
            else {
                inventory.blockers.push(format!(
                    "场景 {} 的 tombstone 缺少可信 WC2 来源基线",
                    tombstone.identity.scenario_id
                ));
                continue;
            };
            let actual_source_baseline = scenario_owned_source_fingerprint(
                &canonical_assets,
                &tombstone.identity.file_name,
                &tombstone.identity.areas_enable,
            )?;
            if actual_source_baseline != expected_source_baseline
                && actual_source_baseline != scenario_owned_source_fingerprint(
                    &tombstone.working_copy_path, &tombstone.identity.file_name, &tombstone.identity.areas_enable,
                )? {
                inventory.blockers.push(format!(
                    "场景 {} 的 WC2 权威来源在删除计划生成前发生变化，请重新载入工程",
                    tombstone.identity.scenario_id
                ));
                continue;
            }
            for file_name in [
                tombstone.identity.file_name.as_str(),
                tombstone.identity.areas_enable.as_str(),
            ] {
                if retained_enable_files.contains(&file_name.to_ascii_lowercase()) {
                    continue;
                }
                match fs::symlink_metadata(canonical_assets.join(file_name)) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(CommandError::new(
                            "DEPLOYMENT_VERIFICATION_FAILED",
                            format!("无法检查待删除场景文件 {file_name}：{error}"),
                            false,
                        ));
                    }
                    Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                        inventory.blockers.push(format!(
                            "待删除场景文件 {file_name} 不是非链接普通文件"
                        ));
                    }
                    Ok(_) => inventory.removed_asset_files.push(file_name.into()),
                }
            }
        }

        if let Some(context) = map_context {
            adapt_legacy_area_enable_tables(&canonical_assets, context, &mapping_targets, &mut files, &mut inventory)?;
        }

        for path in &inventory.removed_asset_files {
            if files.contains_key(&path.to_ascii_lowercase()) {
                inventory.blockers.push(format!(
                    "场景生命周期同时请求写入和删除同一路径：{path}"
                ));
            }
        }

        inventory.import_ids.sort();
        inventory.tombstone_import_ids.sort();
        inventory.removed_asset_files.sort();
        inventory.removed_asset_files.dedup();
        inventory.external_target_paths.sort();
        inventory.external_target_paths.dedup();
        inventory.target_bindings.sort();
        inventory.blockers.sort();
        inventory.blockers.dedup();
        inventory.state_files = files.into_values().collect();
        inventory.file_names = inventory
            .state_files
            .iter()
            .map(|state| {
                deployment_relative_path(
                    DeployTargetScope::Assets,
                    target_scope,
                    &state.relative_path,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        inventory.file_names.sort();
        Ok(inventory)
    }

    pub(super) fn event_deployment_inventory(
        &self,
        assets_root: &Path,
        target_scope: DeployTargetScope,
        target_bindings: &BTreeMap<String, EventDeployTargetBinding>,
    ) -> Result<EventDeploymentInventory, CommandError> {
        collect_event_deployment_inventory(
            &self.imported_event_documents,
            assets_root,
            target_scope,
            target_bindings,
        )
    }

    pub fn plan_deploy(
        &mut self,
        request: CommandEnvelope<DeployPlanRequest>,
    ) -> Result<CommandResult<DeployPlan>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        self.ensure_no_deployment_recovery_attention()?;
        let operation_id = request.operation_id;
        let (import_id, source_map_id, target_slot) = match request.payload {
            DeployPlanRequest::Map {
                import_id,
                source_map_id,
                target_slot,
            } => (import_id, source_map_id, target_slot),
            DeployPlanRequest::ProjectResources { kind } => {
                return self.plan_project_resources_deploy(operation_id, summary, kind);
            }
            DeployPlanRequest::ScenarioResourcesWithTargets {
                kind,
                target_binding_version,
                scenario_targets,
                event_targets,
            } => {
                if target_binding_version != 1 {
                    return Err(CommandError::new(
                        "UNSUPPORTED_DEPLOY_TARGET_BINDING_VERSION",
                        format!(
                            "不支持部署目标绑定协议 v{target_binding_version}；当前只接受 v1"
                        ),
                        false,
                    )
                    .field("targetBindingVersion"));
                }
                return self.plan_scenario_resources_deploy(
                    operation_id,
                    summary,
                    kind,
                    scenario_targets,
                    event_targets,
                );
            }
            DeployPlanRequest::ScenarioResources { kind } => {
                return self.plan_scenario_resources_deploy(
                    operation_id,
                    summary,
                    kind,
                    Vec::new(),
                    Vec::new(),
                );
            }
        };
        if !(1..=MAX_NATIVE_MAP_ID).contains(&target_slot) {
            return Err(CommandError::new(
                "INVALID_DEPLOY_TARGET",
                format!("目标地图槽必须在 1 到 {MAX_NATIVE_MAP_ID} 之间"),
                false,
            )
            .field("targetSlot"));
        }
        let import_id = import_id.trim();
        if import_id.is_empty() {
            return Err(CommandError::new(
                "INVALID_DEPLOY_SOURCE",
                "导入工作副本 ID 不能为空",
                false,
            )
            .field("importId"));
        }
        let imported = self.imported_packages.get(import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "导入工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let canonical_map = imported
            .maps
            .get(&source_map_id)
            .ok_or_else(|| {
                CommandError::new(
                    "INVALID_NATIVE_PACKAGE",
                    "导入工作副本缺少已验证的规范地图模型",
                    false,
                )
            })?;
        let native_descriptor = imported.contract.native_map(source_map_id);
        let mappings = native_descriptor
            .map(|map| deploy_file_mappings(map, target_slot))
            .transpose()?
            .unwrap_or_default();
        let deployment_inventory = self.managed_resources.deployment_inventory()?;
        let target_scope = deployment_inventory.target_scope;
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets_root = root.join("app/src/main/assets");
        let map_assets_sha256 = directory_tree_sha256(&assets_root, "地图部署目标", "STALE_DEPLOY_PLAN")?;
        let map_source_sha256 = directory_tree_sha256(&imported.working_copy_path, "地图部署来源", "STALE_DEPLOY_PLAN")?;
        let verified_maps = load_verified_project_artifact_working_copy(&imported.working_copy_path, &imported.contract)?;
        if verified_maps.into_iter().map(|map| (map.map_id, map)).collect::<BTreeMap<_, _>>() != imported.maps {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", "地图来源文件与当前编辑状态不一致，请重新载入来源", true));
        }
        let scenario_inventory = self.scenario_deployment_inventory(
            &assets_root,
            target_scope,
            Some(MapDeploymentContext {
                mappings: &mappings,
                target_slot,
                deployed_area_count: canonical_map.area_count(),
            }),
            &BTreeMap::new(),
        )?;
        let event_inventory = self.event_deployment_inventory(
            &assets_root,
            target_scope,
            &BTreeMap::new(),
        )?;
        let mut reasons = if !imported.contract.is_native() {
            vec![".wc2map 不包含已验证的 WC2 原生运行文件，必须先显式转换并通过无损门禁".into()]
        } else if canonical_map.grid_size != 8 {
            vec!["当前 WC2 部署仅支持 8 网格地图".into()]
        } else {
            Vec::new()
        };
        if let Some(reason) = map_adjacency_deployment_blocker(root, canonical_map)? {
            reasons.push(reason);
        }
        if let Some(reason) = map_economy_deployment_blocker(root, canonical_map)? {
            reasons.push(reason);
        }
        if let Some(descriptor) = native_descriptor {
            if let Some(reason) = map_visual_scale_deployment_blocker(root, &imported.working_copy_path, descriptor)? {
                reasons.push(reason);
            }
            if !descriptor.runtime_visuals_complete() {
                reasons.push(
                    "来源地图缺少完整运行视觉；只能编辑，不能部署到游戏工程".into(),
                );
            }
            if descriptor.uses_area_mask_visuals()
                && !project_supports_area_mask_visuals(root)?
            {
                reasons.push(
                    "来源地图使用独立地块遮罩，但目标工程没有可验证的 map{id}/NNNN.png 加载能力"
                        .into(),
                );
            }
        }
        reasons.extend(self.managed_resources.deployment_blockers());
        reasons.extend(scenario_inventory.blockers);
        reasons.extend(event_inventory.blockers);
        if self.deployment_recovery_requires_attention()? {
            reasons.push(
                "检测到未解决或无效的 WC2 部署事务；必须先在恢复中心完成审计与恢复".into(),
            );
        }
        let blocked = !reasons.is_empty();
        let plan_id = format!("deploy-{operation_id}");
        if self.deploy_plans.contains_key(&plan_id) {
            return Err(CommandError::new(
                "DUPLICATE_OPERATION",
                "该操作 ID 已创建过部署计划",
                false,
            ));
        }
        let mut managed_files = mappings
            .iter()
            .map(|mapping| {
                deployment_relative_path(
                    DeployTargetScope::Assets,
                    target_scope,
                    &mapping.target_path,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        managed_files.push(deployment_relative_path(DeployTargetScope::Assets, target_scope, "maplist.xml")?);
        managed_files.extend(scenario_inventory.file_names);
        managed_files.extend(event_inventory.file_names);
        managed_files.extend(deployment_inventory.file_names.clone());
        validate_unique_deploy_paths(&managed_files)?;
        managed_files.sort();
        let obsolete_map_files =
            find_obsolete_map_files(&assets_root, target_slot)?;
        let mut removed_asset_files = scenario_inventory.removed_asset_files;
        removed_asset_files.extend(event_inventory.removed_asset_files.iter().cloned());
        let planned_removals = planned_deploy_removals(
            target_scope,
            &obsolete_map_files,
            &removed_asset_files,
            &deployment_inventory.removal_names,
            &managed_files,
        )?;
        let plan = DeployPlan {
            plan_id: plan_id.clone(),
            revision: summary.revision,
            target_scope,
            blocked,
            reasons,
            managed_files,
            planned_removals,
            source: DeployPlanSource::Map {
                import_id: import_id.to_owned(),
                source_map_id,
                target_slot,
                grid_size: canonical_map.grid_size,
            },
        };
        if directory_tree_sha256(&assets_root, "地图部署目标", "STALE_DEPLOY_PLAN")? != map_assets_sha256
            || directory_tree_sha256(&imported.working_copy_path, "地图部署来源", "STALE_DEPLOY_PLAN")? != map_source_sha256 {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", "地图部署计划生成期间来源或工程资源发生变化，请重新生成", true));
        }
        self.deploy_plans.insert(
            plan_id,
            StoredDeployPlan {
                public: plan.clone(),
                managed_inventory: deployment_inventory,
                deployment_target_baselines: Vec::new(),
                map_baseline: Some(MapDeploymentBaseline { source_tree_sha256: map_source_sha256, target_tree_sha256: map_assets_sha256 }),
            },
        );
        Ok(CommandResult {
            operation_id,
            revision: summary.revision,
            value: plan,
            warnings: Vec::new(),
        })
    }

    pub(super) fn plan_project_resources_deploy(
        &mut self,
        operation_id: String,
        summary: ProjectSummary,
        kind: ProjectResourceDeploymentKind,
    ) -> Result<CommandResult<DeployPlan>, CommandError> {
        let inventory = self.managed_resources.file_batch_deployment_inventory()?;
        let mut reasons = self.managed_resources.deployment_blockers();
        if inventory.resource_ids.is_empty()
            && inventory.file_names.is_empty()
            && inventory.removal_names.is_empty()
        {
            reasons.push("当前没有需要发布的项目级受管资源变化".into());
        }
        let dirty_scenario_count = self
            .imported_scenarios
            .values()
            .filter(|imported| imported.working_copy_path != imported.deployed_working_copy_path)
            .count()
            .saturating_add(
                self.scenario_tombstones
                    .values()
                    .filter(|imported| {
                        imported.working_copy_path != imported.deployed_working_copy_path
                    })
                    .count(),
            );
        let dirty_event_count = self
            .imported_event_documents
            .values()
            .filter(|imported| imported.working_copy_path != imported.deployed_working_copy_path)
            .count();
        if dirty_scenario_count > 0 || dirty_event_count > 0 {
            reasons.push(format!(
                "存在 {dirty_scenario_count} 个脏场景资源和 {dirty_event_count} 个脏事件资源；项目资源计划不能证明跨资源事务完整性，请改用地图部署计划统一发布"
            ));
        }
        if self.deployment_recovery_requires_attention()? {
            reasons.push(
                "检测到未解决或无效的 WC2 部署事务；必须先在恢复中心完成审计与恢复".into(),
            );
        }
        reasons.sort();
        reasons.dedup();
        let mut managed_files = inventory.file_names.clone();
        validate_unique_deploy_paths(&managed_files)?;
        managed_files.sort();
        let planned_removals = planned_deploy_removals(
            inventory.target_scope,
            &[],
            &[],
            &inventory.removal_names,
            &managed_files,
        )?;
        let plan_id = format!("deploy-{operation_id}");
        if self.deploy_plans.contains_key(&plan_id) {
            return Err(CommandError::new(
                "DUPLICATE_OPERATION",
                "该操作 ID 已创建过部署计划",
                false,
            ));
        }
        let plan = DeployPlan {
            plan_id: plan_id.clone(),
            revision: summary.revision,
            target_scope: inventory.target_scope,
            blocked: !reasons.is_empty(),
            reasons,
            managed_files,
            planned_removals,
            source: DeployPlanSource::ProjectResources {
                kind,
                managed_resource_ids: inventory.resource_ids.clone(),
            },
        };
        self.deploy_plans.insert(
            plan_id,
            StoredDeployPlan {
                public: plan.clone(),
                managed_inventory: inventory,
                deployment_target_baselines: Vec::new(),
                map_baseline: None,
            },
        );
        Ok(CommandResult {
            operation_id,
            revision: summary.revision,
            value: plan,
            warnings: Vec::new(),
        })
    }

    pub(super) fn plan_scenario_resources_deploy(
        &mut self,
        operation_id: String,
        summary: ProjectSummary,
        kind: ScenarioResourceDeploymentKind,
        scenario_targets: Vec<ScenarioDeployTargetBinding>,
        event_targets: Vec<EventDeployTargetBinding>,
    ) -> Result<CommandResult<DeployPlan>, CommandError> {
        let inventory = self.managed_resources.file_batch_deployment_inventory()?;
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets = root.join("app/src/main/assets");
        let scenario_targets = index_scenario_target_bindings(scenario_targets)?;
        let event_targets = index_event_target_bindings(event_targets)?;
        let scenario_inventory = self.scenario_deployment_inventory(
            &assets,
            inventory.target_scope,
            None,
            &scenario_targets,
        )?;
        let event_inventory = self.event_deployment_inventory(
            &assets,
            inventory.target_scope,
            &event_targets,
        )?;
        let mut reasons = self.managed_resources.deployment_blockers();
        reasons.extend(scenario_inventory.blockers.iter().cloned());
        reasons.extend(event_inventory.blockers.iter().cloned());
        if scenario_inventory.import_ids.is_empty()
            && scenario_inventory.tombstone_import_ids.is_empty()
            && event_inventory.import_ids.is_empty()
            && inventory.resource_ids.is_empty()
            && scenario_inventory.removed_asset_files.is_empty()
            && event_inventory.removed_asset_files.is_empty()
            && inventory.removal_names.is_empty()
        {
            reasons.push("当前没有需要发布的场景、事件或联动项目资源变化".into());
        }
        if self.deployment_recovery_requires_attention()? {
            reasons.push(
                "检测到未解决或无效的 WC2 部署事务；必须先在恢复中心完成审计与恢复".into(),
            );
        }
        reasons.sort();
        reasons.dedup();

        let mut managed_files = scenario_inventory.file_names.clone();
        managed_files.extend(event_inventory.file_names.iter().cloned());
        managed_files.extend(inventory.file_names.iter().cloned());
        validate_unique_deploy_paths(&managed_files)?;
        managed_files.sort();
        let mut removed_asset_files = scenario_inventory.removed_asset_files.clone();
        removed_asset_files.extend(event_inventory.removed_asset_files.iter().cloned());
        let planned_removals = planned_deploy_removals(
            inventory.target_scope,
            &[],
            &removed_asset_files,
            &inventory.removal_names,
            &managed_files,
        )?;
        let deployment_target_baselines = capture_target_baselines(
            &assets,
            scenario_inventory
                .external_target_paths
                .iter()
                .chain(event_inventory.external_target_paths.iter())
                .cloned(),
        )?;
        let plan_id = format!("deploy-{operation_id}");
        if self.deploy_plans.contains_key(&plan_id) {
            return Err(CommandError::new(
                "DUPLICATE_OPERATION",
                "该操作 ID 已创建过部署计划",
                false,
            ));
        }
        let plan = DeployPlan {
            plan_id: plan_id.clone(),
            revision: summary.revision,
            target_scope: inventory.target_scope,
            blocked: !reasons.is_empty(),
            reasons,
            managed_files,
            planned_removals,
            source: DeployPlanSource::ScenarioResources {
                kind,
                scenario_import_ids: scenario_inventory.import_ids,
                scenario_tombstone_import_ids: scenario_inventory.tombstone_import_ids,
                event_import_ids: event_inventory.import_ids,
                managed_resource_ids: inventory.resource_ids.clone(),
                scenario_targets: scenario_inventory.target_bindings,
                event_targets: event_inventory.target_bindings,
            },
        };
        self.deploy_plans.insert(
            plan_id,
            StoredDeployPlan {
                public: plan.clone(),
                managed_inventory: inventory,
                deployment_target_baselines,
                map_baseline: None,
            },
        );
        Ok(CommandResult {
            operation_id,
            revision: summary.revision,
            value: plan,
            warnings: Vec::new(),
        })
    }

}




fn adapt_legacy_area_enable_tables(
    assets: &Path,
    context: MapDeploymentContext<'_>,
    mapping_targets: &BTreeSet<String>,
    files: &mut BTreeMap<String, AssetsDeploymentStateFile>,
    inventory: &mut ScenarioDeploymentInventory,
) -> Result<(), CommandError> {
    let area_count = context.deployed_area_count;
    for name in ["conquest.xml", "tutorails.xml"] {
        let path = assets.join(name);
        if !path.is_file() { continue; }
        
        let Ok(inspection) = inspect_legacy_map_scenario_xml(&path) else { continue; };
        let (Some(enable), Some(state)) = (inspection.areas_enable.as_deref(), inspection.area_enable_state.as_ref()) else { continue; };
        let key = enable.to_ascii_lowercase();
        if inspection.map_id != context.target_slot || state.area_count == area_count
            || area_count == 0 || area_count > i32::MAX as u32
            || files.contains_key(&key) || mapping_targets.contains(&key)
            || inventory.removed_asset_files.iter().any(|path| path.eq_ignore_ascii_case(enable))
            || inspection.referenced_area_ids.iter().any(|id| *id >= area_count)
            || area_enable_file_has_other_owner(assets, name, &key)? { continue; }
        let mut bytes = (area_count as i32).to_le_bytes().to_vec();
        bytes.extend(state.enabled_areas.iter().take(area_count as usize).map(|enabled| u8::from(*enabled)));
        bytes.resize(4 + area_count as usize, 0);
        inventory.notices.push(format!(
            "{name} 的地块启用表 {enable} 按地块编号从 {} 个调整为 {area_count} 个以匹配地图 #{}；新增地块保持关闭，原文件保留在部署备份中",
            state.area_count, context.target_slot,
        ));
        files.insert(key, AssetsDeploymentStateFile { relative_path: enable.to_owned(), bytes });
    }
    inventory.notices.sort();
    Ok(())
}

fn area_enable_file_has_other_owner(assets: &Path, owner: &str, enable: &str) -> Result<bool, CommandError> {
    let entries = fs::read_dir(assets).map_err(|error| CommandError::new(
        "DEPLOYMENT_VERIFICATION_FAILED", format!("无法枚举地块启用表引用：{error}"), false))?;
    for entry in entries {
        let entry = entry.map_err(|error| CommandError::new(
            "DEPLOYMENT_VERIFICATION_FAILED", format!("无法读取地块启用表引用：{error}"), false))?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue; };
        if name.eq_ignore_ascii_case(owner)
            || !(is_scenario_xml_file_name(&name) || is_legacy_map_scenario_file_name(&name)) { continue; }
        
        let bytes = read_working_copy_file(assets, &entry.path())?;
        if String::from_utf8_lossy(&bytes).to_ascii_lowercase().contains(enable) { return Ok(true); }
    }
    Ok(false)
}
