use std::collections::{BTreeMap, BTreeSet};

use adapters::{
    encode_project_area_map_state, native_area_binary_identity, native_area_binary_matches_geometry,
    read_scenario_map_area_evidence, NativeAreaBinaryIdentity,
};
use domain::{
    CanonicalArea, CanonicalAreaType, CanonicalScenarioTaxMode, CanonicalScenarioTaxOverride,
    CanonicalScenarioTaxRules, CommandEnvelope, CommandError, CommandResult,
    MapEconomyAreaTypeMutation, MapEconomyBatchOperation, MapEconomyNumberMutation,
    ScenarioTaxAreaTypeMutation, ScenarioTaxBatchOperation, ScenarioTaxBatchSelector,
    ScenarioTaxNumberMutation, ScenarioTaxOverrideFilter, ScenarioTaxTablePage,
    ScenarioTaxTableQuery, ScenarioTaxTableRow, MAX_NATIVE_AREA_COUNT,
};

use super::{
    change_set, dirty_chunks_for_areas, increment_revision, native_path_string,
    load_verified_scenario_xml_inspection, project_supports_area_movement_costs,
    validate_import_id, validate_scenario_id,
    ImportedPackage, ImportedScenario, MapSemanticEditTarget, SemanticEdit, SemanticEditTarget,
    SpatialMutation, WorkspaceService,
};

const MAX_PAGE_SIZE: u16 = 200;
const MAX_SEARCH_CHARACTERS: usize = 200;
const MAX_BATCH_AREA_IDS: usize = MAX_NATIVE_AREA_COUNT as usize;
const MAX_MULTIPLIER_PERCENT: u16 = 1_000;

#[derive(Clone, Copy)]
enum EconomyBatchTarget {
    Scenario,
    SharedMap,
}

impl EconomyBatchTarget {
    fn invalid_code(self) -> &'static str {
        match self {
            Self::Scenario => "INVALID_SCENARIO_TAX_BATCH",
            Self::SharedMap => "INVALID_MAP_ECONOMY_BATCH",
        }
    }

    fn empty_code(self) -> &'static str {
        match self {
            Self::Scenario => "SCENARIO_TAX_BATCH_EMPTY_SELECTION",
            Self::SharedMap => "MAP_ECONOMY_BATCH_EMPTY_SELECTION",
        }
    }

    fn unknown_area_code(self) -> &'static str {
        match self {
            Self::Scenario => "UNKNOWN_SCENARIO_AREA",
            Self::SharedMap => "UNKNOWN_MAP_AREA",
        }
    }
}

struct ScenarioTaxAssociation<'a> {
    scenario: &'a ImportedScenario,
    package: &'a ImportedPackage,
    map: &'a domain::CanonicalMap,
    identity: NativeAreaBinaryIdentity,
}

pub struct PreparedScenarioTaxTableQuery {
    operation_id: String,
    revision: u64,
    query: ScenarioTaxTableQuery,
    scenario: ImportedScenario,
    areas: Vec<CanonicalArea>,
    identity: NativeAreaBinaryIdentity,
}

impl PreparedScenarioTaxTableQuery {
    pub fn run(self) -> Result<CommandResult<ScenarioTaxTablePage>, CommandError> {
        let Self {
            operation_id,
            revision,
            query,
            scenario,
            areas,
            identity,
        } = self;
        verify_scenario_snapshot(&scenario)?;

        let search = normalized_search(query.search.as_deref());
        let rows = areas
            .iter()
            .filter(|area| matches_query(area, &scenario, &query, search.as_deref()))
            .collect::<Vec<_>>();
        let filtered_count = u32::try_from(rows.len())
            .map_err(|_| CommandError::internal("场景收入筛选结果数量超出 u32 范围"))?;
        let offset = usize::try_from(query.offset)
            .map_err(|_| invalid_query("offset", "分页偏移超出当前平台范围"))?;
        let page_rows = rows
            .into_iter()
            .skip(offset)
            .take(query.limit as usize)
            .map(|area| table_row(area, &scenario))
            .collect::<Vec<_>>();
        let consumed = query
            .offset
            .checked_add(page_rows.len() as u32)
            .ok_or_else(|| invalid_query("offset", "分页偏移计算溢出"))?;
        let next_offset = (consumed < filtered_count).then_some(consumed);
        let area_count = u32::try_from(areas.len())
            .map_err(|_| CommandError::internal("地图地块数量超出 u32 范围"))?;

        Ok(CommandResult {
            operation_id,
            revision,
            value: ScenarioTaxTablePage {
                scenario_import_id: query.scenario_import_id,
                scenario_id: query.scenario_id,
                map_import_id: query.map_import_id,
                map_id: query.map_id,
                map_area_sha256: identity.sha256,
                area_count,
                filtered_count,
                offset: query.offset,
                limit: query.limit,
                next_offset,
                rows: page_rows,
            },
            warnings: Vec::new(),
        })
    }
}

