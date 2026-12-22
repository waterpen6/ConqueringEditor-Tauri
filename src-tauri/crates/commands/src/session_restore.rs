use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use adapters::{
    battle_dialogue_string_key,
    inspect_app_build_identity, inspect_app_icons, inspect_app_names, inspect_army_definitions,
    inspect_asset_library,
    inspect_battle_entry_atlases, inspect_battle_music, inspect_battle_presentation,
    inspect_campaign_card_atlases, inspect_card_definitions, inspect_card_ui_resource,
    inspect_commander_definitions, inspect_conquest_list, inspect_country_visual_resources,
    inspect_general_portraits, inspect_main_hud_resource, inspect_main_menu_backgrounds,
    inspect_country_profiles, inspect_main_menu_title_atlases, inspect_map_display,
    inspect_map_object_scale,
    inspect_medal_rules,
    inspect_project_artifact_working_copy,
    inspect_project_presentation_asset, inspect_scenario_events_xml, inspect_scenario_xml,
    inspect_string_tables, is_scenario_xml_file_name, native_source_matches_migration_report,
    parse_event_trigger_rules, project_artifact_changed_files,
    scenario_events_source_fingerprint, scenario_owned_source_fingerprint, TUTORIAL_SCENARIO_FILE,
};
use domain::{
    ArmyDefinitionIdentity, BattlePresentationIdentity, CanonicalArea,
    CanonicalBattleEntryAtlasFile, CanonicalBattlePresentationCoverAsset, CanonicalBlockedEdge,
    CanonicalConstructionKind, CanonicalEventTriggerRules, CanonicalInstallation,
    CanonicalScenarioArea, CanonicalScenarioMaintenanceRules, CanonicalScenarioMode,
    CanonicalScenarioRuleInheritance, CanonicalScenarioTaxRules,
    CardDefinitionIdentity, CommandError,
    DirtyChunk, ImportPreview,
    ImportedMapSummary, MapPresentationAssetTarget, ProjectSessionDescriptor,
    ProjectSessionOverview, ProjectSummary, RasterCellChange, ScenarioAreaBatchOperation,
    ScenarioEventsResourceDescriptor, ScenarioResourceDescriptor, ScenarioWorldWrapEligibility,
    ValidationIssue, MAX_NATIVE_AREA_COUNT, MAX_NATIVE_MAP_ID,
};
use ::history::History;
use serde::Deserialize;
use serde_json::Value;
use storage::{
    directory_tree_sha256, latest_project_session_checkpoint,
    project_session_resource_version_presence,
    read_project_session_resource_tombstone, resolve_working_copy_locator,
    scan_project_session_checkpoints, scan_semantic_history_session,
    ManagedResourceCheckpointCache, ProjectArtifactCapabilityCheckpoint,
    ProjectSessionCheckpoint, ProjectSessionResource, ProjectSessionResourceKind,
    ProjectSessionResourceVersionPresence, SemanticHistoryAction, SemanticHistoryEvent,
    SemanticHistoryScan, SemanticHistoryWriter, VerifiedSemanticHistoryHashes,
};
use viewport::ViewportIndex;

