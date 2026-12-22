use super::*;

impl WorkspaceService {
    pub fn apply_deploy(
        &mut self,
        request: CommandEnvelope<DeployApplyRequest>,
    ) -> Result<CommandResult<DeployResult>, CommandError> {
        self.apply_deploy_with_control(request, &|| false, &|| true, &mut |_| {})
    }

    pub fn apply_deploy_with_control(
        &mut self,
        request: CommandEnvelope<DeployApplyRequest>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<DeployResult>, CommandError> {
        let mut control = TransactionalOperationControl {
            total: DEPLOY_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "validating",
            0,
            "正在校验部署请求与 revision",
            "deployment.apply.progress.validating",
        )?;
        let result = self.apply_deploy_inner(request, &mut control)?;
        control.report(
            "finalizing",
            6,
            "正在持久化部署结果与语义历史",
            "deployment.apply.progress.finalizing",
            false,
        );
        let mut result = self.finish_persisted_result(result, SemanticHistoryOperation::Deploy);
        if !result.warnings.iter().any(|issue| {
            matches!(
                issue.code.as_str(),
                "SESSION_CHECKPOINT_WRITE_FAILED"
                    | "SEMANTIC_HISTORY_WRITE_FAILED"
                    | "SEMANTIC_HISTORY_INTERRUPTED"
            )
        }) {
            result
                .warnings
                .extend(self.prune_deployment_backups(&result.value));
        }
        
        
        result.value.map_resource_state = self.root.as_ref()
            .and_then(|root| inspect_project_map_resource_state(root).ok());
        control.report(
            "completed",
            DEPLOY_TOTAL_STEPS,
            "部署与状态持久化已完成",
            "deployment.apply.progress.completed",
            false,
        );
        Ok(result)
    }

    pub(super) fn apply_deploy_inner(
        &mut self,
        request: CommandEnvelope<DeployApplyRequest>,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<DeployResult>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        self.ensure_no_deployment_recovery_attention()?;
        let stored_plan = self
            .deploy_plans
            .get(&request.payload.plan_id)
            .cloned()
            .ok_or_else(|| CommandError::new("UNKNOWN_DEPLOY_PLAN", "部署计划不存在", false))?;
        let plan = stored_plan.public;
        let planned_managed_inventory = stored_plan.managed_inventory;
        let deployment_target_baselines = stored_plan.deployment_target_baselines;
        if plan.revision != summary.revision {
            return Err(CommandError::new(
                "REVISION_CONFLICT",
                "部署计划基于旧 revision，请重新生成计划",
                true,
            ));
        }
        if plan.blocked {
            return Err(CommandError::new(
                "DEPLOYMENT_BLOCKED",
                plan.reasons.join("；"),
                false,
            ));
        }
        if matches!(
            &plan.source,
            DeployPlanSource::ProjectResources { .. }
                | DeployPlanSource::ScenarioResources { .. }
        ) {
            return self.apply_resource_deploy(
                request.operation_id,
                summary,
                plan,
                planned_managed_inventory,
                deployment_target_baselines,
                control,
            );
        }
        control.checkpoint(
            "inventory",
            1,
            "正在复检地图、场景、事件与受管资源库存",
            "deployment.apply.progress.inventory",
        )?;
        let (import_id, source_map_id, target_slot, grid_size) = match &plan.source {
            DeployPlanSource::Map {
                import_id,
                source_map_id,
                target_slot,
                grid_size,
            } => (import_id.clone(), *source_map_id, *target_slot, *grid_size),
            DeployPlanSource::ProjectResources { .. } => unreachable!(
                "非地图部署计划已在地图部署前分派"
            ),
            DeployPlanSource::ScenarioResources { .. } => unreachable!(
                "非地图部署计划已在地图部署前分派"
            ),
        };
        let imported = self
            .imported_packages
            .get(&import_id)
            .cloned()
            .ok_or_else(|| CommandError::new("UNKNOWN_IMPORT", "部署源工作副本已失效", false))?;
        let map = imported
            .contract
            .native_map(source_map_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "DEPLOYMENT_BLOCKED",
                    "部署源不是包含已验证运行文件的 native 地图包",
                    false,
                )
            })?;
        if map.grid_size != 8 || map.grid_size != grid_size {
            return Err(CommandError::new(
                "DEPLOYMENT_BLOCKED",
                "部署源地图网格能力与计划不一致",
                false,
            ));
        }
        let mappings = deploy_file_mappings(&map, target_slot)?;
        let deployment_inventory = self.managed_resources.deployment_inventory()?;
        if deployment_inventory != planned_managed_inventory {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "部署计划冻结的项目资源内容或库存已经变化，请重新生成计划",
                true,
            ));
        }
        let target_scope = deployment_inventory.target_scope;
        if target_scope != plan.target_scope {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "部署计划的目录交换作用域与当前受管资源状态不一致，请重新生成计划",
                true,
            ));
        }
        let root = self
            .root
            .as_ref()
            .cloned()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let canonical_map = imported.maps.get(&source_map_id).ok_or_else(|| {
            CommandError::new("STALE_DEPLOY_PLAN", "部署源缺少规范地图模型，请重新生成计划", true)
        })?;
        if let Some(reason) = map_adjacency_deployment_blocker(&root, canonical_map)? {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", reason, true));
        }
        if let Some(reason) = map_economy_deployment_blocker(&root, canonical_map)? {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", reason, true));
        }
        if let Some(reason) = map_visual_scale_deployment_blocker(&root, &imported.working_copy_path, &map)? {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", reason, true));
        }
        if !map.runtime_visuals_complete()
            || (map.uses_area_mask_visuals() && !project_supports_area_mask_visuals(&root)?)
        {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "部署源运行视觉或目标工程独立地块遮罩能力已不满足计划要求，请重新生成计划",
                true,
            ));
        }
        let app = root.join("app");
        let main = app.join("src/main");
        let assets = main.join("assets");
        let map_baseline = stored_plan.map_baseline.as_ref()
            .ok_or_else(|| CommandError::new("STALE_DEPLOY_PLAN", "地图部署计划缺少目标基线，请重新生成", true))?;
        let target_baseline = map_baseline.target_tree_sha256.as_str();
        if directory_tree_sha256(&imported.working_copy_path, "地图部署来源", "STALE_DEPLOY_PLAN")? != map_baseline.source_tree_sha256 {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", "地图部署来源在确认后发生变化，请重新生成计划", true));
        }
        if directory_tree_sha256(&assets, "地图部署目标", "STALE_DEPLOY_PLAN")? != target_baseline {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", "地图部署目标在确认后发生变化，请重新生成计划", true));
        }
        let mut map = map;
        preserve_project_map_name(&root, &imported.source_path, &mut map)?;
        let mut catalog_map = map.clone();
        catalog_map.map_id = target_slot;
        let map_list_bytes = workspace_map_resources::encode_project_map_catalog(&assets, &[catalog_map])?;
        let scenario_inventory = self.scenario_deployment_inventory(
            &assets,
            target_scope,
            Some(MapDeploymentContext {
                mappings: &mappings,
                target_slot,
                deployed_area_count: map.area_count,
            }),
            &BTreeMap::new(),
        )?;
        if !scenario_inventory.blockers.is_empty() {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                scenario_inventory.blockers.join("；"),
                true,
            ));
        }
        let planned_scenario_inventory = scenario_inventory.clone();
        let event_inventory =
            self.event_deployment_inventory(&assets, target_scope, &BTreeMap::new())?;
        if !event_inventory.blockers.is_empty() {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                event_inventory.blockers.join("；"),
                true,
            ));
        }
        let managed_resource_ids = deployment_inventory.resource_ids;
        let managed_resource_files = deployment_inventory.state_files;
        let managed_resource_removals = deployment_inventory.removal_names;
        let scenario_import_ids = scenario_inventory.import_ids;
        let scenario_tombstone_import_ids = scenario_inventory.tombstone_import_ids;
        let scenario_state_files = scenario_inventory.state_files;
        let scenario_removal_files = scenario_inventory.removed_asset_files;
        let event_import_ids = event_inventory.import_ids.clone();
        let event_state_files = event_inventory.state_files.clone();
        let mut current_plan_files = mappings
            .iter()
            .map(|mapping| {
                deployment_relative_path(
                    DeployTargetScope::Assets,
                    target_scope,
                    &mapping.target_path,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        current_plan_files.push(deployment_relative_path(DeployTargetScope::Assets, target_scope, "maplist.xml")?);
        current_plan_files.extend(scenario_inventory.file_names);
        current_plan_files.extend(event_inventory.file_names.clone());
        current_plan_files.extend(deployment_inventory.file_names);
        validate_unique_deploy_paths(&current_plan_files)?;
        current_plan_files.sort();
        if current_plan_files != plan.managed_files {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "部署计划的文件库存与当前受管资源状态不一致，请重新生成计划",
                true,
            ));
        }
        let current_obsolete_map_files = find_obsolete_map_files(&assets, target_slot)?;
        let mut current_removed_asset_files = scenario_removal_files.clone();
        current_removed_asset_files.extend(event_inventory.removed_asset_files.iter().cloned());
        let current_planned_removals = planned_deploy_removals(
            target_scope,
            &current_obsolete_map_files,
            &current_removed_asset_files,
            &managed_resource_removals,
            &current_plan_files,
        )?;
        if current_planned_removals != plan.planned_removals {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "部署计划的删除库存与当前地图及事件资源状态不一致，请重新生成计划",
                true,
            ));
        }
        let next_revision = increment_revision(summary.revision)?;
        let target = match target_scope {
            DeployTargetScope::Assets => assets.as_path(),
            DeployTargetScope::Main => main.as_path(),
            DeployTargetScope::App => app.as_path(),
        };
        let transaction_root = deployment_transaction_root(&root, target_scope);
        control.checkpoint(
            "preparing",
            2,
            "正在创建目标目录的可取消影子副本",
            "deployment.apply.progress.preparing",
        )?;
        let mut exchange = match target_scope {
            DeployTargetScope::App => DeploymentTransaction::FileBatch(
                prepare_file_batch_exchange(target, &transaction_root, &request.operation_id)?,
            ),
            DeployTargetScope::Assets | DeployTargetScope::Main => {
                DeploymentTransaction::Directory(prepare_directory_exchange_cancellable(
                    target,
                    &transaction_root,
                    &request.operation_id,
                    control.is_canceled,
                )?)
            }
        };
        control.checkpoint(
            "staging",
            3,
            "正在暂存地图、场景、事件与受管资源",
            "deployment.apply.progress.staging",
        )?;
        let staging_assets_root = match target_scope {
            DeployTargetScope::Assets => exchange.staging_root().to_path_buf(),
            DeployTargetScope::Main => exchange.staging_root().join("assets"),
            DeployTargetScope::App => exchange.staging_root().join("src/main/assets"),
        };
        let obsolete_inventory_root = match target_scope {
            DeployTargetScope::App => assets.as_path(),
            DeployTargetScope::Assets | DeployTargetScope::Main => staging_assets_root.as_path(),
        };
        if directory_tree_sha256(obsolete_inventory_root, "地图部署暂存基线", "STALE_DEPLOY_PLAN")? != target_baseline {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", "地图资源在暂存期间发生变化，请重新生成计划", true));
        }
        let obsolete_map_files =
            find_obsolete_map_files(obsolete_inventory_root, target_slot)?;
        if obsolete_map_files != current_obsolete_map_files {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "目标地图文件在事务准备期间发生变化，请重新生成计划",
                true,
            ));
        }
        for path in &obsolete_map_files {
            let target_path =
                deployment_relative_path(DeployTargetScope::Assets, target_scope, path)?;
            if !exchange.remove_file(Path::new(&target_path))? {
                return Err(CommandError::new(
                    "STALE_DEPLOY_PLAN",
                    format!("待替换地图文件在事务准备期间发生变化：{path}"),
                    true,
                ));
            }
        }
        let asset_removal_paths = planned_deploy_removals(
            target_scope,
            &[],
            &current_removed_asset_files,
            &[],
            &current_plan_files,
        )?;
        for path in &asset_removal_paths {
            if !exchange.remove_file(Path::new(path))? {
                return Err(CommandError::new(
                    "STALE_DEPLOY_PLAN",
                    format!("待删除场景或事件资产在事务准备期间发生变化：{path}"),
                    true,
                ));
            }
        }
        for path in &managed_resource_removals {
            if !exchange.remove_file(Path::new(path))? {
                return Err(CommandError::new(
                    "STALE_DEPLOY_PLAN",
                    format!("待删除受管资源在事务准备期间发生变化：{path}"),
                    true,
                ));
            }
        }
        let removed_files = plan.planned_removals.clone();
        let mut applied_files = Vec::with_capacity(
            mappings
                .len()
                .saturating_add(scenario_state_files.len())
                .saturating_add(event_state_files.len())
                .saturating_add(managed_resource_files.len()),
        );
        let mut applied_map_files = Vec::with_capacity(mappings.len());
        for mapping in &mappings {
            let bytes = read_map_deployment_file(
                &imported.working_copy_path,
                &map,
                target_slot,
                mapping,
            )?;
            let target_path = deployment_relative_path(
                DeployTargetScope::Assets,
                target_scope,
                &mapping.target_path,
            )?;
            exchange.stage_file(Path::new(&target_path), &bytes)?;
            applied_files.push(target_path);
            applied_map_files.push(mapping.target_path.clone());
        }
        applied_map_files.sort();
        let map_list_path = deployment_relative_path(DeployTargetScope::Assets, target_scope, "maplist.xml")?;
        exchange.stage_file(Path::new(&map_list_path), &map_list_bytes)?;
        applied_files.push(map_list_path);
        validate_native_map_files(
            &staging_assets_root,
            target_slot,
            &map,
            &applied_map_files,
            &imported.working_copy_path,
        )?;
        for state in scenario_state_files {
            let target_path = deployment_relative_path(
                DeployTargetScope::Assets,
                target_scope,
                &state.relative_path,
            )?;
            exchange.stage_file(Path::new(&target_path), &state.bytes)?;
            applied_files.push(target_path);
        }
        for state in event_state_files {
            let target_path = deployment_relative_path(
                DeployTargetScope::Assets,
                target_scope,
                &state.relative_path,
            )?;
            exchange.stage_file(Path::new(&target_path), &state.bytes)?;
            applied_files.push(target_path);
        }
        for state in managed_resource_files {
            let target_path =
                deployment_relative_path(state.target_scope, target_scope, &state.relative_path)?;
            exchange.stage_file(Path::new(&target_path), &state.bytes)?;
            applied_files.push(target_path);
        }
        validate_staged_map_bundle(
            self.root.as_ref().ok_or_else(|| CommandError::internal("工程根目录不存在"))?,
            &assets,
            &staging_assets_root,
            target_scope,
            &map,
            target_slot,
            &applied_files,
            &removed_files,
        )?;
        control.checkpoint(
            "verifying",
            4,
            "正在复检完整部署暂存结果",
            "deployment.apply.progress.verifying",
        )?;
        self.managed_resources.verify_staged_deployment(
            &managed_resource_ids,
            exchange.staging_root(),
            target_scope,
            &applied_files,
            &removed_files,
        )?;
        if !scenario_import_ids.is_empty() {
            with_staged_assets(
                &assets, &staging_assets_root, target_scope, &applied_files, &removed_files,
                |verification_assets| validate_staged_imported_scenarios(
                    self.root.as_deref().ok_or_else(|| CommandError::internal("工程根目录不存在"))?,
                    &self.imported_scenarios, &scenario_import_ids, verification_assets,
                ),
            )?;
        }
        for import_id in &scenario_tombstone_import_ids {
            let tombstone = self.scenario_tombstones.get(import_id).ok_or_else(|| {
                CommandError::new(
                    "STALE_DEPLOY_PLAN",
                    "场景删除 tombstone 在事务暂存期间失效",
                    true,
                )
            })?;
            for file_name in [
                tombstone.identity.file_name.as_str(),
                tombstone.identity.areas_enable.as_str(),
            ] {
                if !scenario_removal_files.iter().any(|name| name.eq_ignore_ascii_case(file_name)) {
                    continue;
                }
                match fs::symlink_metadata(staging_assets_root.join(file_name)) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(CommandError::new(
                            "DEPLOYMENT_VERIFICATION_FAILED",
                            format!("无法复检已暂存删除的场景文件 {file_name}：{error}"),
                            false,
                        ));
                    }
                    Ok(_) => {
                        return Err(CommandError::new(
                            "DEPLOYMENT_VERIFICATION_FAILED",
                            format!("场景删除事务暂存后仍存在文件 {file_name}"),
                            false,
                        ));
                    }
                }
            }
        }
        for import_id in &event_import_ids {
            let imported = self
                .imported_event_documents
                .get(import_id)
                .ok_or_else(|| {
                    CommandError::new("STALE_DEPLOY_PLAN", "事件部署源工作副本已失效", true)
                })?;
            let inspection = inspect_scenario_events_xml(
                &staging_assets_root.join(&imported.contract.file_name),
            )?;
            let blocking_issues = validate_scenario_event_bundle(
                &inspection.document,
                &inspection.contract,
                inspection.popup_layout.as_ref(),
            )
            .into_iter()
            .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
            .count();
            if inspection.contract != imported.contract
                || inspection.document != imported.document
                || inspection.popup_layout != imported.popup_layout
                || blocking_issues != 0
            {
                return Err(CommandError::new(
                    "DEPLOYMENT_VERIFICATION_FAILED",
                    format!(
                        "暂存目录中的事件工作副本 {import_id} 与目标文档、媒体库存或弹窗布局不一致"
                    ),
                    false,
                ));
            }
        }
        let fresh_scenario_inventory = self.scenario_deployment_inventory(
            &assets,
            target_scope,
            Some(MapDeploymentContext {
                mappings: &mappings,
                target_slot,
                deployed_area_count: map.area_count,
            }),
            &BTreeMap::new(),
        )?;
        if fresh_scenario_inventory != planned_scenario_inventory {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "场景来源、tombstone 或场景工作副本在事务暂存期间发生变化，请重新生成计划",
                true,
            ));
        }
        let fresh_event_inventory =
            self.event_deployment_inventory(&assets, target_scope, &BTreeMap::new())?;
        if fresh_event_inventory != event_inventory {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "事件源或事件工作副本在事务暂存期间发生变化，请重新生成计划",
                true,
            ));
        }
        let mut scenario_source_baselines = BTreeMap::new();
        let mut event_source_baselines = BTreeMap::new();
        for import_id in &scenario_import_ids {
            let imported = self
                .imported_scenarios
                .get(import_id)
                .expect("场景部署暂存复检后活动场景必须仍存在");
            let areas_enable = imported.scenario.areas_enable.as_deref().ok_or_else(|| {
                CommandError::new(
                    "DEPLOYMENT_VERIFICATION_FAILED",
                    "场景部署目标缺少唯一地块启用 BIN 身份",
                    false,
                )
            })?;
            scenario_source_baselines.insert(
                import_id.clone(),
                scenario_owned_source_fingerprint(
                    &staging_assets_root,
                    &imported.contract.file_name,
                    areas_enable,
                )?,
            );
        }
        for import_id in &scenario_tombstone_import_ids {
            let tombstone = self
                .scenario_tombstones
                .get(import_id)
                .expect("场景部署暂存复检后 tombstone 必须仍存在");
            scenario_source_baselines.insert(
                import_id.clone(),
                scenario_owned_source_fingerprint(
                    &staging_assets_root,
                    &tombstone.identity.file_name,
                    &tombstone.identity.areas_enable,
                )?,
            );
        }
        for import_id in &event_import_ids {
            let imported = self
                .imported_event_documents
                .get(import_id)
                .expect("事件部署暂存复检后事件文档必须仍存在");
            let inspection = inspect_scenario_events_xml(
                &staging_assets_root.join(&imported.contract.file_name),
            )?;
            event_source_baselines.insert(
                import_id.clone(),
                scenario_events_source_fingerprint(&inspection.contract),
            );
        }
        applied_files.sort();
        let map_count = projected_map_count(&assets, target_slot)?;
        let managed_resource_checkpoints = self
            .managed_resources
            .validate_deployment_checkpoints(&managed_resource_ids)?;
        let deployed_map_baseline = map_deployment_baseline::prepare_map_deployment_baseline(
            &imported, source_map_id, self.working_copy_root.as_ref()
                .ok_or_else(|| CommandError::internal("地图部署缺少工作副本目录"))?,
            &import_id, &request.operation_id,
        )?;
        if directory_tree_sha256(&assets, "地图部署提交基线", "STALE_DEPLOY_PLAN")? != target_baseline
            || directory_tree_sha256(&imported.working_copy_path, "地图部署来源", "STALE_DEPLOY_PLAN")? != map_baseline.source_tree_sha256 {
            return Err(CommandError::new("STALE_DEPLOY_PLAN", "地图资源在部署提交前发生变化，已停止写入", true));
        }
        control.enter_commit(
            "committing",
            5,
            "正在原子交换部署目录",
            "deployment.apply.progress.committing",
        )?;
        let backup_path = exchange.commit()?;
        if let Some(imported) = self.imported_packages.get_mut(&import_id) {
            imported.saved_working_copy_path = imported.working_copy_path.clone();
            imported.deployed_working_copy_path = deployed_map_baseline;
        }
        for import_id in &scenario_import_ids {
            if let Some(imported) = self.imported_scenarios.get_mut(import_id) {
                imported.saved_working_copy_path = imported.working_copy_path.clone();
                imported.deployed_working_copy_path = imported.working_copy_path.clone();
                imported.source_baseline_sha256 = Some(
                    scenario_source_baselines
                        .remove(import_id)
                        .expect("活动场景暂存来源基线必须已经生成"),
                );
            }
        }
        for import_id in &scenario_tombstone_import_ids {
            if let Some(imported) = self.scenario_tombstones.get_mut(import_id) {
                imported.saved_working_copy_path = imported.working_copy_path.clone();
                imported.deployed_working_copy_path = imported.working_copy_path.clone();
                imported.source_baseline_sha256 = Some(
                    scenario_source_baselines
                        .remove(import_id)
                        .expect("场景 tombstone 暂存来源基线必须已经生成"),
                );
            }
        }
        for import_id in &event_import_ids {
            if let Some(imported) = self.imported_event_documents.get_mut(import_id) {
                imported.saved_working_copy_path = imported.working_copy_path.clone();
                imported.deployed_working_copy_path = imported.working_copy_path.clone();
                imported.source_baseline_sha256 = event_source_baselines.remove(import_id);
            }
        }
        self.managed_resources
            .apply_validated_deployment_checkpoints(managed_resource_checkpoints);
        let mut next = summary;
        next.revision = next_revision;
        next.map_count = map_count;
        if next.active_map_id == target_slot {
            next.area_count = map.area_count;
        }
        next.dirty_import_ids = self.dirty_import_ids();
        next.dirty = !next.dirty_import_ids.is_empty();
        next.pending_deployment_import_ids = self.pending_deployment_import_ids();
        next.can_undo = self.history.can_undo();
        next.can_redo = self.history.can_redo();
        self.summary = Some(next.clone());
        self.deploy_plans.remove(&plan.plan_id);
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: next.revision,
            value: DeployResult {
                map_resource_state: None,
                plan_id: plan.plan_id,
                target_scope,
                applied_files,
                removed_files,
                backup_path: native_path_string(&backup_path),
                source: DeployResultSource::Map {
                    source_map_id,
                    target_slot,
                },
            },
            warnings: std::iter::once(ValidationIssue::info(
                "DEPLOYMENT_BACKUP_RETAINED",
                match target_scope {
                    DeployTargetScope::Assets => "部署已完成，原 assets 目录保留在事务备份路径",
                    DeployTargetScope::Main => "部署已完成，原 main 目录保留在事务备份路径",
                    DeployTargetScope::App => {
                        "部署已完成，本次受管文件原值保留在独立文件批事务备份路径"
                    }
                },
            )).chain(planned_scenario_inventory.notices.iter().map(|notice|
                ValidationIssue::info("LEGACY_AREA_ENABLE_ADAPTED", notice.clone()))).collect(),
        })
    }

    pub(super) fn apply_resource_deploy(
        &mut self,
        operation_id: String,
        summary: ProjectSummary,
        plan: DeployPlan,
        planned_inventory: ManagedDeploymentInventory,
        deployment_target_baselines: Vec<DeploymentTargetBaseline>,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<DeployResult>, CommandError> {
        control.checkpoint(
            "inventory",
            1,
            "正在复检场景、事件与受管资源库存",
            "deployment.apply.progress.inventory",
        )?;
        let (
            source_kind,
            planned_scenario_import_ids,
            planned_scenario_tombstone_import_ids,
            planned_event_import_ids,
            planned_resource_ids,
            planned_scenario_targets,
            planned_event_targets,
        ) = match &plan.source {
            DeployPlanSource::ProjectResources {
                kind,
                managed_resource_ids,
            } => (
                ResourceDeploymentSourceKind::Project(*kind),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                managed_resource_ids.clone(),
                Vec::new(),
                Vec::new(),
            ),
            DeployPlanSource::ScenarioResources {
                kind,
                scenario_import_ids,
                scenario_tombstone_import_ids,
                event_import_ids,
                managed_resource_ids,
                scenario_targets,
                event_targets,
            } => (
                ResourceDeploymentSourceKind::Scenario(*kind),
                scenario_import_ids.clone(),
                scenario_tombstone_import_ids.clone(),
                event_import_ids.clone(),
                managed_resource_ids.clone(),
                scenario_targets.clone(),
                event_targets.clone(),
            ),
            DeployPlanSource::Map { .. } => {
                return Err(CommandError::internal(
                    "地图部署计划不能进入非地图资源部署执行器",
                ));
            }
        };
        let inventory = self.managed_resources.file_batch_deployment_inventory()?;
        if inventory != planned_inventory || inventory.resource_ids != planned_resource_ids {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "资源部署计划与当前项目级受管资源库存不一致，请重新生成计划",
                true,
            ));
        }
        if inventory.target_scope != plan.target_scope {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "资源部署计划的目录交换作用域已经变化，请重新生成计划",
                true,
            ));
        }
        let blockers = self.managed_resources.deployment_blockers();
        if !blockers.is_empty() {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                blockers.join("；"),
                true,
            ));
        }
        let root = self
            .root
            .as_ref()
            .cloned()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let app = root.join("app");
        let main = app.join("src/main");
        let assets = main.join("assets");
        let canonical_assets_target = fs::canonicalize(&assets).map_err(|error| {
            CommandError::new(
                "INVALID_REMAKE_PROJECT",
                format!("无法规范化 WC2 assets 目录：{error}"),
                false,
            )
        })?;
        let includes_scenario_resources = matches!(
            source_kind,
            ResourceDeploymentSourceKind::Scenario(_)
        );
        let scenario_targets = index_scenario_target_bindings(planned_scenario_targets)?;
        let event_targets = index_event_target_bindings(planned_event_targets)?;
        verify_target_baselines(&assets, &deployment_target_baselines)?;
        let scenario_inventory = if includes_scenario_resources {
            self.scenario_deployment_inventory(
                &assets,
                plan.target_scope,
                None,
                &scenario_targets,
            )?
        } else {
            ScenarioDeploymentInventory::default()
        };
        let event_inventory = if includes_scenario_resources {
            self.event_deployment_inventory(&assets, plan.target_scope, &event_targets)?
        } else {
            EventDeploymentInventory::default()
        };
        if !scenario_inventory.blockers.is_empty() || !event_inventory.blockers.is_empty() {
            let mut reasons = scenario_inventory.blockers.clone();
            reasons.extend(event_inventory.blockers.iter().cloned());
            reasons.sort();
            reasons.dedup();
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                reasons.join("；"),
                true,
            ));
        }
        if scenario_inventory.import_ids != planned_scenario_import_ids
            || scenario_inventory.tombstone_import_ids
                != planned_scenario_tombstone_import_ids
            || event_inventory.import_ids != planned_event_import_ids
        {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "场景、删除 tombstone 或事件部署库存已经变化，请重新生成计划",
                true,
            ));
        }
        let mut current_files = scenario_inventory.file_names.clone();
        current_files.extend(event_inventory.file_names.iter().cloned());
        current_files.extend(inventory.file_names.iter().cloned());
        validate_unique_deploy_paths(&current_files)?;
        current_files.sort();
        if current_files != plan.managed_files {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "资源部署计划的写入库存已经变化，请重新生成计划",
                true,
            ));
        }
        let mut removed_asset_files = scenario_inventory.removed_asset_files.clone();
        removed_asset_files.extend(event_inventory.removed_asset_files.iter().cloned());
        let current_removals = planned_deploy_removals(
            inventory.target_scope,
            &[],
            &removed_asset_files,
            &inventory.removal_names,
            &current_files,
        )?;
        if current_removals != plan.planned_removals {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "资源部署计划的删除库存已经变化，请重新生成计划",
                true,
            ));
        }
        if scenario_inventory.import_ids.is_empty()
            && scenario_inventory.tombstone_import_ids.is_empty()
            && event_inventory.import_ids.is_empty()
            && inventory.resource_ids.is_empty()
        {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                if includes_scenario_resources {
                    "当前已没有需要发布的场景、事件或联动项目资源变化"
                } else {
                    "当前已没有需要发布的项目级受管资源变化"
                },
                true,
            ));
        }
        let next_revision = increment_revision(summary.revision)?;

        let target = match plan.target_scope {
            DeployTargetScope::Assets => assets.as_path(),
            DeployTargetScope::Main => main.as_path(),
            DeployTargetScope::App => app.as_path(),
        };
        let transaction_root = deployment_transaction_root(&root, plan.target_scope);
        control.checkpoint(
            "preparing",
            2,
            "正在创建目标目录的可取消影子副本",
            "deployment.apply.progress.preparing",
        )?;
        let mut exchange = match plan.target_scope {
            DeployTargetScope::App => DeploymentTransaction::FileBatch(
                prepare_file_batch_exchange(target, &transaction_root, &operation_id)?,
            ),
            DeployTargetScope::Assets | DeployTargetScope::Main => {
                DeploymentTransaction::Directory(prepare_directory_exchange_cancellable(
                    target,
                    &transaction_root,
                    &operation_id,
                    control.is_canceled,
                )?)
            }
        };
        control.checkpoint(
            "staging",
            3,
            "正在暂存场景、事件与受管资源",
            "deployment.apply.progress.staging",
        )?;
        for path in &plan.planned_removals {
            if !exchange.remove_file(Path::new(path))? {
                return Err(CommandError::new(
                    "STALE_DEPLOY_PLAN",
                    format!("待删除资源在事务准备期间发生变化：{path}"),
                    true,
                ));
            }
        }
        let mut applied_files = Vec::with_capacity(
            scenario_inventory
                .state_files
                .len()
                .saturating_add(event_inventory.state_files.len())
                .saturating_add(inventory.state_files.len()),
        );
        for state in &scenario_inventory.state_files {
            let target_path = deployment_relative_path(
                DeployTargetScope::Assets,
                plan.target_scope,
                &state.relative_path,
            )?;
            exchange.stage_file(Path::new(&target_path), &state.bytes)?;
            applied_files.push(target_path);
        }
        for state in &event_inventory.state_files {
            let target_path = deployment_relative_path(
                DeployTargetScope::Assets,
                plan.target_scope,
                &state.relative_path,
            )?;
            exchange.stage_file(Path::new(&target_path), &state.bytes)?;
            applied_files.push(target_path);
        }
        for state in &inventory.state_files {
            let target_path = deployment_relative_path(
                state.target_scope,
                plan.target_scope,
                &state.relative_path,
            )?;
            exchange.stage_file(Path::new(&target_path), &state.bytes)?;
            applied_files.push(target_path);
        }
        control.checkpoint(
            "verifying",
            4,
            "正在复检完整资源部署暂存结果",
            "deployment.apply.progress.verifying",
        )?;
        self.managed_resources.verify_staged_deployment(
            &inventory.resource_ids,
            exchange.staging_root(),
            plan.target_scope,
            &applied_files,
            &plan.planned_removals,
        )?;
        let staging_assets_root = match plan.target_scope {
            DeployTargetScope::Assets => exchange.staging_root().to_path_buf(),
            DeployTargetScope::Main => exchange.staging_root().join("assets"),
            DeployTargetScope::App => exchange.staging_root().join("src/main/assets"),
        };
        if applied_files.contains(&deployment_relative_path(
            DeployTargetScope::Assets, plan.target_scope, "armydef.xml",
        )?) {
            with_staged_assets(
                &assets, &staging_assets_root, plan.target_scope,
                &applied_files, &plan.planned_removals, |verification_assets| {
                    project_path_support::ensure_army_production_runtime(
                        self.root.as_ref().ok_or_else(|| CommandError::internal("工程根目录不存在"))?,
                        &adapters::inspect_army_definitions(verification_assets)?,
                    )?;
                    validate_staged_army_references(verification_assets)
                },
            )?;
        }
        if !scenario_inventory.import_ids.is_empty() {
            with_staged_scenario_assets(
                &assets, &staging_assets_root, plan.target_scope,
                &applied_files, &plan.planned_removals,
                &self.imported_scenarios, &scenario_inventory.import_ids,
                |verification_assets| validate_staged_imported_scenarios(
                    self.root.as_deref().ok_or_else(|| CommandError::internal("工程根目录不存在"))?,
                    &self.imported_scenarios, &scenario_inventory.import_ids, verification_assets,
                ),
            )?;
        }
        for import_id in &scenario_inventory.tombstone_import_ids {
            let tombstone = self.scenario_tombstones.get(import_id).ok_or_else(|| {
                CommandError::new(
                    "STALE_DEPLOY_PLAN",
                    "场景删除 tombstone 在事务暂存期间失效",
                    true,
                )
            })?;
            for file_name in [
                tombstone.identity.file_name.as_str(),
                tombstone.identity.areas_enable.as_str(),
            ] {
                if !scenario_inventory.removed_asset_files.iter().any(|name| name.eq_ignore_ascii_case(file_name)) {
                    continue;
                }
                match fs::symlink_metadata(staging_assets_root.join(file_name)) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(CommandError::new(
                            "DEPLOYMENT_VERIFICATION_FAILED",
                            format!("无法复检已暂存删除的场景文件 {file_name}：{error}"),
                            false,
                        ));
                    }
                    Ok(_) => {
                        return Err(CommandError::new(
                            "DEPLOYMENT_VERIFICATION_FAILED",
                            format!("场景删除事务暂存后仍存在文件 {file_name}"),
                            false,
                        ));
                    }
                }
            }
        }
        for import_id in &event_inventory.import_ids {
            let imported = self
                .imported_event_documents
                .get(import_id)
                .ok_or_else(|| {
                    CommandError::new("STALE_DEPLOY_PLAN", "事件部署源工作副本已失效", true)
                })?;
            let inspection = inspect_scenario_events_xml(
                &staging_assets_root.join(&imported.contract.file_name),
            )?;
            let blocking_issues = validate_scenario_event_bundle(
                &inspection.document,
                &inspection.contract,
                inspection.popup_layout.as_ref(),
            )
            .into_iter()
            .filter(|issue| matches!(issue.level, domain::IssueLevel::Error))
            .count();
            if inspection.contract != imported.contract
                || inspection.document != imported.document
                || inspection.popup_layout != imported.popup_layout
                || blocking_issues != 0
            {
                return Err(CommandError::new(
                    "DEPLOYMENT_VERIFICATION_FAILED",
                    format!(
                        "暂存目录中的事件工作副本 {import_id} 与目标文档、媒体库存或弹窗布局不一致"
                    ),
                    false,
                ));
            }
        }
        let fresh_inventory = self.managed_resources.file_batch_deployment_inventory()?;
        if fresh_inventory != inventory {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "项目资源来源或工作副本在事务暂存期间发生变化，请重新生成计划",
                true,
            ));
        }
        let fresh_scenario_inventory = if includes_scenario_resources {
            self.scenario_deployment_inventory(
                &assets,
                plan.target_scope,
                None,
                &scenario_targets,
            )?
        } else {
            ScenarioDeploymentInventory::default()
        };
        if fresh_scenario_inventory != scenario_inventory {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "场景来源、tombstone 或工作副本在事务暂存期间发生变化，请重新生成计划",
                true,
            ));
        }
        let fresh_event_inventory = if includes_scenario_resources {
            self.event_deployment_inventory(&assets, plan.target_scope, &event_targets)?
        } else {
            EventDeploymentInventory::default()
        };
        if fresh_event_inventory != event_inventory {
            return Err(CommandError::new(
                "STALE_DEPLOY_PLAN",
                "事件源或事件工作副本在事务暂存期间发生变化，请重新生成计划",
                true,
            ));
        }
        verify_target_baselines(&assets, &deployment_target_baselines)?;
        let mut scenario_source_baselines = BTreeMap::new();
        let mut event_source_baselines = BTreeMap::new();
        for import_id in &scenario_inventory.import_ids {
            let imported = self
                .imported_scenarios
                .get(import_id)
                .expect("场景部署暂存复检后活动场景必须仍存在");
            let areas_enable = imported.scenario.areas_enable.as_deref().ok_or_else(|| {
                CommandError::new(
                    "DEPLOYMENT_VERIFICATION_FAILED",
                    "场景部署目标缺少唯一地块启用 BIN 身份",
                    false,
                )
            })?;
            scenario_source_baselines.insert(
                import_id.clone(),
                scenario_owned_source_fingerprint(
                    &staging_assets_root,
                    &imported.contract.file_name,
                    areas_enable,
                )?,
            );
        }
        for import_id in &scenario_inventory.tombstone_import_ids {
            let tombstone = self
                .scenario_tombstones
                .get(import_id)
                .expect("场景部署暂存复检后 tombstone 必须仍存在");
            scenario_source_baselines.insert(
                import_id.clone(),
                scenario_owned_source_fingerprint(
                    &staging_assets_root,
                    &tombstone.identity.file_name,
                    &tombstone.identity.areas_enable,
                )?,
            );
        }
        for import_id in &event_inventory.import_ids {
            let imported = self
                .imported_event_documents
                .get(import_id)
                .expect("事件部署暂存复检后事件文档必须仍存在");
            let inspection = inspect_scenario_events_xml(
                &staging_assets_root.join(&imported.contract.file_name),
            )?;
            event_source_baselines.insert(
                import_id.clone(),
                scenario_events_source_fingerprint(&inspection.contract),
            );
        }
        applied_files.sort();
        let managed_resource_checkpoints = self
            .managed_resources
            .validate_deployment_checkpoints(&inventory.resource_ids)?;
        let checkpoint_only = applied_files.is_empty() && plan.planned_removals.is_empty();
        if checkpoint_only {
            self.managed_resources.verify_checkpoint_only_deployment(&inventory.resource_ids)?;
        }
        control.enter_commit(
            "committing",
            5,
            "正在原子交换部署目录",
            "deployment.apply.progress.committing",
        )?;
        let backup_path = if checkpoint_only {
            drop(exchange);
            PathBuf::new()
        } else {
            exchange.commit()?
        };
        for import_id in &scenario_inventory.import_ids {
            if let Some(imported) = self.imported_scenarios.get_mut(import_id) {
                imported.saved_working_copy_path = imported.working_copy_path.clone();
                imported.deployed_working_copy_path = imported.working_copy_path.clone();
                if let Some(binding) = scenario_targets.get(import_id) {
                    imported.source_path = canonical_assets_target.join(&binding.scenario_path);
                }
                imported.source_baseline_sha256 = Some(
                    scenario_source_baselines
                        .remove(import_id)
                        .expect("活动场景暂存来源基线必须已经生成"),
                );
            }
        }
        for import_id in &scenario_inventory.tombstone_import_ids {
            if let Some(imported) = self.scenario_tombstones.get_mut(import_id) {
                imported.saved_working_copy_path = imported.working_copy_path.clone();
                imported.deployed_working_copy_path = imported.working_copy_path.clone();
                imported.source_baseline_sha256 = Some(
                    scenario_source_baselines
                        .remove(import_id)
                        .expect("场景 tombstone 暂存来源基线必须已经生成"),
                );
            }
        }
        for import_id in &event_inventory.import_ids {
            if let Some(imported) = self.imported_event_documents.get_mut(import_id) {
                imported.saved_working_copy_path = imported.working_copy_path.clone();
                imported.deployed_working_copy_path = imported.working_copy_path.clone();
                if let Some(binding) = event_targets.get(import_id) {
                    imported.source_path = canonical_assets_target.join(&binding.document_path);
                }
                imported.source_baseline_sha256 = event_source_baselines.remove(import_id);
            }
        }
        self.managed_resources
            .apply_validated_deployment_checkpoints(managed_resource_checkpoints);
        let mut next = summary;
        next.revision = next_revision;
        next.dirty_import_ids = self.dirty_import_ids();
        next.dirty = !next.dirty_import_ids.is_empty();
        next.pending_deployment_import_ids = self.pending_deployment_import_ids();
        next.can_undo = self.history.can_undo();
        next.can_redo = self.history.can_redo();
        self.summary = Some(next.clone());
        self.deploy_plans.remove(&plan.plan_id);
        let result_source = match source_kind {
            ResourceDeploymentSourceKind::Project(kind) => DeployResultSource::ProjectResources {
                kind,
                applied_resource_ids: inventory.resource_ids.clone(),
            },
            ResourceDeploymentSourceKind::Scenario(kind) => DeployResultSource::ScenarioResources {
                kind,
                deployed_scenario_import_ids: scenario_inventory.import_ids.clone(),
                deployed_scenario_tombstone_import_ids: scenario_inventory
                    .tombstone_import_ids
                    .clone(),
                deployed_event_import_ids: event_inventory.import_ids.clone(),
                applied_resource_ids: inventory.resource_ids.clone(),
            },
        };
        let warning = if includes_scenario_resources {
            ValidationIssue::info(
                "SCENARIO_RESOURCES_DEPLOYED",
                match plan.target_scope {
                    DeployTargetScope::Assets => {
                        "场景、事件及联动资源已发布，原 assets 目录保留在事务备份路径"
                    }
                    DeployTargetScope::Main => {
                        "场景、事件及联动资源已发布，原 main 目录保留在事务备份路径"
                    }
                    DeployTargetScope::App => {
                        "场景、事件及联动资源已发布，原值保留在独立文件批事务备份路径"
                    }
                },
            )
        } else {
            ValidationIssue::info(
                "PROJECT_RESOURCES_DEPLOYED",
                match plan.target_scope {
                    DeployTargetScope::Assets => {
                        "项目级资源已发布，原 assets 目录保留在事务备份路径"
                    }
                    DeployTargetScope::Main => {
                        "项目级资源已发布，原 main 目录保留在事务备份路径"
                    }
                    DeployTargetScope::App => {
                        "项目级资源已发布，原值保留在独立文件批事务备份路径"
                    }
                },
            )
        };
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: DeployResult {
                map_resource_state: None,
                plan_id: plan.plan_id,
                target_scope: plan.target_scope,
                applied_files,
                removed_files: plan.planned_removals,
                backup_path: native_path_string(&backup_path),
                source: result_source,
            },
            warnings: if checkpoint_only { Vec::new() } else { vec![warning] },
        })
    }

    pub fn scan_mod_orphan_resources(
        &self,
        request: CommandEnvelope<ModOrphanScanRequest>,
    ) -> Result<CommandResult<ModOrphanResourceScan>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        self.ensure_no_deployment_recovery_attention()?;
        let summary = self.project_summary()?;
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let scan = mod_slimming::scan(root)?;
        let message = if scan.candidates.is_empty() {
            "未发现可以由静态引用证据证明为孤岛的图片或音频资源"
        } else {
            "扫描仅列出无直接引用且不属于动态命名保护族的资源，清理前仍需逐项确认"
        };
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: scan,
            warnings: vec![ValidationIssue::info("MOD_ORPHAN_SCAN_COMPLETED", message)],
        })
    }

    pub fn remove_mod_orphan_resources(
        &mut self,
        request: CommandEnvelope<RemoveModOrphanResourcesRequest>,
    ) -> Result<CommandResult<ModOrphanRemovalReceipt>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        self.ensure_no_deployment_recovery_attention()?;
        let summary = self.project_summary()?;
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?
            .clone();
        let backup_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("编辑器工作副本根目录尚未初始化"))?
            .join("resource-cleanup-backups");
        let receipt = mod_slimming::remove(&root, &backup_root, &request.payload)?;
        self.deploy_plans.clear();
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: receipt,
            warnings: vec![ValidationIssue::info(
                "MOD_ORPHAN_RESOURCES_REMOVED",
                "所选资源已从 Mod 工程移出并保留在编辑器本地备份目录",
            )],
        })
    }

    pub fn prepare_remake_apk_build(
        &self,
        request: CommandEnvelope<BuildRequest>,
    ) -> Result<PreparedRemakeBuild, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        self.ensure_no_deployment_recovery_attention()?;
        if !summary.pending_deployment_import_ids.is_empty() {
            return Err(CommandError::new(
                "PENDING_DEPLOYMENT_REQUIRED",
                format!(
                    "仍有 {} 个编辑器资源版本尚未部署到 WC2；必须先完成受控部署再构建 APK",
                    summary.pending_deployment_import_ids.len()
                ),
                false,
            )
            .localized("core.command-error.pending-deployment-required")
            .message_param(
                "count",
                summary.pending_deployment_import_ids.len().to_string(),
            ));
        }
        let variant = BuildVariant::parse(&request.payload.variant)?;
        let target_abi = BuildTargetAbi::parse(&request.payload.target_abi)?;
        let mumu_target_id = match (
            request.payload.install_to_mumu,
            request.payload.mumu_target_id.as_deref(),
        ) {
            (true, Some(target_id)) if !target_id.trim().is_empty() => Some(target_id),
            (true, _) => {
                return Err(CommandError::new(
                    "MUMU_TARGET_REQUIRED",
                    "启用 MuMu 安装验收时必须明确选择目标实例",
                    false,
                )
                .field("mumuTargetId"));
            }
            (false, Some(_)) => {
                return Err(CommandError::new(
                    "INVALID_COMMAND",
                    "未启用 MuMu 安装验收时不能提交目标实例",
                    false,
                )
                .field("mumuTargetId"));
            }
            (false, None) => None,
        };
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let environment_root = request
            .payload
            .environment_root
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(Path::new);
        let output_directory = request
            .payload
            .output_directory
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(Path::new)
            .map(remake_build::resolve_build_output_directory)
            .transpose()?;
        let plan = remake_build::create_build_plan_with_options(
            root,
            variant,
            target_abi,
            environment_root,
        )?;
        let app_identity = (variant.uses_coexist_identity() || mumu_target_id.is_some())
            .then(|| inspect_app_build_identity(&root.join("app")).map(|value| value.project))
            .transpose()?;
        if let Some(identity) = &app_identity {
            if !identity.complete
                || identity.manifest_package_name != identity.gradle_application_id
            {
                return Err(CommandError::new(
                    "APP_PACKAGE_IDENTITY_UNRESOLVED",
                    "Manifest 与 Gradle 未提供一致的完整 APK 包名，不能生成可验证的运行包",
                    false,
                ));
            }
        }
        if variant.uses_coexist_identity() {
            let identity = app_identity
                .as_ref()
                .ok_or_else(|| CommandError::internal("并存构建缺少应用身份检查"))?;
            let suffix = plan
                .application_id_suffix()
                .ok_or_else(|| CommandError::internal("并存构建缺少动态包名后缀"))?;
            let actual_application_id = plan
                .application_id()
                .ok_or_else(|| CommandError::internal("并存构建缺少动态包名"))?;
            let expected_application_id = format!("{}{suffix}", identity.package_name);
            if actual_application_id != expected_application_id {
                return Err(CommandError::new(
                    "COEXIST_PACKAGE_IDENTITY_MISMATCH",
                    "ids-coexist.txt 的基础包名与 WC2 Manifest/Gradle 应用身份不一致",
                    false,
                ));
            }
        }
        let mumu_acceptance = if let Some(target_id) = mumu_target_id {
            let identity = app_identity
                .as_ref()
                .ok_or_else(|| CommandError::internal("MuMu 验收缺少应用身份检查"))?;
            let runtime_package = plan.application_id().unwrap_or(&identity.package_name);
            Some(remake_build::create_mumu_acceptance_plan_in_installation(
                root,
                request.payload.mumu_install_directory.as_deref().map(Path::new),
                target_id,
                runtime_package,
                &request.operation_id,
            )?)
        } else {
            None
        };
        if request.payload.install_to_mumu && mumu_acceptance.is_none() {
            return Err(CommandError::new(
                "MUMU_TARGET_REQUIRED",
                "启用 MuMu 安装验收时必须明确选择目标实例",
                false,
            )
            .field("mumuTargetId"));
        }
        let operation_id = request.operation_id;
        let target_name = mumu_acceptance
            .as_ref()
            .map(|acceptance| acceptance.target().name.clone());
        let variant_name = variant.request_name();
        let target_abi_name = target_abi.request_name();
        let accepted = CommandResult {
            operation_id: operation_id.clone(),
            revision: summary.revision,
            value: OperationAccepted {
                operation_id: operation_id.clone(),
                accepted: true,
                message: target_name.as_ref().map_or_else(
                    || format!("{variant_name} / {target_abi_name} APK 构建已进入后台队列"),
                    |name| {
                        format!(
                            "{variant_name} / {target_abi_name} APK 构建与 MuMu 实例 {name} 验收已进入后台队列"
                        )
                    },
                ),
            },
            warnings: vec![ValidationIssue::info(
                "BUILD_QUEUED",
                if target_name.is_some() {
                    "构建、显式目标安装和运行验收将在工作区锁外执行"
                } else {
                    "构建将在工作区锁外执行工程内 Gradle Wrapper"
                },
            )],
        };
        Ok(PreparedRemakeBuild {
            operation_id,
            accepted,
            plan,
            output_directory,
            mumu_acceptance,
        })
    }

    pub fn prepare_mumu_device_discovery(
        &self,
        request: CommandEnvelope<MumuDeviceQuery>,
    ) -> Result<PreparedMumuDeviceDiscovery, CommandError> {
        request.validate_api_version()?;
        
        let summary = self.project_summary()?;
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?
            .clone();
        Ok(PreparedMumuDeviceDiscovery {
            operation_id: request.operation_id,
            revision: summary.revision,
            root,
            installation_directory: request.payload.mumu_install_directory.map(PathBuf::from),
        })
    }

    pub(super) fn deployment_recovery_requires_attention(&self) -> Result<bool, CommandError> {
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        Ok(build_deployment_recovery_overview(root)?.requires_attention)
    }

    pub(super) fn ensure_no_deployment_recovery_attention(&self) -> Result<(), CommandError> {
        let root = self.root.as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let overview = settle_deployment_recovery(root)?;
        if overview.requires_attention {
            return Err(deployment_recovery_error(&overview));
        }
        Ok(())
    }

    pub(super) fn check_revision(&self, expected: Option<u64>) -> Result<(), CommandError> {
        let current = self.project_summary()?.revision;
        if let Some(expected) = expected {
            if expected != current {
                return Err(CommandError::new(
                    "REVISION_CONFLICT",
                    format!("请求 revision {expected} 与当前 {current} 不一致"),
                    true,
                ));
            }
        }
        Ok(())
    }

    pub(super) fn check_import_revision(&self, expected: Option<u64>) -> Result<(), CommandError> {
        let current = self
            .summary
            .as_ref()
            .map(|summary| summary.revision)
            .unwrap_or(0);
        if expected.is_some_and(|expected| expected != current) {
            return Err(CommandError::new(
                "REVISION_CONFLICT",
                format!("请求 revision 与当前 {current} 不一致"),
                true,
            ));
        }
        Ok(())
    }
}