impl WorkspaceService {
    pub fn prepare_scenario_tax_table_query(
        &self,
        request: CommandEnvelope<ScenarioTaxTableQuery>,
    ) -> Result<PreparedScenarioTaxTableQuery, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let revision = self.project_summary()?.revision;
        let operation_id = request.operation_id;
        let query = request.payload;
        validate_query(&query)?;
        let association = self.scenario_tax_association(
            &query.scenario_import_id,
            &query.scenario_id,
            &query.map_import_id,
            query.map_id,
        )?;
        let areas = association
            .map
            .areas
            .values()
            .cloned()
            .collect::<Vec<_>>();
        Ok(PreparedScenarioTaxTableQuery {
            operation_id,
            revision,
            query,
            scenario: association.scenario.clone(),
            areas,
            identity: association.identity,
        })
    }

    pub fn query_scenario_tax_table(
        &self,
        request: CommandEnvelope<ScenarioTaxTableQuery>,
    ) -> Result<CommandResult<ScenarioTaxTablePage>, CommandError> {
        self.prepare_scenario_tax_table_query(request)?.run()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_scenario_tax_batch(
        &mut self,
        operation_id: String,
        current: domain::ProjectSummary,
        import_id: String,
        scenario_id: String,
        map_import_id: String,
        map_id: u32,
        selector: ScenarioTaxBatchSelector,
        operation: ScenarioTaxBatchOperation,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        let association = self.scenario_tax_association(
            &import_id,
            &scenario_id,
            &map_import_id,
            map_id,
        )?;
        verify_scenario_memory(&association)?;
        let selected =
            selected_area_ids(association.map, &selector, EconomyBatchTarget::Scenario)?;
        let mut target = association.scenario.scenario.tax_rules.clone();
        apply_batch_operation(association.map, &selected, &operation, &mut target)?;

        self.set_scenario_tax_rules(operation_id, current, import_id, scenario_id, target)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_map_economy_batch(
        &mut self,
        operation_id: String,
        current: domain::ProjectSummary,
        import_id: String,
        map_id: u32,
        scenario_import_id: String,
        scenario_id: String,
        selector: ScenarioTaxBatchSelector,
        operation: MapEconomyBatchOperation,
    ) -> Result<CommandResult<domain::ChangeSet>, CommandError> {
        if matches!(&operation, MapEconomyBatchOperation::SetMovementCost { movement_cost } if *movement_cost > 1) {
            let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
            if !project_supports_area_movement_costs(root, false)? {
                return Err(CommandError::new("AREA_MOVEMENT_COST_RUNTIME_REQUIRED",
                    format!("当前游戏工程 {} 尚不支持地块行动力消耗。请更新此工程的游戏逻辑，或更换最新游戏工程并选择迁移当前数据", native_path_string(root)), false));
            }
        }
        if matches!(&operation, MapEconomyBatchOperation::SetUnitCapacity { unit_capacity } if *unit_capacity < 4) {
            let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
            let cpp = root.join("app/src/main/cpp");
            let read_runtime = |file: &str| std::fs::read_to_string(cpp.join(file)).map_err(|error|
                CommandError::new("AREA_UNIT_CAPACITY_RUNTIME_REQUIRED",
                    format!("无法确认游戏工程 {} 的叠兵上限支持（{file}：{error}）。请更新此工程的游戏逻辑，或更换最新游戏工程并迁移当前数据", native_path_string(root)), false));
            let loader = read_runtime("code/MapExtension.cpp")?;
            let armies = read_runtime("code/basicElements/AreaArmy.cpp")?;
            let cmake = read_runtime("CMakeLists.txt")?;
            if !loader.contains("GetAreaUnitCapacity") || !loader.contains("\"unitCapacity\"")
                || !armies.contains("AreaHasUnitSpace(this)")
                || !cmake.lines().any(|line| line.trim() == "code/MapExtension.cpp")
                || !cmake.lines().any(|line| line.trim() == "code/basicElements/AreaArmy.cpp") {
                return Err(CommandError::new("AREA_UNIT_CAPACITY_RUNTIME_REQUIRED",
                    format!("当前游戏工程 {} 尚不支持地块叠兵上限。请更新此工程的游戏逻辑，或更换最新游戏工程并选择迁移当前数据", native_path_string(root)), false));
            }
        }
        if matches!(&operation, MapEconomyBatchOperation::SetCombatBonus { value: Some(_), .. }) {
            let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
            let cpp = root.join("app/src/main/cpp");
            for (file, required) in [
                ("code/MapExtension.cpp", "int GetAreaDefenseBonus(const CArea *area)"),
                ("code/MapExtension.cpp", "\"attackBonus\""),
                ("code/fights/FightAssist.cpp", "armyExtraAttack += GetAreaAttackBonus(area)"),
                ("code/fights/FightAssist.cpp", "armyDefence += GetAreaDefenseBonus(area)"),
                ("code/ai/AIStrategy.cpp", "GetAreaDefenseBonus(targetArea)"),
            ] {
                let source = std::fs::read_to_string(cpp.join(file)).map_err(|error| CommandError::new(
                    "AREA_COMBAT_RUNTIME_REQUIRED", format!("无法核对地块攻防支持：{file}：{error}"), false))?;
                if !source.contains(required) {
                    return Err(CommandError::new("AREA_COMBAT_RUNTIME_REQUIRED", "此工程的自定义战斗逻辑尚未支持地块攻防增益，请先升级游戏逻辑；原有地块配置已保留", false));
                }
            }
        }
        let (target_map, before, after, type_selection) = {
            let association = self.scenario_tax_association(
                &scenario_import_id,
                &scenario_id,
                &import_id,
                map_id,
            )?;
            verify_scenario_memory(&association)?;
            if !association.package.contract.supports_area_edit(map_id) {
                return Err(CommandError::new(
                    "LOSSY_EDIT_BLOCKED",
                    "目标地图缺少完整原生地块编辑能力，禁止写入共享经济数据",
                    false,
                )
                .field("mapId"));
            }
            let selected = selected_area_ids(
                association.map,
                &selector,
                EconomyBatchTarget::SharedMap,
            )?;
            let mut target_map = association.map.clone();
            let (mut before, mut after) = apply_map_batch_operation(
                association.map,
                &association.scenario.scenario.tax_rules,
                &selected,
                &operation,
                &mut target_map,
            )?;
            let type_ids = selected.iter().copied().filter(|id| match &operation {
                MapEconomyBatchOperation::Patch { area_type: MapEconomyAreaTypeMutation::Set { .. }, .. } => true,
                MapEconomyBatchOperation::CopyScenarioEffective =>
                    association.scenario.scenario.tax_rules.mode == CanonicalScenarioTaxMode::Independent
                    && association.scenario.scenario.tax_rules.overrides.get(id).is_some_and(|value| value.area_type.is_some()),
                _ => false,
            }).collect::<Vec<_>>();
            let type_selection = adapters::encode_project_area_type_selection(
                &association.package.working_copy_path, &association.package.contract, map_id, &type_ids)?;
            if let Some((_, changed_ids)) = &type_selection {
                for id in changed_ids {
                    before.entry(*id).or_insert_with(|| association.map.areas[id].clone());
                    after.entry(*id).or_insert_with(|| target_map.areas[id].clone());
                }
            }
            (target_map, before, after, type_selection)
        };

        if after.is_empty() {
            return Ok(CommandResult {
                operation_id,
                revision: current.revision,
                value: change_set(&current, Vec::new(), Vec::new()),
                warnings: Vec::new(),
            });
        }

        let next_revision = increment_revision(current.revision)?;
        let imported = self.imported_packages.get(&import_id).ok_or_else(|| {
            CommandError::new("UNKNOWN_IMPORT", "地图工作副本不存在或已失效", false)
                .field("importId")
        })?;
        let mut encoded = encode_project_area_map_state(&imported.working_copy_path, &imported.contract, &target_map)?;
        encoded.extend(type_selection.map(|(file, _)| file));
        let viewport_index = imported
            .viewport_indexes
            .get(&map_id)
            .ok_or_else(|| CommandError::internal("目标地图的视口空间索引意外丢失"))?;
        let affected_area_ids = after.keys().copied().collect::<Vec<_>>();
        let dirty_chunks = dirty_chunks_for_areas(viewport_index, &affected_area_ids)?;
        let version_update =
            viewport_index.prepare_chunk_version_update(&dirty_chunks, next_revision)?;
        let source_path = imported.working_copy_path.clone();
        let contract = imported.contract.clone();
        let (after_path, after_contract, maps) = self.materialize_edit_version(
            &operation_id,
            &import_id,
            imported,
            encoded,
            SpatialMutation::PreserveRaster,
            |maps| {
                if maps.get(&map_id) == Some(&target_map) {
                    Ok(())
                } else {
                    Err(CommandError::new(
                        "WORKING_COPY_VERIFICATION_FAILED",
                        "派生工作副本复检结果与共享地图经济批处理不一致",
                        false,
                    ))
                }
            },
        )?;

        let edit = SemanticEdit {
            edit_id: operation_id.clone(),
            import_id: import_id.clone(),
            target: SemanticEditTarget::Map {
                map_id,
                before_contract: Box::new(contract),
                after_contract: Box::new(after_contract.clone()),
                dirty_chunks: dirty_chunks.clone(),
                edit: MapSemanticEditTarget::AreaBatch { before, after },
            },
            before_working_copy_path: source_path,
            after_working_copy_path: after_path.clone(),
        };
        let imported = self.imported_packages.get_mut(&import_id).ok_or_else(|| {
            CommandError::internal("共享地图经济批处理提交时工作副本注册信息意外丢失")
        })?;
        imported.working_copy_path = after_path;
        imported.contract = after_contract;
        imported.maps = maps;
        imported
            .viewport_indexes
            .get_mut(&map_id)
            .expect("提交前已验证的视口空间索引必须仍存在")
            .commit_chunk_version_update(version_update);
        let edit = self.record_semantic_edit(edit);
        self.deploy_plans.clear();

        let next = self.next_summary(current, next_revision);
        self.summary = Some(next.clone());
        Ok(CommandResult {
            operation_id,
            revision: next.revision,
            value: change_set_with_updates(&next, edit.affected_entities(), dirty_chunks,
                ChangeSetUpdates { map_topology_updates: self.map_topology_update_for_edit(&edit, true)?, ..ChangeSetUpdates::default() }),
            warnings: Vec::new(),
        })
    }

    fn scenario_tax_association<'a>(
        &'a self,
        scenario_import_id: &str,
        scenario_id: &str,
        map_import_id: &str,
        map_id: u32,
    ) -> Result<ScenarioTaxAssociation<'a>, CommandError> {
        validate_import_id(scenario_import_id)?;
        validate_import_id(map_import_id)?;
        validate_scenario_id(scenario_id)?;
        let scenario = self
            .imported_scenarios
            .get(scenario_import_id)
            .ok_or_else(|| unknown_import("scenarioImportId", "场景工作副本不存在或已失效"))?;
        if scenario.scenario.id != scenario_id {
            return Err(CommandError::new(
                "UNKNOWN_SCENARIO",
                "场景 ID 与导入工作副本不一致",
                false,
            )
            .field("scenarioId"));
        }
        if scenario.scenario.map_id != map_id {
            return Err(CommandError::new(
                "SCENARIO_TAX_MAP_ID_MISMATCH",
                format!(
                    "场景绑定地图 {}，不能关联地图 {} 的共享收入",
                    scenario.scenario.map_id, map_id
                ),
                false,
            )
            .field("mapId"));
        }
        let package = self
            .imported_packages
            .get(map_import_id)
            .ok_or_else(|| unknown_import("mapImportId", "地图工作副本不存在或已失效"))?;
        if !package.contract.is_native() {
            return Err(CommandError::new(
                "SCENARIO_TAX_NATIVE_MAP_REQUIRED",
                "场景收入关联要求 native 地图包；.wc2map 不包含可与 WC2 运行文件核对的原生地块身份",
                false,
            )
            .field("mapImportId"));
        }
        let map = package.maps.get(&map_id).ok_or_else(|| {
            CommandError::new(
                "UNKNOWN_MAP",
                format!("地图工作副本不包含地图 {map_id}"),
                false,
            )
            .field("mapId")
        })?;
        let expected = scenario
            .contract
            .runtime_evidence
            .map_areas
            .as_ref()
            .ok_or_else(|| {
                CommandError::new(
                    "SCENARIO_TAX_MAP_EVIDENCE_UNAVAILABLE",
                    "场景工作副本缺少锁定的 area{mapId}.bin 运行证据",
                    false,
                )
                .field("scenarioImportId")
            })?;
        let identity = native_area_binary_identity(map)?;
        if identity.relative_path != expected.file_name
            || identity.byte_length != expected.byte_length
            || identity.sha256 != expected.sha256
        {
            
            let evidence =
                read_scenario_map_area_evidence(&scenario.working_copy_path, map_id)?;
            if &evidence.contract != expected
                || !native_area_binary_matches_geometry(map, &evidence.state_file.bytes)?
            {
                return Err(CommandError::new(
                    "SCENARIO_TAX_MAP_IDENTITY_MISMATCH",
                    "地图工作副本与场景锁定的地块空间身份不一致；仅允许海陆属性变化，禁止按相同地块数量猜测关联",
                    false,
                )
                .field("mapImportId"));
            }
        }
        Ok(ScenarioTaxAssociation {
            scenario,
            package,
            map,
            identity,
        })
    }
}

