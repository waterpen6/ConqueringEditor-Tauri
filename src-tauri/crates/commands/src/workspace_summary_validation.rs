use super::*;

impl WorkspaceService {
    pub(super) fn scenario_army_runtime_issues(
        &self,
        resource_id: &str,
        scenario: &CanonicalScenario,
        area_enable_state: Option<&domain::ScenarioAreaEnableState>,
    ) -> Vec<ValidationIssue> {
        if scenario.areas.values().all(|area| area.armies.is_empty()) {
            return Vec::new();
        }
        let catalog = self.managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| CommandError::new(
                "SCENARIO_ARMY_DEFINITIONS_UNAVAILABLE",
                "工程没有完整的 armydef.xml 受控工作副本",
                false,
            ))
            .and_then(inspect_army_definition_catalog);
        validate_scenario_army_runtime_references(resource_id, scenario, catalog.as_ref(), area_enable_state)
    }

    pub(super) fn next_summary(&self, mut current: ProjectSummary, next_revision: u64) -> ProjectSummary {
        current.revision = next_revision;
        current.dirty_import_ids = self.dirty_import_ids();
        current.dirty = !current.dirty_import_ids.is_empty();
        current.pending_deployment_import_ids = self.pending_deployment_import_ids();
        current.can_undo = self.history.can_undo();
        current.can_redo = self.history.can_redo();
        current
    }

    pub(super) fn update_summary_for_edit(&self, summary: &mut ProjectSummary, edit: &SemanticEdit) {
        if let SemanticEditTarget::ScenarioLifecycle { identity, .. } = &edit.target {
            if let Some(imported) = self.imported_scenarios.get(&edit.import_id) {
                summary.active_scenario.clone_from(&imported.scenario.id);
                summary.active_map_id = imported.scenario.map_id;
                summary.country_count = imported.scenario.countries.len();
                summary.army_count = imported.scenario.army_count();
            } else if summary.active_scenario == identity.scenario_id {
                if let Some(imported) = self.imported_scenarios.values().next() {
                    summary.active_scenario.clone_from(&imported.scenario.id);
                    summary.active_map_id = imported.scenario.map_id;
                    summary.country_count = imported.scenario.countries.len();
                    summary.army_count = imported.scenario.army_count();
                } else {
                    summary.active_scenario = "WC2 工程已连接".into();
                    summary.country_count = 0;
                    summary.army_count = 0;
                }
            }
            return;
        }
        if !matches!(
            edit.target,
            SemanticEditTarget::ScenarioArea { .. }
                | SemanticEditTarget::ScenarioAreaEnable { .. }
                | SemanticEditTarget::ScenarioAreaBrush { .. }
                | SemanticEditTarget::ScenarioAreaBatch { .. }
                | SemanticEditTarget::ScenarioDialogues { .. }
                | SemanticEditTarget::ScenarioDiplomacy { .. }
                | SemanticEditTarget::ScenarioMaintenance { .. }
                | SemanticEditTarget::ScenarioTax { .. }
                | SemanticEditTarget::ScenarioWorldWrap { .. }
                | SemanticEditTarget::ScenarioCountries { .. }
        ) {
            return;
        }
        let Some(imported) = self.imported_scenarios.get(&edit.import_id) else {
            return;
        };
        summary.active_scenario.clone_from(&imported.scenario.id);
        summary.active_map_id = imported.scenario.map_id;
        summary.country_count = imported.scenario.countries.len();
        summary.army_count = imported.scenario.army_count();
    }

    pub(super) fn dirty_import_ids(&self) -> Vec<String> {
        let mut ids = self
            .imported_packages
            .iter()
            .filter(|(_, imported)| imported.working_copy_path != imported.saved_working_copy_path)
            .map(|(import_id, _)| import_id.clone())
            .chain(
                self.imported_scenarios
                    .iter()
                    .filter(|(_, imported)| {
                        imported.working_copy_path != imported.saved_working_copy_path
                    })
                    .map(|(import_id, _)| import_id.clone()),
            )
            .chain(
                self.scenario_tombstones
                    .iter()
                    .filter(|(_, imported)| {
                        imported.working_copy_path != imported.saved_working_copy_path
                    })
                    .map(|(import_id, _)| import_id.clone()),
            )
            .chain(
                self.imported_event_documents
                    .iter()
                    .filter(|(_, imported)| {
                        imported.working_copy_path != imported.saved_working_copy_path
                    })
                    .map(|(import_id, _)| import_id.clone()),
            )
            .collect::<Vec<_>>();
        ids.extend(self.managed_resources.dirty_ids());
        ids.sort();
        ids.dedup();
        ids
    }

    pub(super) fn pending_deployment_import_ids(&self) -> Vec<String> {
        let mut ids = self
            .imported_packages
            .iter()
            .filter(|(_, imported)| {
                imported.working_copy_path != imported.deployed_working_copy_path
            })
            .map(|(import_id, _)| import_id.clone())
            .chain(
                self.imported_scenarios
                    .iter()
                    .filter(|(_, imported)| {
                        imported.working_copy_path != imported.deployed_working_copy_path
                    })
                    .map(|(import_id, _)| import_id.clone()),
            )
            .chain(
                self.scenario_tombstones
                    .iter()
                    .filter(|(_, imported)| {
                        imported.working_copy_path != imported.deployed_working_copy_path
                    })
                    .map(|(import_id, _)| import_id.clone()),
            )
            .chain(
                self.imported_event_documents
                    .iter()
                    .filter(|(_, imported)| {
                        imported.working_copy_path != imported.deployed_working_copy_path
                    })
                    .map(|(import_id, _)| import_id.clone()),
            )
            .collect::<Vec<_>>();
        ids.extend(self.managed_resources.pending_deployment_ids());
        ids.sort();
        ids.dedup();
        ids
    }

    pub fn validate_project(
        &self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<Vec<ValidationIssue>>, CommandError> {
        self.validate_project_with_control(request, &|| false, &mut |_| {})
    }

    pub fn validate_project_with_control(
        &self,
        request: CommandEnvelope<serde_json::Value>,
        is_canceled: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    ) -> Result<CommandResult<Vec<ValidationIssue>>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let project_event_path = self
            .root
            .as_ref()
            .map(|root| root.join("app/src/main/assets/scenario_events.xml"))
            .filter(|path| path.exists())
            .filter(|path| {
                !self
                    .imported_event_documents
                    .values()
                    .any(|imported| imported.source_path.as_path() == path.as_path())
            });
        let total = 1u64
            .saturating_add(self.imported_packages.len() as u64)
            .saturating_add(self.imported_scenarios.len() as u64)
            .saturating_add(self.imported_event_documents.len() as u64)
            .saturating_add(u64::from(project_event_path.is_some()))
            .saturating_add(self.managed_resources.iter().count() as u64);
        let mut completed = 0u64;
        operation_checkpoint(
            is_canceled,
            on_progress,
            "validating",
            completed,
            total,
            "正在校验工程根与基础摘要",
            "validation.progress.summary",
        )?;
        let mut issues = validation::validate_summary(&summary);
        let army_catalog = self
            .managed_resources
            .get_typed::<ImportedCountryDefinitions>(COUNTRY_DEFINITIONS_IMPORT_ID)
            .ok_or_else(|| {
                CommandError::new(
                    "SCENARIO_ARMY_DEFINITIONS_UNAVAILABLE",
                    "无法复检场景驻军兵种：工程没有完整的 armydef.xml 受控工作副本",
                    false,
                )
            })
            .and_then(inspect_army_definition_catalog);
        if let Some(root) = &self.root {
            issues.extend(validation::validate_remake_root(root));
        }
        completed = completed.saturating_add(1);

        if self.imported_packages.is_empty()
            && self.imported_scenarios.is_empty()
            && self.imported_event_documents.is_empty()
        {
            issues.push(
                ValidationIssue::info(
                    "NO_IMPORTED_WORKING_COPY",
                    "当前工程尚未注册地图归档、场景 XML 或事件 XML 工作副本",
                )
                .localized("validation.issue.no-imported-working-copy"),
            );
        }
        for (import_id, imported) in &self.imported_packages {
            operation_checkpoint(
                is_canceled,
                on_progress,
                "validating-maps",
                completed,
                total,
                "正在复检地图工作副本",
                "validation.progress.maps",
            )?;
            let import_field = format!("imports.{import_id}");
            match load_verified_project_artifact_working_copy(
                &imported.working_copy_path,
                &imported.contract,
            ) {
                Ok(maps) => {
                    let maps = maps
                        .into_iter()
                        .map(|map| (map.map_id, map))
                        .collect::<BTreeMap<_, _>>();
                    if maps != imported.maps {
                        issues.push(issue_at(
                            ValidationIssue::error(
                                "IMPORTED_STATE_DIVERGED",
                                format!(
                                    "导入工作副本 {import_id} 的磁盘规范数据与当前内存状态不一致"
                                ),
                            )
                            .localized("validation.issue.map-state-diverged")
                            .message_param("importId", import_id),
                            import_field,
                        ));
                        continue;
                    }

                    issues.push(issue_at(
                        ValidationIssue::info(
                            "IMPORTED_WORKING_COPY_VALID",
                            format!(
                                "导入工作副本 {import_id} 已通过 {} 的文件库存、协议与规范模型复检",
                                imported.contract.format_name()
                            ),
                        )
                        .localized("validation.issue.map-working-copy-valid")
                        .message_param("importId", import_id)
                        .message_param("format", imported.contract.format_name()),
                        import_field.clone(),
                    ));
                    for map in maps.values() {
                        let map_field = format!("{import_field}.maps.{}", map.map_id);
                        if map.wrap_x.is_none() {
                            issues.push(issue_at(
                                ValidationIssue::warning(
                                    "WRAP_X_UNKNOWN",
                                    format!(
                                        "地图 {} 未声明水平循环语义，相关转换必须继续阻断",
                                        map.map_id
                                    ),
                                )
                                .localized("validation.issue.wrap-x-unknown")
                                .message_param("mapId", map.map_id),
                                format!("{map_field}.wrapX"),
                            ));
                        }
                        if !imported.contract.supports_area_edit(map.map_id) {
                            issues.push(issue_at(
                                ValidationIssue::warning(
                                    "LEGACY_EDITOR_METADATA_MISSING",
                                    format!(
                                        "地图 {} 缺少完整编辑元数据，只允许查看和原版本保留式导出",
                                        map.map_id
                                    ),
                                )
                                .localized("validation.issue.legacy-editor-metadata-missing")
                                .message_param("mapId", map.map_id),
                                map_field.clone(),
                            ));
                        }
                        if imported.contract.supports_area_edit(map.map_id)
                            && !imported.contract.supports_topology_edit(map.map_id)
                        {
                            issues.push(issue_at(
                                ValidationIssue::warning(
                                    "TOPOLOGY_EDIT_METADATA_INCOMPLETE",
                                    format!(
                                        "地图 {} 的邻接或阻断边依赖兼容规范化，只允许查看和来源保留式导出",
                                        map.map_id
                                    ),
                                )
                                .localized("validation.issue.topology-metadata-incomplete")
                                .message_param("mapId", map.map_id),
                                format!("{map_field}.adjacency"),
                            ));
                        }
                        if let Err(blocker) = imported
                            .contract
                            .validate_raster_edit_support(&imported.working_copy_path, map)
                        {
                            let blocker_message = blocker.message;
                            issues.push(issue_at(
                                ValidationIssue::warning(
                                    "RASTER_EDIT_ASSET_PIPELINE_INCOMPLETE",
                                    if imported.contract.is_native() {
                                        format!(
                                            "地图 {} 的 native 栅格写回前置检查失败：{}",
                                            map.map_id, blocker_message
                                        )
                                    } else {
                                        format!(
                                            "地图 {} 的栅格写回前置检查失败：{}",
                                            map.map_id, blocker_message
                                        )
                                    },
                                )
                                .localized(if imported.contract.is_native() {
                                    "validation.issue.native-raster-pipeline-incomplete"
                                } else {
                                    "validation.issue.wc2-raster-pipeline-incomplete"
                                })
                                .message_param("mapId", map.map_id)
                                .message_param("reason", blocker_message),
                                format!("{map_field}.areaIds"),
                            ));
                        }
                        if let Err(blocker) = imported
                            .contract
                            .validate_presentation_edit_support(&imported.working_copy_path, map)
                        {
                            issues.push(issue_at(
                                ValidationIssue::warning(
                                    "MAP_PRESENTATION_EDIT_BLOCKED",
                                    format!(
                                        "地图 {} 的 presentation 写回前置检查失败：{}",
                                        map.map_id, blocker.message
                                    ),
                                )
                                .localized("validation.issue.map-presentation-edit-blocked")
                                .message_param("mapId", map.map_id)
                                .message_param("reason", blocker.message),
                                format!("{map_field}.presentation"),
                            ));
                        }
                        if map.grid_size == 4 {
                            issues.push(issue_at(
                                ValidationIssue::warning(
                                    "GRID4_DEPLOYMENT_BLOCKED",
                                    format!(
                                        "地图 {} 使用 4 网格，只允许编辑和导出，不能部署到当前 WC2",
                                        map.map_id
                                    ),
                                )
                                .localized("validation.issue.grid4-deployment-blocked")
                                .message_param("mapId", map.map_id),
                                format!("{map_field}.gridSize"),
                            ));
                        }
                        if !imported.contract.is_native() {
                            issues.push(issue_at(
                                ValidationIssue::warning(
                                    "WC2_REMAKE_DEPLOYMENT_BLOCKED",
                                    format!(
                                        "地图 {} 来自 .wc2map 编辑工程，不含已验证的 WC2 原生运行文件",
                                        map.map_id
                                    ),
                                )
                                .localized("validation.issue.wc2-remake-deployment-blocked")
                                .message_param("mapId", map.map_id),
                                map_field,
                            ));
                        }
                    }
                }
                Err(error) => issues.push(issue_at(
                    ValidationIssue::error(
                        "IMPORTED_WORKING_COPY_INVALID",
                        format!("导入工作副本 {import_id} 未通过复检：{}", error.message),
                    )
                    .localized("validation.issue.map-working-copy-invalid")
                    .message_param("importId", import_id)
                    .message_param("error", &error.message),
                    import_field,
                )),
            }
            completed = completed.saturating_add(1);
        }

        for (import_id, imported) in &self.imported_scenarios {
            operation_checkpoint(
                is_canceled,
                on_progress,
                "validating-scenarios",
                completed,
                total,
                "正在复检场景工作副本",
                "validation.progress.scenarios",
            )?;
            let import_field = format!("imports.{import_id}");
            match load_verified_scenario_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            ) {
                Ok(inspection)
                    if inspection.scenario == imported.scenario
                        && inspection.world_wrap_eligibility == imported.world_wrap_eligibility =>
                {
                    let scenario = inspection.scenario;
                    issues.push(issue_at(
                        ValidationIssue::info(
                            "SCENARIO_WORKING_COPY_VALID",
                            format!(
                                "场景 {} 已通过 XML、运行证据 SHA-256 与对象语义复检",
                                scenario.id
                            ),
                        )
                        .localized("validation.issue.scenario-working-copy-valid")
                        .message_param("scenarioId", &scenario.id),
                        import_field,
                    ));
                    if scenario.world_wrap && !inspection.world_wrap_eligibility.eligible {
                        issues.push(issue_at(
                            ValidationIssue::error(
                                "SCENARIO_WORLD_WRAP_INELIGIBLE",
                                world_wrap_blocked_message(&inspection.world_wrap_eligibility),
                            ),
                            format!("imports.{import_id}.scenario.worldWrap"),
                        ));
                    }
                    issues.extend(validate_scenario_army_runtime_references(
                        import_id,
                        &scenario,
                        army_catalog.as_ref(),
                        inspection.area_enable_state.as_ref(),
                    ));
                }
                Ok(_) => issues.push(issue_at(
                    ValidationIssue::error(
                        "IMPORTED_STATE_DIVERGED",
                        format!("场景工作副本 {import_id} 的磁盘状态与内存状态不一致"),
                    )
                    .localized("validation.issue.scenario-state-diverged")
                    .message_param("importId", import_id),
                    import_field,
                )),
                Err(error) => issues.push(issue_at(
                    ValidationIssue::error(
                        "IMPORTED_WORKING_COPY_INVALID",
                        format!("场景工作副本 {import_id} 未通过复检：{}", error.message),
                    )
                    .localized("validation.issue.scenario-working-copy-invalid")
                    .message_param("importId", import_id)
                    .message_param("error", &error.message),
                    import_field,
                )),
            }
            completed = completed.saturating_add(1);
        }

        for (import_id, imported) in &self.imported_event_documents {
            operation_checkpoint(
                is_canceled,
                on_progress,
                "validating-events",
                completed,
                total,
                "正在复检事件工作副本",
                "validation.progress.events",
            )?;
            let import_field = format!("imports.{import_id}");
            match load_verified_scenario_events_xml_inspection(
                &imported.working_copy_path,
                &imported.contract,
            ) {
                Ok(inspection)
                    if inspection.document == imported.document
                        && inspection.popup_layout == imported.popup_layout =>
                {
                    issues.push(issue_at(
                        ValidationIssue::info(
                            "SCENARIO_EVENTS_WORKING_COPY_VALID",
                            format!(
                                "事件工作副本 {import_id} 已通过 SHA-256、XML 安全边界与结构复检"
                            ),
                        )
                        .localized("validation.issue.events-working-copy-valid")
                        .message_param("importId", import_id),
                        import_field.clone(),
                    ));
                    issues.extend(
                        validate_scenario_event_bundle(
                            &inspection.document,
                            &imported.contract,
                            inspection.popup_layout.as_ref(),
                        )
                        .into_iter()
                        .map(|issue| issue_under(issue, &import_field)),
                    );
                }
                Ok(_) => issues.push(issue_at(
                    ValidationIssue::error(
                        "IMPORTED_STATE_DIVERGED",
                        format!("事件工作副本 {import_id} 的磁盘状态与内存状态不一致"),
                    )
                    .localized("validation.issue.events-state-diverged")
                    .message_param("importId", import_id),
                    import_field,
                )),
                Err(error) => issues.push(issue_at(
                    ValidationIssue::error(
                        "IMPORTED_WORKING_COPY_INVALID",
                        format!("事件工作副本 {import_id} 未通过复检：{}", error.message),
                    )
                    .localized("validation.issue.events-working-copy-invalid")
                    .message_param("importId", import_id)
                    .message_param("error", &error.message),
                    import_field,
                )),
            }
            completed = completed.saturating_add(1);
        }

        if let Some(event_path) = project_event_path {
            operation_checkpoint(
                is_canceled,
                on_progress,
                "validating-events",
                completed,
                total,
                "正在校验 WC2 工程内尚未导入的事件文件",
                "validation.progress.events",
            )?;
            let field = "project.app/src/main/assets/scenario_events.xml";
            match inspect_scenario_events_xml(&event_path) {
                Ok(inspection) => {
                    issues.push(issue_at(
                        ValidationIssue::info(
                            "PROJECT_SCENARIO_EVENTS_INSPECTED",
                            "WC2 工程内尚未导入的 scenario_events.xml 已完成只读结构检查",
                        ),
                        field.to_owned(),
                    ));
                    issues.extend(
                        validate_scenario_event_bundle(
                            &inspection.document,
                            &inspection.contract,
                            inspection.popup_layout.as_ref(),
                        )
                        .into_iter()
                        .map(|issue| issue_under(issue, field)),
                    );
                }
                Err(error) => issues.push(issue_at(
                    ValidationIssue::error(
                        "PROJECT_SCENARIO_EVENTS_INVALID",
                        format!("WC2 工程内的 scenario_events.xml 无法读取：{}", error.message),
                    ),
                    field.to_owned(),
                )),
            }
            completed = completed.saturating_add(1);
        }

        for (resource_id, resource) in self.managed_resources.iter() {
            operation_checkpoint(
                is_canceled,
                on_progress,
                "validating-resources",
                completed,
                total,
                "正在复检项目级受管资源",
                "validation.progress.resources",
            )?;
            let field = format!("imports.{resource_id}");
            match resource.validate() {
                Ok(issue) => issues.push(issue_at(issue, field)),
                Err(error) => issues.push(issue_at(
                    ValidationIssue::error(
                        "IMPORTED_WORKING_COPY_INVALID",
                        format!("项目级受管资源 {resource_id} 未通过复检：{}", error.message),
                    ),
                    field,
                )),
            }
            completed = completed.saturating_add(1);
        }

        if !issues
            .iter()
            .any(|issue| matches!(issue.level, domain::IssueLevel::Error))
        {
            issues.push(
                ValidationIssue::info("PROJECT_VALID", "当前工程及已注册工作副本未发现阻断错误")
                    .localized("validation.issue.project-valid"),
            );
        }
        operation_checkpoint(
            is_canceled,
            on_progress,
            "completed",
            total,
            total,
            "工程校验已完成",
            "validation.progress.finishing",
        )?;
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: issues,
            warnings: Vec::new(),
        })
    }

}