fn validate_staged_map_bundle(
    project_root: &Path,
    assets: &Path,
    staging_assets: &Path,
    scope: DeployTargetScope,
    map: &NativePackageMapManifestV3,
    target_slot: u32,
    applied_files: &[String],
    removed_files: &[String],
) -> Result<(), CommandError> {
    let validate = |root: &Path| {
        if applied_files.contains(&deployment_relative_path(
            DeployTargetScope::Assets, scope, "armydef.xml",
        )?) {
            project_path_support::ensure_army_production_runtime(
                project_root, &adapters::inspect_army_definitions(root)?,
            )?;
            validate_staged_army_references(root)?;
        }
        validate_staged_scenario_map_compatibility(root, target_slot, map.area_count)?;
        let mut target = map.clone();
        target.map_id = target_slot;
        workspace_map_resources::validate_deployed_map_relations(root, &[target], project_root)
    };
    with_staged_assets(assets, staging_assets, scope, applied_files, removed_files, validate)
}

fn validate_staged_imported_scenarios(
    project_root: &Path,
    imported_scenarios: &BTreeMap<String, ImportedScenario>,
    import_ids: &[String],
    assets: &Path,
) -> Result<(), CommandError> {
    for import_id in import_ids {
        let imported = imported_scenarios.get(import_id).ok_or_else(|| {
            CommandError::new("STALE_DEPLOY_PLAN", "场景部署源工作副本已失效", true)
        })?;
        let inspection = inspect_scenario_xml(&assets.join(&imported.contract.file_name))?;
        project_path_support::ensure_scenario_control_runtime(project_root, &inspection.scenario)?;
        if inspection.scenario != imported.scenario
            || inspection.area_enable_state != imported.area_enable_state
            || (inspection.scenario.world_wrap && !inspection.world_wrap_eligibility.eligible)
        {
            return Err(CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                format!("暂存目录中的场景 {} 与目标状态、地块启用表或地图循环资格不一致", imported.scenario.id),
                false,
            ));
        }
    }
    Ok(())
}