fn verify_scenario_memory(association: &ScenarioTaxAssociation<'_>) -> Result<(), CommandError> {
    verify_scenario_snapshot(association.scenario)
}

fn verify_scenario_snapshot(scenario: &ImportedScenario) -> Result<(), CommandError> {
    let inspection = load_verified_scenario_xml_inspection(
        &scenario.working_copy_path,
        &scenario.contract,
    )?;
    if inspection.scenario != scenario.scenario
        || inspection.world_wrap_eligibility != scenario.world_wrap_eligibility
        || inspection.area_enable_state != scenario.area_enable_state
    {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            "场景收入表查询所用内存状态与受控工作副本不一致",
            false,
        ));
    }
    Ok(())
}

fn validate_query(query: &ScenarioTaxTableQuery) -> Result<(), CommandError> {
    if query.limit == 0 || query.limit > MAX_PAGE_SIZE {
        return Err(invalid_query(
            "limit",
            format!("分页大小必须在 1 到 {MAX_PAGE_SIZE} 之间"),
        ));
    }
    if query
        .search
        .as_deref()
        .is_some_and(|value| value.chars().count() > MAX_SEARCH_CHARACTERS)
    {
        return Err(invalid_query(
            "search",
            format!("搜索文本不能超过 {MAX_SEARCH_CHARACTERS} 个字符"),
        ));
    }
    Ok(())
}