pub(super) fn validate_scenario_army_runtime_references(
    import_id: &str,
    scenario: &CanonicalScenario,
    army_catalog: Result<&CanonicalArmyDefinitionCatalog, &CommandError>,
    area_enable_state: Option<&domain::ScenarioAreaEnableState>,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for area in scenario.areas.values().filter(|area| !area.armies.is_empty()) {
        
        
        if area_enable_state.is_some_and(|state| {
            scenario.areas_enable.as_deref() == Some(state.file_name.as_str())
                && state.is_enabled(area.id) == Some(false)
        }) {
            continue;
        }
        let field_prefix = format!("imports.{import_id}.scenario.areas.{}", area.id);
        let Some(country) = scenario
            .countries
            .iter()
            .find(|country| country.id == area.country_id)
        else {
            issues.push(issue_at(
                ValidationIssue::error(
                    "SCENARIO_ARMY_COUNTRY_UNRESOLVED",
                    format!("地块 {} 含有驻军，但所属国家无法解析", area.id),
                ),
                format!("{field_prefix}.countryId"),
            ));
            continue;
        };
        let catalog = match army_catalog {
            Ok(catalog) => catalog,
            Err(error) => {
                issues.push(issue_at(
                    ValidationIssue::error(
                        "SCENARIO_ARMY_DEFINITIONS_UNAVAILABLE",
                        format!("无法复检场景驻军兵种：{}", error.message),
                    ),
                    format!("{field_prefix}.armies"),
                ));
                continue;
            }
        };
        let country_key = if country.name.is_empty() {
            "others"
        } else {
            country.name.as_str()
        };
        for (index, army) in area.armies.iter().enumerate() {
            if !army_definition_resolves_for_runtime(catalog, country_key, &army.unit_type) {
                issues.push(issue_at(
                    ValidationIssue::error(
                        "SCENARIO_ARMY_DEFINITION_UNRESOLVED",
                        format!(
                            "兵种 {} 无法在国家资源组 {} 或 others 中解析，游戏会跳过该驻军",
                            army.unit_type, country_key
                        ),
                    ),
                    format!("{field_prefix}.armies[{index}].unitType"),
                ));
            }
        }
    }
    issues
}