fn with_staged_scenario_assets(
    assets: &Path,
    staging_assets: &Path,
    scope: DeployTargetScope,
    applied_files: &[String],
    removed_files: &[String],
    imported_scenarios: &BTreeMap<String, ImportedScenario>,
    import_ids: &[String],
    validate: impl FnOnce(&Path) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    if scope != DeployTargetScope::App {
        return validate(staging_assets);
    }
    
    
    let temporary = tempfile::tempdir()
        .map_err(|error| CommandError::internal(format!("无法准备剧本校验目录：{error}")))?;
    let mut files = BTreeSet::new();
    for import_id in import_ids {
        let imported = imported_scenarios.get(import_id)
            .ok_or_else(|| CommandError::new("STALE_DEPLOY_PLAN", "场景部署源工作副本已失效", true))?;
        files.insert(imported.contract.file_name.clone());
        files.insert(format!("area{}.bin", imported.scenario.map_id));
        if let Some(name) = &imported.scenario.areas_enable { files.insert(name.clone()); }
    }
    for name in files {
        let relative = deployment_relative_path(DeployTargetScope::Assets, scope, &name)?;
        if removed_files.contains(&relative) { continue; }
        let source = if applied_files.contains(&relative) { staging_assets } else { assets };
        match fs::symlink_metadata(source.join(&name)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(CommandError::internal(format!("无法读取剧本校验依赖 {name}：{error}"))),
            Ok(_) => {},
        }
        let bytes = read_working_copy_file(source, &source.join(&name))?;
        write_atomic(&temporary.path().join(&name), &bytes)?;
    }
    validate(temporary.path())
}