fn normalized_search(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase)
}

fn matches_query(
    area: &CanonicalArea,
    scenario: &ImportedScenario,
    query: &ScenarioTaxTableQuery,
    search: Option<&str>,
) -> bool {
    if query
        .shared_area_type
        .is_some_and(|area_type| area.area_type != area_type)
    {
        return false;
    }
    let overridden = scenario.scenario.tax_rules.overrides.contains_key(&area.id);
    if (matches!(
        query.override_filter,
        ScenarioTaxOverrideFilter::Overridden
    ) && !overridden)
        || (matches!(
            query.override_filter,
            ScenarioTaxOverrideFilter::Inherited
        ) && overridden)
    {
        return false;
    }
    search.is_none_or(|needle| {
        area.id.to_string().contains(needle) || area.name.to_lowercase().contains(needle)
    })
}

fn table_row(area: &CanonicalArea, scenario: &ImportedScenario) -> ScenarioTaxTableRow {
    let scenario_override = scenario.scenario.tax_rules.overrides.get(&area.id).cloned();
    let active_override = (scenario.scenario.tax_rules.mode == CanonicalScenarioTaxMode::Independent)
        .then_some(scenario_override.as_ref())
        .flatten();
    ScenarioTaxTableRow {
        area_id: area.id,
        name: area.name.clone(),
        shared_area_type: area.area_type,
        shared_tax: area.tax,
        shared_industry: area.industry,
        effective_area_type: active_override
            .and_then(|value| value.area_type)
            .unwrap_or(area.area_type),
        effective_tax: active_override
            .and_then(|value| value.tax)
            .unwrap_or(area.tax),
        effective_industry: active_override
            .and_then(|value| value.industry)
            .unwrap_or(area.industry),
        scenario_override,
    }
}