#[cfg(test)]
#[test]
fn disabled_legacy_armies_keep_xml_but_reenable_restores_reference_validation() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("battle_axis1.xml");
    let source = br#"<battle map="1" areasenable="battle_axis1.bin"><list name="country"><country id="player" name="de" ai="0" alliance="1" /></list><list name="area"><area id="0" country="missing"><army type="legacy_unit" level="1" /></area></list><list name="dialogue" /></battle>"#;
    fs::write(&path, source).unwrap();
    let mut geometry = vec![0; 48];
    geometry[..4].copy_from_slice(&1i32.to_le_bytes());
    fs::write(temporary.path().join("area1.bin"), geometry).unwrap();
    fs::write(temporary.path().join("battle_axis1.bin"), [1,0,0,0,0]).unwrap();
    let inspected = adapters::inspect_scenario_xml(&path).unwrap();
    assert!(inspected.area_enable_state.is_some());
    let unavailable = CommandError::new("TEST_NO_CATALOG", "test catalog", false);
    let issues = validate_scenario_army_runtime_references("legacy", &inspected.scenario,
        Err(&unavailable), inspected.area_enable_state.as_ref());
    assert!(issues.is_empty());
    assert_eq!(fs::read(&path).unwrap(), source);
    assert_eq!(inspected.scenario.areas[&0].armies.len(), 1);
    let mut enabled = inspected.area_enable_state.clone().unwrap();
    enabled.enabled_areas[0] = true;
    enabled.enabled_area_count = 1;
    let issues = validate_scenario_army_runtime_references("legacy", &inspected.scenario,
        Err(&unavailable), Some(&enabled));
    assert_eq!(issues[0].code, "SCENARIO_ARMY_COUNTRY_UNRESOLVED");
    assert!(!validate_scenario_army_runtime_references("legacy", &inspected.scenario,
        Err(&unavailable), None).is_empty());
    enabled.enabled_areas[0] = false;
    enabled.file_name = "another.bin".into();
    assert!(!validate_scenario_army_runtime_references("legacy", &inspected.scenario,
        Err(&unavailable), Some(&enabled)).is_empty());
}
