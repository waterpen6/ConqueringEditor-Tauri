use super::*;
use crate::session_restore::{load_reusable_project_resources, ReusableProjectResources};
use sha2::{Digest, Sha256};
use storage::VerifiedSemanticHistoryHashes;

impl WorkspaceService {
    pub fn new(working_copy_root: PathBuf) -> Self {
        Self {
            working_copy_root: Some(working_copy_root),
            ..Self::default()
        }
    }

    
    
    pub fn replace_artifact_import_provider_owner(
        &mut self,
        owner_id: &str,
        registrations: &[ArtifactImportProviderRegistration],
    ) -> Result<ArtifactImportProviderOwnerToken, CommandError> {
        self.artifact_import_providers
            .replace_owner(owner_id, registrations)
    }

    
    
    pub fn unregister_artifact_import_provider_owner(
        &mut self,
        token: &ArtifactImportProviderOwnerToken,
    ) -> bool {
        self.artifact_import_providers.unregister_owner(token)
    }

    
    pub fn artifact_import_provider_descriptors(&self) -> Vec<ArtifactImportProviderDescriptor> {
        self.artifact_import_providers.descriptors()
    }

    pub fn open_project(
        &mut self,
        request: CommandEnvelope<OpenProjectPayload>,
    ) -> Result<ProjectOpenResult, CommandError> {
        self.open_project_with_control(request, &|| false, &|| true, &mut |_| {})
    }