fn selected_area_ids(
    map: &domain::CanonicalMap,
    selector: &ScenarioTaxBatchSelector,
    target: EconomyBatchTarget,
) -> Result<BTreeSet<u32>, CommandError> {
    let selected = match selector {
        ScenarioTaxBatchSelector::All => map.areas.keys().copied().collect(),
        ScenarioTaxBatchSelector::AreaIds { area_ids } => {
            if area_ids.is_empty() || area_ids.len() > MAX_BATCH_AREA_IDS {
                return Err(CommandError::new(
                    target.invalid_code(),
                    format!("批处理地块 ID 数量必须在 1 到 {MAX_BATCH_AREA_IDS} 之间"),
                    false,
                )
                .field("selector.areaIds"));
            }
            let selected = area_ids.iter().copied().collect::<BTreeSet<_>>();
            if selected.len() != area_ids.len() {
                return Err(CommandError::new(
                    target.invalid_code(),
                    "批处理地块 ID 不能重复",
                    false,
                )
                .field("selector.areaIds"));
            }
            selected
        }
        ScenarioTaxBatchSelector::SharedAreaType { area_type } => map
            .areas
            .values()
            .filter(|area| area.area_type == *area_type)
            .map(|area| area.id)
            .collect(),
    };
    if selected.is_empty() {
        return Err(CommandError::new(
            target.empty_code(),
            "批处理选择器没有匹配任何地块",
            false,
        )
        .field("selector"));
    }
    if let Some(area_id) = selected.iter().find(|area_id| !map.areas.contains_key(area_id)) {
        return Err(CommandError::new(
            target.unknown_area_code(),
            format!("批处理地块 {area_id} 不在已验证地图范围内"),
            false,
        )
        .field("selector.areaIds"));
    }
    Ok(selected)
}