fn with_staged_assets(
    assets: &Path,
    staging_assets: &Path,
    scope: DeployTargetScope,
    applied_files: &[String],
    removed_files: &[String],
    validate: impl FnOnce(&Path) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    if scope != DeployTargetScope::App {
        return validate(staging_assets);
    }
    
    
    let temporary = tempfile::tempdir()
        .map_err(|error| CommandError::internal(format!("无法准备地图关联校验目录：{error}")))?;
    let snapshot = prepare_derived_working_copy(assets, temporary.path(), "map-validation")?;
    for path in removed_files {
        if let Some(relative) = path.strip_prefix("src/main/assets/") {
            fs::remove_file(snapshot.staging_root().join(relative)).map_err(|error| {
                CommandError::new("DEPLOYMENT_VERIFICATION_FAILED", format!("无法校验资源删除 {relative}：{error}"), false)
            })?;
        }
    }
    for path in applied_files {
        if let Some(relative) = path.strip_prefix("src/main/assets/") {
            let bytes = read_working_copy_file(staging_assets, &staging_assets.join(relative))?;
            write_atomic(&snapshot.staging_root().join(relative), &bytes)?;
        }
    }
    validate(snapshot.staging_root())
}

fn validate_staged_army_references(assets_root: &Path) -> Result<(), CommandError> {
    let catalog = adapters::inspect_army_definitions(assets_root)?;
    let entries = fs::read_dir(assets_root)
        .map_err(|error| scenario_map_compatibility_error(format!("无法枚举兵种关联剧本：{error}")))?;
    for entry in entries {
        let entry = entry.map_err(|error| scenario_map_compatibility_error(
            format!("无法读取兵种关联剧本目录项：{error}"),
        ))?;
        let Some(file_name) = entry.file_name().to_str().map(str::to_owned) else { continue; };
        if !is_scenario_xml_file_name(&file_name) { continue; }
        let inspection = inspect_scenario_xml(&entry.path())?;
        if let Some(issue) = workspace_summary_validation::validate_scenario_army_runtime_references(
            &file_name, &inspection.scenario, Ok(&catalog), inspection.area_enable_state.as_ref(),
        ).into_iter().find(|issue| matches!(issue.level, domain::IssueLevel::Error)) {
            return Err(CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                format!("兵种修改与剧本 {file_name} 不兼容：{}", issue.message),
                false,
            ));
        }
    }
    Ok(())
}

