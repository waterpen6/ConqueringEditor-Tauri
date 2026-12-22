use super::*;

pub(crate) struct MapObjectScaleValues {
    pub(crate) army: u16,
    pub(crate) building: u16,
    pub(crate) construction: u16,
    pub(crate) flag: u16,
    pub(crate) flags_only_with_armies: Option<bool>,
    pub(crate) placements: Option<std::collections::BTreeMap<String, Option<domain::MapObjectTransform>>>,
}

impl WorkspaceService {
    pub(super) fn mutate_country_profiles(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        project: CanonicalCountryProfileProject,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != COUNTRY_PROFILES_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "国家通用档案只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级国家通用档案工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_country_profiles(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_country_profile_edit(
            working_copy_root,
            imported,
            &operation_id,
            &project,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        country_profile_updates: vec![CountryProfileProjectUpdate {
                            import_id,
                            project: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::CountryProfiles {
                preserve_scenario_alliances: true,
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
                related_visuals: None,
                related_scenarios: Box::new([]),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedCountryProfiles>(COUNTRY_PROFILES_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("国家通用档案提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.project = materialized.project;
        let profile_count = imported.project.profiles.len();
        let override_count = imported.project.scenario_overrides.len();
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    country_profile_updates: edit.country_profile_update(true),
                    gameplay_rules_updates: edit.gameplay_rules_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "COUNTRY_PROFILES_STORED",
                format!(
                    "国家通用档案已写入受控工作副本：{} 个国家，{} 条剧本字段覆盖",
                    profile_count,
                    override_count
                ),
            )],
        })
    }

    pub(super) fn mutate_map_display(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        global_scale_percent: u16,
        scenario_overrides: Vec<domain::CanonicalMapDisplayOverride>,
        fog_overrides: Vec<domain::CanonicalFogOfWarOverride>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != MAP_DISPLAY_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "地图显示倍率只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedMapDisplay>(MAP_DISPLAY_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级地图显示配置工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_map_display(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_map_display_edit(
            working_copy_root,
            imported,
            &operation_id,
            global_scale_percent,
            &scenario_overrides,
            &fog_overrides,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        map_display_updates: vec![MapDisplayProjectUpdate {
                            import_id,
                            project: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::MapDisplay {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedMapDisplay>(MAP_DISPLAY_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("地图显示配置提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.project = materialized.project;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    map_display_updates: edit.map_display_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "MAP_DISPLAY_STORED",
                format!(
                    "地图显示配置已写入受控工作副本：全局倍率 {global_scale_percent}%，{} 个尺寸覆盖，{} 个战争迷雾覆盖",
                    scenario_overrides.len(),
                    fog_overrides.len()
                ),
            )],
        })
    }

    pub(super) fn mutate_map_object_scale(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        values: MapObjectScaleValues,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let MapObjectScaleValues {
            army: army_scale_percent,
            building: building_scale_percent,
            construction: construction_scale_percent,
            flag: flag_scale_percent,
            flags_only_with_armies,
            placements,
        } = values;
        if placements.as_ref().is_some_and(|patch| patch.values().any(Option::is_some)) {
            let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
            for (file, marker) in [
                ("app/src/main/cpp/code/MapObjectTuning.h", "struct MapObjectTuningTransform"),
                ("app/src/main/cpp/code/CGameRes.cpp", "RenderTunedMapArmyImage(army_image"),
                ("app/src/main/cpp/code/MapObjectAnchors.cpp", "RenderTunedMapConstruction(constructionArea"),
                ("app/src/main/cpp/code/MapExtension.cpp", "MapObjectTuning().mapId = MapID"),
                ("app/src/main/cpp/code/basicElements/AreaArmy.cpp", "ScopedMapObjectTuningArmy tuning"),
                ("app/src/main/cpp/code/SelectArmy.cpp", "ScopedMapObjectTuningArmy tuning"),
                ("app/src/main/cpp/code/CGameRes.cpp", "MapObjectTuningUIRect(\"health\""),
                ("app/src/main/cpp/code/GameplayHud.cpp", "FindMapObjectTuningName(mapArea"),
            ] {
                let source = std::fs::read_to_string(root.join(file)).map_err(|error| CommandError::new(
                    "MAP_OBJECT_TUNING_RUNTIME_REQUIRED", format!("此工程需要升级模板才能使用地图微调，草稿已保留：{file}：{error}"), false))?;
                if !source.contains(marker) { return Err(CommandError::new("MAP_OBJECT_TUNING_RUNTIME_REQUIRED",
                    "此工程的地图显示逻辑需要先通过模板升级以支持微调，当前草稿已保留。", false)); }
            }
        }
        if flags_only_with_armies == Some(true) {
            let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
            for (file, required) in [
                ("app/src/main/cpp/code/CGameRes.cpp", "root->Attribute(\"flagsOnlyWithArmies\")"),
                ("app/src/main/cpp/code/MapObjectAnchors.cpp", "GetMapFlagsOnlyWithArmies() && (!area || area->armyCount <= 0)"),
            ] {
                let source = std::fs::read_to_string(root.join(file)).map_err(|error| CommandError::new(
                    "FLAG_VISIBILITY_RUNTIME_REQUIRED", format!("无法核对旗帜显示支持：{file}：{error}"), false))?;
                if !source.contains(required) {
                    return Err(CommandError::new("FLAG_VISIBILITY_RUNTIME_REQUIRED", "此工程的自定义旗帜逻辑尚不支持按驻军显示，请先升级游戏逻辑；大小设置与原有旗帜配置已保留", false));
                }
            }
        }
        validate_import_id(&import_id)?;
        if import_id != MAP_OBJECT_SCALE_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "地图对象缩放只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级地图对象缩放工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_map_object_scale(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_map_object_scale_edit(
            working_copy_root,
            imported,
            &operation_id,
            army_scale_percent,
            building_scale_percent,
            construction_scale_percent,
            flag_scale_percent,
            flags_only_with_armies,
            placements.as_ref(),
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        map_object_scale_updates: vec![MapObjectScaleProjectUpdate {
                            import_id,
                            project: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::MapObjectScale {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedMapObjectScale>(MAP_OBJECT_SCALE_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("地图对象缩放提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.project = materialized.project;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    map_object_scale_updates: edit.map_object_scale_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "MAP_OBJECT_SCALE_STORED",
                format!(
                    "地图对象缩放已写入受控工作副本：兵模 {army_scale_percent}%，建筑/设施 {building_scale_percent}%，城市/工厂 {construction_scale_percent}%，旗帜 {flag_scale_percent}%"
                ),
            )],
        })
    }

    pub(super) fn mutate_asset_library(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        mutation: AssetLibraryMutation,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != ASSET_LIBRARY_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "统一素材库只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级统一素材库工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_asset_library(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_asset_library_edit(
            working_copy_root,
            imported,
            &operation_id,
            &mutation,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        asset_library_updates: vec![AssetLibraryProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::AssetLibrary {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedAssetLibrary>(ASSET_LIBRARY_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("统一素材库提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    asset_library_updates: edit.asset_library_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "ASSET_LIBRARY_UPDATED",
                "统一素材库变更已通过媒体与清单复检并写入项目级受控工作副本",
            )],
        })
    }

    pub(super) fn mutate_app_icons(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        source_path: PathBuf,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != APP_ICONS_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "应用图标只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedAppIcons>(APP_ICONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级应用图标工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_app_icons(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized =
            materialize_app_icon_edit(working_copy_root, imported, &operation_id, &source_path)?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        app_icon_updates: vec![AppIconProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::AppIcons {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedAppIcons>(APP_ICONS_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("应用图标提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    app_icon_updates: edit.app_icon_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "APP_ICONS_STORED",
                "应用图标已按冻结算法生成五种密度的普通与圆形 PNG，并写入 main 作用域受控工作副本",
            )],
        })
    }

    pub(super) fn mutate_app_names(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        value: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != APP_NAMES_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "应用名称只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedAppNames>(APP_NAMES_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级应用名称工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_app_names(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized =
            materialize_app_name_edit(working_copy_root, imported, &operation_id, &value)?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        app_name_updates: vec![AppNameProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::AppNames {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedAppNames>(APP_NAMES_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("应用名称提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    app_name_updates: edit.app_name_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "APP_NAMES_STORED",
                "应用名称已同步写入六份本地化 XML；除 app_name 文本字节区间外的内容保持原样",
            )],
        })
    }

    pub(super) fn mutate_app_build_identity(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        package_name: String,
        version_code: u32,
        version_name: String,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != APP_BUILD_IDENTITY_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "应用构建身份只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedAppBuildIdentity>(APP_BUILD_IDENTITY_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级应用构建身份工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_app_build_identity(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized = materialize_app_build_identity_edit(
            working_copy_root,
            imported,
            &operation_id,
            &package_name,
            version_code,
            &version_name,
        )?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        app_build_identity_updates: vec![AppBuildIdentityProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::AppBuildIdentity {
                before: Box::new(before),
                after: Box::new(materialized.inspection.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedAppBuildIdentity>(APP_BUILD_IDENTITY_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("应用构建身份提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    app_build_identity_updates: edit.app_build_identity_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "APP_BUILD_IDENTITY_STORED",
                "包名、versionCode 与 versionName 已同步写入 Manifest 和 Gradle，并进入 app 作用域受控工作副本",
            )],
        })
    }

    pub(super) fn mutate_medal_rules(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        rules: Option<CanonicalMedalRules>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != MEDAL_RULES_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "勋章与军衔规则只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedMedalRules>(MEDAL_RULES_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级勋章规则工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_medal_rules(imported)?;
        let before_path = imported.working_copy_path.clone();
        let resetting = rules.is_none();
        let mut rules = rules.unwrap_or_else(CanonicalMedalRules::remake_defaults);
        if resetting {
            adapters::copy_medal_rule_extensions(&before.rules, &mut rules)?;
        }
        let materialized =
            materialize_medal_rules_edit(working_copy_root, imported, &operation_id, &rules)?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        medal_rule_updates: vec![MedalRulesProjectUpdate {
                            import_id,
                            project: before,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::MedalRules {
                before: Box::new(before),
                after: Box::new(materialized.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedMedalRules>(MEDAL_RULES_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("勋章规则提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.project = materialized.project;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    medal_rule_updates: edit.medal_rule_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                if resetting {
                    "MEDAL_RULES_RESET"
                } else {
                    "MEDAL_RULES_STORED"
                },
                if resetting {
                    "勋章与军衔的已建模值已恢复为 WC2 原版默认，来源扩展属性保持不变"
                } else {
                    "勋章与军衔规则已写入受控工作副本，来源扩展属性保持不变"
                },
            )],
        })
    }

    pub(super) fn mutate_string_tables(
        &mut self,
        operation_id: String,
        current: ProjectSummary,
        import_id: String,
        updates: Vec<StringTableValuePatch>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        validate_import_id(&import_id)?;
        if import_id != STRING_TABLES_IMPORT_ID {
            return Err(CommandError::new(
                "UNKNOWN_IMPORT",
                "多语言字符串表只能通过项目级受管资源修改",
                false,
            )
            .field("importId"));
        }
        if updates
            .iter()
            .any(|update| reserved_campaign_card_metadata_key(&update.key))
        {
            return Err(CommandError::new(
                "STRING_TABLE_KEY_OWNED_BY_CAMPAIGN_CARDS",
                "战役卡标题、时间和文字模式键由战役卡组合模块独占；请在战役卡面板修改",
                false,
            )
            .field("updates"));
        }
        let working_copy_root = self
            .working_copy_root
            .as_ref()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let imported = self
            .managed_resources
            .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "UNKNOWN_IMPORT",
                    "项目级字符串表工作副本不存在或已失效",
                    false,
                )
                .field("importId")
            })?;
        let before = verify_imported_string_tables(imported)?;
        let before_path = imported.working_copy_path.clone();
        let materialized =
            materialize_string_table_edit(working_copy_root, imported, &operation_id, &updates)?;
        if !materialized.changed {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set_with_updates(
                    &current,
                    Vec::new(),
                    Vec::new(),
                    ChangeSetUpdates {
                        string_table_updates: vec![StringTableProjectUpdate {
                            import_id,
                            project: before.project,
                        }],
                        ..ChangeSetUpdates::default()
                    },
                ),
                warnings: Vec::new(),
            });
        }
        let next_revision = increment_revision(current.revision)?;
        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::StringTables {
                before_contract: before.contract,
                after_contract: materialized.inspection.contract.clone(),
                before: Box::new(before.project),
                after: Box::new(materialized.inspection.project.clone()),
            },
            before_working_copy_path: before_path,
            after_working_copy_path: materialized.working_copy_path.clone(),
        };
        let imported = self
            .managed_resources
            .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
            .ok_or_else(|| CommandError::internal("字符串表提交时受管资源意外丢失"))?;
        imported.working_copy_path = materialized.working_copy_path;
        imported.inspection = materialized.inspection;
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();
        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                edit.affected_entities(),
                Vec::new(),
                ChangeSetUpdates {
                    string_table_updates: edit.string_table_update(true),
                    ..ChangeSetUpdates::default()
                },
            ),
            warnings: vec![ValidationIssue::info(
                "STRING_TABLES_STORED",
                format!(
                    "{} 个字符串表坐标已批量写入受控工作副本；未修改文件保持逐字节不变",
                    updates.len()
                ),
            )],
        })
    }

    pub(super) fn map_topology_update_for_edit(
        &self,
        semantic_edit: &SemanticEdit,
        use_after: bool,
    ) -> Result<Vec<MapTopologyUpdate>, CommandError> {
        let SemanticEditTarget::Map {
            map_id,
            edit: map_edit,
            ..
        } = &semantic_edit.target
        else {
            return Ok(Vec::new());
        };
        if matches!(map_edit, MapSemanticEditTarget::Area { .. } | MapSemanticEditTarget::AreaBatch { .. }) {
            let changed = match map_edit {
                MapSemanticEditTarget::Area { before, after, .. } => before.movement_cost != after.movement_cost || before.entry_costs != after.entry_costs,
                MapSemanticEditTarget::AreaBatch { before, after } => before.iter().any(|(id, area)| after.get(id).is_some_and(|next| area.movement_cost != next.movement_cost || area.entry_costs != next.entry_costs)),
                _ => false,
            };
            if !changed { return Ok(Vec::new()); }
            let map = self.imported_packages.get(&semantic_edit.import_id).and_then(|imported| imported.maps.get(map_id))
                .ok_or_else(|| CommandError::internal("行动力历史恢复时目标地图丢失"))?;
            let mut movement_rules = map.movement_rules();
            let areas: Vec<&CanonicalArea> = match map_edit {
                MapSemanticEditTarget::Area { before, after, .. } => vec![if use_after { after } else { before }],
                MapSemanticEditTarget::AreaBatch { before, after } => (if use_after { after } else { before }).values().collect(),
                _ => unreachable!(),
            };
            for area in areas {
                if area.movement_cost == 1 && area.entry_costs.is_empty() { movement_rules.remove(&area.id); }
                else { movement_rules.insert(area.id, domain::AreaMovementRules { movement_cost: area.movement_cost, entry_costs: area.entry_costs.clone() }); }
            }
            return Ok(vec![MapTopologyUpdate { import_id: semantic_edit.import_id.clone(), map_id: *map_id,
                adjacency: map.adjacency.clone(), blocked_edges: map.blocked_edges.clone(), one_way_edges: map.one_way_edges.clone(), movement_rules }]);
        }
        let (edge, blocked, connected) = match map_edit {
            MapSemanticEditTarget::Passage { edge, before, after } => (*edge, if use_after { after.blocked } else { before.blocked }, None),
            MapSemanticEditTarget::BlockedEdge {
                edge,
                before_blocked,
                after_blocked,
            } => (
                *edge,
                if use_after {
                    *after_blocked
                } else {
                    *before_blocked
                },
                None,
            ),
            MapSemanticEditTarget::PhysicalEdge {
                edge,
                before_connected,
                after_connected,
                before_blocked,
                after_blocked,
                ..
            } => (
                *edge,
                if use_after { *after_blocked } else { *before_blocked },
                Some(if use_after { *after_connected } else { *before_connected }),
            ),
            _ => return Ok(Vec::new()),
        };
        let imported = self
            .imported_packages
            .get(&semantic_edit.import_id)
            .ok_or_else(|| CommandError::internal("拓扑历史恢复时工作副本注册信息意外丢失"))?;
        let map = imported
            .maps
            .get(map_id)
            .ok_or_else(|| CommandError::internal("拓扑历史恢复时目标地图意外丢失"))?;
        let mut target = map.clone();
        if let MapSemanticEditTarget::Passage { edge, before, after } = map_edit {
            target.set_passage_state(*edge, if use_after { *after } else { *before });
        }
        if let MapSemanticEditTarget::PhysicalEdge { edge, before_direction, after_direction, .. } = map_edit {
            target.set_passage_state(*edge, domain::CanonicalPassageState { blocked, direction: if use_after { *after_direction } else { *before_direction } });
        }
        let mut blocked_edges = target.blocked_edges.clone();
        let mut adjacency = map.adjacency.clone();
        match (blocked_edges.binary_search(&edge), blocked) {
            (Err(index), true) => blocked_edges.insert(index, edge),
            (Ok(index), false) => {
                blocked_edges.remove(index);
            }
            _ => {}
        }
        if let Some(connected) = connected {
            for (area_id, neighbor) in [(edge.left, edge.right), (edge.right, edge.left)] {
                let neighbors = adjacency
                    .get_mut(&area_id)
                    .ok_or_else(|| CommandError::internal("拓扑历史恢复时邻接列表意外丢失"))?;
                if connected {
                    if !neighbors.contains(&neighbor) {
                        neighbors.push(neighbor);
                        neighbors.sort_unstable();
                    }
                } else {
                    neighbors.retain(|candidate| *candidate != neighbor);
                }
            }
        }
        Ok(vec![MapTopologyUpdate {
            movement_rules: target.movement_rules(),
            import_id: semantic_edit.import_id.clone(),
            map_id: *map_id,
            adjacency,
            blocked_edges,
            one_way_edges: target.one_way_edges,
        }])
    }

    fn map_resize_update_for_edit(
        &self,
        semantic_edit: &SemanticEdit,
    ) -> Result<Vec<MapResizeUpdate>, CommandError> {
        let SemanticEditTarget::Map {
            map_id,
            edit: MapSemanticEditTarget::Resize { .. },
            ..
        } = &semantic_edit.target
        else {
            return Ok(Vec::new());
        };
        Ok(vec![self.map_resize_update(&semantic_edit.import_id, *map_id)?])
    }

    pub fn undo(
        &mut self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let edit = self.undo_semantic_edit()?;
        let edit_id = edit.edit_id.clone();
        let refresh_commander_references =
            semantic_edit_affects_commander_reference_index(&edit);
        let mut result = self.undo_inner(request)?;
        result.value.managed_resources = self.managed_resources.descriptors();
        if refresh_commander_references {
            self.append_commander_reference_index_update(&mut result.value);
        }
        Ok(self.finish_persisted_result(result, SemanticHistoryOperation::Undo { edit_id }))
    }

    pub(super) fn undo_inner(
        &mut self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let current = self.project_summary()?;
        let edit = self.undo_semantic_edit()?;
        let next_revision = increment_revision(current.revision)?;
        let map_topology_updates = self.map_topology_update_for_edit(&edit, false)?;
        self.restore_edit_version(&edit, EditDirection::Undo, next_revision)?;
        let map_resize_updates = self.map_resize_update_for_edit(&edit)?;
        let moved = self.history.undo();
        debug_assert!(moved.is_some());
        self.compact_semantic_history_residency();
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, next_revision);
        self.update_summary_for_edit(&mut next, &edit);
        let entities = edit.affected_entities();
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                entities,
                edit.dirty_chunks(),
                ChangeSetUpdates {
                    map_wrap_x_updates: edit.map_wrap_x_update(false),
                    map_topology_updates,
                    map_resize_updates,
                    map_presentation_updates: edit.map_presentation_update(false),
                    map_annotation_updates: edit.map_annotation_update(false),
                    scenario_area_updates: edit.scenario_area_update(false),
                    scenario_area_removals: edit.scenario_area_removal(false),
                    scenario_area_enable_updates: edit.scenario_area_enable_update(false),
                    scenario_country_updates: edit.scenario_country_update(false),
                    scenario_dialogue_updates: edit.scenario_dialogue_update(false),
                    scenario_diplomacy_updates: edit.scenario_diplomacy_update(false),
                    scenario_maintenance_updates: edit.scenario_maintenance_update(false),
                    scenario_tax_updates: edit.scenario_tax_update(false),
                    scenario_world_wrap_updates: edit.scenario_world_wrap_update(false),
                    scenario_lifecycle_updates: edit.scenario_lifecycle_update(false),
                    scenario_runtime_identity_updates:
                        scenario_runtime_identity_updates_for_edit(
                            &edit,
                            self.scenario_runtime_identity.as_ref(),
                        ),
                    event_artifact_updates: Vec::new(),
                    event_document_updates: edit.event_document_update(false),
                    event_trigger_updates: edit.event_trigger_update(false),
                    event_asset_updates: edit.event_asset_update(false),
                    event_popup_layout_updates: edit.event_popup_layout_update(false),
                    army_definition_updates: edit.army_definition_update(false),
                    card_definition_updates: edit.card_definition_update(false),
                    card_ui_updates: edit.card_ui_update(false),
                    main_hud_updates: edit.main_hud_update(false),
                    main_menu_background_updates: edit.main_menu_background_update(false),
                    main_menu_title_atlas_updates: edit.main_menu_title_atlas_update(false),
                    general_portrait_updates: edit.general_portrait_update(false),
                    country_visual_updates: edit.country_visual_update(false),
                    commander_definition_updates: edit.commander_definition_update(false),
                    commander_reference_index_updates: Vec::new(),
                    campaign_card_atlas_updates: edit.campaign_card_atlas_update(false),
                    battle_entry_atlas_updates: edit.battle_entry_atlas_update(false),
                    battle_presentation_updates: edit.battle_presentation_update(false),
                    conquest_list_updates: edit.conquest_list_update(false),
                    battle_music_updates: edit.battle_music_update(false),
                    map_display_updates: edit.map_display_update(false),
                    country_profile_updates: edit.country_profile_update(false),
                    gameplay_rules_updates: edit.gameplay_rules_update(false),
                    map_object_scale_updates: edit.map_object_scale_update(false),
                    asset_library_updates: edit.asset_library_update(false),
                    app_icon_updates: edit.app_icon_update(false),
                    app_name_updates: edit.app_name_update(false),
                    app_build_identity_updates: edit.app_build_identity_update(false),
                    medal_rule_updates: edit.medal_rule_update(false),
                    string_table_updates: edit.string_table_update(false),
                },
            ),
            warnings: Vec::new(),
        })
    }

    pub fn redo(
        &mut self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        let edit = self.redo_semantic_edit()?;
        let edit_id = edit.edit_id.clone();
        let refresh_commander_references =
            semantic_edit_affects_commander_reference_index(&edit);
        let mut result = self.redo_inner(request)?;
        result.value.managed_resources = self.managed_resources.descriptors();
        if refresh_commander_references {
            self.append_commander_reference_index_update(&mut result.value);
        }
        Ok(self.finish_persisted_result(result, SemanticHistoryOperation::Redo { edit_id }))
    }

    pub(super) fn redo_inner(
        &mut self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<ChangeSet>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let current = self.project_summary()?;
        let edit = self.redo_semantic_edit()?;
        let next_revision = increment_revision(current.revision)?;
        let map_topology_updates = self.map_topology_update_for_edit(&edit, true)?;
        self.restore_edit_version(&edit, EditDirection::Redo, next_revision)?;
        let map_resize_updates = self.map_resize_update_for_edit(&edit)?;
        let moved = self.history.redo();
        debug_assert!(moved.is_some());
        self.compact_semantic_history_residency();
        self.deploy_plans.clear();
        let mut next = self.next_summary(current, next_revision);
        self.update_summary_for_edit(&mut next, &edit);
        let entities = edit.affected_entities();
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: next.revision,
            value: change_set_with_updates(
                &next,
                entities,
                edit.dirty_chunks(),
                ChangeSetUpdates {
                    map_wrap_x_updates: edit.map_wrap_x_update(true),
                    map_topology_updates,
                    map_resize_updates,
                    map_presentation_updates: edit.map_presentation_update(true),
                    map_annotation_updates: edit.map_annotation_update(true),
                    scenario_area_updates: edit.scenario_area_update(true),
                    scenario_area_removals: edit.scenario_area_removal(true),
                    scenario_area_enable_updates: edit.scenario_area_enable_update(true),
                    scenario_country_updates: edit.scenario_country_update(true),
                    scenario_dialogue_updates: edit.scenario_dialogue_update(true),
                    scenario_diplomacy_updates: edit.scenario_diplomacy_update(true),
                    scenario_maintenance_updates: edit.scenario_maintenance_update(true),
                    scenario_tax_updates: edit.scenario_tax_update(true),
                    scenario_world_wrap_updates: edit.scenario_world_wrap_update(true),
                    scenario_lifecycle_updates: edit.scenario_lifecycle_update(true),
                    scenario_runtime_identity_updates:
                        scenario_runtime_identity_updates_for_edit(
                            &edit,
                            self.scenario_runtime_identity.as_ref(),
                        ),
                    event_artifact_updates: Vec::new(),
                    event_document_updates: edit.event_document_update(true),
                    event_trigger_updates: edit.event_trigger_update(true),
                    event_asset_updates: edit.event_asset_update(true),
                    event_popup_layout_updates: edit.event_popup_layout_update(true),
                    army_definition_updates: edit.army_definition_update(true),
                    card_definition_updates: edit.card_definition_update(true),
                    card_ui_updates: edit.card_ui_update(true),
                    main_hud_updates: edit.main_hud_update(true),
                    main_menu_background_updates: edit.main_menu_background_update(true),
                    main_menu_title_atlas_updates: edit.main_menu_title_atlas_update(true),
                    general_portrait_updates: edit.general_portrait_update(true),
                    country_visual_updates: edit.country_visual_update(true),
                    commander_definition_updates: edit.commander_definition_update(true),
                    commander_reference_index_updates: Vec::new(),
                    campaign_card_atlas_updates: edit.campaign_card_atlas_update(true),
                    battle_entry_atlas_updates: edit.battle_entry_atlas_update(true),
                    battle_presentation_updates: edit.battle_presentation_update(true),
                    conquest_list_updates: edit.conquest_list_update(true),
                    battle_music_updates: edit.battle_music_update(true),
                    map_display_updates: edit.map_display_update(true),
                    country_profile_updates: edit.country_profile_update(true),
                    gameplay_rules_updates: edit.gameplay_rules_update(true),
                    map_object_scale_updates: edit.map_object_scale_update(true),
                    asset_library_updates: edit.asset_library_update(true),
                    app_icon_updates: edit.app_icon_update(true),
                    app_name_updates: edit.app_name_update(true),
                    app_build_identity_updates: edit.app_build_identity_update(true),
                    medal_rule_updates: edit.medal_rule_update(true),
                    string_table_updates: edit.string_table_update(true),
                },
            ),
            warnings: Vec::new(),
        })
    }

}
