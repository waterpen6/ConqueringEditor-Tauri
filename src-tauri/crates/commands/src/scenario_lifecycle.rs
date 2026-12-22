use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::Path,
};

use adapters::{
    encode_string_table_removals, encode_string_table_updates,
    generate_battle_entry_atlas_addition_files, generate_battle_entry_atlas_removal_files,
    generate_battle_presentation_addition, generate_battle_presentation_removal,
    generate_battle_presentation_update, generate_conquest_button_visual_files,
    generate_conquest_list_addition, generate_conquest_list_removal, generate_scenario_template_v1,
    inspect_battle_entry_atlases, inspect_battle_presentation, inspect_campaign_card_atlases,
    inspect_conquest_list, inspect_scenario_runtime_identity, inspect_scenario_xml,
    inspect_string_tables, load_verified_scenario_events_xml_inspection,
    read_scenario_runtime_state_files, render_conquest_button_preview,
    scenario_owned_source_fingerprint, BattleEntryAtlasInspection, BattleEntryAtlasStateFile,
    CampaignCardAtlasInspection, CampaignCardAtlasStateFile, GeneratedBattleListMutation,
    GeneratedConquestList, ScenarioXmlInspection, BATTLE_ENTRY_ATLAS_FILES,
    BATTLE_PRESENTATION_FILE, CONQUEST_LIST_FILE, SCENARIO_EVENTS_FILE_NAME,
    STRING_TABLE_FILE_IDENTITIES,
};
use domain::{
    BattlePresentationIdentity, CampaignCardSeries, CanonicalBattlePresentation,
    CanonicalBattlePresentationMarkerList, CanonicalScenarioMode, CommandError, CommandResult,
    ProjectSummary, ScenarioResourceDescriptor, StringTableValuePatch, ValidationIssue,
    MAX_NATIVE_MAP_ID,
};
use storage::{
    encode_project_session_resource_tombstone_with_metadata, prepare_derived_working_copy_batch,
    prepare_working_copy, write_atomic, ProjectSessionResourceKind, WorkingCopyBatch,
    PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE,
};

use crate::{
    battle_entry_atlases::{
        verify_imported as verify_imported_battle_entry_atlases, ImportedBattleEntryAtlases,
        BATTLE_ENTRY_ATLASES_IMPORT_ID,
    },
    battle_entry_candidates::verify_imported_candidates,
    battle_presentation::{ImportedBattlePresentation, BATTLE_PRESENTATION_IMPORT_ID},
    campaign_card_atlases::{ImportedCampaignCardAtlases, CAMPAIGN_CARD_ATLASES_IMPORT_ID},
    campaign_card_composition::metadata_state_from_project,
    change_set_with_updates,
    conquest_list::{ImportedConquestList, CONQUEST_LIST_IMPORT_ID},
    history_conflict, increment_revision, project_session_resource,
    scenario_identity_blocked_message, scenario_resource_sort_key,
    string_tables::{ImportedStringTables, STRING_TABLES_IMPORT_ID},
    ChangeSetUpdates, EditDirection, ImportedEventDocument, ImportedScenario,
    ImportedScenarioTombstone, ProjectSessionResourceInput, RelatedBattleEntryAtlasLifecycleEdit,
    RelatedBattlePresentationLifecycleEdit, RelatedCampaignCardAtlasLifecycleEdit,
    RelatedConquestListLifecycleEdit, RelatedScenarioEventLifecycleEdit,
    RelatedStringTableLifecycleEdit, ScenarioBattlePresentationBaseline,
    ScenarioBattlePresentationIdentity, ScenarioImportBaseline, ScenarioImportSnapshot,
    ScenarioLifecycleIdentity, ScenarioLifecycleVersion, ScenarioStringTablesBaseline,
    ScenarioStringTablesIdentity, SemanticEdit, SemanticEditTarget, WorkspaceService,
};

const SCENARIO_FORMAT: &str = "scenario-xml";
const MAX_SCENARIO_TITLE_BYTES: usize = 512;

pub(crate) struct ScenarioCreationSpec {
    pub(crate) mode: CanonicalScenarioMode,
    pub(crate) map_id: u32,
    pub(crate) title: String,
    pub(crate) series: Option<String>,
    pub(crate) entry_asset_import_id: Option<String>,
    pub(crate) thumbnail_source_path: Option<std::path::PathBuf>,
}

#[derive(Debug)]
enum ListMutation {
    Conquest {
        before: ImportedConquestList,
        generated: GeneratedConquestList,
    },
    Battle {
        before: ImportedBattlePresentation,
        generated: GeneratedBattleListMutation,
    },
}

#[derive(Debug)]
struct StringMutation {
    before: ImportedStringTables,
    encoded: adapters::EncodedStringTableUpdates,
}

#[derive(Debug)]
struct EventRemoval {
    import_id: String,
    before: ImportedEventDocument,
    indexes: Vec<u32>,
}

#[derive(Debug)]
struct EventResetMutation {
    import_id: String,
    before: ImportedEventDocument,
    current_index: Option<u32>,
    baseline: Option<domain::CanonicalEventScenario>,
}

#[derive(Debug)]
struct CampaignCardLifecycleMutation {
    before: ImportedCampaignCardAtlases,
    generated: Vec<CampaignCardAtlasStateFile>,
    before_metadata: crate::campaign_card_composition::CampaignCardMetadataState,
    after_metadata: crate::campaign_card_composition::CampaignCardMetadataState,
}

#[derive(Debug)]
enum BattleEntryLifecycleMutation {
    Addition {
        candidate_import_id: String,
        identity: BattlePresentationIdentity,
        before: ImportedBattleEntryAtlases,
        generated: Vec<BattleEntryAtlasStateFile>,
    },
    Removal {
        identity: BattlePresentationIdentity,
        before: ImportedBattleEntryAtlases,
        generated: Vec<BattleEntryAtlasStateFile>,
    },
}

impl BattleEntryLifecycleMutation {
    fn identity(&self) -> &BattlePresentationIdentity {
        match self {
            Self::Addition { identity, .. } | Self::Removal { identity, .. } => identity,
        }
    }

    fn before(&self) -> &ImportedBattleEntryAtlases {
        match self {
            Self::Addition { before, .. } | Self::Removal { before, .. } => before,
        }
    }

    fn generated(&self) -> &[BattleEntryAtlasStateFile] {
        match self {
            Self::Addition { generated, .. } | Self::Removal { generated, .. } => generated,
        }
    }

    fn candidate_import_id(&self) -> Option<&str> {
        match self {
            Self::Addition {
                candidate_import_id,
                ..
            } => Some(candidate_import_id),
            Self::Removal { .. } => None,
        }
    }

