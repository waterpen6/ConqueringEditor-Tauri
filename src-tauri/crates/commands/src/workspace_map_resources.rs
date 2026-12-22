use super::*;
#[cfg(test)]
#[path = "map_roundtrip_integration_tests.rs"]
mod roundtrip_tests;
#[path = "project_map_management.rs"]
mod management;
pub use management::{ManageProjectMapPayload, MapManagementBlocker, ProjectMapCatalog, ProjectMapCatalogEntry};
pub(crate) use management::ensure_sparse_selection_runtime;
#[path = "map_replacement_related.rs"]
mod related;
#[path = "map_migration_scenario.rs"]
mod migration_scenario;
#[path = "map_migration_placement.rs"]
mod migration_placement;
#[path = "map_migration_gameplay.rs"]
mod migration_gameplay;
#[path = "map_migration_events.rs"]
mod migration_events;
#[path = "map_migration_economy.rs"]
mod migration_economy;
#[path = "map_migration_apply.rs"]
mod migration_apply;
#[path = "map_migration_history.rs"]
mod migration_history;
#[path = "map_replacement_staging.rs"]
mod replacement_staging;
#[path = "map_exchange_refresh.rs"]
mod exchange_refresh;
use related::{prepare_map_related_replacement, RelatedMapReplacement};
pub(crate) use related::{map_dependent_event_indexes, map_event_binding_supported};

const MAP_RESOURCE_EXPORT_IMPORT_ID: &str = "current-project-map-resources";
const MAP_REPLACEMENT_TOKEN_PROTOCOL: &str = "project-map-replacement/v6-migration";
const CLEANUP_SAMPLE_LIMIT: usize = 16;
const MAX_CLEANUP_FILE_COUNT: usize = 50_000;
const EVENT_DOCUMENT_FILES: [&str; 2] = ["scenario_events.xml", "conquest_events.xml"];
const EVENT_ASSET_DIRECTORIES: [&str; 3] = ["event_images", "event_media", "event_popup"];
const CONQUEST_COUNTRY_BINDINGS_FILE: &str = "ew3_conquest_country.xml";
const SCENARIO_RELATED_FILES: [&str; 5] = [
    domain::GAMEPLAY_RULES_FILE,
    "battlelist.xml",
    "conquestlist.xml",
    MAP_DISPLAY_FILE,
    CONQUEST_COUNTRY_BINDINGS_FILE,
];
const MAP_LIST_FILE: &str = "maplist.xml";
const MAP_RUNTIME_SELECTION_FILE: &str = "map.ini";
const EVENT_SCENARIO_BINDING_ATTRIBUTES: [&str; 7] =
    ["file", "name", "key", "id", "series", "level", "mode"];