use crate::{
    application_build_identity::IMPORT_ID as APP_BUILD_IDENTITY_IMPORT_ID,
    application_identity::{APP_ICONS_IMPORT_ID, APP_NAMES_IMPORT_ID},
    asset_library::ASSET_LIBRARY_IMPORT_ID,
    battle_entry_atlases::{
        ImportedBattleEntryAtlases, BATTLE_ENTRY_ATLASES_FORMAT,
        BATTLE_ENTRY_ATLASES_IMPORT_ID,
    },
    battle_presentation::{
        ImportedBattlePresentation, BATTLE_PRESENTATION_FORMAT,
        BATTLE_PRESENTATION_IMPORT_ID,
    },
    campaign_card_atlases::{
        ImportedCampaignCardAtlases, CAMPAIGN_CARD_ATLASES_FORMAT,
        CAMPAIGN_CARD_ATLASES_IMPORT_ID,
    },
    campaign_card_composition::{metadata_state_from_project, CampaignCardMetadataState},
    card_ui::CARD_UI_IMPORT_ID,
    commander_definitions::COMMANDER_DEFINITIONS_IMPORT_ID,
    conquest_list::{ImportedConquestList, CONQUEST_LIST_FORMAT, CONQUEST_LIST_IMPORT_ID},
    country_definitions::{
        inspect_country_definition_contracts, RelatedCountryDefinitionEdit,
        COUNTRY_DEFINITIONS_IMPORT_ID,
    },
    country_profiles::COUNTRY_PROFILES_IMPORT_ID,
    country_visuals::{
        changed_country_visual_sprites, verify_country_visual_history_transition,
        CountryVisualSpriteIdentity, RelatedCountryVisualEdit, COUNTRY_VISUALS_IMPORT_ID,
    },
    event_capabilities,
    general_portraits::{
        verify_history_transition, verify_materialized_rename,
        GENERAL_PORTRAITS_IMPORT_ID,
    },
    interface_assets::{BATTLE_MUSIC_IMPORT_ID, MAIN_MENU_BACKGROUNDS_IMPORT_ID},
    main_hud::MAIN_HUD_IMPORT_ID,
    main_menu_title_atlases::MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
    map_display::MAP_DISPLAY_IMPORT_ID,
    map_object_scale::MAP_OBJECT_SCALE_IMPORT_ID,
    managed_resource_providers,
    managed_resources::{
        registered_resource_source_path, restore_registered_resource, source_state_files_match,
        ManagedProjectResource, ManagedResourceProviderRegistration, ManagedResourceRegistry,
        ManagedResourceRestoreRequest, PreparedManagedResourceRegistry,
        MANAGED_RESOURCE_CHECKPOINT_RESTORE_SCHEMA,
    },
    medal_rules::MEDAL_RULES_IMPORT_ID,
    project_artifact_capability_report, scenario_capabilities,
    ProjectArtifactCapabilityReport,
    string_tables::{ImportedStringTables, STRING_TABLES_FORMAT},
    tutorial_commander_references::{
        IMPORT_ID as TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID,
        RESOURCE_PATH as TUTORIAL_COMMANDER_RESOURCE_PATH,
    },
    ImportedEventDocument, ImportedPackage, ImportedScenario, ImportedScenarioTombstone,
    MapSemanticEditTarget, RelatedBattleEntryAtlasLifecycleEdit,
    RelatedBattlePresentationLifecycleEdit,
    RelatedCampaignCardAtlasLifecycleEdit,
    RelatedConquestListLifecycleEdit, RelatedEventEdit, RelatedScenarioEventLifecycleEdit,
    RelatedCommanderPortraitRename, RelatedCommanderScenarioRename,
    RelatedStringTableEdit, RelatedStringTableLifecycleEdit,
    RelatedTutorialCommanderRename, ScenarioLifecycleIdentity, ScenarioLifecycleVersion,
    semantic_edit_battle_entry_history_reference, SemanticEdit, SemanticEditSlot,
    SemanticEditTarget,
    SEMANTIC_HISTORY_RESIDENT_PER_STACK, STRING_TABLES_IMPORT_ID,
};

mod history;
mod cache;
mod map;
mod resources;
mod restore;
mod scenario;

use history::*;
pub(crate) use cache::{load_reusable_project_resources, ReusableProjectResources};
use map::*;
use resources::*;
use restore::*;
pub(crate) use restore::{event_preview, scenario_preview, package_preview, package_preview_with_report};
use scenario::*;

const HISTORY_LIMIT: usize = 1_000;

pub(super) fn rebuild_semantic_history_edits(
    working_copy_root: &Path,
    session_id: &str,
    edit_ids: &[String],
) -> Result<BTreeMap<String, Arc<SemanticEdit>>, CommandError> {
    let scan = scan_semantic_history_session(working_copy_root, session_id)?;
    if !scan.issues.is_empty() {
        return Err(CommandError::new(
            "SESSION_HISTORY_INVALID",
            "磁盘 History 存在完整性问题，无法重建已换出的编辑",
            false,
        ));
    }
    let replayed = replay_history_ids(&scan.events)?;
    let mut edits = BTreeMap::new();
    for edit_id in edit_ids {
        let record = replayed.records.get(edit_id).ok_or_else(|| {
            CommandError::new(
                "SESSION_HISTORY_INVALID",
                format!("History 栈引用了不存在的编辑 {edit_id}"),
                false,
            )
        })?;
        edits.insert(
            edit_id.clone(),
            Arc::new(rebuild_edit(working_copy_root, edit_id, record)?),
        );
    }
    Ok(edits)
}
pub(super) struct PreparedSessionRestore {
    pub(super) session_id: String,
    pub(super) summary: ProjectSummary,
    pub(super) history: History<SemanticEditSlot>,
    pub(super) imported_packages: BTreeMap<String, ImportedPackage>,
    pub(super) imported_scenarios: BTreeMap<String, ImportedScenario>,
    pub(super) scenario_tombstones: BTreeMap<String, ImportedScenarioTombstone>,
    pub(super) imported_event_documents: BTreeMap<String, ImportedEventDocument>,
    pub(super) managed_resources: ManagedResourceRegistry,
    pub(super) managed_resource_checkpoint_cache: Option<ManagedResourceCheckpointCache>,
    pub(super) previews: Vec<ImportPreview>,
    pub(super) semantic_history: SemanticHistoryWriter,
    pub(super) semantic_history_resources: BTreeMap<String, ProjectSessionResource>,
}