    fn is_addition(&self) -> bool {
        matches!(self, Self::Addition { .. })
    }

    fn into_before(self) -> ImportedBattleEntryAtlases {
        match self {
            Self::Addition { before, .. } | Self::Removal { before, .. } => before,
        }
    }
}

struct ScenarioLifecycleBaseline {
    source_path: std::path::PathBuf,
    saved_working_copy_path: std::path::PathBuf,
    deployed_working_copy_path: std::path::PathBuf,
    source_baseline_sha256: Option<String>,
}

mod create;
mod conquest_allocation;
mod delete_reset;
mod switch_map;
mod prepare_related;
mod state;
mod transaction;
mod verify_commit;




fn verify_target_lifecycle_version(
    import_id: &str,
    identity: &ScenarioLifecycleIdentity,
    target: &ScenarioLifecycleVersion,
    baseline: &ScenarioLifecycleBaseline,
) -> Result<(), CommandError> {
    match target {
        ScenarioLifecycleVersion::Present(imported) => {
            if imported.source_path != baseline.source_path
                || ScenarioLifecycleIdentity::from_scenario(&imported.scenario)? != *identity
            {
                return Err(history_conflict("活动场景目标版本与生命周期资源身份不一致"));
            }
            verify_present_lifecycle_version(imported)
        }
        ScenarioLifecycleVersion::Absent(imported) => {
            if imported.source_path != baseline.source_path || imported.identity != *identity {
                return Err(history_conflict(
                    "场景 tombstone 目标版本与生命周期资源身份不一致",
                ));
            }
            verify_absent_lifecycle_version(import_id, imported)
        }
    }
}

fn imported_scenario_matches_history(
    actual: &ImportedScenario,
    expected: &ImportedScenario,
) -> bool {
    actual.source_path == expected.source_path
        && actual.working_copy_path == expected.working_copy_path
        && actual.contract == expected.contract
        && actual.scenario == expected.scenario
        && actual.world_wrap_eligibility == expected.world_wrap_eligibility
        && actual.area_enable_state == expected.area_enable_state
}

fn scenario_tombstone_matches_history(
    actual: &ImportedScenarioTombstone,
    expected: &ImportedScenarioTombstone,
) -> bool {
    actual.source_path == expected.source_path
        && actual.working_copy_path == expected.working_copy_path
        && actual.identity == expected.identity
}

fn verify_present_lifecycle_version(imported: &ImportedScenario) -> Result<(), CommandError> {
    let inspection = adapters::load_verified_scenario_xml_inspection(
        &imported.working_copy_path,
        &imported.contract,
    )
    .map_err(|_| history_conflict("场景生命周期历史版本无法通过工作副本复检"))?;
    if inspection.scenario != imported.scenario
        || inspection.world_wrap_eligibility != imported.world_wrap_eligibility
        || inspection.area_enable_state != imported.area_enable_state
    {
        return Err(history_conflict(
            "场景生命周期历史版本与记录的规范状态不一致",
        ));
    }
    Ok(())
}