const EVENT_DEFINITION_ATTRIBUTES: &[&str] = &[
    "id", "name", "description", "type", "once", "enabled", "hidden", "priority",
    "cooldown", "prerequisite", "branchMode", "weight", "failurePolicy", "failureTimeout",
    "fallbackEventId", "delay",
];
const EVENT_TRIGGER_ATTRIBUTES: &[&str] = &[
    "mode", "round", "rounds", "chance", "period", "randomStart", "randomEnd",
    "sustainTurns", "country", "phase", "area", "sourceCountry", "targetCountry", "eventId",
    "choiceId", "army",
];
const EVENT_NOTICE_ATTRIBUTES: &[&str] = &[
    "enabled", "title", "body", "effect", "background", "popupBackground", "popupStyle",
    "audio", "audioMode", "bgmPolicy", "audioStopPolicy", "audioDurationTurns", "audioLoop",
];
const EVENT_IMAGE_ATTRIBUTES: &[&str] = &["src", "fit"];
const EVENT_CONDITIONS_ATTRIBUTES: &[&str] = &["join"];
const EVENT_EMPTY_ATTRIBUTES: &[&str] = &[];
const EVENT_CHOICES_ATTRIBUTES: &[&str] = &["enabled"];
const EVENT_CHOICE_ATTRIBUTES: &[&str] = &["id", "text", "description"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct MapReplacementInventory {
    map_files: Vec<String>,
    scenario_files: Vec<String>,
    event_files: Vec<String>,
    related_files: Vec<String>,
}

impl MapReplacementInventory {
    fn all_files(&self) -> Vec<String> {
        let mut files = self.map_files.clone();
        files.extend(self.scenario_files.iter().cloned());
        files.extend(self.event_files.iter().cloned());
        files.extend(self.related_files.iter().cloned());
        files.sort();
        files
    }

    fn selected_cleanup_files(
        &self,
        map_ids: &BTreeSet<u32>,
    ) -> Vec<String> {
        self.map_files.iter()
            .filter(|path| managed_map_file_id(path).is_some_and(|id| map_ids.contains(&id)))
            .cloned().collect()
    }

    fn all_file_count(&self) -> usize {
        self.map_files.len()
            + self.scenario_files.len()
            + self.event_files.len()
            + self.related_files.len()
    }
}

#[derive(Debug, Clone, Default)]
struct RelatedConflictInventory {
    scenario_count: usize,
    event_count: usize,
    samples: Vec<String>,
}

#[derive(Debug, Clone)]
struct PreservedScenarioCompatibility {
    file_name: String,
    area_count: u32,
}

impl RelatedConflictInventory {
    fn push_scenario(&mut self, message: String) {
        self.scenario_count = self.scenario_count.saturating_add(1);
        self.push_sample(message);
    }

    fn push_event(&mut self, message: String) {
        self.event_count = self.event_count.saturating_add(1);
        self.push_sample(message);
    }

    fn push_sample(&mut self, message: String) {
        if self.samples.len() < CLEANUP_SAMPLE_LIMIT {
            self.samples.push(message);
        }
    }
}

#[derive(Debug, Clone)]
struct PreparedProjectMapReplacement {
    plan: ProjectMapReplacementPlan,
    imported: ImportedPackage,
    maps: Vec<NativePackageMapManifestV3>,
    map_list_bytes: Vec<u8>,
    related: RelatedMapReplacement,
    inventory: MapReplacementInventory,
    source_tree_sha256: String,
    runtime_map_id: Option<u32>,
}

impl WorkspaceService {
    pub fn prepare_project_map_replacement(
        &self,
        request: CommandEnvelope<PrepareProjectMapReplacementPayload>,
    ) -> Result<CommandResult<ProjectMapReplacementPlan>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        self.ensure_no_deployment_recovery_attention()?;
        let prepared = self.build_project_map_replacement(
            &request.payload.import_id,
            &request.payload.map_ids,
            request.payload.remove_scenarios,
            request.payload.remove_events,
            request.payload.preserve_country_resources,
        )?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: prepared.plan.revision,
            value: prepared.plan,
            warnings: Vec::new(),
        })
    }

    pub fn apply_project_map_replacement(
        &mut self,
        request: CommandEnvelope<ApplyProjectMapReplacementPayload>,
    ) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        self.apply_project_map_replacement_with_control(
            request,
            &|| false,
            &|| true,
            &mut |_| {},
        )
    }

    pub fn apply_project_map_replacement_with_control(
        &mut self,
        request: CommandEnvelope<ApplyProjectMapReplacementPayload>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        self.apply_prepared_project_map_replacement(request, None, is_canceled, begin_commit, on_progress)
    }

    pub(super) fn apply_detached_project_maps(&mut self, import_id: String, map_ids: Vec<u32>, operation_id: String)
        -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        if !self.detached_map_exchange { return Err(CommandError::internal("地图交换上下文缺失")); }
        let prepared = self.build_project_map_replacement(&import_id, &map_ids, false, false, true)?;
        if prepared.plan.blocked {
            let details = prepared.plan.reasons.iter().chain(&prepared.plan.conflict_samples).cloned().collect::<Vec<_>>().join("；");
            return Err(CommandError::new("MAP_MIGRATION_CONFLICT", details, false));
        }
        let request = CommandEnvelope {
            api_version: domain::API_VERSION, operation_id, expected_revision: Some(prepared.plan.revision),
            payload: ApplyProjectMapReplacementPayload { import_id, map_ids, plan_token: prepared.plan.plan_token.clone(),
                confirm_cleanup: true, remove_scenarios: false, remove_events: false, preserve_country_resources: true }
        };
        self.apply_prepared_project_map_replacement(request, Some(prepared), &|| false, &|| true, &mut |_| {})
    }

    fn apply_prepared_project_map_replacement(&mut self, request: CommandEnvelope<ApplyProjectMapReplacementPayload>,
        prepared: Option<PreparedProjectMapReplacement>, is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool, on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate))
        -> Result<CommandResult<ProjectMapReplacementResult>, CommandError> {
        let started = std::time::Instant::now();
        let mut control = TransactionalOperationControl {
            total: DEPLOY_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "validating",
            0,
            "正在校验地图替换请求、确认状态与工程版本",
            "deployment.map-replacement.progress.validating",
        )?;
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        self.ensure_no_deployment_recovery_attention()?;
        if !request.payload.confirm_cleanup {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_CONFIRMATION_REQUIRED",
                "替换地图会删除当前地图资源以及用户选定的关联数据，必须显式确认",
                false,
            )
            .field("confirmCleanup"));
        }
        validate_map_replacement_token(&request.payload.plan_token)?;

        control.checkpoint(
            "inventory",
            1,
            "正在复检来源地图、关联资源策略与冲突库存",
            "deployment.map-replacement.progress.inventory",
        )?;
        let prepared = match prepared { Some(prepared) => prepared, None => self.build_project_map_replacement(
            &request.payload.import_id,
            &request.payload.map_ids,
            request.payload.remove_scenarios,
            request.payload.remove_events,
            request.payload.preserve_country_resources,
        )? };
        if prepared.plan.plan_token != request.payload.plan_token {
            return Err(CommandError::new(
                "STALE_MAP_REPLACEMENT_PLAN",
                "来源地图或当前工程资源已变化，请重新生成地图替换计划",
                true,
            ));
        }
        if prepared.plan.blocked {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_BLOCKED",
                prepared.plan.reasons.join("；"),
                false,
            ));
        }

        crate::game_map_exchange::trace_exchange("apply-plan-verified", started);

        let root = self
            .root
            .as_ref()
            .cloned()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets = root.join("app/src/main/assets");
        control.checkpoint(
            "preparing",
            2,
            "正在创建游戏资源目录的可取消影子副本",
            "deployment.map-replacement.progress.preparing",
        )?;
        let cleanup_files = prepared.inventory.selected_cleanup_files(&prepared.plan.map_ids.iter().copied().collect());
        let mut writable: BTreeSet<String> = cleanup_files.iter().chain(prepared.related.files.keys()).cloned().collect();
        writable.extend([MAP_LIST_FILE.into(), MAP_RUNTIME_SELECTION_FILE.into()]);
        for map in &prepared.maps {
            writable.extend(deploy_file_mappings(map, map.map_id)?.into_iter().map(|mapping| mapping.target_path));
            writable.insert(format!("mapversions{}.xml", map.map_id));
        }
        let exchange = replacement_staging::ReplacementStaging::prepare(&assets, &root,
            &request.operation_id, writable, self.detached_map_exchange, control.is_canceled)?;
        let staged_inventory = collect_map_replacement_inventory(exchange.staging_root())?;
        crate::game_map_exchange::trace_exchange("shadow-created", started);
        if staged_inventory != prepared.inventory {
            return Err(CommandError::new(
                "STALE_MAP_REPLACEMENT_PLAN",
                "目标资源在影子副本创建期间发生变化，请重新生成地图替换计划",
                true,
            ));
        }
        let frozen_files = prepared.inventory.all_files();
        let cleanup_files = prepared.inventory.selected_cleanup_files(
            &prepared.plan.map_ids.iter().copied().collect(),
        );
        let staged_source_tree_sha256 = directory_tree_sha256(
            &prepared.imported.working_copy_path,
            "地图替换来源工作副本",
            "WORKING_COPY_VERIFICATION_FAILED",
        )?;
        let staged_plan_token = build_map_replacement_token(
            prepared.plan.revision,
            &root,
            &prepared.plan.import_id,
            &prepared.imported.contract,
            &staged_source_tree_sha256,
            &prepared.maps,
            prepared.plan.remove_scenarios,
            prepared.plan.remove_events,
            prepared.plan.preserve_country_resources,
            exchange.staging_root(),
            &frozen_files,
        )?;
        if staged_plan_token != request.payload.plan_token {
            return Err(CommandError::new(
                "STALE_MAP_REPLACEMENT_PLAN",
                "来源地图或目标资源在影子副本创建期间发生变化，请重新生成地图替换计划",
                true,
            ));
        }

        control.checkpoint(
            "staging",
            3,
            "正在清理旧地图与已选关联资源并暂存新地图",
            "deployment.map-replacement.progress.staging",
        )?;
        for relative_path in &cleanup_files {
            if !exchange.remove_staged_file(Path::new(relative_path))? {
                return Err(CommandError::new(
                    "STALE_MAP_REPLACEMENT_PLAN",
                    format!("待清理资源在事务准备期间发生变化：{relative_path}"),
                    true,
                ));
            }
        }

        for (path, bytes) in &prepared.related.files {
            exchange.stage_file(Path::new(path), bytes)?;
        }
        let mut applied_files = Vec::with_capacity(prepared.plan.replacement_file_count);
        exchange.stage_file(Path::new(MAP_LIST_FILE), &prepared.map_list_bytes)?;
        applied_files.push(MAP_LIST_FILE.into());
        let runtime_map_id = prepared
            .runtime_map_id
            .ok_or_else(|| CommandError::internal("地图替换计划缺少运行入口地图编号"))?;
        exchange.stage_file(
            Path::new(MAP_RUNTIME_SELECTION_FILE),
            format!("{runtime_map_id}\n").as_bytes(),
        )?;
        applied_files.push(MAP_RUNTIME_SELECTION_FILE.into());
        for map in &prepared.maps {
            let mappings = deploy_file_mappings(map, map.map_id)?;
            let mut applied_map_files = Vec::with_capacity(mappings.len());
            let mut batch = Vec::new();
            let mut batch_bytes = 0;
            for mapping in &mappings {
                let bytes = if let Some(bytes) = prepared.related.map_overrides.get(&mapping.target_path) {
                    bytes.clone()
                } else { read_map_deployment_file(
                    &prepared.imported.working_copy_path,
                    map,
                    map.map_id,
                    mapping,
                )? };
                batch_bytes += bytes.len();
                batch.push((PathBuf::from(&mapping.target_path), bytes));
                if batch.len() >= 128 || batch_bytes >= 16 * 1024 * 1024 {
                    exchange.stage_files(&batch)?;
                    batch.clear(); batch_bytes = 0;
                    if (control.is_canceled)() { return Err(operation_canceled()); }
                }
                applied_files.push(mapping.target_path.clone());
                applied_map_files.push(mapping.target_path.clone());
            }
            exchange.stage_files(&batch)?;
            crate::game_map_exchange::trace_exchange("map-written", started);
            applied_map_files.sort();
            validate_native_map_files(
                exchange.staging_root(),
                map.map_id,
                map,
                &applied_map_files,
                &prepared.imported.working_copy_path,
            )?;
            crate::game_map_exchange::trace_exchange("map-validated", started);
        }
        let history = migration_history::prepare_map_history(&assets, exchange.staging_root(), &prepared.maps, &prepared.inventory)?;
        crate::game_map_exchange::trace_exchange("resources-staged", started);
        for (path, bytes) in &history.files {
            exchange.stage_file(Path::new(path), bytes)?;
            applied_files.push(path.clone());
        }
        migration_history::clean_unreferenced_history_objects(exchange.staging_root(), &history)?;
        applied_files.sort();
        let final_source_tree_sha256 = directory_tree_sha256(
            &prepared.imported.working_copy_path,
            "地图替换来源工作副本",
            "WORKING_COPY_VERIFICATION_FAILED",
        )?;
        if final_source_tree_sha256 != prepared.source_tree_sha256 {
            return Err(CommandError::new(
                "STALE_MAP_REPLACEMENT_PLAN",
                "来源地图在暂存期间发生变化，请重新导入并生成地图替换计划",
                true,
            ));
        }

        control.checkpoint(
            "verifying",
            4,
            "正在复检新地图、保留数据与已选清理结果",
            "deployment.map-replacement.progress.verifying",
        )?;
        let next_inventory = collect_map_replacement_inventory(exchange.staging_root())?;
        validate_deployed_map_relations(exchange.staging_root(), &prepared.maps, &root)?;
        let mut expected_scenarios = prepared.inventory.scenario_files.clone();
        let mut expected_related = prepared.inventory.related_files.clone();
        for path in prepared.related.files.keys() {
            if is_scenario_runtime_file_name(path) { expected_scenarios.push(path.clone()); }
            if SCENARIO_RELATED_FILES.contains(&path.as_str()) || is_legacy_tutorial_script_file_name(path) { expected_related.push(path.clone()); }
        }
        expected_scenarios.sort();
        expected_scenarios.dedup();
        let expected_scenario_files = expected_scenarios.as_slice();
        expected_related.sort();
        expected_related.dedup();
        let expected_related_files = expected_related.as_slice();
        let mut expected_events = prepared.inventory.event_files.clone();
        expected_events.extend(prepared.related.files.keys().filter(|path|
            EVENT_DOCUMENT_FILES.contains(&path.as_str()) || EVENT_ASSET_DIRECTORIES.iter().any(|directory| path.starts_with(&format!("{directory}/")))).cloned());
        expected_events.sort(); expected_events.dedup();
        let expected_event_files = expected_events.as_slice();
        let cleanup_set = cleanup_files.iter().collect::<BTreeSet<_>>();
        let mut expected_maps = prepared.inventory.map_files.iter()
            .filter(|path| !cleanup_set.contains(path)).cloned().collect::<Vec<_>>();
        expected_maps.extend(applied_files.iter().cloned());
        expected_maps.extend(prepared.related.files.keys().filter(|path| managed_map_file_id(path).is_some()).cloned());
        expected_maps.sort();
        expected_maps.dedup();
        if next_inventory.scenario_files.as_slice() != expected_scenario_files
            || next_inventory.event_files.as_slice() != expected_event_files
            || next_inventory.related_files.as_slice() != expected_related_files
            || next_inventory.map_files != expected_maps
        {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_VERIFICATION_FAILED",
                "地图替换暂存结果与选定的清理和保留策略不一致",
                false,
            )
            .details(serde_json::json!({
                "mapFiles": inventory_difference(&expected_maps, &next_inventory.map_files),
                "scenarioFiles": inventory_difference(
                    expected_scenario_files,
                    &next_inventory.scenario_files,
                ),
                "eventFiles": inventory_difference(
                    expected_event_files,
                    &next_inventory.event_files,
                ),
                "relatedFiles": inventory_difference(
                    expected_related_files,
                    &next_inventory.related_files,
                ),
            })));
        }
        for (path, bytes) in &prepared.related.files {
            if fs::read(exchange.staging_root().join(path)).map_err(|error| CommandError::internal(error.to_string()))? != *bytes {
                return Err(CommandError::new("MAP_REPLACEMENT_VERIFICATION_FAILED", format!("关联资源写入结果不一致：{path}"), false));
            }
            if is_scenario_xml_file_name(path) || path.eq_ignore_ascii_case("tutorails.xml") {
                let inspection = inspect_scenario_xml(&exchange.staging_root().join(path))?;
                let expected = prepared.maps.iter().find(|map| map.map_id == inspection.scenario.map_id)
                    .ok_or_else(|| CommandError::internal("地图解耦越过了所选地图范围"))?;
                if inspection.area_enable_state.as_ref().is_none_or(|state| state.area_count != expected.area_count) {
                    return Err(CommandError::new("MAP_REPLACEMENT_VERIFICATION_FAILED", format!("{path} 的启用表与新地图地块数量不一致"), false));
                }
            } else if is_legacy_map_scenario_file_name(path) {
                let inspection = inspect_legacy_map_scenario_xml(&exchange.staging_root().join(path))?;
                if prepared.plan.remove_scenarios && !inspection.referenced_area_ids.is_empty() {
                    return Err(CommandError::new("MAP_REPLACEMENT_VERIFICATION_FAILED", format!("{path} 仍保留活动的旧地块引用"), false));
                }
            } else if is_legacy_tutorial_script_file_name(path)
                && prepared.plan.remove_scenarios
                && !inspect_legacy_tutorial_script_xml(&exchange.staging_root().join(path))?.is_empty()
            {
                return Err(CommandError::new("MAP_REPLACEMENT_VERIFICATION_FAILED", format!("{path} 仍保留活动的旧地块命令"), false));
            }
        }

        let preserved_drafts = self.preserve_map_migration_drafts(&assets, exchange.staging_root(), &prepared.related.consumed_drafts)?;
        let final_token = build_map_replacement_token(prepared.plan.revision, &root,
            &prepared.plan.import_id, &prepared.imported.contract, &prepared.source_tree_sha256,
            &prepared.maps, prepared.plan.remove_scenarios, prepared.plan.remove_events,
            prepared.plan.preserve_country_resources, &assets, &frozen_files)?;
        if final_token != prepared.plan.plan_token {
            return Err(CommandError::new("STALE_MAP_REPLACEMENT_PLAN", "迁移校验期间原工程发生变化，已保留原件，请重新检查", true));
        }
        control.enter_commit(
            "committing",
            5,
            "正在原子交换游戏资源目录并保留恢复备份",
            "deployment.map-replacement.progress.committing",
        )?;
        crate::game_map_exchange::trace_exchange("before-commit", started);
        let backup_path = if self.detached_map_exchange {
            let mut batch = prepare_file_batch_exchange(&root.join("app"),
                &deployment_transaction_root(&root, DeployTargetScope::App), &request.operation_id)?;
            let paths: BTreeSet<_> = cleanup_files.iter().chain(applied_files.iter())
                .chain(prepared.related.files.keys()).chain(history.created_objects.iter()).cloned().collect();
            let mut staged = Vec::new();
            let mut staged_bytes = 0;
            for path in paths {
                let relative = Path::new("src/main/assets").join(&path);
                let before = match fs::read(assets.join(&path)) {
                    Ok(bytes) => Some(bytes),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                    Err(error) => return Err(CommandError::internal(error.to_string())),
                };
                let after = match fs::read(exchange.staging_root().join(&path)) {
                    Ok(bytes) => Some(bytes),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                    Err(error) => return Err(CommandError::internal(error.to_string())),
                };
                if before == after && path != MAP_RUNTIME_SELECTION_FILE { continue; }
                let hash = before.as_ref().map(|bytes| format!("{:x}", Sha256::digest(bytes)));
                batch.expect_target_sha256(&relative, hash.as_deref())?;
                if let Some(bytes) = after {
                    staged_bytes += bytes.len(); staged.push((relative, bytes));
                    if staged.len() >= 128 || staged_bytes >= 16 * 1024 * 1024 {
                        batch.stage_files(&staged)?; staged.clear(); staged_bytes = 0;
                    }
                }
                else { batch.stage_removal(&relative)?; }
            }
            batch.stage_files(&staged)?;
            batch.commit()?.backup_path
        } else { exchange.commit()?.backup_path };
        crate::game_map_exchange::trace_exchange("committed", started);
        let root_path = root.to_string_lossy().into_owned();
        let map_ids = prepared.plan.map_ids.clone();
        let import_id = prepared.plan.import_id.clone();
        let result_counts = (
            cleanup_files.len(), 0, 0, 0,
        );
        let mut preservation_notices = prepared.plan.notices.clone();

        if self.detached_map_exchange {
            if let Err(error) = exchange_refresh::publish(&root, &request.operation_id) {
                preservation_notices.push(format!("地图已提交，快速刷新回执未完成，将按完整资源校验刷新：{}", error.message));
            }
            return Ok(CommandResult {
                operation_id: request.operation_id, revision: prepared.plan.revision,
                value: ProjectMapReplacementResult {
                    metadata_update: None, import_id, root_path,
                    backup_path: backup_path.to_string_lossy().into_owned(), map_ids,
                    replaced_file_count: applied_files.len() + prepared.related.files.len(),
                    removed_map_file_count: result_counts.0, removed_scenario_file_count: 0,
                    removed_event_file_count: 0, removed_related_file_count: 0,
                    reloaded_project: None, reload_error: None,
                },
                warnings: preservation_notices.into_iter().map(|message|
                    ValidationIssue::info("MAP_EXCHANGE_PRESERVED", message)).collect(),
            });
        }

        control.report(
            "finalizing",
            6,
            "地图资源已替换，正在重新装载当前工程会话",
            "deployment.map-replacement.progress.finalizing",
            false,
        );
        self.clear_project_session();
        let reload_request = CommandEnvelope {
            api_version: domain::API_VERSION,
            operation_id: format!("{}-reload", request.operation_id),
            expected_revision: None,
            payload: OpenProjectPayload {
                root_path: root_path.clone(),
                fresh: false,
            },
        };
        let (reloaded_project, reload_error, revision, mut warnings) =
            match self.open_project_preserving_map_drafts(reload_request, preserved_drafts) {
                Ok(project) => {
                    let revision = project.summary.revision;
                    let warnings = project.warnings.clone();
                    (Some(Box::new(project)), None, revision, warnings)
                }
                Err(error) => {
                    let warning = ValidationIssue::warning(
                        "MAP_REPLACEMENT_RELOAD_FAILED",
                        format!(
                            "地图资源已经替换，但工程自动重载失败：{}；请重新打开工程",
                            error.message
                        ),
                    );
                    (
                        None,
                        Some(DeploymentRecoveryReloadError {
                            code: error.code,
                            message: error.message,
                            retryable: error.retryable,
                        }),
                        0,
                        vec![warning],
                    )
                }
            };
        warnings.push(ValidationIssue::info(
            "MAP_REPLACEMENT_BACKUP_CREATED",
            format!(
                "替换前资源已保留于 {}",
                backup_path.display()
            ),
        ));
        for notice in preservation_notices {
            warnings.push(ValidationIssue::info(
                "MAP_REPLACEMENT_RELATED_DATA_PRESERVED",
                notice,
            ));
        }
        control.report_with_params(
            "completed",
            DEPLOY_TOTAL_STEPS,
            "地图资源替换与工程会话重载已完成",
            "deployment.map-replacement.progress.completed",
            BTreeMap::from([
                ("mapCount".into(), map_ids.len().to_string()),
                ("removedCount".into(), (result_counts.0 + result_counts.1 + result_counts.2 + result_counts.3).to_string()),
            ]),
            false,
        );
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision,
            value: ProjectMapReplacementResult {
                metadata_update: None,
                import_id,
                root_path,
                backup_path: backup_path.to_string_lossy().into_owned(),
                map_ids,
                replaced_file_count: applied_files.len() + prepared.related.files.len(),
                removed_map_file_count: result_counts.0,
                removed_scenario_file_count: result_counts.1,
                removed_event_file_count: result_counts.2,
                removed_related_file_count: result_counts.3,
                reloaded_project,
                reload_error,
            },
            warnings,
        })
    }

    pub fn export_imported_map_resources(
        &self,
        request: CommandEnvelope<ExportImportedMapResourcesPayload>,
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        self.export_imported_map_resources_with_control(
            request,
            &|| false,
            &|| true,
            &mut |_| {},
        )
    }

    pub fn export_imported_map_resources_with_control(
        &self,
        request: CommandEnvelope<ExportImportedMapResourcesPayload>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        let mut control = TransactionalOperationControl {
            total: EXPORT_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "validating",
            0,
            "正在校验提取结果、所选地图与另存目标",
            "deployment.map-resource-save.progress.validating",
        )?;
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let import_id = request.payload.import_id.trim();
        if import_id.is_empty() {
            return Err(CommandError::new(
                "INVALID_EXPORT_SOURCE",
                "另存地图资源的导入 ID 不能为空",
                false,
            )
            .field("importId"));
        }
        let selected_map_id_count = request.payload.map_ids.len();
        let selected_map_ids = request
            .payload
            .map_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if selected_map_ids.is_empty() || selected_map_ids.len() != selected_map_id_count {
            return Err(CommandError::new(
                "INVALID_EXPORT_SOURCE",
                "另存地图资源必须选择至少一张且不能包含重复地图 ID",
                false,
            )
            .field("mapIds"));
        }
        let target_value = request.payload.target_path.trim();
        let target = Path::new(target_value);
        if target_value.is_empty()
            || target
                .extension()
                .and_then(|extension| extension.to_str())
                .is_none_or(|extension| !extension.eq_ignore_ascii_case("zip"))
        {
            return Err(CommandError::new(
                "INVALID_EXPORT_TARGET",
                "提取结果必须另存为 .zip 地图资源包",
                false,
            )
            .field("targetPath"));
        }
        let imported = self
            .imported_packages
            .get(import_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "待另存的地图提取结果不存在或已失效", false)
                    .field("importId")
            })?;
        let native_contract = imported.contract.native_contract().ok_or_else(|| {
            CommandError::new(
                "LOSSY_EXPORT_BLOCKED",
                ".wc2map 编辑工程不能作为游戏地图资源包另存；请先导出 native-v3/v4",
                false,
            )
        })?;
        let source_manifest = native_contract.v3_manifest().ok_or_else(|| {
            CommandError::new(
                "LOSSY_EXPORT_BLOCKED",
                "native-v1/v2 缺少可安全筛选的严格清单，不能另存地图子集",
                false,
            )
        })?;
        let available_map_ids = source_manifest
            .maps
            .iter()
            .map(|map| map.map_id)
            .collect::<BTreeSet<_>>();
        let unknown_map_ids = selected_map_ids
            .difference(&available_map_ids)
            .copied()
            .collect::<Vec<_>>();
        if !unknown_map_ids.is_empty() {
            return Err(CommandError::new(
                "INVALID_EXPORT_SOURCE",
                format!("另存选择了提取结果中不存在的地图：{unknown_map_ids:?}"),
                false,
            )
            .field("mapIds"));
        }

        control.checkpoint(
            "reading",
            1,
            "正在复检提取工作副本与所选地图文件",
            "deployment.map-resource-save.progress.reading",
        )?;
        load_verified_project_artifact_working_copy(
            &imported.working_copy_path,
            &imported.contract,
        )?;
        let transaction = prepare_atomic_file_write(target, &request.operation_id)?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        if transaction.target_path().starts_with(working_copy_root)
            || transaction.target_path() == imported.source_path
        {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                "另存目标不能位于编辑器受管工作副本中，也不能覆盖原始地图来源",
                false,
            )
            .field("targetPath"));
        }

        control.checkpoint(
            "staging",
            2,
            "正在生成只包含所选地图的严格 native 资源包",
            "deployment.map-resource-save.progress.staging",
        )?;
        let gameplay = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID);
        let written = adapters::write_native_package_map_selection_with_gameplay(
            &imported.working_copy_path,
            native_contract,
            &selected_map_ids,
            transaction.staging_path(),
            gameplay.map(|r| (&r.project, r.working_copy_path.as_path())),
            self.managed_resources.get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID).map(|r| &r.project),
        )?;
        let inspected = inspect_project_artifact_archive(
            transaction.staging_path(),
            ArtifactKind::NativePackage,
        )?;
        let inspected_manifest = inspected
            .contract
            .native_contract()
            .and_then(|contract| contract.v3_manifest());
        if inspected_manifest != Some(&written.manifest)
            || inspected.entry_count != written.summary.entry_count
            || inspected.total_uncompressed_bytes != written.summary.total_uncompressed_bytes
        {
            return Err(CommandError::new(
                "EXPORT_VERIFICATION_FAILED",
                "另存地图资源包的清单、文件库存或解压体积复检不一致",
                false,
            ));
        }

        control.checkpoint(
            "verifying",
            3,
            "所选地图资源包已通过严格协议与库存复检",
            "deployment.map-resource-save.progress.verifying",
        )?;
        control.enter_commit(
            "committing",
            4,
            "正在原子保存所选地图资源包",
            "deployment.map-resource-save.progress.committing",
        )?;
        let artifact_path = transaction.commit()?;
        let mut warnings = Vec::new();
        let edit_only_count = written
            .manifest
            .maps
            .iter()
            .filter(|map| !map.runtime_visuals_complete())
            .count();
        if edit_only_count > 0 {
            warnings.push(ValidationIssue::info(
                "MAP_RESOURCE_EDIT_ONLY_MAPS_PRESERVED",
                format!(
                    "资源包完整保留了 {edit_only_count} 张仅编辑地图；后续可继续编辑，但补齐运行图集前不能直接替换游戏工程"
                ),
            ));
        }
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: ExportResult {
                import_id: import_id.into(),
                format: format!("native-v{}", written.manifest.version),
                artifact_path: artifact_path.to_string_lossy().into_owned(),
                entry_count: written.summary.entry_count as u64,
                archive_bytes: written.summary.archive_bytes,
            },
            warnings,
        })
    }

    pub fn export_project_map_resources(
        &self,
        request: CommandEnvelope<ExportProjectMapResourcesPayload>,
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        self.export_project_map_resources_with_control(
            request,
            &|| false,
            &|| true,
            &mut |_| {},
        )
    }

    pub fn export_project_map_resources_with_control(
        &self,
        request: CommandEnvelope<ExportProjectMapResourcesPayload>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ExportResult>, CommandError> {
        let mut control = TransactionalOperationControl {
            total: EXPORT_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "validating",
            0,
            "正在校验当前工程地图资源与导出目标",
            "deployment.map-export.progress.validating",
        )?;
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        self.ensure_no_deployment_recovery_attention()?;
        let summary = self.project_summary()?;
        let target_value = request.payload.target_path.trim();
        let target = Path::new(target_value);
        if target_value.is_empty()
            || target
                .extension()
                .and_then(|extension| extension.to_str())
                .is_none_or(|extension| !extension.eq_ignore_ascii_case("zip"))
        {
            return Err(CommandError::new(
                "INVALID_EXPORT_TARGET",
                "当前工程地图资源必须导出为 .zip 文件",
                false,
            )
            .field("targetPath"));
        }
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets = root.join("app/src/main/assets");
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let temporary_root = working_copy_root.join("map-resource-exports");

        control.checkpoint(
            "reading",
            1,
            "正在提取当前工程地图、运行图集与地块收入文件",
            "deployment.map-export.progress.reading",
        )?;
        let working_copy = prepare_working_copy(&temporary_root, &request.operation_id)?;
        let saved = self.imported_packages.values().find(|package|
            (package.source_path == *root || package.source_path == assets)
                && package.contract.native_contract().is_some_and(|contract| contract.v3_manifest().is_some()));
        let (export_root, native_contract, warnings) = if let Some(package) = saved {
            if package.working_copy_path != package.saved_working_copy_path {
                return Err(CommandError::new("MAP_OPERATION_UNSAVED_DRAFT", "地图后台保存尚未完成，请保存完成后导出", true));
            }
            load_verified_project_artifact_working_copy(&package.working_copy_path, &package.contract)?;
            (package.working_copy_path.clone(), package.contract.native_contract().unwrap().clone(), Vec::new())
        } else {
            let extracted = extract_native_source(root, working_copy.staging_root())?;
            (working_copy.staging_root().to_path_buf(), extracted.contract, extracted.warnings)
        };
        let transaction = prepare_atomic_file_write(target, &request.operation_id)?;
        if transaction.target_path().starts_with(&assets)
            || transaction.target_path().starts_with(working_copy_root)
        {
            return Err(CommandError::new(
                "UNSAFE_PATH",
                "导出目标不能位于当前工程 assets 或编辑器受管工作副本内部",
                false,
            )
            .field("targetPath"));
        }

        control.checkpoint(
            "staging",
            2,
            "正在生成严格 native 地图资源归档",
            "deployment.map-export.progress.staging",
        )?;
        let selected_map_ids = native_contract.maps().iter().map(|map| map.map_id).collect();
        let gameplay = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID);
        let written = adapters::write_native_package_map_selection_with_gameplay(
            &export_root,
            &native_contract,
            &selected_map_ids,
            transaction.staging_path(),
            gameplay.map(|r| (&r.project, r.working_copy_path.as_path())),
            self.managed_resources.get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID).map(|r| &r.project),
        )?;
        let inspected = inspect_project_artifact_archive(
            transaction.staging_path(),
            ArtifactKind::NativePackage,
        )?;
        if inspected.contract.native_contract().and_then(|contract| contract.v3_manifest()) != Some(&written.manifest)
            || inspected.entry_count != written.summary.entry_count
            || inspected.total_uncompressed_bytes != written.summary.total_uncompressed_bytes
        {
            return Err(CommandError::new(
                "EXPORT_VERIFICATION_FAILED",
                "当前工程地图归档复检结果与提取工作副本不一致",
                false,
            ));
        }

        control.checkpoint(
            "verifying",
            3,
            "地图资源归档已通过协议、地图几何与收入文件复检",
            "deployment.map-export.progress.verifying",
        )?;
        control.enter_commit(
            "committing",
            4,
            "正在原子提交当前工程地图资源归档",
            "deployment.map-export.progress.committing",
        )?;
        let artifact_path = transaction.commit()?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: ExportResult {
                import_id: MAP_RESOURCE_EXPORT_IMPORT_ID.into(),
                format: native_contract.format_name().into(),
                artifact_path: artifact_path.to_string_lossy().into_owned(),
                entry_count: written.summary.entry_count as u64,
                archive_bytes: written.summary.archive_bytes,
            },
            warnings,
        })
    }

    fn build_project_map_replacement(
        &self,
        import_id: &str,
        requested_map_ids: &[u32],
        remove_scenarios: bool,
        remove_events: bool,
        preserve_country_resources: bool,
    ) -> Result<PreparedProjectMapReplacement, CommandError> {
        let import_id = import_id.trim();
        if import_id.is_empty() {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "地图替换来源不能为空",
                false,
            )
            .field("importId"));
        }
        let summary = self.project_summary()?;
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let assets = root.join("app/src/main/assets");
        let target_tree_before = directory_tree_sha256(&assets, "地图替换目标资源", "MAP_REPLACEMENT_SOURCE_CHANGED")?;
        let imported = self
            .imported_packages
            .get(import_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new("UNKNOWN_IMPORT", "地图替换来源工作副本不存在或已失效", false)
                    .field("importId")
            })?;
        let mut verified_maps = load_verified_project_artifact_working_copy(
            &imported.working_copy_path,
            &imported.contract,
        )?;
        let mut reasons = Vec::new();
        let mut unpreserved_edits = summary.dirty;
        for id in summary.pending_deployment_import_ids.iter().filter(|id| id.as_str() != import_id) {
            if self.map_operation_draft_is_saved(id) { continue; }
            
            
            let preserved = self.imported_packages.get(id).is_some_and(|package| {
                package.working_copy_path == package.saved_working_copy_path
                    && package.maps.keys().all(|map_id| requested_map_ids.contains(map_id))
                    && load_verified_project_artifact_working_copy(&package.saved_working_copy_path, &package.contract).is_ok()
            });
            if !preserved { unpreserved_edits = true; }
        }
        if unpreserved_edits {
            reasons.push(
                "关联编辑的自动保存或应用尚未完成，地图替换已停止以保护现有数据"
                    .into(),
            );
        }
        if !preserve_country_resources {
            reasons.push("地图替换必须保留国家、兵种和共享资源；请在对应资源管理中手动清理".into());
        }
        if summary.pending_deployment_import_ids.iter().any(|id| id == import_id)
            && map_deployment_baseline::changed_map_ids(&imported)?.iter()
                .any(|map_id| !requested_map_ids.contains(map_id))
        {
            reasons.push("当前来源还有未选中地图的待部署编辑，请先应用或导出这些编辑，避免重载后丢失".into());
        }
        let mut maps = match imported.contract.native_contract() {
            Some(contract) => contract.maps().to_vec(),
            None => {
                reasons.push(
                    ".wc2map 是外部 WC2 地图工具工程，不包含经过验证的游戏运行文件；请导出 native-v3/v4 ZIP 后再替换"
                        .into(),
                );
                Vec::new()
            }
        };
        let requested_map_id_count = requested_map_ids.len();
        let requested_map_ids = requested_map_ids.iter().copied().collect::<BTreeSet<_>>();
        if requested_map_ids.is_empty() || requested_map_ids.len() != requested_map_id_count {
            reasons.push("地图替换必须选择至少一张且不能包含重复地图 ID".into());
        }
        let available_map_ids = maps.iter().map(|map| map.map_id).collect::<BTreeSet<_>>();
        let unknown_map_ids = requested_map_ids
            .difference(&available_map_ids)
            .copied()
            .collect::<Vec<_>>();
        if !unknown_map_ids.is_empty() {
            reasons.push(format!("地图替换选择了来源中不存在的地图：{unknown_map_ids:?}"));
        }
        maps.retain(|map| requested_map_ids.contains(&map.map_id));
        for map in &mut maps { preserve_project_map_name(root, &imported.source_path, map)?; }
        maps.sort_by_key(|map| map.map_id);
        let verified_map_ids = verified_maps
            .iter()
            .map(|map| map.map_id)
            .collect::<BTreeSet<_>>();
        let map_ids = maps.iter().map(|map| map.map_id).collect::<Vec<_>>();
        if maps.is_empty() && imported.contract.is_native() {
            reasons.push("原生地图包没有可替换的地图".into());
        }
        if maps
            .iter()
            .any(|map| !verified_map_ids.contains(&map.map_id))
        {
            return Err(CommandError::new(
                "WORKING_COPY_VERIFICATION_FAILED",
                "地图替换来源清单与规范地图模型不一致",
                false,
            ));
        }
        let area_mask_runtime_supported = if maps.iter().any(|map| map.uses_area_mask_visuals()) {
            project_supports_area_mask_visuals(root)?
        } else {
            true
        };
        for map in &maps {
            if let Some(reason) = map_visual_scale_deployment_blocker(root, &imported.working_copy_path, map)? {
                reasons.push(reason);
            }
            if map.grid_size != 8 {
                reasons.push(format!(
                    "地图 #{} 使用 {} 网格，当前 Remake 运行端只支持 8 网格替换",
                    map.map_id, map.grid_size
                ));
            }
            if !map.runtime_visuals_complete() {
                reasons.push(format!(
                    "地图 #{} 只完成了逻辑资源提取，缺少可验证的运行地块图集；可在编辑器中查看地块 ID 和经济数据，但不能执行工程替换",
                    map.map_id
                ));
            }
            if map.uses_area_mask_visuals() && !area_mask_runtime_supported {
                reasons.push(format!(
                    "地图 #{} 使用独立地块遮罩，但当前目标工程源码没有可验证的 map{{id}}/NNNN.png 加载能力",
                    map.map_id
                ));
            }
            if let Some(canonical_map) = verified_maps
                .iter()
                .find(|candidate| candidate.map_id == map.map_id)
            {
                if let Some(reason) = map_adjacency_deployment_blocker(root, canonical_map)? {
                    reasons.push(reason);
                }
                if let Some(reason) = map_economy_deployment_blocker(root, canonical_map)? {
                    reasons.push(reason);
                }
            }
        }
        let mut replacement_files = Vec::new();
        if !maps.is_empty() {
            replacement_files.push(MAP_LIST_FILE.into());
            replacement_files.push(MAP_RUNTIME_SELECTION_FILE.into());
        }
        for map in &maps {
            replacement_files.extend(
                deploy_file_mappings(map, map.map_id)?
                    .into_iter()
                    .map(|mapping| mapping.target_path),
            );
        }
        validate_unique_deploy_paths(&replacement_files)?;
        replacement_files.sort();
        let inventory = collect_map_replacement_inventory(&assets)?;
        let map_list_bytes = encode_project_map_catalog(&assets, &maps)?;
        let (runtime_map_id, runtime_map_notice) = if maps.is_empty() {
            (None, None)
        } else {
            let all_map_ids = inventory.map_files.iter()
                .filter_map(|path| path.strip_prefix("area")?.strip_suffix(".bin")?.parse::<u32>().ok())
                .filter(|id| *id > 0 && *id <= MAX_NATIVE_MAP_ID)
                .chain(map_ids.iter().copied()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
            let (map_id, notice) = select_runtime_map_id(&assets, &all_map_ids)?;
            (Some(map_id), Some(notice))
        };
        let frozen_files = inventory.all_files();
        let cleanup_files = inventory.selected_cleanup_files(&requested_map_ids);
        validate_unique_deploy_paths(&frozen_files)?;
        let related = if remove_scenarios {
            prepare_map_related_replacement(&assets, &inventory, &maps, true, remove_events)?
        } else {
            migration_apply::prepare_auto_migration(self, &assets, &inventory, &maps,
                &mut verified_maps, &imported.working_copy_path, remove_events)?
        };
        let conflicts = &related.conflicts;
        if related.migration_reports.iter().any(|report| report.migrated_scenarios > 0)
            && !project_supports_map_migration_runtime(root)? {
            reasons.push("目标游戏尚未具备稳定驻军标识及旧地图存档加载能力；需同步对应运行代码后再应用自动迁移。旧工程和原资源保持可用".into());
        }
        replacement_files.extend(related.files.keys().cloned());
        validate_unique_deploy_paths(&replacement_files)?;
        if conflicts.scenario_count > 0 {
            reasons.push(format!(
                "发现 {} 个不能自动迁移的关联冲突；请按详情处理，原剧本及共享资源完整保留",
                conflicts.scenario_count
            ));
        }
        if conflicts.event_count > 0 {
            reasons.push(format!(
                "发现 {} 个无法证明与新地图兼容的事件绑定；请停用地图相关事件或手动修正，事件文档与素材不会被删除",
                conflicts.event_count
            ));
        }
        let preserved_scenario_file_count = inventory.scenario_files.len() + inventory.related_files.len();
        let preserved_event_file_count = inventory.event_files.len();
        let mut notices = runtime_map_notice.into_iter().collect::<Vec<_>>();
        notices.push("仅替换所选编号的地图；其它地图、国家配置、兵种、卡牌、国旗、颜色、外交和共享素材保持不变".into());
        notices.push("征服国家配置、场景清单、地图显示配置及所有事件素材始终保留，未使用资源等待手动清理".into());
        notices.extend(related.notices.iter().cloned());
        if !remove_scenarios && preserved_scenario_file_count > 0 {
            notices.push("已按地块来源关系迁移关联布局与收入覆盖；请查看自动迁移明细及未解决项".into());
        }
        let source_tree_sha256 = directory_tree_sha256(
            &imported.working_copy_path,
            "地图替换来源工作副本",
            "WORKING_COPY_VERIFICATION_FAILED",
        )?;
        let plan_token = build_map_replacement_token(
            summary.revision,
            root,
            import_id,
            &imported.contract,
            &source_tree_sha256,
            &maps,
            remove_scenarios,
            remove_events,
            preserve_country_resources,
            &assets,
            &frozen_files,
        )?;
        if directory_tree_sha256(&assets, "地图替换目标资源", "MAP_REPLACEMENT_SOURCE_CHANGED")? != target_tree_before {
            return Err(CommandError::new("MAP_REPLACEMENT_SOURCE_CHANGED", "地图替换计划生成期间目标资源发生变化，请重新检查", true));
        }
        let plan = ProjectMapReplacementPlan {
            import_id: import_id.into(),
            plan_token,
            revision: summary.revision,
            artifact_kind: imported.contract.artifact_kind_name(),
            map_ids,
            replacement_file_count: replacement_files.len(),
            existing_map_file_count: cleanup_files.len(),
            scenario_file_count: inventory.scenario_files.len(),
            event_file_count: inventory.event_files.len(),
            related_file_count: inventory.related_files.len(),
            cleanup_file_count: cleanup_files.len(),
            cleanup_samples: cleanup_files
                .iter()
                .take(CLEANUP_SAMPLE_LIMIT)
                .cloned()
                .collect(),
            remove_scenarios,
            remove_events,
            preserve_country_resources,
            preserved_scenario_file_count,
            preserved_event_file_count,
            conflicting_scenario_count: conflicts.scenario_count,
            conflicting_event_count: conflicts.event_count,
            conflict_samples: conflicts.samples.clone(),
            notices,
            migration_reports: related.migration_reports.clone(),
            blocked: !reasons.is_empty(),
            reasons,
        };
        Ok(PreparedProjectMapReplacement {
            plan,
            imported,
            maps,
            map_list_bytes,
            related,
            inventory,
            source_tree_sha256,
            runtime_map_id,
        })
    }
}