fn apply_batch_operation(
    map: &domain::CanonicalMap,
    selected: &BTreeSet<u32>,
    operation: &ScenarioTaxBatchOperation,
    target: &mut CanonicalScenarioTaxRules,
) -> Result<(), CommandError> {
    match operation {
        ScenarioTaxBatchOperation::ReplaceFromShared => {
            target.mode = CanonicalScenarioTaxMode::Independent;
            for area_id in selected {
                let area = &map.areas[area_id];
                let source_attributes = target
                    .overrides
                    .get(area_id)
                    .map(|value| value.source_attributes.clone())
                    .unwrap_or_default();
                target.overrides.insert(
                    *area_id,
                    CanonicalScenarioTaxOverride {
                        area_type: Some(area.area_type),
                        tax: Some(area.tax),
                        industry: Some(area.industry),
                        source_attributes,
                    },
                );
            }
        }
        ScenarioTaxBatchOperation::ClearOverrides => {
            for area_id in selected {
                target.overrides.remove(area_id);
            }
            if target.mode == CanonicalScenarioTaxMode::Shared && !target.overrides.is_empty() {
                return Err(CommandError::new(
                    "SCENARIO_TAX_DORMANT_PARTIAL_CLEAR_BLOCKED",
                    "共享模式下只能一次清除全部休眠覆盖；部分清除会生成不可提交的共享税收状态",
                    false,
                )
                .field("selector"));
            }
        }
        ScenarioTaxBatchOperation::Patch {
            area_type,
            tax,
            industry,
        } => {
            validate_patch(area_type, tax, industry)?;
            target.mode = CanonicalScenarioTaxMode::Independent;
            for area_id in selected {
                let area = &map.areas[area_id];
                let mut value = target.overrides.get(area_id).cloned().unwrap_or(
                    CanonicalScenarioTaxOverride {
                        area_type: None,
                        tax: None,
                        industry: None,
                        source_attributes: Default::default(),
                    },
                );
                apply_area_type_mutation(&mut value.area_type, *area_type);
                apply_number_mutation(&mut value.tax, area.tax, *tax, "tax")?;
                apply_number_mutation(
                    &mut value.industry,
                    area.industry,
                    *industry,
                    "industry",
                )?;
                if value.area_type.is_none()
                    && value.tax.is_none()
                    && value.industry.is_none()
                    && value.source_attributes.is_empty()
                {
                    target.overrides.remove(area_id);
                } else {
                    target.overrides.insert(*area_id, value);
                }
            }
        }
    }
    Ok(())
}