pub(super) fn verify_absent_lifecycle_version(
    import_id: &str,
    imported: &ImportedScenarioTombstone,
) -> Result<(), CommandError> {
    verify_tombstone_directory(&imported.working_copy_path)
        .map_err(|_| history_conflict("场景生命周期 tombstone 目录无效"))?;
    let path = imported
        .working_copy_path
        .join(PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|_| history_conflict("场景生命周期 tombstone 无法读取"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(history_conflict(
            "场景生命周期 tombstone 必须是非链接普通文件",
        ));
    }
    let actual =
        fs::read(&path).map_err(|_| history_conflict("场景生命周期 tombstone 无法读取"))?;
    let expected = encode_project_session_resource_tombstone_with_metadata(
        import_id,
        ProjectSessionResourceKind::Scenario,
        SCENARIO_FORMAT,
        imported.identity.tombstone_metadata(),
    )
    .map_err(|_| history_conflict("场景生命周期 tombstone 身份无法编码"))?;
    if actual != expected {
        return Err(history_conflict(
            "场景生命周期 tombstone 内容与历史身份不一致",
        ));
    }
    Ok(())
}

fn related_conquest_current(
    related: &RelatedConquestListLifecycleEdit,
    direction: EditDirection,
) -> &ImportedConquestList {
    match direction {
        EditDirection::Undo => &related.after,
        EditDirection::Redo => &related.before,
    }
}

fn related_conquest_target(
    related: Option<&RelatedConquestListLifecycleEdit>,
    direction: EditDirection,
) -> Option<&ImportedConquestList> {
    related.map(|related| match direction {
        EditDirection::Undo => related.before.as_ref(),
        EditDirection::Redo => related.after.as_ref(),
    })
}

fn verify_related_conquest_restore(
    registry: &crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedConquestListLifecycleEdit>,
    direction: EditDirection,
) -> Result<(), CommandError> {
    let Some(related) = related else {
        return Ok(());
    };
    let expected = related_conquest_current(related, direction);
    let target = related_conquest_target(Some(related), direction)
        .expect("存在关联征服列表时必须存在目标版本");
    let actual = registry
        .get_typed::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
        .ok_or_else(|| history_conflict("历史记录关联的征服列表已失效"))?;
    if actual.source_assets_root != expected.source_assets_root
        || actual.working_copy_path != expected.working_copy_path
        || actual.project != expected.project
        || crate::conquest_list::verify_imported_conquest_list(actual)
            .map_err(|_| history_conflict("当前征服列表无法通过历史复检"))?
            != expected.project
        || target.source_assets_root != expected.source_assets_root
        || inspect_conquest_list(&target.working_copy_path)
            .map_err(|_| history_conflict("征服列表目标历史版本无法复检"))?
            != target.project
    {
        return Err(history_conflict("征服列表与场景生命周期历史记录不一致"));
    }
    Ok(())
}

fn commit_related_conquest_restore(
    registry: &mut crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedConquestListLifecycleEdit>,
    direction: EditDirection,
) {
    let Some(target) = related_conquest_target(related, direction) else {
        return;
    };
    let actual = registry
        .get_typed_mut::<ImportedConquestList>(CONQUEST_LIST_IMPORT_ID)
        .expect("生命周期恢复提交前已验证征服列表存在");
    actual.working_copy_path = target.working_copy_path.clone();
    actual.project = target.project.clone();
}

fn related_battle_current(
    related: &RelatedBattlePresentationLifecycleEdit,
    direction: EditDirection,
) -> &ImportedBattlePresentation {
    match direction {
        EditDirection::Undo => &related.after,
        EditDirection::Redo => &related.before,
    }
}

fn related_battle_target(
    related: Option<&RelatedBattlePresentationLifecycleEdit>,
    direction: EditDirection,
) -> Option<&ImportedBattlePresentation> {
    related.map(|related| match direction {
        EditDirection::Undo => related.before.as_ref(),
        EditDirection::Redo => related.after.as_ref(),
    })
}

fn verify_related_battle_restore(
    registry: &crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedBattlePresentationLifecycleEdit>,
    direction: EditDirection,
) -> Result<(), CommandError> {
    let Some(related) = related else {
        return Ok(());
    };
    let expected = related_battle_current(related, direction);
    let target = related_battle_target(Some(related), direction)
        .expect("存在关联战役列表时必须存在目标版本");
    let actual = registry
        .get_typed::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
        .ok_or_else(|| history_conflict("历史记录关联的战役列表已失效"))?;
    if actual.source_assets_root != expected.source_assets_root
        || actual.working_copy_path != expected.working_copy_path
        || actual.project != expected.project
        || crate::battle_presentation::verify_imported_battle_presentation(actual)
            .map_err(|_| history_conflict("当前战役列表无法通过历史复检"))?
            != expected.project
        || target.source_assets_root != expected.source_assets_root
        || inspect_battle_presentation(&target.working_copy_path)
            .map_err(|_| history_conflict("战役列表目标历史版本无法复检"))?
            != target.project
    {
        return Err(history_conflict("战役列表与场景生命周期历史记录不一致"));
    }
    Ok(())
}

fn commit_related_battle_restore(
    registry: &mut crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedBattlePresentationLifecycleEdit>,
    direction: EditDirection,
) {
    let Some(target) = related_battle_target(related, direction) else {
        return;
    };
    let actual = registry
        .get_typed_mut::<ImportedBattlePresentation>(BATTLE_PRESENTATION_IMPORT_ID)
        .expect("生命周期恢复提交前已验证战役列表存在");
    actual.working_copy_path = target.working_copy_path.clone();
    actual.project = target.project.clone();
}

fn related_battle_entry_atlas_current(
    related: &RelatedBattleEntryAtlasLifecycleEdit,
    direction: EditDirection,
) -> &ImportedBattleEntryAtlases {
    match direction {
        EditDirection::Undo => &related.after,
        EditDirection::Redo => &related.before,
    }
}

fn related_battle_entry_atlas_target(
    related: Option<&RelatedBattleEntryAtlasLifecycleEdit>,
    direction: EditDirection,
) -> Option<&ImportedBattleEntryAtlases> {
    related.map(|related| match direction {
        EditDirection::Undo => related.before.as_ref(),
        EditDirection::Redo => related.after.as_ref(),
    })
}

fn verify_related_battle_entry_atlas_restore(
    registry: &crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedBattleEntryAtlasLifecycleEdit>,
    direction: EditDirection,
) -> Result<(), CommandError> {
    let Some(related) = related else {
        return Ok(());
    };
    let expected = related_battle_entry_atlas_current(related, direction);
    let target = related_battle_entry_atlas_target(Some(related), direction)
        .expect("存在关联战役入口 Atlas 时必须存在目标版本");
    let actual = registry
        .get_typed::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
        .ok_or_else(|| history_conflict("历史记录关联的战役入口 Atlas 已失效"))?;
    if actual.source_assets_root != expected.source_assets_root
        || actual.working_copy_path != expected.working_copy_path
        || actual.inspection != expected.inspection
        || verify_imported_battle_entry_atlases(actual)
            .map_err(|_| history_conflict("当前战役入口 Atlas 无法通过历史复检"))?
            != expected.inspection
        || target.source_assets_root != expected.source_assets_root
        || inspect_battle_entry_atlases(&target.working_copy_path)
            .map_err(|_| history_conflict("战役入口 Atlas 目标历史版本无法复检"))?
            != target.inspection
    {
        return Err(history_conflict(
            "战役入口 Atlas 与场景生命周期历史记录不一致",
        ));
    }
    Ok(())
}

fn commit_related_battle_entry_atlas_restore(
    registry: &mut crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedBattleEntryAtlasLifecycleEdit>,
    direction: EditDirection,
) {
    let Some(target) = related_battle_entry_atlas_target(related, direction) else {
        return;
    };
    let actual = registry
        .get_typed_mut::<ImportedBattleEntryAtlases>(BATTLE_ENTRY_ATLASES_IMPORT_ID)
        .expect("生命周期恢复提交前已验证战役入口 Atlas 存在");
    actual.working_copy_path = target.working_copy_path.clone();
    actual.inspection = target.inspection.clone();
}

fn related_campaign_card_atlas_current(
    related: &RelatedCampaignCardAtlasLifecycleEdit,
    direction: EditDirection,
) -> &ImportedCampaignCardAtlases {
    match direction {
        EditDirection::Undo => &related.after,
        EditDirection::Redo => &related.before,
    }
}

fn related_campaign_card_atlas_target(
    related: Option<&RelatedCampaignCardAtlasLifecycleEdit>,
    direction: EditDirection,
) -> Option<&ImportedCampaignCardAtlases> {
    related.map(|related| match direction {
        EditDirection::Undo => related.before.as_ref(),
        EditDirection::Redo => related.after.as_ref(),
    })
}

fn verify_related_campaign_card_atlas_restore(
    registry: &crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedCampaignCardAtlasLifecycleEdit>,
    direction: EditDirection,
) -> Result<(), CommandError> {
    let Some(related) = related else {
        return Ok(());
    };
    let expected = related_campaign_card_atlas_current(related, direction);
    let target = related_campaign_card_atlas_target(Some(related), direction)
        .expect("存在关联征服入口 Atlas 时必须存在目标版本");
    let actual = registry
        .get_typed::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
        .ok_or_else(|| history_conflict("历史记录关联的征服入口 Atlas 已失效"))?;
    if actual.source_assets_root != expected.source_assets_root
        || actual.working_copy_path != expected.working_copy_path
        || actual.inspection != expected.inspection
        || crate::verify_imported_campaign_card_atlases(actual)
            .map_err(|_| history_conflict("当前征服入口 Atlas 无法通过历史复检"))?
            != expected.inspection
        || target.source_assets_root != expected.source_assets_root
        || inspect_campaign_card_atlases(&target.working_copy_path)
            .map_err(|_| history_conflict("征服入口 Atlas 目标历史版本无法复检"))?
            != target.inspection
    {
        return Err(history_conflict(
            "征服入口 Atlas 与场景生命周期历史记录不一致",
        ));
    }
    Ok(())
}

fn commit_related_campaign_card_atlas_restore(
    registry: &mut crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedCampaignCardAtlasLifecycleEdit>,
    direction: EditDirection,
) {
    let Some(target) = related_campaign_card_atlas_target(related, direction) else {
        return;
    };
    let actual = registry
        .get_typed_mut::<ImportedCampaignCardAtlases>(CAMPAIGN_CARD_ATLASES_IMPORT_ID)
        .expect("生命周期恢复提交前已验证征服入口 Atlas 存在");
    actual.working_copy_path = target.working_copy_path.clone();
    actual.inspection = target.inspection.clone();
}

fn related_string_current(
    related: &RelatedStringTableLifecycleEdit,
    direction: EditDirection,
) -> &ImportedStringTables {
    match direction {
        EditDirection::Undo => &related.after,
        EditDirection::Redo => &related.before,
    }
}

fn related_string_target(
    related: Option<&RelatedStringTableLifecycleEdit>,
    direction: EditDirection,
) -> Option<&ImportedStringTables> {
    related.map(|related| match direction {
        EditDirection::Undo => related.before.as_ref(),
        EditDirection::Redo => related.after.as_ref(),
    })
}

fn verify_related_string_restore(
    registry: &crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedStringTableLifecycleEdit>,
    direction: EditDirection,
) -> Result<(), CommandError> {
    let Some(related) = related else {
        return Ok(());
    };
    let expected = related_string_current(related, direction);
    let target = related_string_target(Some(related), direction)
        .expect("存在关联字符串表时必须存在目标版本");
    let actual = registry
        .get_typed::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
        .ok_or_else(|| history_conflict("历史记录关联的字符串表已失效"))?;
    if actual.source_assets_root != expected.source_assets_root
        || actual.working_copy_path != expected.working_copy_path
        || actual.inspection != expected.inspection
        || crate::string_tables::verify_imported_string_tables(actual)
            .map_err(|_| history_conflict("当前字符串表无法通过历史复检"))?
            != expected.inspection
        || target.source_assets_root != expected.source_assets_root
        || inspect_string_tables(&target.working_copy_path)
            .map_err(|_| history_conflict("字符串表目标历史版本无法复检"))?
            != target.inspection
    {
        return Err(history_conflict("字符串表与场景生命周期历史记录不一致"));
    }
    Ok(())
}

fn commit_related_string_restore(
    registry: &mut crate::managed_resources::ManagedResourceRegistry,
    related: Option<&RelatedStringTableLifecycleEdit>,
    direction: EditDirection,
) {
    let Some(target) = related_string_target(related, direction) else {
        return;
    };
    let actual = registry
        .get_typed_mut::<ImportedStringTables>(STRING_TABLES_IMPORT_ID)
        .expect("生命周期恢复提交前已验证字符串表存在");
    actual.working_copy_path = target.working_copy_path.clone();
    actual.inspection = target.inspection.clone();
}

fn related_event_current(
    related: &RelatedScenarioEventLifecycleEdit,
    direction: EditDirection,
) -> &ImportedEventDocument {
    match direction {
        EditDirection::Undo => &related.after,
        EditDirection::Redo => &related.before,
    }
}

fn related_event_target(
    related: Option<&RelatedScenarioEventLifecycleEdit>,
    direction: EditDirection,
) -> Option<&ImportedEventDocument> {
    related.map(|related| match direction {
        EditDirection::Undo => related.before.as_ref(),
        EditDirection::Redo => related.after.as_ref(),
    })
}

fn verify_related_event_restore(
    imported_events: &BTreeMap<String, ImportedEventDocument>,
    related: Option<&RelatedScenarioEventLifecycleEdit>,
    direction: EditDirection,
) -> Result<(), CommandError> {
    let Some(related) = related else {
        return Ok(());
    };
    let expected = related_event_current(related, direction);
    let target =
        related_event_target(Some(related), direction).expect("存在关联事件文档时必须存在目标版本");
    let actual = imported_events
        .get(&related.import_id)
        .ok_or_else(|| history_conflict("历史记录关联的事件文档已失效"))?;
    if !imported_event_matches_history(actual, expected)
        || load_verified_scenario_events_xml_inspection(&actual.working_copy_path, &actual.contract)
            .map_err(|_| history_conflict("当前事件文档无法通过历史复检"))?
            .document
            != expected.document
        || target.source_path != expected.source_path
    {
        return Err(history_conflict("事件文档与场景生命周期历史记录不一致"));
    }
    let inspection =
        load_verified_scenario_events_xml_inspection(&target.working_copy_path, &target.contract)
            .map_err(|_| history_conflict("事件文档目标历史版本无法复检"))?;
    if inspection.document != target.document || inspection.popup_layout != target.popup_layout {
        return Err(history_conflict("事件文档目标版本与生命周期历史记录不一致"));
    }
    Ok(())
}

fn imported_event_matches_history(
    actual: &ImportedEventDocument,
    expected: &ImportedEventDocument,
) -> bool {
    actual.source_path == expected.source_path
        && actual.working_copy_path == expected.working_copy_path
        && actual.contract == expected.contract
        && actual.document == expected.document
        && actual.popup_layout == expected.popup_layout
}

fn commit_related_event_restore(
    imported_events: &mut BTreeMap<String, ImportedEventDocument>,
    related: Option<&RelatedScenarioEventLifecycleEdit>,
    direction: EditDirection,
) {
    let Some(related) = related else {
        return;
    };
    let target =
        related_event_target(Some(related), direction).expect("存在关联事件文档时必须存在目标版本");
    let actual = imported_events
        .get_mut(&related.import_id)
        .expect("生命周期恢复提交前已验证事件文档存在");
    actual.working_copy_path = target.working_copy_path.clone();
    actual.contract = target.contract.clone();
    actual.document = target.document.clone();
    actual.popup_layout = target.popup_layout.clone();
}

pub(super) fn scenario_resource_descriptor(
    identity: &ScenarioLifecycleIdentity,
    working_copy_path: &Path,
) -> ScenarioResourceDescriptor {
    let relative_path = format!("app/src/main/assets/{}", identity.file_name);
    ScenarioResourceDescriptor {
        resource_id: relative_path.clone(),
        relative_path,
        artifact_path: working_copy_path
            .join(&identity.file_name)
            .to_string_lossy()
            .into_owned(),
        file_name: identity.file_name.clone(),
        mode: identity.mode,
        countries: Vec::new(),
        catalog_preview: None,
    }
}

fn lifecycle_change_set(
    summary: &ProjectSummary,
    edit: &SemanticEdit,
    use_after: bool,
    identity_report: domain::ScenarioRuntimeIdentityReport,
) -> domain::ChangeSet {
    change_set_with_updates(
        summary,
        edit.affected_entities(),
        Vec::new(),
        ChangeSetUpdates {
            scenario_lifecycle_updates: edit.scenario_lifecycle_update(use_after),
            gameplay_rules_updates: edit.gameplay_rules_update(use_after),
            scenario_runtime_identity_updates: vec![domain::ScenarioRuntimeIdentityUpdate {
                report: identity_report,
            }],
            event_document_updates: edit.event_document_update(use_after),
            battle_entry_atlas_updates: edit.battle_entry_atlas_update(use_after),
            campaign_card_atlas_updates: edit.campaign_card_atlas_update(use_after),
            battle_presentation_updates: edit.battle_presentation_update(use_after),
            conquest_list_updates: edit.conquest_list_update(use_after),
            string_table_updates: edit.string_table_update(use_after),
            ..ChangeSetUpdates::default()
        },
    )
}

fn materialize_battle_entry_mutation(
    transaction: &storage::WorkingCopyBatchTransaction,
    mutation: &BattleEntryLifecycleMutation,
) -> Result<BattleEntryAtlasInspection, CommandError> {
    let staging = transaction.staging_member("battle-entry-atlases")?;
    let mut paths = BTreeSet::new();
    for state in mutation.generated() {
        if !paths.insert(state.relative_path.to_ascii_lowercase()) {
            return Err(working_copy_error(
                "战役入口 Atlas 生成结果包含重复或大小写冲突路径",
            ));
        }
        write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
    }
    if paths
        != mutation
            .before()
            .inspection
            .files
            .keys()
            .map(|path| path.to_ascii_lowercase())
            .collect::<BTreeSet<_>>()
    {
        return Err(working_copy_error(
            "战役入口 Atlas 生命周期事务没有覆盖冻结库存中的严格 14 文件集合",
        ));
    }
    let after = inspect_battle_entry_atlases(&staging)?;
    if mutation.is_addition() {
        verify_battle_entry_addition_projection(
            &mutation.before().inspection,
            &after,
            mutation.identity(),
        )?;
    } else {
        verify_battle_entry_removal_projection(
            &mutation.before().inspection,
            &after,
            mutation.identity(),
        )?;
    }
    Ok(after)
}

fn verify_battle_entry_addition_projection(
    before: &BattleEntryAtlasInspection,
    after: &BattleEntryAtlasInspection,
    identity: &BattlePresentationIdentity,
) -> Result<(), CommandError> {
    verify_battle_entry_container_projection(before, after)?;
    if before
        .files
        .iter()
        .any(|(path, contract)| after.files.get(path) == Some(contract))
        || before.project.atlases.iter().any(|source| {
            !after.project.atlases.iter().any(|target| {
                same_battle_entry_atlas_layout(source, target)
                    && source.xml_sha256 != target.xml_sha256
                    && source.texture_sha256 != target.texture_sha256
            })
        })
        || after.project.sprites.len() != before.project.sprites.len() + 7
        || before.project.sprites.iter().any(|sprite| {
            !after
                .project
                .sprites
                .iter()
                .any(|candidate| candidate == sprite)
        })
        || before
            .project
            .sprites
            .iter()
            .any(|sprite| sprite.identity == *identity)
        || after
            .project
            .sprites
            .iter()
            .filter(|sprite| sprite.identity == *identity)
            .count()
            != 7
    {
        return Err(working_copy_error(
            "战役入口 Atlas 新增没有形成七精灵增量或改变了非目标领域投影",
        ));
    }
    Ok(())
}

fn verify_battle_entry_removal_projection(
    before: &BattleEntryAtlasInspection,
    after: &BattleEntryAtlasInspection,
    identity: &BattlePresentationIdentity,
) -> Result<(), CommandError> {
    verify_battle_entry_container_projection(before, after)?;
    if before.project.atlases.iter().any(|source| {
        !after.project.atlases.iter().any(|target| {
            same_battle_entry_atlas_layout(source, target) && source.xml_sha256 != target.xml_sha256
        })
    }) || before.project.sprites.len() != after.project.sprites.len() + 7
        || after.project.sprites.iter().any(|sprite| {
            !before
                .project
                .sprites
                .iter()
                .any(|candidate| candidate == sprite)
        })
        || before
            .project
            .sprites
            .iter()
            .filter(|sprite| sprite.identity == *identity)
            .count()
            != 7
        || after
            .project
            .sprites
            .iter()
            .any(|sprite| sprite.identity == *identity)
    {
        return Err(working_copy_error(
            "战役入口 Atlas 删除没有形成七精灵减量或改变了非目标领域投影",
        ));
    }
    Ok(())
}

fn verify_battle_entry_container_projection(
    before: &BattleEntryAtlasInspection,
    after: &BattleEntryAtlasInspection,
) -> Result<(), CommandError> {
    if !before.project.complete
        || !after.project.complete
        || before.project.initialized != after.project.initialized
        || before.project.source_extensions_present != after.project.source_extensions_present
        || before.project.missing_paths != after.project.missing_paths
        || before
            .files
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != after
                .files
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
        || before.project.atlases.len() != after.project.atlases.len()
        || before.project.atlases.iter().any(|source| {
            !after
                .project
                .atlases
                .iter()
                .any(|target| same_battle_entry_atlas_layout(source, target))
        })
    {
        return Err(working_copy_error(
            "战役入口 Atlas 生命周期改写改变了库存、格式、尺寸或扩展边界",
        ));
    }
    Ok(())
}

fn same_battle_entry_atlas_layout(
    source: &domain::CanonicalBattleEntryAtlas,
    target: &domain::CanonicalBattleEntryAtlas,
) -> bool {
    source.kind == target.kind
        && source.locale == target.locale
        && source.xml_path == target.xml_path
        && source.texture_path == target.texture_path
        && source.texture_format == target.texture_format
        && source.texture_width == target.texture_width
        && source.texture_height == target.texture_height
        && source.source_extensions_present == target.source_extensions_present
}

fn materialize_list_mutation(
    transaction: &storage::WorkingCopyBatchTransaction,
    mutation: &ListMutation,
) -> Result<(), CommandError> {
    match mutation {
        ListMutation::Conquest { generated, .. } => {
            let staging = transaction.staging_member("conquest-list")?;
            write_atomic(&staging.join(CONQUEST_LIST_FILE), &generated.bytes)?;
            if inspect_conquest_list(&staging)? != generated.project {
                return Err(working_copy_error(
                    "征服删除事务中的 conquestlist.xml 与确定性改写结果不一致",
                ));
            }
        }
        ListMutation::Battle { generated, .. } => {
            let staging = transaction.staging_member("battle-presentation")?;
            write_atomic(&staging.join(BATTLE_PRESENTATION_FILE), &generated.bytes)?;
            if inspect_battle_presentation(&staging)? != generated.project {
                return Err(working_copy_error(
                    "战役删除事务中的 battlelist.xml 与确定性改写结果不一致",
                ));
            }
        }
    }
    Ok(())
}

fn materialize_event_removal(
    transaction: &storage::WorkingCopyBatchTransaction,
    removal: &EventRemoval,
    scenario_file_name: &str,
) -> Result<adapters::ScenarioEventsXmlInspection, CommandError> {
    let staging = transaction.staging_member("events")?;
    let mut contract = removal.before.contract.clone();
    let mut indexes = removal.indexes.clone();
    indexes.sort_unstable_by(|left, right| right.cmp(left));
    for index in indexes {
        let state = adapters::encode_event_scenario_state(&staging, &contract, Some(index), None)?;
        write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
        contract = adapters::refresh_scenario_events_xml_contract(&staging, &contract)?;
    }
    let inspection = load_verified_scenario_events_xml_inspection(&staging, &contract)?;
    verify_event_removal(
        &removal.before.document,
        &inspection.document,
        scenario_file_name,
    )?;
    if inspection.popup_layout != removal.before.popup_layout
        || inspection.contract.assets != removal.before.contract.assets
    {
        return Err(working_copy_error(
            "场景删除事务意外改变了事件媒体或 Popup Layout",
        ));
    }
    Ok(inspection)
}

fn materialize_scenario_snapshot(
    staging: &Path,
    snapshot: &ScenarioImportBaseline,
) -> Result<(), CommandError> {
    adapters::load_verified_scenario_xml_inspection(
        &snapshot.working_copy_path,
        &snapshot.contract,
    )?;
    let xml = fs::read(
        snapshot
            .working_copy_path
            .join(&snapshot.contract.file_name),
    )
    .map_err(|error| working_copy_error(format!("无法读取场景导入快照 XML：{error}")))?;
    write_atomic(&staging.join(&snapshot.contract.file_name), &xml)?;
    for state in read_scenario_runtime_state_files(
        &snapshot.working_copy_path,
        &snapshot.contract.runtime_evidence,
    )? {
        write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
    }
    Ok(())
}

fn materialize_campaign_card_mutation(
    transaction: &storage::WorkingCopyBatchTransaction,
    mutation: &CampaignCardLifecycleMutation,
) -> Result<CampaignCardAtlasInspection, CommandError> {
    let staging = transaction.staging_member("campaign-card-atlases")?;
    for state in &mutation.generated {
        write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
    }
    let after = inspect_campaign_card_atlases(&staging)?;
    let before = &mutation.before.inspection.project;
    if after == mutation.before.inspection
        || before.initialized != after.project.initialized
        || before.complete != after.project.complete
        || before.complete_image_editable != after.project.complete_image_editable
        || before.managed_text_editing_supported != after.project.managed_text_editing_supported
        || before.metadata_synchronized != after.project.metadata_synchronized
        || before.source_extensions_present != after.project.source_extensions_present
        || before.metadata_documents != after.project.metadata_documents
        || before.cards != after.project.cards
        || before.missing_paths != after.project.missing_paths
        || mutation.before.inspection.files.keys().collect::<Vec<_>>()
            != after.files.keys().collect::<Vec<_>>()
    {
        return Err(working_copy_error(
            "征服入口图修改改变了非目标战役卡结构、文件库存或扩展边界",
        ));
    }
    Ok(after)
}

fn materialize_event_reset(
    transaction: &storage::WorkingCopyBatchTransaction,
    mutation: &EventResetMutation,
    scenario_file_name: &str,
) -> Result<adapters::ScenarioEventsXmlInspection, CommandError> {
    let staging = transaction.staging_member("events")?;
    let mut replacement = mutation.baseline.clone();
    if let Some(replacement) = replacement.as_mut() {
        replacement.source_index = mutation
            .current_index
            .unwrap_or(mutation.before.document.scenarios.len() as u32);
    }
    let state = adapters::encode_event_scenario_state(
        &staging,
        &mutation.before.contract,
        mutation.current_index,
        replacement.as_ref(),
    )?;
    write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
    let contract =
        adapters::refresh_scenario_events_xml_contract(&staging, &mutation.before.contract)?;
    let inspection = load_verified_scenario_events_xml_inspection(&staging, &contract)?;
    let mut expected = mutation.before.document.clone();
    match (mutation.current_index, replacement) {
        (Some(index), Some(replacement)) => {
            let target = expected
                .scenarios
                .get_mut(index as usize)
                .ok_or_else(|| working_copy_error("事件绑定恢复索引越界"))?;
            *target = replacement;
        }
        (Some(index), None) => {
            if index as usize >= expected.scenarios.len() {
                return Err(working_copy_error("事件绑定删除索引越界"));
            }
            expected.scenarios.remove(index as usize);
        }
        (None, Some(replacement)) => expected.scenarios.push(replacement),
        (None, None) => return Err(working_copy_error("事件绑定恢复没有当前目标或导入快照状态")),
    }
    for (index, scenario) in expected.scenarios.iter_mut().enumerate() {
        scenario.source_index = index as u32;
    }
    if inspection.document != expected
        || inspection.popup_layout != mutation.before.popup_layout
        || inspection.contract.assets != mutation.before.contract.assets
        || event_reference_indexes(&inspection.document, scenario_file_name).len() > 1
    {
        return Err(working_copy_error(
            "事件绑定恢复意外改变了非目标语义、媒体库存或 Popup Layout",
        ));
    }
    Ok(inspection)
}

fn conquest_title_values(
    project: &domain::CanonicalStringTableProject,
    key: &str,
) -> Result<Vec<Option<String>>, CommandError> {
    STRING_TABLE_FILE_IDENTITIES
        .into_iter()
        .map(|identity| {
            let document = project
                .documents
                .iter()
                .find(|document| {
                    document.locale == identity.locale && document.device == identity.device
                })
                .ok_or_else(|| {
                    lifecycle_error(format!("字符串表库存缺少 {}", identity.file_name))
                })?;
            Ok(document
                .entries
                .iter()
                .find(|entry| entry.key == key)
                .map(|entry| entry.value.clone()))
        })
        .collect()
}

fn event_scenario_state_equal(
    left: Option<&domain::CanonicalEventScenario>,
    right: Option<&domain::CanonicalEventScenario>,
) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            let mut left = left.clone();
            let mut right = right.clone();
            left.source_index = 0;
            right.source_index = 0;
            left == right
        }
        _ => false,
    }
}