pub(super) fn encode_project_map_catalog(
    assets: &Path,
    maps: &[NativePackageMapManifestV3],
) -> Result<Vec<u8>, CommandError> {
    let changed_ids = maps.iter().map(|map| map.map_id).collect::<BTreeSet<_>>();
    
    let mut all = if assets.join(MAP_LIST_FILE).exists() {
        Vec::new()
    } else {
        let inventory = collect_map_replacement_inventory(assets)?;
        if inventory.map_files.iter().any(|path| path.starts_with("area") && path.ends_with(".bin")) {
            let snapshot = tempfile::tempdir().map_err(|error| CommandError::internal(format!("无法创建地图清单副本：{error}")))?;
            extract_native_source(assets, snapshot.path())?.contract.maps().to_vec()
        } else {
            Vec::new()
        }
    };
    all.retain(|map| !changed_ids.contains(&map.map_id));
    all.extend_from_slice(maps);
    all.sort_by_key(|map| map.map_id);
    adapters::encode_native_map_list_update(assets, &all, &changed_ids)
}

pub(super) fn validate_deployed_map_relations(
    assets: &Path,
    maps: &[NativePackageMapManifestV3],
    project_root: &Path,
) -> Result<(), CommandError> {
    let gameplay = adapters::inspect_gameplay_rules(assets)?;
    adapters::validate_gameplay_asset_references(assets, &gameplay, project_root)?;
    let inventory = collect_map_replacement_inventory(assets)?;
    let related = prepare_map_related_replacement(assets, &inventory, maps, false, false)?;
    if related.conflicts.scenario_count > 0 || related.conflicts.event_count > 0 {
        return Err(CommandError::new("DEPLOYMENT_BLOCKED", format!(
            "地图关联校验未通过，请在地图替换中检查关联资源：{}", related.conflicts.samples.join("；")
        ), false));
    }
    Ok(())
}