#[derive(Debug, Clone)]
struct RecordEvent {
    edit_id: String,
    descriptor: Value,
    changes: BTreeMap<String, (ProjectSessionResource, ProjectSessionResource)>,
}

fn history_entry_should_be_rebuilt(
    index: usize,
    stack_len: usize,
    record: Option<&RecordEvent>,
) -> bool {
    history_index_is_resident(index, stack_len)
        || record.is_some_and(history_record_requires_battle_entry_reference)
}

fn history_index_is_resident(index: usize, stack_len: usize) -> bool {
    index >= stack_len.saturating_sub(SEMANTIC_HISTORY_RESIDENT_PER_STACK)
}

fn history_record_requires_battle_entry_reference(record: &RecordEvent) -> bool {
    matches!(
        record.descriptor.get("kind").and_then(Value::as_str),
        Some("scenario-lifecycle")
            | Some("battle-entry-atlases")
            | Some("battle-presentation")
    )
}

struct ReplayedHistory {
    undo_ids: Vec<String>,
    redo_ids: Vec<String>,
    records: BTreeMap<String, RecordEvent>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommonDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CommanderIdentityRenameDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    current_name: String,
    new_name: String,
    before_file_sha256: Option<String>,
    after_file_sha256: Option<String>,
    scenario_import_ids: Vec<String>,
    updates_tutorial: bool,
    updates_string_tables: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioLifecycleDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    file_name: String,
    mode: CanonicalScenarioMode,
    map_id: u32,
    areas_enable: String,
    before_present: bool,
    after_present: bool,
    #[serde(default)]
    reset: bool,
    updates_conquest_list: bool,
    #[serde(default)]
    updates_gameplay_rules: bool,
    updates_battle_presentation: bool,
    #[serde(default)]
    updates_battle_entry_atlases: bool,
    #[serde(default)]
    updates_campaign_card_atlases: bool,
    #[serde(default)]
    before_campaign_metadata: Option<CampaignCardMetadataState>,
    #[serde(default)]
    after_campaign_metadata: Option<CampaignCardMetadataState>,
    updates_string_tables: bool,
    #[serde(default)]
    related_event_import_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    map_id: u32,
    #[serde(default)]
    area_id: Option<u32>,
    #[serde(default)]
    left_area_id: Option<u32>,
    #[serde(default)]
    right_area_id: Option<u32>,
    #[serde(default)]
    affected_area_ids: Vec<u32>,
    #[serde(default)]
    changed_cell_count: Option<usize>,
    #[serde(default)]
    before_connected: Option<bool>,
    #[serde(default)]
    after_connected: Option<bool>,
    #[serde(default)]
    before_blocked: Option<bool>,
    #[serde(default)]
    after_blocked: Option<bool>,
    #[serde(default)]
    before_wrap_x: Option<bool>,
    #[serde(default)]
    after_wrap_x: Option<bool>,
    #[serde(default)]
    target: Option<MapPresentationAssetTarget>,
    #[serde(default)]
    relative_path: Option<String>,
    #[serde(default)]
    before_sha256: Option<String>,
    #[serde(default)]
    after_sha256: Option<String>,
    dirty_chunks: Vec<DirtyChunk>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScenarioDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    #[serde(default)]
    area_id: Option<u32>,
    #[serde(default)]
    affected_country_ids: Vec<String>,
    #[serde(default)]
    related_event_import_id: Option<String>,
    #[serde(default)]
    updates_country_definitions: bool,
    #[serde(default)]
    updates_country_visuals: bool,
    #[serde(default)]
    updates_country_profiles: bool,
    #[serde(default)]
    updates_gameplay_rules: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CountryProfileDescriptor {
    #[serde(default)]
    preserve_scenario_alliances: bool,
    #[serde(default)]
    updates_country_visuals: bool,
    #[serde(default)]
    scenario_import_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioDialogueDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    before_dialogue_count: usize,
    after_dialogue_count: usize,
    #[serde(default)]
    updates_string_tables: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioDiplomacyDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    before_configured: bool,
    after_configured: bool,
    before_relation_count: usize,
    after_relation_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioMaintenanceDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    before: CanonicalScenarioMaintenanceRules,
    after: CanonicalScenarioMaintenanceRules,
    #[serde(default)]
    before_inheritance: Option<CanonicalScenarioRuleInheritance>,
    #[serde(default)]
    after_inheritance: Option<CanonicalScenarioRuleInheritance>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioTaxDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    before: CanonicalScenarioTaxRules,
    after: CanonicalScenarioTaxRules,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EventTriggerDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_index: u32,
    event_index: u32,
    event_id: String,
    before: CanonicalEventTriggerRules,
    after: CanonicalEventTriggerRules,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioWorldWrapDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    before_enabled: bool,
    after_enabled: bool,
    #[serde(default)]
    before_inheritance: Option<CanonicalScenarioRuleInheritance>,
    #[serde(default)]
    after_inheritance: Option<CanonicalScenarioRuleInheritance>,
    eligibility: ScenarioWorldWrapEligibility,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioAreaEnableDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    area_id: u32,
    file_name: String,
    before_enabled: bool,
    after_enabled: bool,
    before_eligibility: ScenarioWorldWrapEligibility,
    after_eligibility: ScenarioWorldWrapEligibility,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioAreaBrushDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    country_id: String,
    area_ids: Vec<u32>,
    created_area_ids: Vec<u32>,
    file_name: String,
    before_enabled_area_count: u32,
    after_enabled_area_count: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenarioAreaBatchDescriptor {
    #[serde(default)]
    updates_gameplay_rules: bool,
    schema_version: u32,
    kind: String,
    import_id: String,
    scenario_id: String,
    operation: ScenarioAreaBatchOperation,
    area_ids: Vec<u32>,
    created_area_ids: Vec<u32>,
    file_name: String,
    before_enabled_area_count: u32,
    after_enabled_area_count: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArmyDefinitionDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    affected_identities: Vec<ArmyDefinitionIdentity>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CountryVisualDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    before_atlas_count: usize,
    after_atlas_count: usize,
    before_sprite_count: usize,
    after_sprite_count: usize,
    #[serde(default)]
    changed_sprites: Vec<CountryVisualSpriteIdentity>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CardDefinitionDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    affected_identities: Vec<CardDefinitionIdentity>,
    #[serde(default)]
    updates_country_visuals: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BattleEntryAtlasDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    before_complete: bool,
    after_complete: bool,
    before_files: Vec<CanonicalBattleEntryAtlasFile>,
    after_files: Vec<CanonicalBattleEntryAtlasFile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CampaignCardAtlasDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    before_complete: bool,
    after_complete: bool,
    #[serde(default)]
    before_metadata: Option<CampaignCardMetadataState>,
    #[serde(default)]
    after_metadata: Option<CampaignCardMetadataState>,
    #[serde(default)]
    updates_string_tables: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BattlePresentationDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    affected_battles: Vec<BattlePresentationIdentity>,
    #[serde(default)]
    global_rules_changed: bool,
    before_initialized: bool,
    after_initialized: bool,
    before_battle_count: usize,
    after_battle_count: usize,
    before_file_sha256: Option<String>,
    after_file_sha256: Option<String>,
    #[serde(default)]
    before_cover_assets: Option<Vec<BattlePresentationCoverEvidence>>,
    #[serde(default)]
    after_cover_assets: Option<Vec<BattlePresentationCoverEvidence>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConquestListDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    global_rules_changed: bool,
    before_initialized: bool,
    after_initialized: bool,
    before_entry_count: usize,
    after_entry_count: usize,
    before_file_sha256: Option<String>,
    after_file_sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StringTableDescriptor {
    schema_version: u32,
    kind: String,
    import_id: String,
    affected_coordinates: Vec<String>,
    before_complete: bool,
    after_complete: bool,
    before_file_count: usize,
    after_file_count: usize,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct BattlePresentationCoverEvidence {
    identity: BattlePresentationIdentity,
    asset: CanonicalBattlePresentationCoverAsset,
}

pub(super) fn build_session_overview(
    working_copy_root: &Path,
    project_root: &Path,
    current_session_id: Option<&str>,
    current_revision: u64,
) -> Result<ProjectSessionOverview, CommandError> {
    let checkpoints = scan_project_session_checkpoints(working_copy_root)?;
    let project_root = project_root.to_string_lossy();
    let mut sessions = Vec::new();
    for entry in checkpoints.entries {
        let Some(checkpoint) = entry.checkpoint else {
            continue;
        };
        if checkpoint.project_root != project_root {
            continue;
        }
        let mut issues = Vec::new();
        let history_event_count =
            match scan_semantic_history_session(working_copy_root, &checkpoint.session_id) {
                Ok(scan) => {
                    issues.extend(session_scan_issues(&scan));
                    if let Err(error) = verify_terminal_state(&checkpoint, &scan) {
                        issues.push(session_issue(error.message));
                    }
                    scan.events.len()
                }
                Err(error) => {
                    issues.push(session_issue(error.message));
                    0
                }
            };
        sessions.push(ProjectSessionDescriptor {
            session_id: checkpoint.session_id.clone(),
            revision: checkpoint.revision,
            updated_at_unix_ms: checkpoint.updated_at_unix_ms,
            resource_count: checkpoint.resources.len(),
            history_event_count,
            current: current_session_id == Some(checkpoint.session_id.as_str()),
            can_restore: issues.is_empty()
                && current_session_id != Some(checkpoint.session_id.as_str()),
            issues,
        });
    }
    sessions.sort_by(|left, right| {
        right
            .updated_at_unix_ms
            .cmp(&left.updated_at_unix_ms)
            .then_with(|| left.session_id.cmp(&right.session_id))
    });
    Ok(ProjectSessionOverview {
        revision: current_revision,
        sessions,
    })
}

fn restore_managed_session_resource(
    working_copy_root: &Path,
    project_root: &Path,
    resource: &ProjectSessionResource,
) -> Result<Box<dyn ManagedProjectResource>, CommandError> {
    let providers = managed_resource_providers();
    let source = canonical_directory(&required_source_path(resource)?, "受管资源来源目录")?;
    let expected_source = canonical_directory(
        &registered_resource_source_path(&providers, &resource.resource_id, project_root)?,
        "provider 声明的 WC2 来源目录",
    )?;
    if source != expected_source {
        return Err(CommandError::new(
            "SESSION_RESOURCE_IDENTITY_MISMATCH",
            format!("受管资源 {} 的来源与当前 WC2 工程的 provider 声明不一致", resource.resource_id),
            false,
        ));
    }
    let restored = restore_registered_resource(
        &providers,
        &resource.resource_id,
        ManagedResourceRestoreRequest {
            source_path: source,
            working_copy_path: resolve_working_copy_locator(working_copy_root, &resource.current_version)?,
            saved_working_copy_path: resolve_working_copy_locator(working_copy_root, &resource.saved_version)?,
            source_baseline_sha256: resource.source_baseline_sha256.clone(),
            checkpoint_verified: false,
        },
    )?;
    if restored.descriptor().format != resource.format {
        return Err(CommandError::new(
            "SESSION_RESOURCE_IDENTITY_MISMATCH",
            format!("受管资源 {} 的恢复格式不一致", resource.resource_id),
            false,
        ));
    }
    Ok(restored)
}

pub(super) fn prepare_session_restore_with_control(
    working_copy_root: &Path,
    project_root: &Path,
    current_summary: &ProjectSummary,
    session_id: &str,
    on_progress: &mut dyn FnMut(&'static str, usize, usize) -> Result<(), CommandError>,
) -> Result<PreparedSessionRestore, CommandError> {
    on_progress("scanning", 0, 1)?;
    let checkpoints = scan_project_session_checkpoints(working_copy_root)?;
    let checkpoint = checkpoints
        .valid_checkpoints()
        .find(|checkpoint| {
            checkpoint.session_id == session_id
                && checkpoint.project_root == project_root.to_string_lossy()
        })
        .cloned()
        .ok_or_else(|| {
            CommandError::new(
                "SESSION_NOT_RESTORABLE",
                "没有找到属于当前工程的有效会话检查点",
                false,
            )
            .field("sessionId")
        })?;
    let scan = scan_semantic_history_session(working_copy_root, session_id)?;
    if let Some(issue) = scan.issues.first() {
        return Err(CommandError::new(
            "SESSION_HISTORY_INVALID",
            format!(
                "语义历史在 {} 处损坏：{}",
                issue.path.display(),
                issue.message
            ),
            false,
        ));
    }
    verify_terminal_state(&checkpoint, &scan)?;
    let replayed = replay_history_ids(&scan.events)?;

    let terminal_resources = checkpoint
        .resources
        .iter()
        .cloned()
        .map(|resource| (resource.resource_id.clone(), resource))
        .collect::<BTreeMap<_, _>>();
    let mut imported_packages = BTreeMap::new();
    let mut imported_scenarios = BTreeMap::new();
    let mut scenario_tombstones = BTreeMap::new();
    let mut imported_event_documents = BTreeMap::new();
    let mut managed_resources = ManagedResourceRegistry::default();
    let mut previews = Vec::new();

    let resource_total = terminal_resources.len();
    for (resource_index, resource) in terminal_resources.values().enumerate() {
        on_progress("resources", resource_index, resource_total)?;
        match resource.resource_kind {
            ProjectSessionResourceKind::ProjectArtifact => {
                let restored = restore_package(working_copy_root, resource, checkpoint.revision)?;
                previews.push(package_preview(&resource.resource_id, &restored));
                imported_packages.insert(resource.resource_id.clone(), restored);
            }
            ProjectSessionResourceKind::Scenario => {
                match project_session_resource_version_presence(
                    working_copy_root,
                    resource,
                    &resource.current_version,
                )? {
                    ProjectSessionResourceVersionPresence::Present => {
                        let restored = restore_scenario(working_copy_root, resource)?;
                        previews.push(scenario_preview(&resource.resource_id, &restored));
                        imported_scenarios.insert(resource.resource_id.clone(), restored);
                    }
                    ProjectSessionResourceVersionPresence::Absent => {
                        let restored = restore_scenario_tombstone(working_copy_root, resource)?;
                        scenario_tombstones.insert(resource.resource_id.clone(), restored);
                    }
                }
            }
            ProjectSessionResourceKind::ScenarioEvents => {
                let restored = restore_events(working_copy_root, resource)?;
                previews.push(event_preview(&resource.resource_id, &restored));
                imported_event_documents.insert(resource.resource_id.clone(), restored);
            }
            ProjectSessionResourceKind::ManagedProjectResource => {
                let restored = restore_managed_session_resource(working_copy_root, project_root, resource)?;
                managed_resources.insert_restored(
                    &resource.resource_id,
                    restored,
                    resolve_deployed_working_copy_path(working_copy_root, resource)?,
                )?;
            }
        }
    }

    let required_ids = replayed
        .undo_ids
        .iter()
        .enumerate()
        .filter(|(index, edit_id)| {
            history_entry_should_be_rebuilt(
                *index,
                replayed.undo_ids.len(),
                replayed.records.get(*edit_id),
            )
        })
        .map(|(_, edit_id)| edit_id.clone())
        .chain(
            replayed
                .redo_ids
                .iter()
                .enumerate()
                .filter(|(index, edit_id)| {
                    history_entry_should_be_rebuilt(
                        *index,
                        replayed.redo_ids.len(),
                        replayed.records.get(*edit_id),
                    )
                })
                .map(|(_, edit_id)| edit_id.clone()),
        )
        .collect::<BTreeSet<_>>();
    let resident_ids = replayed
        .undo_ids
        .iter()
        .enumerate()
        .filter(|(index, _)| history_index_is_resident(*index, replayed.undo_ids.len()))
        .map(|(_, edit_id)| edit_id.clone())
        .chain(
            replayed
                .redo_ids
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    history_index_is_resident(*index, replayed.redo_ids.len())
                })
                .map(|(_, edit_id)| edit_id.clone()),
        )
        .collect::<BTreeSet<_>>();
    let mut edits = BTreeMap::new();
    let mut battle_entry_references = BTreeMap::new();
    let history_total = required_ids.len();
    for (history_index, edit_id) in required_ids.into_iter().enumerate() {
        on_progress("history", history_index, history_total)?;
        let record = replayed.records.get(&edit_id).ok_or_else(|| {
            CommandError::new(
                "SESSION_HISTORY_INVALID",
                format!("History 栈引用了不存在的编辑 {edit_id}"),
                false,
            )
        })?;
        let edit = rebuild_edit(working_copy_root, &edit_id, record)?;
        battle_entry_references.insert(
            edit_id.clone(),
            semantic_edit_battle_entry_history_reference(&edit),
        );
        if resident_ids.contains(&edit_id) {
            edits.insert(edit_id, Arc::new(edit));
        }
    }
    let undo = replayed
        .undo_ids
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let edit = edits.get(id).cloned();
            let battle_entry_reference = battle_entry_references
                .get(id)
                .cloned()
                .unwrap_or_default();
            let resident = if history_index_is_resident(index, replayed.undo_ids.len()) {
                edit
            } else {
                None
            };
            SemanticEditSlot::restored(
                id.clone(),
                resident,
                battle_entry_reference,
            )
        })
        .collect();
    let redo = replayed
        .redo_ids
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let edit = edits.get(id).cloned();
            let battle_entry_reference = battle_entry_references
                .get(id)
                .cloned()
                .unwrap_or_default();
            let resident = if history_index_is_resident(index, replayed.redo_ids.len()) {
                edit
            } else {
                None
            };
            SemanticEditSlot::restored(
                id.clone(),
                resident,
                battle_entry_reference,
            )
        })
        .collect();
    drop(edits);
    drop(battle_entry_references);
    let history = History::from_stacks(undo, redo, HISTORY_LIMIT)
        .map_err(|message| CommandError::new("SESSION_HISTORY_INVALID", message, false))?;

    let mut summary = current_summary.clone();
    summary.revision = checkpoint.revision;
    summary.dirty_import_ids = terminal_resources
        .values()
        .filter(|resource| resource.current_version != resource.saved_version)
        .map(|resource| resource.resource_id.clone())
        .collect();
    summary.dirty = !summary.dirty_import_ids.is_empty();
    let mut pending_deployment_import_ids = imported_scenarios
        .iter()
        .filter(|(_, imported)| imported.working_copy_path != imported.deployed_working_copy_path)
        .map(|(import_id, _)| import_id.clone())
        .chain(
            scenario_tombstones
                .iter()
                .filter(|(_, imported)| {
                    imported.working_copy_path != imported.deployed_working_copy_path
                })
                .map(|(import_id, _)| import_id.clone()),
        )
        .chain(
            imported_event_documents
                .iter()
                .filter(|(_, imported)| {
                    imported.working_copy_path != imported.deployed_working_copy_path
                })
                .map(|(import_id, _)| import_id.clone()),
        )
        .chain(
            imported_packages
                .iter()
                .filter(|(_, imported)| {
                    imported.working_copy_path != imported.deployed_working_copy_path
                })
                .map(|(import_id, _)| import_id.clone()),
        )
        .collect::<Vec<_>>();
    pending_deployment_import_ids.extend(managed_resources.pending_deployment_ids());
    pending_deployment_import_ids.sort();
    pending_deployment_import_ids.dedup();
    summary.pending_deployment_import_ids = pending_deployment_import_ids;
    summary.can_undo = history.can_undo();
    summary.can_redo = history.can_redo();
    if let Some(scenario) = imported_scenarios.values().next() {
        summary.active_scenario = scenario.scenario.id.clone();
        summary.active_map_id = scenario.scenario.map_id;
        summary.country_count = scenario.scenario.countries.len();
        summary.army_count = scenario.scenario.army_count();
    } else if let Some(package) = imported_packages.values().next() {
        summary.active_map_id = package
            .maps
            .keys()
            .next()
            .copied()
            .unwrap_or(summary.active_map_id);
        summary.map_count = package.maps.len();
        summary.area_count = package
            .maps
            .get(&summary.active_map_id)
            .map(|map| map.area_count())
            .unwrap_or(0);
    }
    previews.sort_by(|left, right| left.import_id.cmp(&right.import_id));
    on_progress("verifying", 1, 1)?;
    let verified_scan = verify_restore_evidence_unchanged(working_copy_root, &checkpoint, &scan)?;

    Ok(PreparedSessionRestore {
        session_id: session_id.into(),
        summary,
        history,
        imported_packages,
        imported_scenarios,
        scenario_tombstones,
        imported_event_documents,
        managed_resources,
        managed_resource_checkpoint_cache: checkpoint.managed_resource_cache,
        previews,
        semantic_history: SemanticHistoryWriter::resume(&verified_scan)?,
        semantic_history_resources: terminal_resources,
    })
}