#[allow(clippy::type_complexity)]
fn apply_map_batch_operation(
    source_map: &domain::CanonicalMap,
    scenario_tax: &CanonicalScenarioTaxRules,
    selected: &BTreeSet<u32>,
    operation: &MapEconomyBatchOperation,
    target_map: &mut domain::CanonicalMap,
) -> Result<(BTreeMap<u32, CanonicalArea>, BTreeMap<u32, CanonicalArea>), CommandError> {
    if let MapEconomyBatchOperation::Patch {
        area_type,
        tax,
        industry,
    } = operation
    {
        validate_map_patch(area_type, tax, industry)?;
    }

    let mut before = BTreeMap::new();
    let mut after = BTreeMap::new();
    for area_id in selected {
        let source = source_map
            .areas
            .get(area_id)
            .ok_or_else(|| CommandError::internal("已验证选择器中的地图地块意外丢失"))?;
        let target = target_map
            .areas
            .get_mut(area_id)
            .ok_or_else(|| CommandError::internal("共享经济目标地图缺少已验证地块"))?;
        match operation {
            MapEconomyBatchOperation::SetCombatBonus { stat, value } => {
                if value.is_some_and(|value| !(-99..=99).contains(&value)) {
                    return Err(CommandError::new("INVALID_COMMAND", "地块攻防增益须为 -99 到 99 的整数", false).field("value"));
                }
                match stat {
                    domain::AreaCombatStat::Attack => target.attack_bonus = *value,
                    domain::AreaCombatStat::Defense => target.defense_bonus = *value,
                }
            }
            MapEconomyBatchOperation::SetVisualTerrain { terrain } => {
                target.visual_terrain = Some(*terrain);
            }
            MapEconomyBatchOperation::SetTerrain { terrain } => {
                if target.terrain != *terrain && target.visual_terrain.is_none() {
                    target.visual_terrain = Some(target.terrain);
                }
                target.terrain = *terrain;
            }
            MapEconomyBatchOperation::SetMovementCost { movement_cost } => {
                if !(1..=99).contains(movement_cost) {
                    return Err(CommandError::new("INVALID_COMMAND", "进入地块的行动力消耗须为 1 到 99 的整数", false).field("movementCost"));
                }
                target.movement_cost = *movement_cost;
            }
            MapEconomyBatchOperation::SetUnitCapacity { unit_capacity } => {
                if !(1..=4).contains(unit_capacity) {
                    return Err(CommandError::new("INVALID_COMMAND", "地块叠兵上限须为 1 到 4 的整数", false).field("unitCapacity"));
                }
                target.unit_capacity = *unit_capacity;
            }
            MapEconomyBatchOperation::CopyScenarioEffective => {
                if scenario_tax.mode == CanonicalScenarioTaxMode::Independent {
                    if let Some(value) = scenario_tax.overrides.get(area_id) {
                        target.area_type = value.area_type.unwrap_or(source.area_type);
                        target.tax = value.tax.unwrap_or(source.tax);
                        target.industry = value.industry.unwrap_or(source.industry);
                    }
                }
            }
            MapEconomyBatchOperation::Patch {
                area_type,
                tax,
                industry,
            } => {
                apply_map_area_type_mutation(&mut target.area_type, *area_type);
                apply_map_number_mutation(&mut target.tax, *tax, "tax")?;
                apply_map_number_mutation(&mut target.industry, *industry, "industry")?;
            }
        }
        if target != source {
            before.insert(*area_id, source.clone());
            after.insert(*area_id, target.clone());
        }
    }
    Ok((before, after))
}

fn validate_map_patch(
    area_type: &MapEconomyAreaTypeMutation,
    tax: &MapEconomyNumberMutation,
    industry: &MapEconomyNumberMutation,
) -> Result<(), CommandError> {
    if matches!(area_type, MapEconomyAreaTypeMutation::Keep)
        && matches!(tax, MapEconomyNumberMutation::Keep)
        && matches!(industry, MapEconomyNumberMutation::Keep)
    {
        return Err(CommandError::new(
            "INVALID_MAP_ECONOMY_BATCH",
            "共享地图经济补丁至少需要修改一个字段",
            false,
        )
        .field("operation"));
    }
    for (field, mutation) in [("tax", tax), ("industry", industry)] {
        match mutation {
            MapEconomyNumberMutation::Set { value }
                if !(-9_999..=9_999).contains(value) =>
            {
                return Err(CommandError::new(
                    "INVALID_MAP_ECONOMY_BATCH",
                    format!("{field} 固定值必须在 -9999 到 9999 之间"),
                    false,
                )
                .field(format!("operation.{field}.value")));
            }
            MapEconomyNumberMutation::Multiply { percent }
                if *percent > MAX_MULTIPLIER_PERCENT =>
            {
                return Err(CommandError::new(
                    "INVALID_MAP_ECONOMY_BATCH",
                    format!("{field} 倍率必须在 0% 到 {MAX_MULTIPLIER_PERCENT}% 之间"),
                    false,
                )
                .field(format!("operation.{field}.percent")));
            }
            _ => {}
        }
    }
    Ok(())
}

fn apply_map_area_type_mutation(
    value: &mut CanonicalAreaType,
    mutation: MapEconomyAreaTypeMutation,
) {
    match mutation {
        MapEconomyAreaTypeMutation::Keep => {}
        MapEconomyAreaTypeMutation::Set { value: target } => *value = target,
    }
}