fn write_string_changes(
    staging: &Path,
    encoded: &adapters::EncodedStringTableUpdates,
) -> Result<(), CommandError> {
    for state in &encoded.changed_files {
        write_atomic(&staging.join(&state.relative_path), &state.bytes)?;
    }
    if inspect_string_tables(staging)? != encoded.inspection {
        return Err(working_copy_error(
            "场景生命周期事务中的字符串表与确定性改写结果不一致",
        ));
    }
    Ok(())
}

fn replace_scenario_with_tombstone(
    staging: &Path,
    import_id: &str,
    identity: &ScenarioLifecycleIdentity,
    imported: &ImportedScenario,
) -> Result<(), CommandError> {
    let mut expected = BTreeSet::from([imported.contract.file_name.clone()]);
    expected.extend(
        read_scenario_runtime_state_files(staging, &imported.contract.runtime_evidence)?
            .into_iter()
            .map(|state| state.relative_path),
    );
    let entries = fs::read_dir(staging)
        .map_err(|error| working_copy_error(format!("无法枚举场景工作副本：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| working_copy_error(format!("无法读取场景工作副本项：{error}")))?;
    let actual = entries
        .iter()
        .map(|entry| {
            let metadata = fs::symlink_metadata(entry.path())
                .map_err(|error| working_copy_error(format!("无法检查场景工作副本项：{error}")))?;
            let name = entry
                .file_name()
                .to_str()
                .map(str::to_owned)
                .ok_or_else(|| working_copy_error("场景工作副本包含非 UTF-8 文件名"))?;
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(working_copy_error(
                    "场景工作副本只能包含合同证明的非链接普通文件",
                ));
            }
            Ok(name)
        })
        .collect::<Result<BTreeSet<_>, CommandError>>()?;
    if actual != expected {
        return Err(lifecycle_error(
            "场景工作副本包含合同之外的文件；删除已阻断，禁止猜测资源归属",
        ));
    }
    for file_name in expected {
        fs::remove_file(staging.join(file_name))
            .map_err(|error| working_copy_error(format!("无法移除场景受管文件：{error}")))?;
    }
    write_tombstone(staging, import_id, identity)?;
    verify_tombstone_directory(staging)
}

fn write_tombstone(
    root: &Path,
    import_id: &str,
    identity: &ScenarioLifecycleIdentity,
) -> Result<(), CommandError> {
    let bytes = encode_project_session_resource_tombstone_with_metadata(
        import_id,
        ProjectSessionResourceKind::Scenario,
        SCENARIO_FORMAT,
        identity.tombstone_metadata(),
    )?;
    write_atomic(&root.join(PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE), &bytes)
}

fn remove_tombstone_marker(root: &Path) -> Result<(), CommandError> {
    let path = root.join(PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| working_copy_error(format!("无法读取场景 tombstone：{error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(working_copy_error("场景 tombstone 必须是非链接普通文件"));
    }
    fs::remove_file(path)
        .map_err(|error| working_copy_error(format!("无法移除场景 tombstone：{error}")))
}

fn verify_tombstone_directory(root: &Path) -> Result<(), CommandError> {
    let entries = fs::read_dir(root)
        .map_err(|error| working_copy_error(format!("无法枚举场景 tombstone：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| working_copy_error(format!("无法读取场景 tombstone 项：{error}")))?;
    if entries.len() != 1
        || entries[0].file_name().to_str() != Some(PROJECT_SESSION_RESOURCE_TOMBSTONE_FILE)
    {
        return Err(working_copy_error(
            "场景 tombstone 版本只能包含唯一 tombstone 清单",
        ));
    }
    Ok(())
}

fn verify_created_scenario(
    template: &adapters::GeneratedScenarioTemplate,
    inspection: &ScenarioXmlInspection,
) -> Result<(), CommandError> {
    if inspection.scenario != template.scenario
        || inspection.area_enable_state.as_ref() != Some(&template.area_enable_state)
        || inspection.contract.runtime_evidence.map_areas.as_ref()
            != Some(&template.map_area_contract)
    {
        return Err(working_copy_error(
            "场景模板进入批事务后没有保持 XML、地块启用表和地图地块证据语义",
        ));
    }
    Ok(())
}

fn ensure_owned_source_files_absent(
    assets_root: &Path,
    identity: &ScenarioLifecycleIdentity,
) -> Result<(), CommandError> {
    for file_name in [&identity.file_name, &identity.areas_enable] {
        match fs::symlink_metadata(assets_root.join(file_name)) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                return Err(lifecycle_error(format!(
                    "无法检查目标场景文件 {file_name}：{error}"
                )))
            }
            Ok(_) => {
                return Err(lifecycle_error(format!(
                    "目标场景文件 {file_name} 已存在；禁止覆盖来源资源"
                )))
            }
        }
    }
    Ok(())
}

fn ensure_scenario_source_owned_by_project(
    assets_root: &Path,
    imported: &ImportedScenario,
    identity: &ScenarioLifecycleIdentity,
) -> Result<(), CommandError> {
    if imported.source_path.parent() != Some(assets_root)
        || imported
            .source_path
            .file_name()
            .and_then(|name| name.to_str())
            != Some(identity.file_name.as_str())
    {
        return Err(lifecycle_error(
            "只能自动删除当前 WC2 assets 根下的场景；外部来源必须显式导出",
        ));
    }
    Ok(())
}

fn verify_scenario_source_baseline(
    assets_root: &Path,
    imported: &ImportedScenario,
    identity: &ScenarioLifecycleIdentity,
) -> Result<(), CommandError> {
    let expected = imported
        .source_baseline_sha256
        .as_deref()
        .ok_or_else(|| lifecycle_error("场景缺少可信来源基线，不能执行自动删除"))?;
    let actual = scenario_owned_source_fingerprint(
        assets_root,
        &identity.file_name,
        &identity.areas_enable,
    )?;
    if actual != expected {
        return Err(lifecycle_error(
            "WC2 场景 XML 或启用 BIN 在载入后发生变化；请重新载入工程",
        ));
    }
    Ok(())
}

fn event_source_matches_assets(assets_root: &Path, imported: &ImportedEventDocument) -> bool {
    imported.source_path.parent() == Some(assets_root)
        && imported
            .source_path
            .file_name()
            .and_then(|name| name.to_str())
            == Some(SCENARIO_EVENTS_FILE_NAME)
}

fn event_reference_indexes(
    document: &domain::CanonicalScenarioEvents,
    file_name: &str,
) -> Vec<u32> {
    document
        .scenarios
        .iter()
        .enumerate()
        .filter(|(_, scenario)| {
            ["file", "name"].into_iter().any(|key| {
                scenario
                    .attributes
                    .get(key)
                    .is_some_and(|value| value == file_name)
            })
        })
        .map(|(index, _)| index as u32)
        .collect()
}

fn verify_event_removal(
    before: &domain::CanonicalScenarioEvents,
    after: &domain::CanonicalScenarioEvents,
    file_name: &str,
) -> Result<(), CommandError> {
    let mut expected = before
        .scenarios
        .iter()
        .filter(|scenario| {
            !["file", "name"].into_iter().any(|key| {
                scenario
                    .attributes
                    .get(key)
                    .is_some_and(|value| value == file_name)
            })
        })
        .cloned()
        .collect::<Vec<_>>();
    for (index, scenario) in expected.iter_mut().enumerate() {
        scenario.source_index = index as u32;
    }
    if before.file_name != after.file_name
        || expected != after.scenarios
        || !event_reference_indexes(after, file_name).is_empty()
    {
        return Err(working_copy_error(
            "事件文档删除场景绑定时意外改变了非目标语义",
        ));
    }
    Ok(())
}

fn update_summary_for_present_scenario(
    summary: &mut ProjectSummary,
    inspection: &ScenarioXmlInspection,
) {
    summary.active_scenario = inspection.scenario.id.clone();
    summary.active_map_id = inspection.scenario.map_id;
    summary.country_count = inspection.scenario.countries.len();
    summary.army_count = inspection.scenario.army_count();
}

fn validate_title(value: &str) -> Result<String, CommandError> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > MAX_SCENARIO_TITLE_BYTES
        || value.chars().any(char::is_control)
    {
        return Err(
            lifecycle_error("场景标题必须为 1 到 512 字节且不能包含控制字符").field("title"),
        );
    }
    Ok(value.into())
}

fn empty_battle_marker_list() -> CanonicalBattlePresentationMarkerList {
    CanonicalBattlePresentationMarkerList {
        source_present: false,
        markers: Vec::new(),
        source_attributes: Default::default(),
        source_extensions_present: false,
        editing_blocked_reason: None,
    }
}

fn validate_battle_series(value: Option<&str>) -> Result<String, CommandError> {
    let value = value
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if CampaignCardSeries::from_runtime_id(&value).is_none() {
        return Err(lifecycle_error("战役系列必须是 axis、allies、wto 或 nato").field("series"));
    }
    Ok(value)
}

fn validate_map_id(map_id: u32) -> Result<(), CommandError> {
    if !(1..=MAX_NATIVE_MAP_ID).contains(&map_id) {
        return Err(lifecycle_error(format!(
            "场景地图 ID 必须位于 1..{MAX_NATIVE_MAP_ID}"
        ))
        .field("mapId"));
    }
    Ok(())
}

fn ensure_creation_ready(
    report: &domain::ScenarioRuntimeIdentityReport,
) -> Result<(), CommandError> {
    if !report.can_create_scenario() {
        return Err(lifecycle_error(if report.creation_ready.is_some() {
            report.creation_blockers.join("；")
        } else {
            scenario_identity_blocked_message(report)
        }));
    }
    Ok(())
}

fn ensure_listed_scenario_ready(
    report: &domain::ScenarioRuntimeIdentityReport,
    file_name: &str,
) -> Result<(), CommandError> {
    let mut entries = report.entries.iter().filter(|entry|
        entry.scenario_file_name.eq_ignore_ascii_case(file_name));
    let target = entries.next().filter(|entry|
        entry.status == domain::ScenarioRuntimeIdentityStatus::Verified
            && entry.blockers.is_empty());
    let Some(target) = target.filter(|_| entries.next().is_none()) else {
        return Err(lifecycle_error(format!(
            "{file_name} 尚无唯一且已校验的关卡入口，不能执行涉及入口的删除、恢复或换图"
        )));
    };
    for other in report.entries.iter().filter(|entry| !entry.scenario_file_name.eq_ignore_ascii_case(file_name)) {
        if other.status == domain::ScenarioRuntimeIdentityStatus::Blocked && other.runtime_file_names.is_empty() {
            return Err(lifecycle_error(format!("{} 的运行引用尚未解析，不能证明 {file_name} 的资源独占性", other.scenario_file_name)));
        }
        if other.runtime_file_names.iter().any(|name| target.runtime_file_names.iter().any(|owned| name.eq_ignore_ascii_case(owned))) {
            return Err(lifecycle_error(format!("{file_name} 与 {} 共享运行 BIN，不能删除或替换共享资源", other.scenario_file_name)));
        }
    }
    Ok(())
}

fn lifecycle_error(message: impl Into<String>) -> CommandError {
    CommandError::new("SCENARIO_LIFECYCLE_BLOCKED", message, false)
}

fn battle_entry_candidates_required(message: impl Into<String>) -> CommandError {
    CommandError::new("BATTLE_ENTRY_CANDIDATES_REQUIRED", message, false)
        .localized("campaign.scenario.workspace.lifecycle.error.battle-entry-candidates")
        .field("entryAssetImportId")
}

fn working_copy_error(message: impl Into<String>) -> CommandError {
    CommandError::new("WORKING_COPY_VERIFICATION_FAILED", message, false)
}

#[cfg(test)]
mod legacy_mod_tests {
    use super::*;
    fn report() -> domain::ScenarioRuntimeIdentityReport {
        serde_json::from_value(serde_json::json!({
            "protocol":"scenario-runtime-identity/v1", "lifecycleReady":false,
            "blockers":["unrelated missing scenario"],
            "entries":[
                {"mode":"battle","displayName":"target","scenarioFileName":"battle_allies1.xml",
                 "status":"verified","runtimeFileNames":["battle_allies1.bin"]},
                {"mode":"conquest","displayName":"missing","scenarioFileName":"conquest_99.xml","status":"missing"}
            ]
        })).unwrap()
    }
    #[test]
    fn target_lifecycle_is_not_blocked_by_an_unrelated_missing_entry() {
        assert!(ensure_listed_scenario_ready(&report(), "battle_allies1.xml").is_ok());
        assert!(ensure_listed_scenario_ready(&report(), "conquest_99.xml").is_err());
        assert!(ensure_creation_ready(&report()).is_err());
    }
    #[test]
    fn target_lifecycle_still_rejects_shared_or_ambiguous_resources() {
        let mut shared = report();
        shared.entries[1].runtime_file_names = vec!["BATTLE_ALLIES1.BIN".into()];
        assert!(ensure_listed_scenario_ready(&shared, "battle_allies1.xml").is_err());
        let mut ambiguous = report();
        ambiguous.entries.push(ambiguous.entries[0].clone());
        assert!(ensure_listed_scenario_ready(&ambiguous, "battle_allies1.xml").is_err());
        let mut unknown = report();
        unknown.entries[1].status = domain::ScenarioRuntimeIdentityStatus::Blocked;
        assert!(ensure_listed_scenario_ready(&unknown, "battle_allies1.xml").is_err());
    }
}