fn validate_staged_scenario_map_compatibility(
    assets_root: &Path,
    target_map_id: u32,
    target_area_count: u32,
) -> Result<(), CommandError> {
    let mut entries = fs::read_dir(assets_root)
        .map_err(|error| {
            CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                format!("无法枚举部署暂存资源以校验剧本地图引用：{error}"),
                false,
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            CommandError::new(
                "DEPLOYMENT_VERIFICATION_FAILED",
                format!("无法读取部署暂存资源项以校验剧本地图引用：{error}"),
                false,
            )
        })?;
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let file_name = match entry.file_name().into_string() {
            Ok(file_name) => file_name,
            Err(_) => continue,
        };
        if is_scenario_xml_file_name(&file_name) {
            let (inspection, has_unknown_reference_surface) =
                inspect_scenario_xml_for_map_compatibility(&entry.path())?;
            if inspection.scenario.map_id != target_map_id {
                continue;
            }
            if has_unknown_reference_surface {
                return Err(scenario_map_compatibility_error(format!(
                    "{file_name} 包含未建模的地图引用，不能证明与新地图 #{target_map_id} 兼容"
                )));
            }
            let max_area_id = inspection
                .scenario
                .areas
                .keys()
                .chain(inspection.scenario.tax_rules.overrides.keys())
                .copied()
                .max();
            validate_scenario_map_reference_bounds(
                &file_name,
                target_map_id,
                target_area_count,
                max_area_id,
                inspection
                    .area_enable_state
                    .as_ref()
                    .map(|state| state.area_count),
            )?;
            continue;
        }
        if !is_legacy_map_scenario_file_name(&file_name) {
            continue;
        }
        let inspection = inspect_legacy_map_scenario_xml(&entry.path())?;
        if inspection.map_id != target_map_id {
            continue;
        }
        validate_scenario_map_reference_bounds(
            &file_name,
            target_map_id,
            target_area_count,
            inspection.referenced_area_ids.iter().copied().max(),
            inspection
                .area_enable_state
                .as_ref()
                .map(|state| state.area_count),
        )?;
    }
    Ok(())
}

fn validate_scenario_map_reference_bounds(
    file_name: &str,
    target_map_id: u32,
    target_area_count: u32,
    max_area_id: Option<u32>,
    area_enable_count: Option<u32>,
) -> Result<(), CommandError> {
    if let Some(area_id) = max_area_id.filter(|area_id| *area_id >= target_area_count) {
        return Err(scenario_map_compatibility_error(format!(
            "{file_name} 引用地块 {area_id}，但待部署地图 #{target_map_id} 只有 {target_area_count} 个地块"
        )));
    }
    if let Some(area_enable_count) = area_enable_count.filter(|count| *count != target_area_count) {
        return Err(scenario_map_compatibility_error(format!(
            "{file_name} 的地块启用表包含 {area_enable_count} 个地块，但待部署地图 #{target_map_id} 包含 {target_area_count} 个"
        )));
    }
    Ok(())
}

fn scenario_map_compatibility_error(message: String) -> CommandError {
    CommandError::new("DEPLOYMENT_VERIFICATION_FAILED", message, false)
}

#[cfg(test)]
#[path = "resource_deploy_tests.rs"]
mod resource_deploy_tests;