fn apply_map_number_mutation(
    value: &mut i32,
    mutation: MapEconomyNumberMutation,
    field: &str,
) -> Result<(), CommandError> {
    match mutation {
        MapEconomyNumberMutation::Keep => {}
        MapEconomyNumberMutation::Set { value: target } => *value = target,
        MapEconomyNumberMutation::Multiply { percent } => {
            *value = scaled_income_value(
                *value,
                percent,
                field,
                "MAP_ECONOMY_BATCH_OVERFLOW",
                "MAP_ECONOMY_BATCH_RANGE_EXCEEDED",
            )?;
        }
    }
    Ok(())
}

fn validate_patch(
    area_type: &ScenarioTaxAreaTypeMutation,
    tax: &ScenarioTaxNumberMutation,
    industry: &ScenarioTaxNumberMutation,
) -> Result<(), CommandError> {
    if matches!(area_type, ScenarioTaxAreaTypeMutation::Keep)
        && matches!(tax, ScenarioTaxNumberMutation::Keep)
        && matches!(industry, ScenarioTaxNumberMutation::Keep)
    {
        return Err(CommandError::new(
            "INVALID_SCENARIO_TAX_BATCH",
            "批处理补丁至少需要修改一个字段",
            false,
        )
        .field("operation"));
    }
    for (field, mutation) in [("tax", tax), ("industry", industry)] {
        match mutation {
            ScenarioTaxNumberMutation::Set { value }
                if !(-9_999..=9_999).contains(value) =>
            {
                return Err(CommandError::new(
                    "INVALID_SCENARIO_TAX_BATCH",
                    format!("{field} 固定值必须在 -9999 到 9999 之间"),
                    false,
                )
                .field(format!("operation.{field}.value")));
            }
            ScenarioTaxNumberMutation::Multiply { percent }
                if *percent > MAX_MULTIPLIER_PERCENT =>
            {
                return Err(CommandError::new(
                    "INVALID_SCENARIO_TAX_BATCH",
                    format!("{field} 倍率必须在 0% 到 {MAX_MULTIPLIER_PERCENT}% 之间"),
                    false,
                )
                .field(format!("operation.{field}.percent")));
            }
            _ => {}
        }
    }
    Ok(())
}

fn apply_area_type_mutation(
    value: &mut Option<CanonicalAreaType>,
    mutation: ScenarioTaxAreaTypeMutation,
) {
    match mutation {
        ScenarioTaxAreaTypeMutation::Keep => {}
        ScenarioTaxAreaTypeMutation::Inherit => *value = None,
        ScenarioTaxAreaTypeMutation::Set { value: target } => *value = Some(target),
    }
}

fn apply_number_mutation(
    value: &mut Option<i32>,
    shared: i32,
    mutation: ScenarioTaxNumberMutation,
    field: &str,
) -> Result<(), CommandError> {
    match mutation {
        ScenarioTaxNumberMutation::Keep => {}
        ScenarioTaxNumberMutation::Inherit => *value = None,
        ScenarioTaxNumberMutation::Set { value: target } => *value = Some(target),
        ScenarioTaxNumberMutation::Multiply { percent } => {
            let base = (*value).unwrap_or(shared);
            *value = Some(scaled_income_value(
                base,
                percent,
                field,
                "SCENARIO_TAX_BATCH_OVERFLOW",
                "SCENARIO_TAX_BATCH_RANGE_EXCEEDED",
            )?);
        }
    }
    Ok(())
}

fn scaled_income_value(
    base: i32,
    percent: u16,
    field: &str,
    overflow_code: &'static str,
    range_code: &'static str,
) -> Result<i32, CommandError> {
    let product = i64::from(base)
        .checked_mul(i64::from(percent))
        .ok_or_else(|| {
            CommandError::new(
                overflow_code,
                format!("{field} 倍率计算溢出"),
                false,
            )
            .field(format!("operation.{field}"))
        })?;
    let scaled = if product >= 0 {
        product.saturating_add(50) / 100
    } else {
        product.saturating_sub(50) / 100
    };
    if !(-9_999..=9_999).contains(&scaled) {
        return Err(CommandError::new(
            range_code,
            format!("{field} 倍率结果 {scaled} 超出 -9999 到 9999"),
            false,
        )
        .field(format!("operation.{field}")));
    }
    Ok(scaled as i32)
}

fn invalid_query(field: &str, message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_SCENARIO_TAX_QUERY", message, false).field(field)
}

fn unknown_import(field: &str, message: &str) -> CommandError {
    CommandError::new("UNKNOWN_IMPORT", message, false).field(field)
}
use crate::{change_set_with_updates, ChangeSetUpdates};