fn select_runtime_map_id(
    assets: &Path,
    map_ids: &[u32],
) -> Result<(u32, String), CommandError> {
    let fallback = map_ids
        .first()
        .copied()
        .ok_or_else(|| CommandError::internal("无法为没有地图的替换计划选择运行入口"))?;
    let path = assets.join(MAP_RUNTIME_SELECTION_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((
                fallback,
                format!(
                    "当前工程缺少 {MAP_RUNTIME_SELECTION_FILE}；替换后将创建并使用地图 #{fallback}"
                ),
            ));
        }
        Err(error) => {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法读取 {MAP_RUNTIME_SELECTION_FILE}：{error}"),
                true,
            ));
        }
    };
    if source_entry_is_link_like(&metadata) || !metadata.is_file() {
        return Err(CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            format!("{MAP_RUNTIME_SELECTION_FILE} 必须是非符号链接普通文件"),
            false,
        ));
    }
    if metadata.len() > 256 {
        return Err(CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            format!("{MAP_RUNTIME_SELECTION_FILE} 超过 256 字节安全上限"),
            false,
        ));
    }
    let bytes = fs::read(&path).map_err(|error| {
        CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            format!("无法读取 {MAP_RUNTIME_SELECTION_FILE}：{error}"),
            true,
        )
    })?;
    let current = std::str::from_utf8(&bytes)
        .ok()
        .map(|value| value.strip_prefix('\u{feff}').unwrap_or(value).trim())
        .filter(|value| !value.is_empty())
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value <= MAX_NATIVE_MAP_ID);
    match current {
        Some(map_id) if map_ids.contains(&map_id) => Ok((
            map_id,
            format!(
                "{MAP_RUNTIME_SELECTION_FILE} 将继续使用新地图集合中的地图 #{map_id}"
            ),
        )),
        Some(map_id) => Ok((
            fallback,
            format!(
                "{MAP_RUNTIME_SELECTION_FILE} 当前指向地图 #{map_id}，新地图集合不包含该编号；替换后将切换到地图 #{fallback}"
            ),
        )),
        None => Ok((
            fallback,
            format!(
                "{MAP_RUNTIME_SELECTION_FILE} 当前内容无效；替换后将重建并使用地图 #{fallback}"
            ),
        )),
    }
}