    pub fn open_project_with_control(
        &mut self,
        request: CommandEnvelope<OpenProjectPayload>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<ProjectOpenResult, CommandError> {
        let mut control = TransactionalOperationControl {
            total: OPEN_PROJECT_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "resolving",
            0,
            "正在解析 WC2 工程路径",
            "deployment.open.progress.resolving",
        )?;
        let result = self.open_project_inner(request, &mut control)?;
        control.report_with_params(
            "completed",
            OPEN_PROJECT_TOTAL_STEPS,
            "工程已打开并完成会话初始化",
            "deployment.open.progress.completed",
            BTreeMap::from([
                ("scenarioCount".into(), result.scenario_resources.len().to_string()),
                ("resourceCount".into(), result.managed_resources.len().to_string()),
            ]),
            false,
        );
        Ok(result)
    }

    pub(super) fn open_project_inner(
        &mut self,
        request: CommandEnvelope<OpenProjectPayload>,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<ProjectOpenResult, CommandError> {
        self.open_project_inner_preserving(request, control, None)
    }

    pub(super) fn open_project_preserving_map_drafts(
        &mut self,
        request: CommandEnvelope<OpenProjectPayload>,
        drafts: crate::map_operation_drafts::MapOperationDrafts,
    ) -> Result<ProjectOpenResult, CommandError> {
        let mut control = TransactionalOperationControl {
            total: OPEN_PROJECT_TOTAL_STEPS,
            is_canceled: &|| false,
            begin_commit: &|| true,
            on_progress: &mut |_| {},
        };
        self.open_project_inner_preserving(request, &mut control, Some(drafts))
    }

    fn open_project_inner_preserving(
        &mut self,
        request: CommandEnvelope<OpenProjectPayload>,
        control: &mut TransactionalOperationControl<'_>,
        drafts: Option<crate::map_operation_drafts::MapOperationDrafts>,
    ) -> Result<ProjectOpenResult, CommandError> {
        let mut drafts = drafts.unwrap_or_default();
        let _open_started = std::time::Instant::now();
        let profile = |stage: &str| {
            if let Some(path) = std::env::var_os("CE_OPEN_PROFILE") {
                use std::io::Write;
                if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(file, "[open-profile] {stage} {}ms", _open_started.elapsed().as_millis());
                }
            }
        };
        request.validate_api_version()?;
        let root = resolve_remake_project_root(&request.payload.root_path)?;
        
        
        let initial_map_resource_state = inspect_project_map_resource_state(&root).ok();
        control.checkpoint(
            "validating",
            1,
            "正在校验 WC2 工程结构与基础文件",
            "deployment.open.progress.validating",
        )?;
        self.ensure_working_copy_lock(&request.operation_id)?;
        crate::project_migration::settle_runtime_upgrade_recovery(&root)?;
        let working_copy_root = self.working_copy_root.as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let deployment_recovery = settle_initial_deployment_recovery(&root, working_copy_root)?;
        if deployment_recovery.requires_attention {
            return Err(deployment_recovery_error(&deployment_recovery));
        }
        let root_issues = ensure_valid_remake_root(&root)?;
        
        
        if !request.payload.fresh {
            storage::restore_portable_project_checkpoint(&root, working_copy_root)?;
        }
        let compatibility_warnings = remake_build::prepare_legacy_project_compatibility(&root)?;
        let summary = inspect_remake_project(&root, 1)?;
        let mut scenario_resources = discover_scenario_resources(&root)?;
        let scenario_events_resource = discover_scenario_events_resource(&root)?;
        let source_catalog = scenario_resources.clone();
        let source_catalog_worker = std::thread::spawn(move ||
            commander_references::inspect_catalog_sources(&source_catalog));
        profile("inventory");
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] inventory {} ms",
            _open_started.elapsed().as_millis()
        );
        control.checkpoint(
            "inventory",
            2,
            "正在盘点场景、恢复事务与工程资源",
            "deployment.open.progress.inventory",
        )?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let recovery_report = scan_working_copy_recovery(&working_copy_root.join("transactions"))?;
        let mut cache_load_warnings = Vec::new();
        profile("portable-restored");
        let mut reusable_resources = if request.payload.fresh {
            ReusableProjectResources::default()
        } else { match load_reusable_project_resources(
            working_copy_root,
            &root,
            &scenario_resources,
            scenario_events_resource.as_ref(),
            summary.revision,
            false,
            summary.active_map_id,
        ) {
            Ok(resources) => resources,
            Err(error) if error.code == "SESSION_PENDING_RESOURCE_RESTORE_FAILED" => return Err(error),
            Err(_) => {
                cache_load_warnings.push(ValidationIssue::info(
                    "PROJECT_DATA_CACHE_UNAVAILABLE",
                    "上次准备的数据暂不可用，将自动重新读取。",
                ));
                ReusableProjectResources::default()
            }
        } };
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] reusable-cache {} ms",
            _open_started.elapsed().as_millis()
        );
        let map_area_mask_prefetch = reusable_resources.map_area_mask_prefetch.take()
            .filter(|prefetch| reusable_resources.imported_packages.get(&prefetch.key.import_id).is_some_and(|imported|
                imported.working_copy_path == prefetch.key.working_copy_path
                    && imported.verified_working_copy_identity.as_ref().map(|identity| &identity.sha256)
                        == prefetch.key.verified_working_copy_sha256.as_ref()))
            .or_else(|| spawn_map_area_mask_prefetch(
            working_copy_root.join(MAP_AREA_MASK_CACHE_DIRECTORY),
            &reusable_resources.imported_packages,
            summary.active_map_id,
        ));
        profile("resources-restored");
        let restored_sources_verified = reusable_resources.managed_resources.is_some()
            && !reusable_resources.imported_packages.is_empty()
            && reusable_resources.imported_packages.values().all(|imported|
                imported.native_source_cache_verified
                    && imported.working_copy_path == imported.deployed_working_copy_path)
            && reusable_resources.imported_scenarios.values().all(|imported|
                imported.working_copy_path == imported.deployed_working_copy_path)
            && reusable_resources.imported_event_documents.values().all(|imported|
                imported.working_copy_path == imported.deployed_working_copy_path)
            && drafts.scenarios.is_empty() && drafts.events.is_empty() && drafts.managed.iter().next().is_none();
        let providers = managed_resource_providers();
        for (id, scenario) in &drafts.scenarios {
            reusable_resources.previews.retain(|preview| &preview.import_id != id);
            reusable_resources.previews.push(crate::session_restore::scenario_preview(id, scenario));
        }
        for (id, event) in &drafts.events {
            reusable_resources.previews.retain(|preview| &preview.import_id != id);
            reusable_resources.previews.push(crate::session_restore::event_preview(id, event));
        }
        reusable_resources.imported_scenarios.append(&mut drafts.scenarios);
        reusable_resources.imported_event_documents.append(&mut drafts.events);
        for tombstone in reusable_resources.scenario_tombstones.values() {
            scenario_resources.retain(|resource| !resource.file_name.eq_ignore_ascii_case(&tombstone.identity.file_name));
        }
        for imported in reusable_resources.imported_scenarios.values() {
            if imported.source_path.parent() != Some(root.join("app/src/main/assets").as_path()) { continue; }
            scenario_resources.retain(|resource| !resource.file_name.eq_ignore_ascii_case(&imported.scenario.file_name));
            let identity = ScenarioLifecycleIdentity::from_scenario(&imported.scenario)?;
            scenario_resources.push(scenario_lifecycle::scenario_resource_descriptor(&identity, &imported.working_copy_path));
        }
        scenario_resources.sort_by(|left, right| scenario_resource_sort_key(&left.file_name).cmp(&scenario_resource_sort_key(&right.file_name)));
        let restored_managed_resources = reusable_resources.managed_resources.take();
        let restored_managed_cache = reusable_resources.managed_resource_checkpoint_cache.take();
        let mut prepared_managed_resources = match restored_managed_resources {
            Some(prepared) => prepared,
            None => prepare_registered_resources_with_control(
                &providers,
                working_copy_root,
                &root.join("app/src/main/assets"),
                &request.operation_id,
                &mut |_, _, _| {
                    control.checkpoint(
                        "resources",
                        3,
                        "正在装载并复检受管资源 Provider",
                        "deployment.open.progress.resources",
                    )
                },
            )?,
        };
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] managed-resources {} ms",
            _open_started.elapsed().as_millis()
        );
        reusable_resources.pending_managed_resources.exclude_deployed_snapshot_resources(&drafts.consumed_managed_ids);
        prepared_managed_resources.registry.restore_pending_snapshot(reusable_resources.pending_managed_resources);
        prepared_managed_resources.registry.restore_pending_snapshot(drafts.managed);
        let mut managed_resource_checkpoint_cache = match restored_managed_cache {
            Some(cache) => Some(cache),
            None => {
                let prepared_cache =
                    (|| -> Result<ManagedResourceCheckpointCache, CommandError> {
                        let source_tree_sha256 = directory_tree_sha256(
                            &root.join("app/src/main"),
                            "受管资源来源树",
                            "MANAGED_RESOURCE_CACHE_SOURCE_INVALID",
                        )?;
                        let mut provider_ids = providers
                            .iter()
                            .map(|provider| provider.resource_id.to_owned())
                            .collect::<Vec<_>>();
                        provider_ids.sort();
                        let mut working_copy_sha256 = BTreeMap::new();
                        for (resource_id, resource) in prepared_managed_resources.registry.iter() {
                            let state = resource.session_state();
                            working_copy_sha256.insert(
                                resource_id.to_owned(),
                                directory_tree_sha256(
                                    &state.working_copy_path,
                                    "受管资源工作副本",
                                    "MANAGED_RESOURCE_CACHE_WORKING_COPY_INVALID",
                                )?,
                            );
                        }
                        Ok(ManagedResourceCheckpointCache {
                        provider_ids,
                        source_tree_sha256,
                        restore_schema: Some(
                            crate::managed_resources::MANAGED_RESOURCE_CHECKPOINT_RESTORE_SCHEMA
                                .into(),
                        ),
                        working_copy_sha256,
                        project_artifact_capabilities: BTreeMap::new(),
                        country_visual_projection: None,
                        capabilities: prepared_managed_resources.capabilities.clone(),
                        warnings: prepared_managed_resources.warnings.clone(),
                    })
                    })();
                match prepared_cache {
                    Ok(cache) => Some(cache),
                    Err(_) => {
                        cache_load_warnings.push(ValidationIssue::info(
                        "MANAGED_RESOURCE_CACHE_UNAVAILABLE",
                        "受管资源来源树摘要暂不可用；本次工程可正常使用，但下次打开将重新读取。",
                    ));
                        None
                    }
                }
            }
        };
        let _projection_started = std::time::Instant::now();
        profile("managed-prepared");
        let recovery_worker = (restored_sources_verified
            && prepared_managed_resources.registry.dirty_ids().is_empty()
            && prepared_managed_resources.registry.pending_deployment_ids().is_empty()).then(|| {
            let snapshot = WorkingCopyRecoverySnapshot {
                working_copy_root: working_copy_root.to_path_buf(),
                project_root: root.to_string_lossy().into_owned(),
                pending_batch_adoption_ids: BTreeSet::new(),
            };
            let revision = summary.revision;
            std::thread::spawn(move || snapshot.build_overview(revision))
        });
        let army_definitions = prepared_managed_resources
            .registry
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .map(inspect_army_definition_catalog)
            .transpose()?;
        let card_definitions = prepared_managed_resources
            .registry
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .map(inspect_card_definition_catalog)
            .transpose()?;
        let card_ui = prepared_managed_resources
            .registry
            .get_typed::<ImportedCardUi>(CARD_UI_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let main_hud = prepared_managed_resources
            .registry
            .get_typed::<ImportedMainHud>(MAIN_HUD_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let main_menu_backgrounds = prepared_managed_resources
            .registry
            .get_typed::<ImportedMainMenuBackgrounds>(MAIN_MENU_BACKGROUNDS_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let main_menu_title_atlases = prepared_managed_resources
            .registry
            .get_typed::<ImportedMainMenuTitleAtlases>(MAIN_MENU_TITLE_ATLASES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let general_portraits = prepared_managed_resources
            .registry
            .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] projection-media {} ms",
            _projection_started.elapsed().as_millis()
        );
        let country_visual_resource = prepared_managed_resources
            .registry
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID);
        let country_visuals = if let Some(resource) = country_visual_resource {
            let cached_project = managed_resource_checkpoint_cache
                .as_ref()
                .and_then(|cache| cache.country_visual_projection.as_ref())
                .filter(|projection| {
                    projection.resource_id == COUNTRY_VISUALS_IMPORT_ID
                        && managed_resource_checkpoint_cache
                            .as_ref()
                            .and_then(|cache| {
                                cache.working_copy_sha256.get(COUNTRY_VISUALS_IMPORT_ID)
                            })
                            == Some(&projection.working_copy_sha256)
                })
                .map(|projection| projection.project.clone());
            let cache_hit = cached_project.is_some();
            let project = match cached_project {
                Some(project) => project,
                None => country_visual_project(resource)?,
            };
            if !cache_hit {
                if let Some(cache) = managed_resource_checkpoint_cache.as_mut() {
                    if let Some(working_copy_sha256) = cache
                        .working_copy_sha256
                        .get(COUNTRY_VISUALS_IMPORT_ID)
                        .cloned()
                    {
                        cache.country_visual_projection = Some(CountryVisualProjectionCheckpoint {
                            resource_id: COUNTRY_VISUALS_IMPORT_ID.into(),
                            current_version: working_copy_locator(
                                working_copy_root,
                                &resource.working_copy_path,
                            )?,
                            working_copy_sha256,
                            project: project.clone(),
                        });
                    }
                }
            }
            #[cfg(debug_assertions)]
            eprintln!("[open-project] country-visual-cache hit={cache_hit}");
            Some(project)
        } else {
            None
        };
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] projection-country-visuals {} ms",
            _projection_started.elapsed().as_millis()
        );
        let gameplay_rules = prepared_managed_resources.registry.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).map(|r| r.project.clone());
        let country_profiles = prepared_managed_resources
            .registry
            .get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let commander_definitions = prepared_managed_resources
            .registry
            .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let campaign_card_atlas_source = prepared_managed_resources
            .registry
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let battle_entry_atlases = prepared_managed_resources
            .registry
            .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let battle_presentation = prepared_managed_resources
            .registry
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let conquest_list = prepared_managed_resources
            .registry
            .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let scenario_runtime_identity = match (&conquest_list, &battle_presentation) {
            (Some(conquest_list), Some(battle_presentation)) => {
                Some(inspect_scenario_runtime_identity(
                    &root,
                    &scenario_resources,
                    conquest_list,
                    battle_presentation,
                )?)
            }
            _ => None,
        };
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] projection-scenario-identity {} ms",
            _projection_started.elapsed().as_millis()
        );
        let battle_music = prepared_managed_resources
            .registry
            .get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let map_display = prepared_managed_resources
            .registry
            .get_typed::<ImportedMapDisplay>(MAP_DISPLAY_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let map_object_scale = prepared_managed_resources
            .registry
            .get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let asset_library = prepared_managed_resources
            .registry
            .get_typed::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let app_icons = prepared_managed_resources
            .registry
            .get_typed::<ImportedAppIcons>(APP_ICONS_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let app_names = prepared_managed_resources
            .registry
            .get_typed::<ImportedAppNames>(APP_NAMES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let app_build_identity = prepared_managed_resources
            .registry
            .get_typed::<ImportedAppBuildIdentity>(APP_BUILD_IDENTITY_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let medal_rules = prepared_managed_resources
            .registry
            .get_typed::<ImportedMedalRules>(MEDAL_RULES_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let string_tables = prepared_managed_resources
            .registry
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let campaign_card_atlases = campaign_card_atlas_source.map(|atlas| {
            let metadata = metadata_state_from_project(&atlas, string_tables.as_ref());
            compose_campaign_card_project(&atlas, &metadata)
        });
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] projection-complete {} ms",
            _projection_started.elapsed().as_millis()
        );
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] assemble {} ms",
            _open_started.elapsed().as_millis()
        );
        let managed_resources = prepared_managed_resources.registry.descriptors();
        let mut warnings = validation::validate_summary(&summary);
        warnings.extend(root_issues);
        warnings.extend(compatibility_warnings.into_iter().map(|message|
            ValidationIssue::warning("RUNTIME_COMPATIBILITY_UPGRADE_SKIPPED", message)));
        warnings.extend(working_copy_recovery_issues(recovery_report));
        warnings.append(&mut cache_load_warnings);
        warnings.extend(prepared_managed_resources.warnings);
        warnings.append(&mut reusable_resources.warnings);
        let cached_artifacts = reusable_resources.previews.clone();
        let mut capabilities = vec![
            CapabilityEntry {
                capability: "wc2map-v1-v8".into(),
                status: CapabilityStatus::Supported,
                message: "支持安全归档、SHA-256 保留层、兼容派生视图、原版本导出与完整字段门禁".into(),
            },
            CapabilityEntry {
                capability: "native-package-v3-v4".into(),
                status: CapabilityStatus::Supported,
                message: "支持 v3/v4 清单、安全库存、循环地图声明与受控工作副本导入".into(),
            },
            CapabilityEntry {
                capability: "native-package-v1-v2".into(),
                status: CapabilityStatus::Supported,
                message: "支持安全导入、运行时派生视图、原版本无损回写与 8 网格部署；缺少编辑元数据时保持只读".into(),
            },
            CapabilityEntry {
                capability: "remake-grid-4-deploy".into(),
                status: CapabilityStatus::Blocked,
                message: "当前 WC2 运行端仅允许 8 网格部署".into(),
            },
            CapabilityEntry {
                capability: "project-session-checkpoint".into(),
                status: CapabilityStatus::Supported,
                message: "工程 revision 与当前/已保存工作副本定位通过严格检查点持久化".into(),
            },
            CapabilityEntry {
                capability: "semantic-history-v1".into(),
                status: CapabilityStatus::Supported,
                message: "导入、语义编辑、撤销、重做、保存和部署写入不可变 SHA-256 事件链；跨重启重建仍需显式会话重载门禁".into(),
            },
        ];
        capabilities.extend(prepared_managed_resources.capabilities);
        if let Some(report) = &scenario_runtime_identity {
            capabilities.push(CapabilityEntry {
                capability: "scenario-runtime-identity-v1".into(),
                status: if report.lifecycle_ready {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: if report.lifecycle_ready {
                    format!(
                        "{} 个列表场景的显示身份、物理 XML 与运行 BIN 已建立完整证据链",
                        report.entries.iter().filter(|entry|
                            entry.status == domain::ScenarioRuntimeIdentityStatus::Verified).count()
                    )
                } else {
                    scenario_identity_blocked_message(report)
                },
            });
        }
        capabilities.extend(project_scenario_lifecycle_capabilities(
            scenario_runtime_identity.as_ref(),
            battle_entry_atlases.as_ref(),
        ));
        control.checkpoint(
            "assembling",
            4,
            "正在组装领域状态、能力报告与引用索引",
            "deployment.open.progress.assembling",
        )?;
        control.enter_commit(
            "committing",
            5,
            "正在切换当前工程并初始化持久会话",
            "deployment.open.progress.committing",
        )?;
        self.session_id = Some(request.operation_id.clone());
        self.root = Some(root);
        self.summary = Some(summary.clone());
        self.history = History::default();
        self.semantic_history = None;
        self.semantic_history_resources.clear();
        self.semantic_history_revision = None;
        self.semantic_history_interruption = None;
        self.imported_packages.clear();
        self.map_area_mask_prefetch = map_area_mask_prefetch;
        self.imported_scenarios.clear();
        self.scenario_import_snapshots.clear();
        self.scenario_tombstones = reusable_resources.scenario_tombstones;
        self.imported_event_documents.clear();
        self.imported_battle_entry_candidates.clear();
        self.managed_resources = prepared_managed_resources.registry;
        self.managed_resource_checkpoint_cache = managed_resource_checkpoint_cache;
        self.scenario_resources = scenario_resources.clone();
        self.scenario_runtime_identity = scenario_runtime_identity.clone();
        let semantic_history_hashes = reusable_resources.semantic_history_hashes.take();
        self.imported_packages = reusable_resources.imported_packages;
        self.imported_scenarios = reusable_resources.imported_scenarios;
        self.imported_event_documents = reusable_resources.imported_event_documents;
        let summary = self.next_summary(summary.clone(), summary.revision);
        self.summary = Some(summary.clone());
        let source_catalog = source_catalog_worker.join()
            .map_err(|_| CommandError::internal("工程目录解析线程意外终止"))?;
        let commander_reference_index = self.rebuild_commander_reference_index_with_catalog(Some(&source_catalog));
        profile("catalog");
        let scenario_resources = self.scenario_resources.clone();
        self.rebuild_scenario_import_snapshots();
        if let Some(index) = &commander_reference_index {
            capabilities.push(CapabilityEntry {
                capability: "commander-reference-index-v1".into(),
                status: if index.complete && index.consistent {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Blocked
                },
                message: if index.complete && index.consistent {
                    "场景、教程、立绘与字符串 key 的指挥官引用已完成结构化盘点".into()
                } else {
                    "指挥官引用索引不完整或不一致；重命名、删除和国家迁移继续阻断".into()
                },
            });
        }
        self.deploy_plans.clear();
        self.pending_batch_adoptions.clear();
        let resource_state_worker = if restored_sources_verified
            && summary.pending_deployment_import_ids.is_empty() && !summary.dirty {
            initial_map_resource_state.filter(|initial| initial.issue.is_none()).map(|initial| {
                let root = self.root.as_ref().unwrap().clone();
                std::thread::spawn(move || inspect_project_map_resource_state(&root).ok()
                    .filter(|latest| latest.issue.is_none() && latest.fingerprint == initial.fingerprint))
            })
        } else { None };
        if let Err(error) = self
            .initialize_semantic_history(&request.operation_id, semantic_history_hashes.as_ref())
        {
            self.semantic_history_interruption = Some(SemanticHistoryInterruption {
                operation_id: request.operation_id.clone(),
                message: error.message.clone(),
            });
            if let Some(capability) = capabilities
                .iter_mut()
                .find(|entry| entry.capability == "semantic-history-v1")
            {
                capability.status = CapabilityStatus::Blocked;
                capability.message =
                    "当前会话语义历史初始化失败；资源检查点仍保留，但跨重启 Undo/Redo 不可用"
                        .into();
            }
            warnings.push(semantic_history_warning(&request.operation_id, error));
        }
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] semantic-history {} ms",
            _open_started.elapsed().as_millis()
        );
        let checkpoint_persisted;
        if let Err(error) = self.persist_project_session_checkpoint() {
            checkpoint_persisted = false;
            #[cfg(debug_assertions)]
            eprintln!(
                "[open-project] checkpoint-error {}: {}",
                error.code, error.message
            );
            warnings.push(session_checkpoint_warning(&request.operation_id, error));
        } else {
            checkpoint_persisted = true;
            if self.semantic_history_interruption.is_none() {
                warnings.extend(self.prune_legacy_deployment_backups());
            }
        }
        profile("checkpoint");
        #[cfg(debug_assertions)]
        eprintln!(
            "[open-project] checkpoint {} ms",
            _open_started.elapsed().as_millis()
        );
        let recovery_result = (|| -> Result<WorkingCopyRecoveryOverview, CommandError> {
            let Some(worker) = recovery_worker else {
                return self.build_working_copy_recovery_overview(summary.revision);
            };
            let mut overview = worker.join()
                .map_err(|_| CommandError::internal("恢复信息扫描线程意外终止"))??;
            if !checkpoint_persisted {
                return self.build_working_copy_recovery_overview(summary.revision);
            }
            
            
            let current = storage::latest_project_session_checkpoint(
                self.working_copy_root.as_ref().unwrap(), self.root.as_ref().unwrap())?;
            let Some(current) = current.filter(|checkpoint| checkpoint.session_id == request.operation_id) else {
                return self.build_working_copy_recovery_overview(summary.revision);
            };
            WorkingCopyRecoverySnapshot::include_checkpoint(&mut overview, &current);
            Ok(overview)
        })();
        let recovery = match recovery_result {
            Ok(recovery) => {
                warnings.extend(recovery.checkpoint_issues.clone());
                recovery
            }
            Err(error) => {
                warnings.push(recovery_scan_warning(error));
                WorkingCopyRecoveryOverview {
                    revision: summary.revision,
                    ..WorkingCopyRecoveryOverview::default()
                }
            }
        };
        profile("ready");
        let project_map_resource_state = resource_state_worker.and_then(|worker| worker.join().ok().flatten());
        Ok(ProjectOpenResult {
            summary,
            project_map_resource_state,
            scenario_resources,
            scenario_events_resource,
            managed_resources,
            cached_artifacts,
            army_definitions,
            card_definitions,
            card_ui,
            main_hud,
            main_menu_backgrounds,
            main_menu_title_atlases,
            general_portraits,
            country_visuals,
            country_profiles,
            gameplay_rules,
            commander_definitions,
            commander_reference_index,
            campaign_card_atlases,
            battle_entry_atlases,
            battle_presentation,
            conquest_list,
            scenario_runtime_identity,
            battle_music,
            map_display,
            map_object_scale,
            asset_library,
            app_icons,
            app_names,
            app_build_identity,
            medal_rules,
            string_tables,
            recovery,
            deployment_recovery,
            capabilities,
            warnings,
        })
    }

    pub fn prepare_deployment_recovery_scan(
        &self,
        request: CommandEnvelope<ScanDeploymentRecoveryPayload>,
    ) -> Result<PreparedDeploymentRecoveryScan, CommandError> {
        request.validate_api_version()?;
        let root = canonical_recovery_project_root(&request.payload.root_path)?;
        let revision = self.recovery_request_revision(&root, request.expected_revision)?;
        Ok(PreparedDeploymentRecoveryScan {
            operation_id: request.operation_id,
            revision,
            root,
        })
    }

    pub fn scan_deployment_recovery(
        &self,
        request: CommandEnvelope<ScanDeploymentRecoveryPayload>,
    ) -> Result<CommandResult<DeploymentRecoveryOverview>, CommandError> {
        self.prepare_deployment_recovery_scan(request)?.run()
    }

    pub fn recover_deployment(
        &mut self,
        request: CommandEnvelope<RecoverDeploymentPayload>,
    ) -> Result<CommandResult<DeploymentRecoveryResult>, CommandError> {
        request.validate_api_version()?;
        if !request.payload.confirm_recovery {
            return Err(CommandError::new(
                "DEPLOYMENT_RECOVERY_CONFIRMATION_REQUIRED",
                "恢复部署文件会把受管文件还原到事务前版本，必须显式确认",
                false,
            )
            .field("confirmRecovery"));
        }
        validate_manifest_sha256(&request.payload.manifest_sha256)?;
        let root = canonical_recovery_project_root(&request.payload.root_path)?;
        let revision = self.recovery_request_revision(&root, request.expected_revision)?;
        let reload_attempted = self.root.as_ref().is_some_and(|current| current == &root);
        if reload_attempted && self.project_summary()?.dirty {
            return Err(CommandError::new(
                "DIRTY_SESSION_BLOCKS_DEPLOYMENT_RECOVERY",
                "当前工程包含未保存编辑；恢复磁盘部署前必须先保存或重新打开工程",
                false,
            ));
        }

        let recovered = recover_deployment_transaction(&root, &request.payload)?;
        let receipt = DeploymentRecoveryReceipt {
            transaction_operation_id: recovered.operation_id,
            transaction_kind: request.payload.transaction_kind,
            target_scope: request.payload.target_scope,
            restored_file_count: recovered.restored_file_count,
            manifest_path: recovered.manifest_path,
        };
        let overview = build_deployment_recovery_overview(&root)?;

        let (reloaded_project, reload_error, result_revision) = if reload_attempted {
            self.clear_project_session();
            let reload_request = CommandEnvelope {
                api_version: domain::API_VERSION,
                operation_id: request.operation_id.clone(),
                expected_revision: None,
                payload: OpenProjectPayload {
                    root_path: root.to_string_lossy().into_owned(),
                    fresh: false,
                },
            };
            match self.open_project(reload_request) {
                Ok(project) => {
                    let revision = project.summary.revision;
                    (Some(project), None, revision)
                }
                Err(error) => (
                    None,
                    Some(DeploymentRecoveryReloadError {
                        code: error.code,
                        message: error.message,
                        retryable: error.retryable,
                    }),
                    0,
                ),
            }
        } else {
            (None, None, revision)
        };

        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: result_revision,
            value: DeploymentRecoveryResult {
                receipt,
                overview,
                reload_attempted,
                reloaded_project,
                reload_error,
            },
            warnings: Vec::new(),
        })
    }

    pub(super) fn recovery_request_revision(
        &self,
        root: &Path,
        expected_revision: Option<u64>,
    ) -> Result<u64, CommandError> {
        if self.root.as_ref().is_some_and(|current| current == root) {
            let current = self.project_summary()?.revision;
            if expected_revision != Some(current) {
                return Err(CommandError::new(
                    "REVISION_CONFLICT",
                    format!("部署恢复请求 revision 必须与当前 {current} 一致"),
                    true,
                ));
            }
            return Ok(current);
        }
        if expected_revision != Some(0) {
            return Err(CommandError::new(
                "REVISION_CONFLICT",
                "未打开或非当前工程的独立恢复请求必须携带 revision 0",
                true,
            ));
        }
        Ok(0)
    }

    pub(super) fn clear_project_session(&mut self) {
        self.session_id = None;
        self.root = None;
        self.summary = None;
        self.history = History::default();
        self.semantic_history = None;
        self.semantic_history_resources.clear();
        self.semantic_history_revision = None;
        self.semantic_history_interruption = None;
        self.imported_packages.clear();
        self.map_area_mask_prefetch = None;
        self.imported_scenarios.clear();
        self.scenario_import_snapshots.clear();
        self.scenario_tombstones.clear();
        self.imported_event_documents.clear();
        self.imported_battle_entry_candidates.clear();
        self.managed_resources = ManagedResourceRegistry::default();
        self.managed_resource_checkpoint_cache = None;
        self.scenario_resources.clear();
        self.scenario_runtime_identity = None;
        self.commander_reference_index = None;
        self.deploy_plans.clear();
        self.pending_batch_adoptions.clear();
    }

    pub(super) fn rebuild_commander_reference_index(
        &mut self,
    ) -> Option<CanonicalCommanderReferenceIndex> {
        self.rebuild_commander_reference_index_with_catalog(None)
    }

    fn rebuild_commander_reference_index_with_catalog(
        &mut self,
        preloaded: Option<&commander_references::CatalogInspections>,
    ) -> Option<CanonicalCommanderReferenceIndex> {
        let root = self.root.as_deref()?;
        let index = commander_references::build_with_catalog(
            root,
            &mut self.scenario_resources,
            &self.imported_scenarios,
            &self.managed_resources,
            preloaded,
        );
        self.commander_reference_index = Some(index.clone());
        Some(index)
    }

    pub(super) fn append_commander_reference_index_update(&mut self, change_set: &mut ChangeSet) {
        self.rebuild_commander_reference_index();
        if let Some(index) = self.commander_reference_index.clone() {
            change_set
                .commander_reference_index_updates
                .push(commander_references::update(index));
            change_set.scenario_resource_catalog = Some(self.scenario_resources.clone());
        }
    }

    pub(super) fn ensure_working_copy_lock(
        &mut self,
        acquisition_id: &str,
    ) -> Result<(), CommandError> {
        if self.working_copy_lock.is_some() {
            return Ok(());
        }
        let root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        self.working_copy_lock = Some(acquire_working_copy_root_lock(root, acquisition_id)?);
        Ok(())
    }

    pub(super) fn persist_project_session_checkpoint(&self) -> Result<(), CommandError> {
        let checkpoint = self.prepare_project_session_checkpoint()?;
        let working_copy_root = self.working_copy_root.as_ref().unwrap();
        let project_root = self.root.as_ref().unwrap();
        write_project_session_checkpoint(working_copy_root, &checkpoint)?;
        if !self.project_summary()?.dirty {
            storage::persist_portable_project_checkpoint(project_root, working_copy_root, &checkpoint)?;
        }
        Ok(())
    }

    pub(super) fn prepare_project_session_checkpoint(&self) -> Result<ProjectSessionCheckpoint, CommandError> {
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let project_root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let session_id = self
            .session_id
            .as_deref()
            .ok_or_else(|| CommandError::internal("当前工程缺少会话 ID"))?;
        let summary = self.project_summary()?;
        let resources = self.project_session_resources(working_copy_root)?;
        let managed_resource_cache = checkpoint_cache_for_resources(
            self.managed_resource_checkpoint_cache.clone(),
            &resources,
        );
        ProjectSessionCheckpoint::new(
            session_id,
            project_root,
            working_copy_root,
            summary.revision,
            resources,
            managed_resource_cache,
            self.pending_batch_adoptions.keys().cloned().collect(),
        )
    }

    pub(super) fn project_session_resources(
        &self,
        working_copy_root: &Path,
    ) -> Result<Vec<ProjectSessionResource>, CommandError> {
        let mut resources = Vec::new();
        for (resource_id, imported) in &self.imported_packages {
            let mut resource = project_session_resource(
                working_copy_root,
                ProjectSessionResourceInput {
                    resource_id,
                    resource_kind: ProjectSessionResourceKind::ProjectArtifact,
                    format: imported.contract.format_name(),
                    source_path: Some(&imported.source_path),
                    current_version: &imported.working_copy_path,
                    saved_version: &imported.saved_working_copy_path,
                    deployed_version: &imported.deployed_working_copy_path,
                    
                    
                    
                    source_baseline_sha256: None,
                    migration_report: imported
                        .migration_report
                        .as_ref()
                        .filter(|_| imported.native_source_cache_verified),
                },
            )?;
            resource.source_artifact_sha256 = imported.source_artifact_sha256.clone();
            resources.push(resource);
        }
        for (resource_id, imported) in &self.imported_scenarios {
            resources.push(project_session_resource(
                working_copy_root,
                ProjectSessionResourceInput {
                    resource_id,
                    resource_kind: ProjectSessionResourceKind::Scenario,
                    format: "scenario-xml".into(),
                    source_path: Some(&imported.source_path),
                    current_version: &imported.working_copy_path,
                    saved_version: &imported.saved_working_copy_path,
                    deployed_version: &imported.deployed_working_copy_path,
                    source_baseline_sha256: imported.source_baseline_sha256.as_deref(),
                    migration_report: None,
                },
            )?);
        }
        for (resource_id, imported) in &self.scenario_tombstones {
            resources.push(project_session_resource(
                working_copy_root,
                ProjectSessionResourceInput {
                    resource_id,
                    resource_kind: ProjectSessionResourceKind::Scenario,
                    format: "scenario-xml".into(),
                    source_path: Some(&imported.source_path),
                    current_version: &imported.working_copy_path,
                    saved_version: &imported.saved_working_copy_path,
                    deployed_version: &imported.deployed_working_copy_path,
                    source_baseline_sha256: imported.source_baseline_sha256.as_deref(),
                    migration_report: None,
                },
            )?);
        }
        for (resource_id, imported) in &self.imported_event_documents {
            resources.push(project_session_resource(
                working_copy_root,
                ProjectSessionResourceInput {
                    resource_id,
                    resource_kind: ProjectSessionResourceKind::ScenarioEvents,
                    format: "scenario-events-xml".into(),
                    source_path: Some(&imported.source_path),
                    current_version: &imported.working_copy_path,
                    saved_version: &imported.saved_working_copy_path,
                    deployed_version: &imported.deployed_working_copy_path,
                    source_baseline_sha256: imported.source_baseline_sha256.as_deref(),
                    migration_report: None,
                },
            )?);
        }
        for (_, resource) in self.managed_resources.iter() {
            let state = resource.session_state();
            resources.push(project_session_resource(
                working_copy_root,
                ProjectSessionResourceInput {
                    resource_id: &state.descriptor.resource_id,
                    resource_kind: ProjectSessionResourceKind::ManagedProjectResource,
                    format: state.descriptor.format.clone(),
                    source_path: Some(&state.source_path),
                    current_version: &state.working_copy_path,
                    saved_version: &state.saved_working_copy_path,
                    deployed_version: self
                        .managed_resources
                        .deployed_working_copy_path(&state.descriptor.resource_id)
                        .ok_or_else(|| {
                            CommandError::internal(format!(
                                "受管资源 {} 缺少部署检查点",
                                state.descriptor.resource_id
                            ))
                        })?,
                    source_baseline_sha256: resource.source_baseline_sha256(),
                    migration_report: None,
                },
            )?);
        }
        resources.sort_by(|left, right| left.resource_id.cmp(&right.resource_id));
        Ok(resources)
    }

    pub(super) fn initialize_semantic_history(
        &mut self,
        operation_id: &str,
        verified_hashes: Option<&VerifiedSemanticHistoryHashes>,
    ) -> Result<(), CommandError> {
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let project_root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let summary = self.project_summary()?;
        let resources = self.project_session_resources(working_copy_root)?;
        let mut writer =
            create_semantic_history_session(working_copy_root, project_root, operation_id)?;
        let payload = session_started_payload(operation_id, summary.revision, &resources);
        if let Some(verified_hashes) = verified_hashes {
            writer.append_session_started_with_verified_hashes(payload, verified_hashes)?;
        } else {
            writer.append(payload)?;
        }
        self.semantic_history_resources = resource_state_map(resources);
        self.semantic_history_revision = Some(summary.revision);
        self.semantic_history = Some(writer);
        Ok(())
    }

    pub(super) fn persist_semantic_history_operation(
        &mut self,
        operation_id: &str,
        revision_after: u64,
        operation: SemanticHistoryOperation,
    ) -> Result<(), CommandError> {
        let unpersisted_edit_id = match &operation {
            SemanticHistoryOperation::Record { edit_id, .. } => Some(edit_id.clone()),
            _ => None,
        };
        let result =
            self.try_persist_semantic_history_operation(operation_id, revision_after, operation);
        if let Err(error) = &result {
            if let Some(edit_id) = unpersisted_edit_id.as_deref() {
                self.pin_semantic_history_edit(edit_id);
            }
            self.semantic_history = None;
            self.semantic_history_interruption = Some(SemanticHistoryInterruption {
                operation_id: operation_id.into(),
                message: error.message.clone(),
            });
        }
        result
    }

    pub(super) fn try_persist_semantic_history_operation(
        &mut self,
        operation_id: &str,
        revision_after: u64,
        operation: SemanticHistoryOperation,
    ) -> Result<(), CommandError> {
        let Some(revision_before) = self.semantic_history_revision else {
            return Ok(());
        };
        if self.semantic_history.is_none() {
            return Ok(());
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let resources = resource_state_map(self.project_session_resources(working_copy_root)?);
        let Some(payload) = semantic_history::operation_payload(
            operation_id,
            revision_before,
            revision_after,
            operation,
            &self.semantic_history_resources,
            &resources,
        ) else {
            return Ok(());
        };
        self.semantic_history
            .as_mut()
            .expect("已检查语义历史 writer 存在")
            .append(payload)?;
        self.semantic_history_resources = resources;
        self.semantic_history_revision = Some(revision_after);
        Ok(())
    }

    pub(super) fn finish_persisted_result<T>(
        &mut self,
        mut result: CommandResult<T>,
        semantic_operation: SemanticHistoryOperation,
    ) -> CommandResult<T> {
        let history_write_failed = if let Err(error) = self.persist_semantic_history_operation(
            &result.operation_id,
            result.revision,
            semantic_operation,
        ) {
            result
                .warnings
                .push(semantic_history_warning(&result.operation_id, error));
            true
        } else {
            false
        };
        if !history_write_failed {
            if let Some(interruption) = &self.semantic_history_interruption {
                result
                    .warnings
                    .push(semantic_history_interrupted_issue(interruption));
            }
        }
        if let Err(error) = self.persist_project_session_checkpoint() {
            result
                .warnings
                .push(session_checkpoint_warning(&result.operation_id, error));
            return result;
        }

        let pending_ids = self
            .pending_batch_adoptions
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        let mut adopted_any = false;
        for operation_id in pending_ids {
            let Some(batch) = self.pending_batch_adoptions.get(&operation_id) else {
                continue;
            };
            match batch.mark_adopted() {
                Ok(()) => {
                    self.pending_batch_adoptions.remove(&operation_id);
                    adopted_any = true;
                }
                Err(error) => result
                    .warnings
                    .push(adoption_marker_warning(&operation_id, error)),
            }
        }
        if adopted_any {
            if let Err(error) = self.persist_project_session_checkpoint() {
                result
                    .warnings
                    .push(session_checkpoint_warning(&result.operation_id, error));
            }
        }
        result
    }

    pub(super) fn working_copy_recovery_snapshot(
        &self,
    ) -> Result<WorkingCopyRecoverySnapshot, CommandError> {
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let project_root = self
            .root
            .as_ref()
            .and_then(|path| path.to_str())
            .ok_or_else(|| {
                CommandError::new(
                    "SESSION_CHECKPOINT_FAILED",
                    "当前工程根目录不是有效 UTF-8，不能匹配恢复检查点",
                    true,
                )
            })?
            .to_owned();
        Ok(WorkingCopyRecoverySnapshot {
            working_copy_root,
            project_root,
            pending_batch_adoption_ids: self.pending_batch_adoptions.keys().cloned().collect(),
        })
    }

    pub(super) fn build_working_copy_recovery_overview(
        &self,
        revision: u64,
    ) -> Result<WorkingCopyRecoveryOverview, CommandError> {
        self.working_copy_recovery_snapshot()?
            .build_overview(revision)
    }

    pub fn prepare_working_copy_recovery(
        &self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<PreparedWorkingCopyRecoveryQuery, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        Ok(PreparedWorkingCopyRecoveryQuery {
            operation_id: request.operation_id,
            revision: summary.revision,
            snapshot: self.working_copy_recovery_snapshot()?,
        })
    }

    pub fn working_copy_recovery(
        &self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<WorkingCopyRecoveryOverview>, CommandError> {
        self.prepare_working_copy_recovery(request)?.run()
    }

    pub fn prepare_project_sessions(
        &self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<PreparedProjectSessionsQuery, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let project_root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?
            .clone();
        Ok(PreparedProjectSessionsQuery {
            operation_id: request.operation_id,
            revision: summary.revision,
            working_copy_root,
            project_root,
            current_session_id: self.session_id.clone(),
            semantic_history_interruption: self.semantic_history_interruption.clone(),
        })
    }

    pub fn project_sessions(
        &self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<ProjectSessionOverview>, CommandError> {
        self.prepare_project_sessions(request)?.run()
    }

    pub fn restore_project_session(
        &mut self,
        request: CommandEnvelope<RestoreProjectSessionPayload>,
    ) -> Result<CommandResult<ProjectSessionRestoreResult>, CommandError> {
        self.restore_project_session_with_control(request, &|| false, &|| true, &mut |_| {})
    }

    pub fn restore_project_session_with_control(
        &mut self,
        request: CommandEnvelope<RestoreProjectSessionPayload>,
        is_canceled: &dyn Fn() -> bool,
        begin_commit: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<ProjectSessionRestoreResult>, CommandError> {
        let mut control = TransactionalOperationControl {
            total: SESSION_RESTORE_TOTAL_STEPS,
            is_canceled,
            begin_commit,
            on_progress,
        };
        control.checkpoint(
            "validating",
            0,
            "正在校验历史会话恢复请求",
            "deployment.session-restore.progress.validating",
        )?;
        let result = self.restore_project_session_inner(request, &mut control)?;
        control.report_with_params(
            "completed",
            SESSION_RESTORE_TOTAL_STEPS,
            "历史会话恢复已完成",
            "deployment.session-restore.progress.completed",
            BTreeMap::from([
                ("undoCount".into(), result.value.recovered_undo_count.to_string()),
                ("redoCount".into(), result.value.recovered_redo_count.to_string()),
            ]),
            false,
        );
        Ok(result)
    }

    pub(super) fn restore_project_session_inner(
        &mut self,
        request: CommandEnvelope<RestoreProjectSessionPayload>,
        control: &mut TransactionalOperationControl<'_>,
    ) -> Result<CommandResult<ProjectSessionRestoreResult>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        if !request.payload.confirm_replace_current {
            return Err(CommandError::new(
                "SESSION_RESTORE_CONFIRMATION_REQUIRED",
                "恢复历史会话会替换当前内存工作区，必须显式确认",
                false,
            )
            .field("confirmReplaceCurrent"));
        }
        if self.session_id.as_deref() == Some(request.payload.session_id.as_str()) {
            return Err(CommandError::new(
                "SESSION_ALREADY_CURRENT",
                "所选会话已经是当前会话",
                false,
            )
            .field("sessionId"));
        }
        let current_summary = self.project_summary()?;
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?
            .clone();
        let project_root = self
            .root
            .as_ref()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?
            .clone();
        let mut prepared = prepare_session_restore_with_control(
            &working_copy_root,
            &project_root,
            &current_summary,
            &request.payload.session_id,
            &mut |stage, _, _| match stage {
                "scanning" => control.checkpoint(
                    "scanning",
                    1,
                    "正在扫描目标检查点与语义历史链",
                    "deployment.session-restore.progress.scanning",
                ),
                "resources" => control.checkpoint(
                    "resources",
                    2,
                    "正在复检并重建会话资源版本",
                    "deployment.session-restore.progress.resources",
                ),
                "history" => control.checkpoint(
                    "history",
                    3,
                    "正在重建 Undo/Redo 语义历史",
                    "deployment.session-restore.progress.history",
                ),
                "verifying" => control.checkpoint(
                    "verifying",
                    3,
                    "正在二次核对检查点、资源与历史证据",
                    "deployment.session-restore.progress.verifying",
                ),
                _ => Err(CommandError::internal("会话恢复器返回了未知进度阶段")),
            },
        )?;
        
        
        let mut added_sound_effects = false;
        for provider in [crate::sound_effects::provider_registration(), crate::sound_effects::extra_provider_registration()] {
            if prepared.managed_resources.contains(provider.resource_id) { continue; }
            added_sound_effects = true;
            let captured = (provider.prepare)(&working_copy_root,
                &project_root.join("app/src/main/assets"), &request.operation_id)?;
            if let Some(resource) = captured.resource {
                let deployed_path = resource.session_state().working_copy_path;
                prepared.managed_resources.insert_restored(provider.resource_id, resource, deployed_path)?;
            }
            prepared.managed_resource_checkpoint_cache = None;
        }
        let undo_count = prepared.history.undo_len();
        let redo_count = prepared.history.redo_len();
        let imported_artifacts = prepared.previews.clone();
        let managed_resources = prepared.managed_resources.descriptors();
        let army_definitions = prepared
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .map(inspect_army_definition_catalog)
            .transpose()?;
        let card_definitions = prepared
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .map(inspect_card_definition_catalog)
            .transpose()?;
        let card_ui = prepared
            .managed_resources
            .get_typed::<ImportedCardUi>(CARD_UI_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let main_hud = prepared
            .managed_resources
            .get_typed::<ImportedMainHud>(MAIN_HUD_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let main_menu_backgrounds = prepared
            .managed_resources
            .get_typed::<ImportedMainMenuBackgrounds>(MAIN_MENU_BACKGROUNDS_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let main_menu_title_atlases = prepared
            .managed_resources
            .get_typed::<ImportedMainMenuTitleAtlases>(MAIN_MENU_TITLE_ATLASES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let general_portraits = prepared
            .managed_resources
            .get_typed::<ImportedGeneralPortraits>(GENERAL_PORTRAITS_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let country_visuals = prepared
            .managed_resources
            .get_typed::<ImportedCountryVisuals>(COUNTRY_VISUALS_IMPORT_ID)
            .map(country_visual_project)
            .transpose()?;
        let commander_definitions = prepared
            .managed_resources
            .get_typed::<ImportedCommanderDefinitions>(COMMANDER_DEFINITIONS_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let campaign_card_atlas_source = prepared
            .managed_resources
            .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let battle_entry_atlases = prepared
            .managed_resources
            .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let battle_presentation = prepared
            .managed_resources
            .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let conquest_list = prepared
            .managed_resources
            .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let assets_root = project_root.join("app/src/main/assets");
        let mut restored_scenario_resources = self.scenario_resources.clone();
        for tombstone in prepared.scenario_tombstones.values() {
            restored_scenario_resources.retain(|resource| {
                !resource
                    .file_name
                    .eq_ignore_ascii_case(&tombstone.identity.file_name)
            });
        }
        for imported in prepared
            .imported_scenarios
            .values()
            .filter(|imported| imported.source_path.parent() == Some(assets_root.as_path()))
        {
            restored_scenario_resources.retain(|resource| {
                !resource
                    .file_name
                    .eq_ignore_ascii_case(&imported.scenario.file_name)
            });
            let identity = ScenarioLifecycleIdentity::from_scenario(&imported.scenario)?;
            restored_scenario_resources.push(scenario_lifecycle::scenario_resource_descriptor(
                &identity,
                &imported.working_copy_path,
            ));
        }
        restored_scenario_resources.sort_by(|left, right| {
            scenario_resource_sort_key(&left.file_name)
                .cmp(&scenario_resource_sort_key(&right.file_name))
        });
        let scenario_runtime_identity = match (&conquest_list, &battle_presentation) {
            (Some(conquest_list), Some(battle_presentation)) => {
                Some(inspect_scenario_runtime_identity(
                    &project_root,
                    &restored_scenario_resources,
                    conquest_list,
                    battle_presentation,
                )?)
            }
            _ => None,
        };
        let battle_music = prepared
            .managed_resources
            .get_typed::<ImportedBattleMusic>(BATTLE_MUSIC_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let map_display = prepared
            .managed_resources
            .get_typed::<ImportedMapDisplay>(MAP_DISPLAY_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let gameplay_rules = prepared.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID).map(|r| r.project.clone());
        let country_profiles = prepared
            .managed_resources
            .get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let map_object_scale = prepared
            .managed_resources
            .get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let asset_library = prepared
            .managed_resources
            .get_typed::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let app_icons = prepared
            .managed_resources
            .get_typed::<ImportedAppIcons>(APP_ICONS_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let app_names = prepared
            .managed_resources
            .get_typed::<ImportedAppNames>(APP_NAMES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let app_build_identity = prepared
            .managed_resources
            .get_typed::<ImportedAppBuildIdentity>(APP_BUILD_IDENTITY_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let medal_rules = prepared
            .managed_resources
            .get_typed::<ImportedMedalRules>(MEDAL_RULES_IMPORT_ID)
            .map(|resource| resource.project.clone());
        let string_tables = prepared
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .map(|resource| resource.inspection.project.clone());
        let campaign_card_atlases = campaign_card_atlas_source.map(|atlas| {
            let metadata = metadata_state_from_project(&atlas, string_tables.as_ref());
            compose_campaign_card_project(&atlas, &metadata)
        });
        let restored_summary = prepared.summary.clone();

        control.checkpoint(
            "assembling",
            4,
            "正在组装恢复后的领域状态与资源投影",
            "deployment.session-restore.progress.assembling",
        )?;
        control.enter_commit(
            "committing",
            5,
            "正在原子替换当前内存会话",
            "deployment.session-restore.progress.committing",
        )?;

        self.session_id = Some(prepared.session_id);
        self.summary = Some(prepared.summary);
        self.history = prepared.history;
        self.imported_packages = prepared.imported_packages;
        self.map_area_mask_prefetch = None;
        self.imported_scenarios = prepared.imported_scenarios;
        self.scenario_tombstones = prepared.scenario_tombstones;
        self.imported_event_documents = prepared.imported_event_documents;
        self.imported_battle_entry_candidates.clear();
        self.managed_resources = prepared.managed_resources;
        self.managed_resource_checkpoint_cache = prepared.managed_resource_checkpoint_cache;
        self.semantic_history = Some(prepared.semantic_history);
        self.semantic_history_resources = prepared.semantic_history_resources;
        self.semantic_history_revision = Some(restored_summary.revision);
        self.semantic_history_interruption = None;
        self.scenario_resources = restored_scenario_resources;
        self.scenario_runtime_identity = scenario_runtime_identity.clone();
        let commander_reference_index = self.rebuild_commander_reference_index();
        let scenario_resources = self.scenario_resources.clone();
        self.deploy_plans.clear();
        self.pending_batch_adoptions.clear();
        self.rebuild_scenario_import_snapshots();

        let mut warnings = Vec::new();
        if added_sound_effects {
            
            
            self.persist_semantic_history_operation(&request.operation_id,
                restored_summary.revision, SemanticHistoryOperation::StateTransition)?;
        }
        if let Err(error) = self.persist_project_session_checkpoint() {
            warnings.push(session_checkpoint_warning(&request.operation_id, error));
        }
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: restored_summary.revision,
            value: ProjectSessionRestoreResult {
                summary: restored_summary,
                imported_artifacts,
                scenario_resources,
                managed_resources,
                army_definitions,
                card_definitions,
                card_ui,
                main_hud,
                main_menu_backgrounds,
                main_menu_title_atlases,
                general_portraits,
                country_visuals,
                country_profiles,
                gameplay_rules,
                commander_definitions,
                commander_reference_index,
                campaign_card_atlases,
                battle_entry_atlases,
                battle_presentation,
                conquest_list,
                scenario_runtime_identity,
                battle_music,
                map_display,
                map_object_scale,
                asset_library,
                app_icons,
                app_names,
                app_build_identity,
                medal_rules,
                string_tables,
                recovered_undo_count: undo_count,
                recovered_redo_count: redo_count,
            },
            warnings,
        })
    }

    pub fn resolve_working_copy_recovery(
        &mut self,
        request: CommandEnvelope<ResolveWorkingCopyRecoveryPayload>,
    ) -> Result<CommandResult<WorkingCopyRecoveryOverview>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let overview = self.build_working_copy_recovery_overview(summary.revision)?;
        let item = overview
            .items
            .iter()
            .find(|item| item.entry_id == request.payload.entry_id)
            .ok_or_else(|| {
                CommandError::new(
                    "WORKING_COPY_RECOVERY_ENTRY_NOT_FOUND",
                    "恢复项不存在、已移动或已由其他操作处理",
                    true,
                )
                .field("entryId")
            })?;
        if !item.allowed_actions.contains(&request.payload.action) {
            return Err(CommandError::new(
                "WORKING_COPY_RECOVERY_ACTION_BLOCKED",
                "当前恢复项没有足够的检查点证明执行所选动作",
                false,
            )
            .field("action"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let transactions_root = working_copy_root.join("transactions");
        let mut warnings = Vec::new();
        match request.payload.action {
            WorkingCopyRecoveryAction::ConfirmAdoption => {
                let operation_id = item
                    .operation_id
                    .as_deref()
                    .ok_or_else(|| CommandError::internal("可确认接管的恢复项意外缺少操作 ID"))?;
                mark_working_copy_recovery_adopted(&transactions_root, operation_id)?;
                self.pending_batch_adoptions.remove(operation_id);
                if let Err(error) = self.persist_project_session_checkpoint() {
                    warnings.push(session_checkpoint_warning(&request.operation_id, error));
                }
            }
            WorkingCopyRecoveryAction::Quarantine => {
                let receipt = quarantine_working_copy_recovery_entry(
                    &transactions_root,
                    &request.payload.entry_id,
                    &request.operation_id,
                )?;
                warnings.push(
                    ValidationIssue::info(
                        "WORKING_COPY_RECOVERY_QUARANTINED",
                        "恢复项已移入隔离目录，未删除任何文件",
                    )
                    .localized("validation.issue.working-copy-recovery-quarantined")
                    .message_param("path", receipt.path.to_string_lossy()),
                );
            }
        }
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: self.build_working_copy_recovery_overview(summary.revision)?,
            warnings,
        })
    }

    pub fn project_summary(&self) -> Result<ProjectSummary, CommandError> {
        self.summary
            .clone()
            .ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))
    }

    pub fn scenario_resource(
        &self,
        resource_id: &str,
    ) -> Result<ScenarioResourceDescriptor, CommandError> {
        self.scenario_resources
            .iter()
            .find(|resource| resource.resource_id == resource_id)
            .cloned()
            .ok_or_else(|| {
                CommandError::new(
                    "SCENARIO_RESOURCE_NOT_FOUND",
                    format!("未找到场景资源 {resource_id}"),
                    true,
                )
            })
    }

    pub fn simulation_resource_overlays(
        &self,
        scenario_resource_id: &str,
    ) -> Result<Vec<SimulationResourceOverlay>, CommandError> {
        let mut overlays = BTreeMap::<String, Vec<u8>>::new();
        let mut removals = BTreeSet::<String>::new();
        let assets_root = Path::new(&self.project_summary()?.root_path).join("app/src/main/assets");
        let scenario_resource = self.scenario_resource(scenario_resource_id)?;
        let scenario_path = Path::new(&scenario_resource.artifact_path);
        let imported_scenario = self.imported_scenarios.values().find(|imported| {
            imported
                .working_copy_path
                .join(&imported.contract.file_name)
                .as_path()
                == scenario_path
        });
        let (scenario, area_enable_state) = if let Some(imported) = imported_scenario {
            let verified = load_verified_scenario_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.scenario != imported.scenario {
                return Err(CommandError::new(
                    "SIMULATION_SCENARIO_STATE_MISMATCH",
                    "剧本工作副本与编辑器内存状态不一致，请重新打开工程",
                    true,
                ));
            }
            for state in read_scenario_runtime_state_files(
                &imported.working_copy_path,
                &imported.contract.runtime_evidence,
            )? {
                insert_simulation_overlay(&mut overlays, state.relative_path, state.bytes)?;
            }
            if verified.scenario.world_wrap && !verified.world_wrap_eligibility.eligible {
                return Err(CommandError::new(
                    "SCENARIO_WORLD_WRAP_INELIGIBLE",
                    world_wrap_blocked_message(&verified.world_wrap_eligibility),
                    false,
                ));
            }
            (verified.scenario, verified.area_enable_state)
        } else {
            let verified = inspect_scenario_xml(scenario_path)?;
            (verified.scenario, verified.area_enable_state)
        };
        if let Some(issue) = self.scenario_army_runtime_issues(scenario_resource_id, &scenario, area_enable_state.as_ref())
            .into_iter().find(|issue| matches!(issue.level, domain::IssueLevel::Error))
        {
            return Err(CommandError::new(issue.code, issue.message, false));
        }
        let scenario_map_id = scenario.map_id;

        for (_, resource) in self.managed_resources.iter() {
            if resource.target_scope() != DeployTargetScope::Assets {
                continue;
            }
            if let Some(reason) = resource.deployment_blocker() {
                return Err(CommandError::new("SIMULATION_RESOURCE_BLOCKED", reason, false));
            }
            for state in resource.validated_state_files()? {
                insert_simulation_overlay(&mut overlays, state.relative_path, state.bytes)?;
            }
            for relative_path in resource.deployment_removals()? {
                insert_simulation_removal(&mut removals, relative_path)?;
            }
        }

        let matching_packages = self
            .imported_packages
            .values()
            .filter(|package| package.maps.contains_key(&scenario_map_id))
            .collect::<Vec<_>>();
        if !matching_packages.is_empty() {
            if matching_packages.len() > 1
                && matching_packages
                    .iter()
                    .any(|package| !package.contract.is_native())
            {
                return Err(CommandError::new(
                    "SIMULATION_MAP_SOURCE_AMBIGUOUS",
                    format!(
                        "地图 {} 同时存在多个不同类型的地图工作副本，无法确定推演权威来源",
                        scenario_map_id
                    ),
                    false,
                ));
            }
            if matching_packages.len() == 1
                && matching_packages
                    .iter()
                    .all(|package| !package.contract.is_native())
            {
                return Err(CommandError::new(
                    "SIMULATION_MAP_DEPLOY_REQUIRED",
                    format!(
                        "地图 {} 当前仅有 .wc2map 编辑工程，必须先生成 native 运行资源才能推演",
                        scenario_map_id
                    ),
                    false,
                ));
            }
            for relative_path in find_obsolete_map_files(&assets_root, scenario_map_id)? {
                insert_simulation_removal(&mut removals, relative_path)?;
            }

            let mut reference_map: Option<CanonicalMap> = None;
            let mut reference_runtime_hashes: Option<BTreeMap<String, String>> = None;
            for package in matching_packages {
                let verified_maps = load_verified_project_artifact_working_copy(
                    &package.working_copy_path,
                    &package.contract,
                )?
                .into_iter()
                .map(|map| (map.map_id, map))
                .collect::<BTreeMap<_, _>>();
                if verified_maps != package.maps {
                    return Err(CommandError::new(
                        "SIMULATION_MAP_STATE_MISMATCH",
                        "地图工作副本与编辑器内存状态不一致，请重新打开工程",
                        true,
                    ));
                }
                let canonical_map = verified_maps.get(&scenario_map_id).ok_or_else(|| {
                    CommandError::internal("地图工作副本缺少已验证的规范地图模型")
                })?;
                if reference_map
                    .as_ref()
                    .is_some_and(|reference| reference != canonical_map)
                {
                    return Err(CommandError::new(
                        "SIMULATION_MAP_SOURCE_AMBIGUOUS",
                        format!(
                            "地图 {} 的多个地图工作副本规范地图不一致，无法确定推演权威来源",
                            scenario_map_id
                        ),
                        false,
                    ));
                }
                reference_map.get_or_insert_with(|| canonical_map.clone());

                let map = package
                    .contract
                    .native_map(scenario_map_id)
                    .ok_or_else(|| {
                        CommandError::internal("native 地图工作副本缺少已登记的地图清单")
                    })?;

                let mut paths = BTreeSet::from(["maplist.xml".to_owned()]);
                paths.extend(map.files.native.iter().cloned());
                paths.extend(map.files.runtime.iter().cloned());
                let mut files = Vec::with_capacity(paths.len());
                let mut runtime_hashes = BTreeMap::new();
                for relative_path in paths {
                    let bytes = fs::read(package.working_copy_path.join(&relative_path)).map_err(
                        |error| {
                            CommandError::new(
                                "SIMULATION_OVERLAY_READ_FAILED",
                                format!("无法读取地图推演覆盖文件 {relative_path}：{error}"),
                                true,
                            )
                        },
                    )?;
                    runtime_hashes.insert(
                        relative_path.clone(),
                        format!("{:x}", Sha256::digest(&bytes)),
                    );
                    files.push((relative_path, bytes));
                }
                if reference_runtime_hashes
                    .as_ref()
                    .is_some_and(|reference| reference != &runtime_hashes)
                {
                    return Err(CommandError::new(
                        "SIMULATION_MAP_SOURCE_AMBIGUOUS",
                        format!(
                            "地图 {} 的多个地图工作副本运行文件内容不一致，无法确定推演权威来源",
                            scenario_map_id
                        ),
                        false,
                    ));
                }
                reference_runtime_hashes.get_or_insert(runtime_hashes);
                for (relative_path, bytes) in files {
                    insert_simulation_overlay(&mut overlays, relative_path, bytes)?;
                }
            }
        }

        for imported in self.imported_event_documents.values() {
            let verified = load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            )?;
            if verified.document != imported.document
                || verified.popup_layout != imported.popup_layout
            {
                return Err(CommandError::new(
                    "SIMULATION_EVENT_STATE_MISMATCH",
                    "事件工作副本与编辑器内存状态不一致，请重新打开工程",
                    true,
                ));
            }
            if let Some(issue) = validate_scenario_event_bundle(
                &verified.document, &verified.contract, verified.popup_layout.as_ref(),
            ).into_iter().find(|issue| matches!(issue.level, domain::IssueLevel::Error)) {
                return Err(CommandError::new(issue.code, issue.message, false));
            }
            let relative_path = imported.contract.file_name.clone();
            let bytes =
                fs::read(imported.working_copy_path.join(&relative_path)).map_err(|error| {
                    CommandError::new(
                        "SIMULATION_OVERLAY_READ_FAILED",
                        format!("无法读取事件推演覆盖文件 {relative_path}：{error}"),
                        true,
                    )
                })?;
            insert_simulation_overlay(&mut overlays, relative_path, bytes)?;
            for asset in &verified.contract.assets {
                insert_simulation_overlay(
                    &mut overlays,
                    asset.relative_path.clone(),
                    read_verified_scenario_event_asset(&imported.working_copy_path, asset)?,
                )?;
            }
            let current_assets = verified
                .contract
                .assets
                .iter()
                .map(|asset| asset.relative_path.to_ascii_lowercase())
                .collect::<BTreeSet<_>>();
            let baseline_path = assets_root.join(&imported.contract.file_name);
            match fs::symlink_metadata(&baseline_path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(CommandError::new(
                        "SIMULATION_EVENT_BASELINE_INVALID",
                        format!("无法检查 WC2 事件基线：{error}"),
                        true,
                    ));
                }
                Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                    return Err(CommandError::new(
                        "SIMULATION_EVENT_BASELINE_INVALID",
                        format!(
                            "WC2 事件基线必须是普通文件：{}",
                            imported.contract.file_name
                        ),
                        false,
                    ));
                }
                Ok(_) => {
                    let baseline = inspect_scenario_events_xml(&baseline_path)?;
                    for asset in baseline.contract.assets {
                        if !current_assets.contains(&asset.relative_path.to_ascii_lowercase()) {
                            insert_simulation_removal(&mut removals, asset.relative_path)?;
                        }
                    }
                }
            }
        }

        removals.retain(|removed| {
            !overlays
                .keys()
                .any(|written| written.eq_ignore_ascii_case(removed))
        });
        let mut result = overlays
            .into_iter()
            .map(|(relative_path, bytes)| SimulationResourceOverlay {
                relative_path,
                bytes,
                remove: false,
            })
            .collect::<Vec<_>>();
        result.extend(
            removals
                .into_iter()
                .map(|relative_path| SimulationResourceOverlay {
                    relative_path,
                    bytes: Vec::new(),
                    remove: true,
                }),
        );
        result.sort_by(|left, right| {
            left.relative_path
                .to_ascii_lowercase()
                .cmp(&right.relative_path.to_ascii_lowercase())
        });
        Ok(result)
    }
}

fn checkpoint_cache_for_resources(
    mut cache: Option<ManagedResourceCheckpointCache>,
    resources: &[ProjectSessionResource],
) -> Option<ManagedResourceCheckpointCache> {
    let project_artifact_versions = resources
        .iter()
        .filter(|resource| resource.resource_kind == ProjectSessionResourceKind::ProjectArtifact)
        .map(|resource| {
            (
                resource.resource_id.as_str(),
                resource.current_version.as_str(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    if let Some(cache) = cache.as_mut() {
        
        cache.working_copy_sha256.retain(|resource_id, _| {
            resources.iter().any(|resource| {
                resource.resource_kind == ProjectSessionResourceKind::ManagedProjectResource
                    && resource.resource_id == *resource_id
                    && resource.current_version == resource.saved_version
                    && resource.deployed_version.as_deref() == Some(resource.current_version.as_str())
            })
        });
        
        
        if cache.country_visual_projection.as_ref().is_some_and(|projection| {
            !cache.working_copy_sha256.contains_key(&projection.resource_id) || !resources.iter().any(|resource| {
                resource.resource_kind == ProjectSessionResourceKind::ManagedProjectResource
                    && resource.resource_id == projection.resource_id
                    && resource.current_version == projection.current_version
            })
        }) {
            cache.country_visual_projection = None;
        }
        cache
            .project_artifact_capabilities
            .retain(|resource_id, artifact| {
                project_artifact_versions
                    .get(resource_id.as_str())
                    .is_some_and(|current_version| {
                        *current_version == artifact.current_version.as_str()
                    })
            });
    }
    cache
}