fn collect_map_replacement_inventory(
    assets: &Path,
) -> Result<MapReplacementInventory, CommandError> {
    let metadata = fs::symlink_metadata(assets).map_err(|error| {
        CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            format!("无法读取游戏资源目录：{error}"),
            true,
        )
    })?;
    if source_entry_is_link_like(&metadata) || !metadata.is_dir() {
        return Err(CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            "游戏资源路径必须是非符号链接目录",
            false,
        ));
    }
    let mut entries = fs::read_dir(assets)
        .map_err(|error| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法枚举游戏资源目录：{error}"),
                true,
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法读取游戏资源目录项：{error}"),
                true,
            )
        })?;
    entries.sort_by_key(|entry| entry.file_name());
    let mut inventory = MapReplacementInventory::default();
    for entry in entries {
        let name = entry.file_name().into_string().map_err(|_| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                "游戏资源目录包含非 UTF-8 文件名",
                false,
            )
        })?;
        let entry_metadata = fs::symlink_metadata(entry.path()).map_err(|error| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法读取游戏资源项 {name} 的类型：{error}"),
                true,
            )
        })?;
        let file_type = entry_metadata.file_type();
        let managed_map_file = name == MAP_LIST_FILE
            || name == MAP_RUNTIME_SELECTION_FILE
            || managed_map_file_id(&name).is_some();
        let recognized_file = managed_map_file
            || is_scenario_runtime_file_name(&name)
            || is_legacy_tutorial_script_file_name(&name)
            || EVENT_DOCUMENT_FILES.contains(&name.as_str())
            || SCENARIO_RELATED_FILES.contains(&name.as_str());
        let area_mask_directory_id = name
            .strip_prefix("map")
            .and_then(|value| value.parse::<u32>().ok());
        let recognized_directory = EVENT_ASSET_DIRECTORIES.contains(&name.as_str())
            || area_mask_directory_id.is_some();
        if source_entry_is_link_like(&entry_metadata)
            && (recognized_file || recognized_directory)
        {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("待替换资源不能是符号链接：{name}"),
                false,
            ));
        }
        if file_type.is_file() {
            if recognized_directory {
                return Err(CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("受管资源目录路径被普通文件占用：{name}"),
                    false,
                ));
            }
            if managed_map_file {
                inventory.map_files.push(name);
            } else if is_scenario_runtime_file_name(&name) {
                inventory.scenario_files.push(name);
            } else if EVENT_DOCUMENT_FILES.contains(&name.as_str()) {
                inventory.event_files.push(name);
            } else if SCENARIO_RELATED_FILES.contains(&name.as_str())
                || is_legacy_tutorial_script_file_name(&name)
            {
                inventory.related_files.push(name);
            }
        } else if recognized_file {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("待替换资源不是普通文件：{name}"),
                false,
            ));
        } else if let Some(map_id) = area_mask_directory_id {
            if !file_type.is_dir() {
                return Err(CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("地图 {map_id} 的独立遮罩路径不是普通目录"),
                    false,
                ));
            }
            collect_area_mask_directory_files(
                &entry.path(),
                &name,
                map_id,
                &mut inventory.map_files,
            )?;
        } else if recognized_directory {
            if !file_type.is_dir() {
                return Err(CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("事件素材路径不是普通目录：{name}"),
                    false,
                ));
            }
            collect_event_directory_files(&entry.path(), &name, &mut inventory.event_files)?;
        }
        if inventory.all_file_count() > MAX_CLEANUP_FILE_COUNT {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("待清理资源数量不能超过 {MAX_CLEANUP_FILE_COUNT}"),
                false,
            ));
        }
    }
    inventory.map_files.sort();
    inventory.scenario_files.sort();
    inventory.event_files.sort();
    inventory.related_files.sort();
    Ok(inventory)
}

fn inventory_difference(expected: &[String], actual: &[String]) -> serde_json::Value {
    let expected_set = expected.iter().cloned().collect::<BTreeSet<_>>();
    let actual_set = actual.iter().cloned().collect::<BTreeSet<_>>();
    let missing = expected_set
        .difference(&actual_set)
        .take(CLEANUP_SAMPLE_LIMIT)
        .cloned()
        .collect::<Vec<_>>();
    let unexpected = actual_set
        .difference(&expected_set)
        .take(CLEANUP_SAMPLE_LIMIT)
        .cloned()
        .collect::<Vec<_>>();
    serde_json::json!({
        "expectedCount": expected.len(),
        "actualCount": actual.len(),
        "missing": missing,
        "unexpected": unexpected,
    })
}

fn collect_area_mask_directory_files(
    root: &Path,
    root_name: &str,
    map_id: u32,
    output: &mut Vec<String>,
) -> Result<(), CommandError> {
    let mut entries = fs::read_dir(root)
        .map_err(|error| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法枚举地图 {map_id} 的独立遮罩目录：{error}"),
                true,
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法读取地图 {map_id} 的独立遮罩：{error}"),
                true,
            )
        })?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().into_string().map_err(|_| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("地图 {map_id} 的独立遮罩目录包含非 UTF-8 文件名"),
                false,
            )
        })?;
        let relative_path = format!("{root_name}/{name}");
        if managed_map_file_id(&relative_path) != Some(map_id) {
            continue;
        }
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法读取独立地块遮罩 {relative_path}：{error}"),
                true,
            )
        })?;
        if source_entry_is_link_like(&metadata) || !metadata.is_file() {
            return Err(CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("独立地块遮罩不是普通文件：{relative_path}"),
                false,
            ));
        }
        output.push(relative_path);
    }
    Ok(())
}

fn collect_event_directory_files(
    root: &Path,
    root_name: &str,
    output: &mut Vec<String>,
) -> Result<(), CommandError> {
    let mut pending = VecDeque::from([(root.to_path_buf(), root_name.to_owned())]);
    while let Some((directory, relative_directory)) = pending.pop_front() {
        let mut entries = fs::read_dir(&directory)
            .map_err(|error| {
                CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("无法枚举事件素材目录 {relative_directory}：{error}"),
                    true,
                )
            })?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| {
                CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("无法读取事件素材目录项：{error}"),
                    true,
                )
            })?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name().into_string().map_err(|_| {
                CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    "事件素材目录包含非 UTF-8 文件名",
                    false,
                )
            })?;
            let relative_path = format!("{relative_directory}/{name}");
            let entry_metadata = fs::symlink_metadata(entry.path()).map_err(|error| {
                CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("无法读取事件素材 {relative_path} 的类型：{error}"),
                    true,
                )
            })?;
            if source_entry_is_link_like(&entry_metadata) {
                return Err(CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("事件素材不能包含符号链接：{relative_path}"),
                    false,
                ));
            }
            let file_type = entry_metadata.file_type();
            if file_type.is_dir() {
                pending.push_back((entry.path(), relative_path));
            } else if file_type.is_file() {
                output.push(relative_path);
                if output.len() > MAX_CLEANUP_FILE_COUNT {
                    return Err(CommandError::new(
                        "MAP_REPLACEMENT_INVENTORY_FAILED",
                        format!("待清理资源数量不能超过 {MAX_CLEANUP_FILE_COUNT}"),
                        false,
                    ));
                }
            } else {
                return Err(CommandError::new(
                    "MAP_REPLACEMENT_INVENTORY_FAILED",
                    format!("事件素材包含不支持的文件类型：{relative_path}"),
                    false,
                ));
            }
        }
    }
    Ok(())
}

fn inspect_preserved_related_conflicts(
    root: &Path,
    assets: &Path,
    inventory: &MapReplacementInventory,
    maps: &[NativePackageMapManifestV3],
    inspect_events: bool,
) -> RelatedConflictInventory {
    let area_counts = maps
        .iter()
        .map(|map| (map.map_id, map.area_count))
        .collect::<BTreeMap<_, _>>();
    let mut conflicts = RelatedConflictInventory::default();
    let scenario_files = inventory
        .scenario_files
        .iter()
        .map(|path| path.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    for relative_path in inventory
        .scenario_files
        .iter()
        .filter(|path| path.to_ascii_lowercase().ends_with(".bin"))
    {
        let expected_xml = format!("{}.xml", &relative_path[..relative_path.len() - 4])
            .to_ascii_lowercase();
        if !scenario_files.contains(&expected_xml) {
            conflicts.push_scenario(format!(
                "{relative_path} 没有同名场景 XML，无法证明该运行文件与新地图兼容"
            ));
        }
    }

    let mut compatible_scenarios = Vec::new();
    for relative_path in inventory
        .scenario_files
        .iter()
        .filter(|path| is_scenario_xml_file_name(path))
    {
        let conflict = match inspect_scenario_xml_for_map_compatibility(
            &assets.join(relative_path),
        ) {
            Err(error) => Some(format!(
                "{relative_path} 无法验证：{}",
                error.message
            )),
            Ok((_, true)) => Some(format!(
                "{relative_path} 包含未建模节点、属性或文本，无法证明其中没有旧地图引用"
            )),
            Ok((inspection, false)) => {
                let scenario = &inspection.scenario;
                match area_counts.get(&scenario.map_id).copied() {
                    None => Some(format!(
                        "{relative_path} 引用替换后不存在的地图 #{}",
                        scenario.map_id
                    )),
                    Some(area_count) => {
                        let invalid_area = scenario
                            .areas
                            .keys()
                            .chain(scenario.tax_rules.overrides.keys())
                            .copied()
                            .find(|area_id| *area_id >= area_count);
                        if let Some(area_id) = invalid_area {
                            Some(format!(
                                "{relative_path} 引用地块 {area_id}，但新地图 #{} 只有 {area_count} 个地块",
                                scenario.map_id
                            ))
                        } else {
                            match &inspection.area_enable_state {
                                None => Some(format!(
                                    "{relative_path} 缺少可验证的 areasenable 地块启用表，无法证明与新地图 #{} 兼容",
                                    scenario.map_id
                                )),
                                Some(state) if state.area_count != area_count => Some(format!(
                                    "{relative_path} 的地块启用表包含 {} 个地块，但新地图 #{} 包含 {area_count} 个",
                                    state.area_count, scenario.map_id
                                )),
                                Some(_) => {
                                    compatible_scenarios.push(PreservedScenarioCompatibility {
                                        file_name: relative_path.clone(),
                                        area_count,
                                    });
                                    None
                                }
                            }
                        }
                    }
                }
            }
        };
        if let Some(conflict) = conflict {
            conflicts.push_scenario(conflict);
        }
    }

    for relative_path in inventory
        .scenario_files
        .iter()
        .filter(|path| is_legacy_map_scenario_file_name(path))
    {
        let conflict = match inspect_legacy_map_scenario_xml(&assets.join(relative_path)) {
            Err(error) => Some(format!(
                "{relative_path} 无法验证：{}",
                error.message
            )),
            Ok(inspection) => match area_counts.get(&inspection.map_id).copied() {
                None => Some(format!(
                    "{relative_path} 引用替换后不存在的地图 #{}",
                    inspection.map_id
                )),
                Some(area_count) => {
                    let invalid_area = inspection
                        .referenced_area_ids
                        .iter()
                        .copied()
                        .find(|area_id| *area_id >= area_count);
                    if let Some(area_id) = invalid_area {
                        Some(format!(
                            "{relative_path} 引用地块 {area_id}，但新地图 #{} 只有 {area_count} 个地块",
                            inspection.map_id
                        ))
                    } else if inspection.file_name.eq_ignore_ascii_case("tutorails.xml")
                        && inspection.areas_enable.is_none()
                    {
                        Some(format!(
                            "{relative_path} 缺少 areasenable 地块启用表引用，无法证明教程与新地图兼容"
                        ))
                    } else if inspection.areas_enable.is_some()
                        && inspection.area_enable_state.is_none()
                    {
                        Some(format!(
                            "{relative_path} 引用的 areasenable 地块启用表缺失，无法证明与新地图兼容"
                        ))
                    } else if let Some(state) = inspection.area_enable_state.as_ref() {
                        if state.area_count != area_count {
                            Some(format!(
                                "{relative_path} 的地块启用表包含 {} 个地块，但新地图 #{} 包含 {area_count} 个",
                                state.area_count, inspection.map_id
                            ))
                        } else {
                            compatible_scenarios.push(PreservedScenarioCompatibility {
                                file_name: relative_path.clone(),
                                area_count,
                            });
                            None
                        }
                    } else {
                        compatible_scenarios.push(PreservedScenarioCompatibility {
                            file_name: relative_path.clone(),
                            area_count,
                        });
                        None
                    }
                }
            },
        };
        if let Some(conflict) = conflict {
            conflicts.push_scenario(conflict);
        }
    }

    let compatible_names = compatible_scenarios
        .iter()
        .map(|scenario| scenario.file_name.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    let battle_project = inventory
        .related_files
        .iter()
        .any(|path| path == "battlelist.xml")
        .then(|| inspect_battle_presentation(assets))
        .transpose()
        .unwrap_or_else(|error| {
            conflicts.push_scenario(format!(
                "battlelist.xml 无法验证：{}",
                error.message
            ));
            None
        });
    let conquest_inspection = inventory
        .related_files
        .iter()
        .any(|path| path == "conquestlist.xml")
        .then(|| inspect_conquest_list_for_map_replacement(assets))
        .transpose()
        .unwrap_or_else(|error| {
            conflicts.push_scenario(format!(
                "conquestlist.xml 无法验证：{}",
                error.message
            ));
            None
        });
    let empty_battle_project = empty_battle_presentation_project();
    let empty_conquest_project = empty_conquest_list_project();
    let conquest_project = conquest_inspection.as_ref().map(|inspection| &inspection.project);
    let scenario_identity = if battle_project.is_some() || conquest_project.is_some() {
        discover_scenario_resources(root)
            .and_then(|resources| {
                inspect_scenario_runtime_identity(
                    root,
                    &resources,
                    conquest_project.unwrap_or(&empty_conquest_project),
                    battle_project.as_ref().unwrap_or(&empty_battle_project),
                )
            })
            .map_err(|error| {
                conflicts.push_scenario(format!(
                    "无法验证剧本清单到运行文件的映射：{}",
                    error.message
                ));
            })
            .ok()
    } else {
        None
    };
    if let Some(project) = battle_project.as_ref() {
        inspect_battle_list_conflicts(
            project,
            scenario_identity.as_ref(),
            &compatible_names,
            &mut conflicts,
        );
    }
    if let Some(inspection) = conquest_inspection.as_ref() {
        inspect_conquest_list_conflicts(
            &inspection.project,
            &inspection.map_reference_safety,
            scenario_identity.as_ref(),
            &compatible_names,
            &mut conflicts,
        );
    }
    if inventory
        .related_files
        .iter()
        .any(|path| path == CONQUEST_COUNTRY_BINDINGS_FILE)
    {
        match inspect_conquest_country_bindings_xml(
            &assets.join(CONQUEST_COUNTRY_BINDINGS_FILE),
        ) {
            Err(error) => conflicts.push_scenario(format!(
                "{CONQUEST_COUNTRY_BINDINGS_FILE} 无法验证：{}",
                error.message
            )),
            Ok(conquest_ids) => {
                for conquest_id in conquest_ids {
                    let scenario_file = format!("conquest_{conquest_id}.xml");
                    if !compatible_names.contains(&scenario_file) {
                        conflicts.push_scenario(format!(
                            "{CONQUEST_COUNTRY_BINDINGS_FILE} 引用未能安全保留的场景 {scenario_file}"
                        ));
                    }
                }
            }
        }
    }

    if inventory
        .related_files
        .iter()
        .any(|path| path == MAP_DISPLAY_FILE)
    {
        match inspect_map_display(assets) {
            Err(error) => conflicts.push_scenario(format!(
                "{MAP_DISPLAY_FILE} 无法验证：{}",
                error.message
            )),
            Ok(display) => {
                for entry in display.scenario_overrides {
                    if !compatible_names.contains(&entry.scenario_id.to_ascii_lowercase()) {
                        conflicts.push_scenario(format!(
                            "{MAP_DISPLAY_FILE} 引用未能安全保留的场景 {}",
                            entry.scenario_id
                        ));
                    }
                }
            }
        }
    }

    let tutorial_area_count = compatible_scenarios
        .iter()
        .find(|scenario| scenario.file_name.eq_ignore_ascii_case("tutorails.xml"))
        .map(|scenario| scenario.area_count);
    for relative_path in inventory
        .related_files
        .iter()
        .filter(|path| is_legacy_tutorial_script_file_name(path))
    {
        let conflict = match tutorial_area_count {
            None => Some(format!(
                "{relative_path} 缺少可安全保留的 tutorails.xml，无法确定教程脚本的地块范围"
            )),
            Some(area_count) => match inspect_legacy_tutorial_script_xml(&assets.join(relative_path)) {
                Err(error) => Some(format!(
                    "{relative_path} 无法验证：{}",
                    error.message
                )),
                Ok(area_ids) => area_ids
                    .into_iter()
                    .find(|area_id| *area_id >= area_count)
                    .map(|area_id| {
                        format!(
                            "{relative_path} 引用地块 {area_id}，但保留教程对应的新地图只有 {area_count} 个地块"
                        )
                    }),
            },
        };
        if let Some(conflict) = conflict {
            conflicts.push_scenario(conflict);
        }
    }

    if inspect_events {
        inspect_preserved_event_conflicts(
            assets,
            inventory,
            &compatible_scenarios,
            &mut conflicts,
        );
    }
    conflicts
}

fn empty_battle_presentation_project() -> CanonicalBattlePresentationProject {
    CanonicalBattlePresentationProject {
        initialized: true,
        file: None,
        battles: Vec::new(),
        global_rules: CanonicalScenarioGlobalRules::default(),
        source_attributes: BTreeMap::new(),
        source_extensions_present: false,
        opaque_battle_count: 0,
    }
}

fn empty_conquest_list_project() -> CanonicalConquestListProject {
    CanonicalConquestListProject {
        initialized: true,
        file: None,
        entries: Vec::new(),
        global_rules: CanonicalScenarioGlobalRules::default(),
        source_attributes: BTreeMap::new(),
        source_extensions_present: false,
        opaque_entry_count: 0,
    }
}

fn inspect_battle_list_conflicts(
    project: &CanonicalBattlePresentationProject,
    identity: Option<&ScenarioRuntimeIdentityReport>,
    compatible_names: &BTreeSet<String>,
    conflicts: &mut RelatedConflictInventory,
) {
    if !project.initialized {
        conflicts.push_scenario("battlelist.xml 未初始化，无法验证战役运行文件映射".into());
    }
    if project.source_extensions_present {
        conflicts.push_scenario(
            "battlelist.xml 包含未建模扩展，无法证明其中没有旧地图或剧本引用".into(),
        );
    }
    if project.opaque_battle_count > 0 {
        conflicts.push_scenario(format!(
            "battlelist.xml 包含 {} 个无法识别的战役条目",
            project.opaque_battle_count
        ));
    }
    for battle in &project.battles {
        let marker_extensions = battle
            .flags
            .markers
            .iter()
            .chain(battle.arrows.markers.iter())
            .any(|marker| marker.source_extensions_present);
        if battle.source_extensions_present
            || battle.flags.source_extensions_present
            || battle.arrows.source_extensions_present
            || marker_extensions
        {
            conflicts.push_scenario(format!(
                "battlelist.xml 的战役 {} 包含未建模扩展，无法证明其中没有旧地图引用",
                battle.name
            ));
        }
    }
    let Some(identity) = identity else {
        return;
    };
    for battle in &project.battles {
        if battle.series == "multiplay" {
            continue;
        }
        let Some(runtime) = identity.entries.iter().find(|entry| {
            entry.series.as_deref() == Some(battle.series.as_str())
                && entry.level == Some(battle.level)
                && entry.display_name == battle.name
        }) else {
            conflicts.push_scenario(format!(
                "battlelist.xml 的战役 {} 没有唯一的运行文件映射",
                battle.name
            ));
            continue;
        };
        if !runtime.blockers.is_empty() {
            conflicts.push_scenario(format!(
                "battlelist.xml 的战役 {} 无法建立安全运行映射：{}",
                battle.name,
                runtime.blockers.join("；")
            ));
        } else if !compatible_names.contains(&runtime.scenario_file_name.to_ascii_lowercase()) {
            conflicts.push_scenario(format!(
                "battlelist.xml 的战役 {} 引用未能安全保留的场景 {}",
                battle.name, runtime.scenario_file_name
            ));
        }
    }
}

fn inspect_conquest_list_conflicts(
    project: &CanonicalConquestListProject,
    map_reference_safety: &ConquestListMapReferenceSafety,
    identity: Option<&ScenarioRuntimeIdentityReport>,
    compatible_names: &BTreeSet<String>,
    conflicts: &mut RelatedConflictInventory,
) {
    if !project.initialized {
        conflicts.push_scenario("conquestlist.xml 未初始化，无法验证征服运行文件映射".into());
    }
    if map_reference_safety.root_extensions_present {
        conflicts.push_scenario(
            "conquestlist.xml 包含未建模扩展，无法证明其中没有旧地图或剧本引用".into(),
        );
    }
    if project.opaque_entry_count > 0 {
        conflicts.push_scenario(format!(
            "conquestlist.xml 包含 {} 个无法识别的征服条目",
            project.opaque_entry_count
        ));
    }
    for entry in &project.entries {
        if map_reference_safety
            .entry_display_indexes
            .contains(&entry.display_index)
        {
            conflicts.push_scenario(format!(
                "conquestlist.xml 的征服 {} 包含未建模扩展，无法证明其中没有旧地图引用",
                entry.name
            ));
        }
    }
    let Some(identity) = identity else {
        return;
    };
    for entry in &project.entries {
        let Some(runtime) = identity
            .entries
            .iter()
            .find(|candidate| {
                candidate.display_index == Some(entry.display_index)
                    && candidate.display_name == entry.name
            })
        else {
            conflicts.push_scenario(format!(
                "conquestlist.xml 的征服 {} 没有唯一的运行文件映射",
                entry.name
            ));
            continue;
        };
        if !runtime.blockers.is_empty() {
            conflicts.push_scenario(format!(
                "conquestlist.xml 的征服 {} 无法建立安全运行映射：{}",
                entry.name,
                runtime.blockers.join("；")
            ));
        } else if !compatible_names.contains(&runtime.scenario_file_name.to_ascii_lowercase()) {
            conflicts.push_scenario(format!(
                "conquestlist.xml 的征服 {} 引用未能安全保留的场景 {}",
                entry.name, runtime.scenario_file_name
            ));
        }
    }
}

fn inspect_preserved_event_conflicts(
    assets: &Path,
    inventory: &MapReplacementInventory,
    scenarios: &[PreservedScenarioCompatibility],
    conflicts: &mut RelatedConflictInventory,
) {
    if inventory
        .event_files
        .iter()
        .any(|path| path == "conquest_events.xml")
    {
        conflicts.push_event(
            "conquest_events.xml 属于无法解析的旧事件主文件，不能证明其中的剧本或地块引用与新地图兼容"
                .into(),
        );
    }
    if !inventory
        .event_files
        .iter()
        .any(|path| path == "scenario_events.xml")
    {
        return;
    }
    let inspection = match inspect_scenario_events_xml(&assets.join("scenario_events.xml")) {
        Ok(inspection) => inspection,
        Err(error) => {
            conflicts.push_event(format!(
                "scenario_events.xml 无法验证：{}",
                error.message
            ));
            return;
        }
    };
    if inspection.root_extensions_present {
        conflicts.push_event(
            "scenario_events.xml 根层包含未建模属性、节点、注释或处理指令，无法证明其中没有旧地图引用"
                .into(),
        );
    }
    for binding in &inspection.document.scenarios {
        let binding_name = binding.display_key();
        let unknown_binding_attribute = first_unmodeled_event_attribute(
            &binding.attributes,
            &EVENT_SCENARIO_BINDING_ATTRIBUTES,
        );
        if binding.extensions_present || unknown_binding_attribute.is_some() {
            let attribute_detail = unknown_binding_attribute
                .map(|attribute| format!("或属性 {attribute:?}"))
                .unwrap_or_default();
            conflicts.push_event(format!(
                "scenario_events.xml 的事件绑定 {binding_name} 包含未建模扩展{attribute_detail}，无法证明其中没有旧地图引用"
            ));
            continue;
        }
        let matched = scenarios
            .iter()
            .filter(|scenario| event_binding_matches_scenario_file(binding, &scenario.file_name))
            .collect::<Vec<_>>();
        let scenario = match matched.as_slice() {
            [scenario] => *scenario,
            [] => {
                conflicts.push_event(format!(
                    "scenario_events.xml 的事件绑定 {binding_name} 未匹配任何可安全保留的场景"
                ));
                continue;
            }
            _ => {
                conflicts.push_event(format!(
                    "scenario_events.xml 的事件绑定 {binding_name} 同时匹配多个场景，无法确定地块范围"
                ));
                continue;
            }
        };
        if let Some((event_id, detail)) = first_event_area_conflict(binding, scenario.area_count) {
            conflicts.push_event(format!(
                "scenario_events.xml 的事件 {event_id} {detail}；场景 {} 对应的新地图包含 {} 个地块",
                scenario.file_name, scenario.area_count
            ));
        }
    }
}

fn event_binding_matches_scenario_file(
    binding: &CanonicalEventScenario,
    file_name: &str,
) -> bool {
    let stem = file_name.strip_suffix(".xml").unwrap_or(file_name);
    if ["file", "name", "key", "id"].iter().any(|name| {
        binding
            .attributes
            .get(*name)
            .is_some_and(|value| value == file_name || value == stem)
    }) {
        return true;
    }
    let Some(value) = file_name
        .strip_prefix("battle_")
        .and_then(|value| value.strip_suffix(".xml"))
    else {
        return false;
    };
    let Some(split) = value
        .char_indices()
        .find(|(_, character)| character.is_ascii_digit())
        .map(|(index, _)| index)
    else {
        return false;
    };
    let (series, level) = value.split_at(split);
    !series.is_empty()
        && !level.is_empty()
        && level.bytes().all(|byte| byte.is_ascii_digit())
        && binding.attributes.get("series").map(String::as_str) == Some(series)
        && binding.attributes.get("level").map(String::as_str) == Some(level)
}

fn first_event_area_conflict(
    binding: &CanonicalEventScenario,
    area_count: u32,
) -> Option<(String, String)> {
    for (event_index, event) in binding.events.iter().enumerate() {
        if related::map_event_disabled(event) { continue; }
        let event_id = if event.id().trim().is_empty() {
            format!("#{}", event_index + 1)
        } else {
            event.id().trim().to_owned()
        };
        if event.extension_locked {
            return Some((
                event_id,
                "包含未建模扩展，无法证明其中没有旧地图引用".into(),
            ));
        }
        for (scope, attributes, allowed) in [
            ("事件", &event.attributes, EVENT_DEFINITION_ATTRIBUTES),
            ("触发器", &event.trigger_attributes, EVENT_TRIGGER_ATTRIBUTES),
            ("通知", &event.notice.attributes, EVENT_NOTICE_ATTRIBUTES),
            ("通知图片容器", &event.notice.images_attributes, EVENT_EMPTY_ATTRIBUTES),
            ("条件容器", &event.conditions_attributes, EVENT_CONDITIONS_ATTRIBUTES),
            ("动作容器", &event.actions_attributes, EVENT_EMPTY_ATTRIBUTES),
            ("选项容器", &event.choices_attributes, EVENT_CHOICES_ATTRIBUTES),
        ] {
            if let Some(attribute) = first_unmodeled_event_attribute(attributes, allowed) {
                return Some((
                    event_id,
                    format!(
                        "的{scope}包含未建模属性 {attribute:?}，无法证明其中没有旧地图引用"
                    ),
                ));
            }
        }
        for (image_index, image) in event.notice.images.iter().enumerate() {
            if let Some(attribute) =
                first_unmodeled_event_attribute(&image.attributes, EVENT_IMAGE_ATTRIBUTES)
            {
                return Some((
                    event_id,
                    format!(
                        "的通知图片 {} 包含未建模属性 {attribute:?}，无法证明其中没有旧地图引用",
                        image_index + 1
                    ),
                ));
            }
        }
        for (choice_index, choice) in event.choices.iter().enumerate() {
            if let Some(attribute) =
                first_unmodeled_event_attribute(&choice.attributes, EVENT_CHOICE_ATTRIBUTES)
            {
                return Some((
                    event_id,
                    format!(
                        "的选项 {} 包含未建模属性 {attribute:?}，无法证明其中没有旧地图引用",
                        choice_index + 1
                    ),
                ));
            }
            if let Some(attribute) = first_unmodeled_event_attribute(
                &choice.actions_attributes,
                EVENT_EMPTY_ATTRIBUTES,
            ) {
                return Some((
                    event_id,
                    format!(
                        "的选项 {} 动作容器包含未建模属性 {attribute:?}，无法证明其中没有旧地图引用",
                        choice_index + 1
                    ),
                ));
            }
        }
        if let Some(area) = event
            .trigger_attributes
            .get("area")
            .map(String::as_str)
            .filter(|value| !value.trim().is_empty())
        {
            if let Some(detail) =
                event_area_reference_conflict(Some(area), area_count, false, "trigger.area")
            {
                return Some((event_id, detail));
            }
        }
        for condition in &event.conditions {
            let Some(condition_type) = condition.attributes.get("type").map(String::as_str) else {
                return Some((event_id, "的条件缺少必需字段 condition.type".into()));
            };
            let Some(allowed_attributes) = event_condition_attributes(condition_type) else {
                return Some((
                    event_id,
                    format!(
                        "包含未知条件类型 {condition_type:?}，无法证明其中没有旧地图引用"
                    ),
                ));
            };
            if let Some(attribute) = first_unmodeled_event_attribute(
                &condition.attributes,
                allowed_attributes,
            ) {
                return Some((
                    event_id,
                    format!(
                        "的条件 {condition_type:?} 包含未建模属性 {attribute:?}，无法证明其中没有旧地图引用"
                    ),
                ));
            }
            if matches!(
                condition_type,
                "areaOwner"
                    | "areaOwnerChanged"
                    | "areaEncircled"
                    | "areaEncirclementChanged"
                    | "areaProperty"
            ) {
                if let Some(detail) = event_area_reference_conflict(
                    condition.attributes.get("area").map(String::as_str),
                    area_count,
                    false,
                    "condition.area",
                ) {
                    return Some((event_id, detail));
                }
            } else if condition_type == "armyProperty" {
                let target_mode = condition
                    .attributes
                    .get("targetMode")
                    .map(String::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or("area");
                if target_mode == "area" {
                    if let Some(detail) = event_area_reference_conflict(
                        condition.attributes.get("area").map(String::as_str),
                        area_count,
                        false,
                        "condition.area",
                    ) {
                        return Some((event_id, detail));
                    }
                }
            }
        }
        let actions = event
            .actions
            .iter()
            .chain(event.choices.iter().flat_map(|choice| choice.actions.iter()));
        for action in actions {
            let Some(action_type) = action.attributes.get("type").map(String::as_str) else {
                return Some((event_id, "的动作缺少必需字段 action.type".into()));
            };
            let Some(allowed_attributes) = event_action_attributes(action_type) else {
                return Some((
                    event_id,
                    format!(
                        "包含未知动作类型 {action_type:?}，无法证明其中没有旧地图引用"
                    ),
                ));
            };
            if let Some(attribute) = first_unmodeled_event_attribute(
                &action.attributes,
                allowed_attributes,
            ) {
                return Some((
                    event_id,
                    format!(
                        "的动作 {action_type:?} 包含未建模属性 {attribute:?}，无法证明其中没有旧地图引用"
                    ),
                ));
            }
            if matches!(
                action_type,
                "transferArea" | "construction" | "areaMovementLock"
            ) {
                if let Some(detail) = event_area_list_conflict(
                    action.attributes.get("areas").map(String::as_str),
                    area_count,
                    false,
                    "action.areas",
                ) {
                    return Some((event_id, detail));
                }
            } else if action_type == "randomSpawnArmy" {
                let detail = match action.attributes.get("areaMode").map(String::as_str) {
                    Some("explicit") => event_area_list_conflict(
                        action.attributes.get("areas").map(String::as_str), area_count, false, "randomSpawnArmy.areas"),
                    Some("adjacent") => event_area_reference_conflict(
                        action.attributes.get("originArea").map(String::as_str), area_count, false, "randomSpawnArmy.originArea"),
                    _ => None,
                };
                if let Some(detail) = detail { return Some((event_id, detail)); }
            } else if action_type == "spawnArmy" {
                if let Some(detail) = event_area_list_conflict(
                    action.attributes.get("areas").map(String::as_str),
                    area_count,
                    true,
                    "spawnArmy.areas",
                ) {
                    return Some((event_id, detail));
                }
            } else if matches!(
                action_type,
                "removeArmy" | "moveArmy" | "armyState"
            ) {
                if let Some(detail) = event_area_reference_conflict(
                    action.attributes.get("area").map(String::as_str),
                    area_count,
                    false,
                    "action.area",
                ) {
                    return Some((event_id, detail));
                }
                if action_type == "moveArmy" {
                    if let Some(detail) = event_area_reference_conflict(
                        action.attributes.get("targetArea").map(String::as_str),
                        area_count,
                        false,
                        "moveArmy.targetArea",
                    ) {
                        return Some((event_id, detail));
                    }
                }
            } else if action_type == "armyProperty" {
                let target_mode = action
                    .attributes
                    .get("targetMode")
                    .map(String::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or("area");
                if target_mode == "area" {
                    if let Some(detail) = event_area_reference_conflict(
                        action.attributes.get("area").map(String::as_str),
                        area_count,
                        false,
                        "armyProperty.area",
                    ) {
                        return Some((event_id, detail));
                    }
                }
            } else if action_type == "countryProperty"
                && action.attributes.get("countryMode").map(String::as_str) == Some("areaOwner")
            {
                if let Some(detail) = event_area_reference_conflict(
                    action.attributes.get("countryArea").map(String::as_str),
                    area_count,
                    false,
                    "countryProperty.countryArea",
                ) {
                    return Some((event_id, detail));
                }
            } else if action_type == "areaProperty" {
                let area_mode = action
                    .attributes
                    .get("areaMode")
                    .map(String::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or("explicit");
                match area_mode {
                    "explicit" => {
                        if let Some(detail) = event_area_list_conflict(
                            action.attributes.get("areas").map(String::as_str),
                            area_count,
                            false,
                            "areaProperty.areas",
                        ) {
                            return Some((event_id, detail));
                        }
                    }
                    "adjacent" => {
                        if let Some(detail) = event_area_reference_conflict(
                            action.attributes.get("originArea").map(String::as_str),
                            area_count,
                            false,
                            "areaProperty.originArea",
                        ) {
                            return Some((event_id, detail));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    None
}

fn event_condition_attributes(condition_type: &str) -> Option<&'static [&'static str]> {
    match condition_type {
        "areaOwner" | "areaOwnerChanged" => Some(&[
            "type", "id", "country", "area", "owned", "group", "negate",
        ]),
        "areaEncircled" | "areaEncirclementChanged" => {
            Some(&["type", "id", "area", "owned", "group", "negate"])
        }
        "countryTurn" | "countryDefeated" => {
            Some(&["type", "id", "country", "group", "negate"])
        }
        "countryLandBelow"
        | "countryLandPercentAtLeast"
        | "countryLandAtMost"
        | "countryLandAtLeast"
        | "moneyAtLeast"
        | "moneyAtMost"
        | "industryAtLeast"
        | "industryAtMost" => Some(&[
            "type", "id", "country", "amount", "group", "negate",
        ]),
        "moneyRange" | "industryRange" => Some(&[
            "type", "id", "country", "min", "max", "group", "negate",
        ]),
        "roundAtLeast" | "roundAtMost" | "roundEquals" => {
            Some(&["type", "id", "amount", "group", "negate"])
        }
        "roundRange" => Some(&["type", "id", "min", "max", "group", "negate"]),
        "roundPeriodic" => Some(&[
            "type", "id", "amount", "period", "group", "negate",
        ]),
        "conditionGroup" => Some(&["type", "id", "parent", "group", "join", "negate"]),
        "variableCompare" => Some(&[
            "type", "id", "key", "valueType", "operator", "value", "group", "negate",
        ]),
        "eventChoice" => Some(&[
            "type", "id", "eventId", "choiceId", "group", "negate",
        ]),
        "armyProperty" => Some(&[
            "type", "id", "targetMode", "area", "country", "selector", "army",
            "instanceId", "property", "operator", "value", "match", "group", "negate",
        ]),
        "countryProperty" => Some(&[
            "type", "id", "country", "property", "index", "operator", "value", "group",
            "negate",
        ]),
        "areaProperty" => Some(&[
            "type", "id", "area", "property", "operator", "value", "group", "negate",
        ]),
        "diplomacyState" => Some(&[
            "type", "id", "allianceA", "allianceB", "relation", "group", "negate",
        ]),
        _ => None,
    }
}

fn event_action_attributes(action_type: &str) -> Option<&'static [&'static str]> {
    match action_type {
        "countryIncident" => Some(&[
            "type", "operation", "property", "min", "max", "duration", "defeatWait",
            "reviveGap", "army", "count", "level", "cards",
        ]),
        "money" | "moneyDelta" | "moneySet" | "industry" | "industryDelta"
        | "industrySet" => Some(&["type", "country", "valueMode", "amount", "min", "max"]),
        "countryState" => Some(&["type", "country", "alliance", "defeated"]),
        "transferArea" => Some(&["type", "country", "areas", "transferArmies"]),
        "spawnArmy" => Some(&[
            "type", "country", "areas", "army", "level", "cards", "count", "movement",
            "exp", "morale", "instanceId", "displayName",
        ]),
        "randomSpawnArmy" => Some(&[
            "candidateOwner", "candidateCountry", "spawnOwner", "spawnCountry",
            "type", "country", "areaMode", "areas", "originArea", "terrain", "construction",
            "minConstructionLevel", "emptyOnly", "distribution", "shortage", "army", "level",
            "cards", "count", "movement", "exp", "morale", "instanceId", "displayName",
        ]),
        "removeArmy" => Some(&[
            "type", "area", "selector", "army", "country", "instanceId",
        ]),
        "moveArmy" => Some(&[
            "type",
            "area",
            "selector",
            "army",
            "country",
            "instanceId",
            "targetArea",
        ]),
        "armyState" => Some(&[
            "type",
            "area",
            "selector",
            "army",
            "country",
            "instanceId",
            "hpDelta",
            "levelDelta",
            "attackDelta",
            "defenseDelta",
            "movementDelta",
        ]),
        "construction" => Some(&["type", "areas", "operation", "construction", "level"]),
        "disableEvent" | "enableEvent" | "resetEvent" | "cancelPendingEvent" => {
            Some(&["type", "eventId", "event"])
        }
        "queueEvent" => Some(&["type", "eventId", "event", "delay"]),
        "incomeModifier" => Some(&["type", "country", "property", "percent", "duration"]),
        "countryMovementLock" => Some(&["type", "country", "duration"]),
        "areaMovementLock" => Some(&["type", "areas", "duration"]),
        "constructionRestriction" => Some(&[
            "type",
            "country",
            "blockArmy",
            "blockCity",
            "blockIndustry",
            "duration",
        ]),
        "diplomacyRelation" => Some(&["type", "allianceA", "allianceB", "relation"]),
        "variableSet" => Some(&["type", "key", "valueType", "value"]),
        "variableAdd" => Some(&["type", "key", "value"]),
        "variableToggle" => Some(&["type", "key"]),
        "armyProperty" => Some(&[
            "type", "targetMode", "area", "country", "selector", "army", "instanceId",
            "property", "operation", "value",
        ]),
        "countryProperty" => Some(&[
            "type", "countryMode", "country", "countryArea", "countryAlliance", "property",
            "index", "operation", "value",
        ]),
        "areaProperty" => Some(&[
            "type", "areaMode", "areas", "country", "originArea", "construction",
            "selectionCount", "property", "operation", "value",
        ]),
        _ => None,
    }
}

fn first_unmodeled_event_attribute<'a>(
    attributes: &'a BTreeMap<String, String>,
    allowed: &[&str],
) -> Option<&'a str> {
    attributes
        .keys()
        .map(String::as_str)
        .find(|attribute| !allowed.contains(attribute))
}

fn event_area_reference_conflict(
    value: Option<&str>,
    area_count: u32,
    allow_auto: bool,
    field: &str,
) -> Option<String> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Some(format!("缺少必需字段 {field}"));
    };
    let area_id = match value.parse::<i64>() {
        Ok(area_id) => area_id,
        Err(_) => return Some(format!("的 {field}={value:?} 不是合法地块编号")),
    };
    if allow_auto && area_id == -1 {
        return None;
    }
    if area_id < 0 {
        return Some(format!("的 {field} 引用了非法负数地块 {area_id}"));
    }
    (area_id >= i64::from(area_count))
        .then(|| format!("的 {field} 引用越界地块 {area_id}"))
}

fn event_area_list_conflict(
    value: Option<&str>,
    area_count: u32,
    allow_auto: bool,
    field: &str,
) -> Option<String> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Some(format!("缺少必需字段 {field}"));
    };
    let mut item_count = 0usize;
    let mut auto_seen = false;
    for part in value
        .split(|character: char| character == ',' || character == ';' || character.is_whitespace())
        .filter(|part| !part.is_empty())
    {
        item_count = item_count.saturating_add(1);
        let area_id = match part.parse::<i64>() {
            Ok(area_id) => area_id,
            Err(_) => return Some(format!("的 {field} 包含非法地块编号 {part:?}")),
        };
        if allow_auto && area_id == -1 {
            auto_seen = true;
            continue;
        }
        if area_id < 0 {
            return Some(format!("的 {field} 引用了非法负数地块 {area_id}"));
        }
        if area_id >= i64::from(area_count) {
            return Some(format!("的 {field} 引用越界地块 {area_id}"));
        }
    }
    if item_count == 0 {
        return Some(format!("的 {field} 没有合法地块编号"));
    }
    (auto_seen && item_count != 1)
        .then(|| format!("的 {field} 只能单独使用 -1 自动选区"))
}

fn is_scenario_runtime_file_name(name: &str) -> bool {
    if is_scenario_xml_file_name(name) || is_legacy_map_scenario_file_name(name) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if lower == "tutorails.bin" {
        return true;
    }
    if lower.strip_prefix("map-m-").and_then(|name| name.strip_suffix(".bin"))
        .is_some_and(|id| id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())) { return true; }
    for suffix in ["-map-migrated.bin", "-map-reset.bin"] {
        if let Some(stem) = lower.strip_suffix(suffix) {
            if stem == "tutorails" || stem == "conquest" || is_scenario_xml_file_name(&format!("{stem}.xml")) { return true; }
        }
    }
    let Some(stem) = lower.strip_suffix(".bin") else {
        return false;
    };
    is_scenario_xml_file_name(&format!("{stem}.xml"))
}

#[allow(clippy::too_many_arguments)]
fn build_map_replacement_token(
    revision: u64,
    root: &Path,
    import_id: &str,
    contract: &ProjectArtifactContract,
    source_tree_sha256: &str,
    maps: &[NativePackageMapManifestV3],
    remove_scenarios: bool,
    remove_events: bool,
    preserve_country_resources: bool,
    assets: &Path,
    frozen_files: &[String],
) -> Result<String, CommandError> {
    let mut hasher = Sha256::new();
    hash_token_field(&mut hasher, MAP_REPLACEMENT_TOKEN_PROTOCOL.as_bytes());
    hash_token_field(&mut hasher, &revision.to_le_bytes());
    hash_token_field(&mut hasher, root.to_string_lossy().as_bytes());
    hash_token_field(&mut hasher, import_id.as_bytes());
    hash_token_field(&mut hasher, contract.artifact_kind_name().as_bytes());
    hash_token_field(&mut hasher, source_tree_sha256.as_bytes());
    hash_token_field(&mut hasher, &[u8::from(remove_scenarios)]);
    hash_token_field(&mut hasher, &[u8::from(remove_events)]);
    hash_token_field(&mut hasher, &[u8::from(preserve_country_resources)]);
    let map_contract = serde_json::to_vec(maps).map_err(|error| {
        CommandError::internal(format!("无法冻结地图替换来源清单：{error}"))
    })?;
    hash_token_field(&mut hasher, &map_contract);
    
    let target_tree = directory_tree_sha256(assets, "地图替换目标资源", "MAP_REPLACEMENT_INVENTORY_FAILED")?;
    hash_token_field(&mut hasher, target_tree.as_bytes());
    for relative_path in frozen_files {
        hash_token_field(&mut hasher, relative_path.as_bytes());
        hash_file_into_token(&mut hasher, assets, relative_path)?;
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn hash_token_field(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

fn hash_file_into_token(
    hasher: &mut Sha256,
    assets: &Path,
    relative_path: &str,
) -> Result<(), CommandError> {
    let path = assets.join(Path::new(relative_path));
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            format!("无法读取待清理资源 {relative_path}：{error}"),
            true,
        )
    })?;
    if source_entry_is_link_like(&metadata) || !metadata.is_file() {
        return Err(CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            format!("待清理资源不是普通文件：{relative_path}"),
            false,
        ));
    }
    hash_token_field(hasher, &metadata.len().to_le_bytes());
    let mut file = fs::File::open(&path).map_err(|error| {
        CommandError::new(
            "MAP_REPLACEMENT_INVENTORY_FAILED",
            format!("无法打开待清理资源 {relative_path}：{error}"),
            true,
        )
    })?;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            CommandError::new(
                "MAP_REPLACEMENT_INVENTORY_FAILED",
                format!("无法读取待清理资源 {relative_path}：{error}"),
                true,
            )
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(())
}

fn validate_map_replacement_token(token: &str) -> Result<(), CommandError> {
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(CommandError::new(
            "INVALID_MAP_REPLACEMENT_PLAN",
            "地图替换计划令牌无效",
            false,
        )
        .field("planToken"));
    }
    Ok(())
}
