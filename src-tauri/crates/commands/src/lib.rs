#![recursion_limit = "256"]
mod mod_release;
mod map_visual_compatibility;
pub use map_visual_compatibility::{MapVisualCompatibilityRequest, MapVisualCompatibilityResult};

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::{BufReader, Read, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use adapters::{
    battle_dialogue_string_key, detect_artifact, encode_event_popup_layout,
    encode_event_scenario_append_batch, encode_event_scenario_state,
    encode_event_trigger_state, parse_event_trigger_rules,
    encode_project_annotation_asset_state, encode_project_annotation_state,
    encode_project_area_state, encode_project_map_wrap_x_state,
    encode_project_map_resize_state,
    encode_project_presentation_asset_state, encode_project_presentation_state,
    encode_project_raster_state, encode_project_topology_state,
    encode_scenario_area_enable_state,
    encode_scenario_area_enable_states, encode_scenario_area_state, encode_scenario_areas_state,
    encode_scenario_commander_identity_rename, encode_scenario_country_alliance_state,
    encode_scenario_country_state,
    encode_scenario_dialogues_state, encode_scenario_diplomacy_state,
    encode_scenario_maintenance_state, encode_scenario_tax_state,
    encode_scenario_world_wrap_state, event_asset_path,
    event_scenario_matches_state,
    extract_native_source, extract_native_source_with_progress, extract_project_artifact_archive,
    inspect_app_build_identity,
    inspect_army_definitions, inspect_battle_presentation,
    inspect_conquest_list_for_map_replacement,
    inspect_conquest_country_bindings_xml, inspect_country_visual_resources,
    inspect_project_artifact_archive, inspect_map_display, inspect_project_artifact_working_copy,
    inspect_native_map_visual_manifest, native_map_visual_area_source_identity,
    inspect_legacy_map_scenario_xml, inspect_legacy_tutorial_script_xml,
    inspect_scenario_events_xml, inspect_scenario_runtime_identity, inspect_scenario_xml,
    inspect_scenario_xml_for_map_compatibility,
    is_legacy_map_scenario_file_name, is_legacy_tutorial_script_file_name,
    is_scenario_xml_file_name,
    load_project_artifact_working_copy, load_scenario_xml_working_copy,
    load_verified_project_artifact_working_copy, load_verified_scenario_events_xml_inspection,
    load_verified_scenario_xml_inspection, load_verified_scenario_xml_working_copy,
    normalize_event_asset_path, normalize_scenario_area_for_xml, probe_native_package_archive,
    read_external_scenario_event_asset,
    read_country_visual_atlas_texture, read_native_map_visual_asset,
    render_source_event_popup_board_preview, render_source_event_popup_confirm_preview,
    render_native_map_visual_area_mask, render_native_map_visual_area_mask_region,
    read_scenario_runtime_state_files, read_verified_scenario_event_asset,
    remap_native_map_metadata,
    refresh_project_artifact_contract_for_map_resize,
    refresh_scenario_events_xml_contract,
    refresh_scenario_xml_contract, scenario_events_source_fingerprint,
    scenario_owned_source_fingerprint, validate_battle_dialogues,
    validate_event_scenario_shape,
    validate_native_map_files, validate_scenario_area, validate_scenario_diplomacy,
    validate_scenario_maintenance, validate_scenario_tax_rules,
    write_project_artifact_archive,
    ArmyDefinitionMutation, ArtifactKind, ArtifactStateFile, ConquestListMapReferenceSafety,
    CardDefinitionMutation, CountryVisualSpriteMutation, CountryVisualSpriteRemoval,
    NativeMapVisualGeometry,
    NativeMapVisualMetadata, NativePackageMapManifestV3, NativeSourceProgress,
    NativeSourceProgressPhase, ProjectArtifactContract,
    ScenarioEventsXmlContract, ScenarioEventsXmlInspection, ScenarioXmlContract,
    ScenarioXmlStateFile, EVENT_POPUP_LAYOUT_PATH, MAP_DISPLAY_FILE,
};
use domain::{
    is_canonical_hex_color, AppBuildIdentityProjectUpdate, AppIconProjectUpdate,
    AppNameProjectUpdate, AreaPropertyPatch, ArmyDefinitionIdentity, ArmyDefinitionUpdate,
    ArtifactMigrationReport, AssetLibraryItemPayload, AssetLibraryMutation,
    AssetLibraryProjectUpdate, BattleEntryAtlasProjectUpdate, BattleEntryTitleLocale,
    BattleEntryTitleTextSource,
    BattleMusicProjectUpdate, BattlePresentationIdentity, BattlePresentationProjectUpdate,
    BuildEnvironmentInspection, BuildRequest, CampaignCardAtlasProjectUpdate, CanonicalAnnotation,
    CanonicalArea,
    CanonicalArmyDefinitionCatalog,
    CanonicalBattleDialogue, CanonicalBattleEntrySprite, CanonicalBattleGlobalRules,
    CanonicalBattlePresentation,
    CanonicalBattlePresentationProject,
    CanonicalAnnotationAsset, CanonicalBlockedEdge, CanonicalCardDefinitionCatalog,
    CanonicalCardUiProject,
    CanonicalConquestCountrySelectStyle, CanonicalConquestListProject,
    CanonicalCardUiTitle,
    CanonicalCommanderDefinitionProject, CanonicalCommanderReferenceIndex,
    CommanderReferenceKind, CommanderStructuralOperation,
    CanonicalCountryProfileProject, CountryProfileProjectUpdate,
    CanonicalCountryVisualProject, CountryVisualAtlasTexturePayload, CountryVisualProjectUpdate,
    CanonicalDiplomacyRules, CanonicalEventPopupLayout,
    CanonicalEventScenario, CanonicalMainHudProject, CanonicalMap, CanonicalMapDisplayProject,
    CanonicalMapObjectScaleProject, CanonicalMapPresentation, CanonicalPoint,
    CanonicalMedalRules, CanonicalMedalRulesProject, CanonicalRect, CanonicalScenario,
    CanonicalScenarioArea, CanonicalScenarioArmy, CanonicalScenarioCountry, CanonicalScenarioEvents,
    CanonicalStringTableProject, CapabilityEntry, CapabilityStatus, CardDefinitionIdentity,
    CardDefinitionUpdate, CardUiProjectUpdate, CardUiTitleTextSource, ChangeSet, CommandEnvelope,
    CommandError,
    CommandResult, CommanderDefinitionProjectUpdate, DeployApplyRequest, DeployPlan,
    DeployPlanRequest, DeployPlanSource, DeployResult, DeployResultSource, DeployTargetScope,
    DeploymentRecoveryItem,
    DeploymentRecoveryKind, DeploymentRecoveryOverview, DeploymentRecoveryReceipt,
    DeploymentRecoveryReloadError, DeploymentRecoveryResult, DirtyChunk, EditorCommand,
    CanonicalEventTriggerRules, EventAssetInventoryUpdate, EventAssetKind, EventAssetPreviewPayload,
    EventRuntimePreviewKind, EventRuntimePreviewPayload,
    EventDeployTargetBinding,
    EventAssetSummary, EventDocumentUpdate, EventPopupLayoutUpdate, EventScenarioState,
    EventTriggerUpdate, ExportAssetLibraryItemPayload, ExportManagedImagePreviewPayload,
    ExportImportedMapResourcesPayload, ExportProjectMapResourcesPayload, ExportRequest, ExportResult,
    GeneralPortraitProjectUpdate, ImportArtifactPayload,
    ImportPreview, ImportedMapSummary, MainHudProjectUpdate, MainMenuBackgroundProjectUpdate,
    MapResizeUpdate,
    MainMenuTitleAtlasProjectUpdate, ManagedAudioPreviewPayload, ManagedImagePreviewPayload,
    MapAnnotationAssetPayload, MapAnnotationUpdate, MapDisplayProjectUpdate,
    MapObjectScaleProjectUpdate,
    MapPresentationAssetTarget, MapPresentationUpdate, MapTopologyUpdate, MapWrapXUpdate,
    MapVisualAreaMaskPayload, MapVisualAreaMaskRegion, MapVisualAssetPayload, MapVisualManifest,
    MapVisualManifestPayload, CanonicalVisualLayerContent,
    MedalRulesProjectUpdate,
    ModOrphanRemovalReceipt, ModOrphanResourceScan, ModOrphanScanRequest,
    MumuDeviceList, MumuDeviceQuery,
    OpenProjectPayload,
    OperationAccepted, ProjectMode, ProjectOpenResult, ProjectSessionOverview,
    ApplyProjectMapReplacementPayload, PrepareProjectMapReplacementPayload,
    ProjectMapReplacementPlan, ProjectMapReplacementResult,
    ProjectMapResourceState, ProjectResourceDeploymentKind, ScenarioResourceDeploymentKind,
    ProjectSessionRestoreResult, ProjectSummary, RasterCellChange, RasterCellRun,
    RecoverDeploymentPayload, RemoveModOrphanResourcesRequest,
    ResolveWorkingCopyRecoveryPayload, RestoreProjectSessionPayload,
    ScanDeploymentRecoveryPayload, ScenarioAreaEnableState, ScenarioAreaEnableUpdate,
    ScenarioAreaBatchOperation, ScenarioAreaObjectState, ScenarioAreaRemoval, ScenarioAreaUpdate,
    ScenarioArmyDraft,
    ScenarioCountryRosterUpdate, ScenarioDialogueUpdate, ScenarioDiplomacyUpdate,
    ScenarioDeployTargetBinding, ScenarioLifecycleAction, ScenarioLifecycleUpdate,
    ScenarioEventsResourceDescriptor, ScenarioMaintenanceUpdate, ScenarioResourceDescriptor,
    ScenarioWorldWrapEligibility,
    ScenarioRuntimeIdentityReport,
    ScenarioTaxUpdate, ScenarioWorldWrapUpdate, CanonicalScenarioGlobalRules,
    CanonicalScenarioMaintenanceRules,
    CanonicalScenarioRuleInheritance, CanonicalScenarioTaxRules,
    ConquestListProjectUpdate, StringTableProjectUpdate, StringTableValuePatch, ValidationIssue,
    ViewportQuery, MAX_NATIVE_AREA_COUNT, MAX_NATIVE_MAP_ID,
    WorkingCopyRecoveryAction, WorkingCopyRecoveryItem, WorkingCopyRecoveryItemStatus,
    WorkingCopyRecoveryOverview,
};
use history::History;
pub use remake_build::mod_release::{ReleaseRequest, ReleaseView};
use remake_build::{
    BuildArtifact, BuildPlan, BuildProgressUpdate, BuildTargetAbi, BuildVariant, MumuAcceptancePlan,
    BUILD_TOTAL_STEPS, MUMU_ACCEPTANCE_TOTAL_STEPS,
};
use sha2::{Digest, Sha256};
use storage::{
    acquire_working_copy_root_lock, checkpoint_references_transaction, directory_tree_sha256,
    create_semantic_history_session, mark_working_copy_recovery_adopted, prepare_atomic_file_write,
    prepare_derived_working_copy, prepare_directory_exchange,
    prepare_directory_exchange_cancellable, prepare_file_batch_exchange, prepare_working_copy,
    quarantine_working_copy_recovery_entry, recover_directory_exchange,
    recover_file_batch_exchange, scan_directory_exchange_recovery, scan_file_batch_recovery,
    resolve_committed_working_copy, scan_project_session_checkpoints, scan_working_copy_intents,
    scan_working_copy_recovery, working_copy_locator,
    write_atomic, write_project_session_checkpoint, DirectoryExchange, FileBatchExchange,
    CountryVisualProjectionCheckpoint, ManagedResourceCheckpointCache, ProjectSessionCheckpoint,
    ProjectSessionCheckpointStatus, ProjectSessionResource, ProjectSessionResourceKind,
    SemanticHistoryWriter, WorkingCopyBatch, WorkingCopyRecoveryReport, WorkingCopyIntentState,
    WorkingCopyRecoveryStatus, WorkingCopyRootLock,
};
use viewport::{ChunkVersionUpdate, PreparedViewportPatch, RasterIndexUpdate, ViewportIndex};

mod application_build_identity;
mod application_identity;
mod asset_library;
mod global_asset_library;
pub use global_asset_library::{GlobalAssetLibrary, GlobalAssetLibrarySnapshot, GlobalAssetLibraryRetentionSnapshot, LegacyAssetLibrarySnapshot};
mod artifact_importers;
mod battle_entry_candidates;
mod battle_entry_atlases;
mod battle_presentation;
mod campaign_card_atlases;
mod campaign_card_composition;
mod card_ui;
mod commander_definitions;
mod commander_bundle;
mod commander_references;
mod conquest_list;
mod country_definitions;
mod country_profiles;
mod country_profile_batch;
mod gameplay_rules;
use gameplay_rules::{ImportedGameplayRules, GAMEPLAY_RULES_IMPORT_ID};
mod country_structure;
mod country_visuals;
mod deployment_targets;
mod event_deployment;
mod general_portraits;
mod interface_assets;
mod sound_effects;
mod main_hud;
pub use adapters::CountrySelectSourceContent;
pub use main_hud::read_import_image;
mod main_menu_title_atlases;
mod map_display;
mod project_migration;
pub use project_migration::{initialize_runtime_template_baseline, MigrateProjectDataRequest, ProjectDataMigrationResult};
mod map_object_scale;
mod map_passage;
mod managed_resources;
mod image_preview_catalog;
pub use image_preview_catalog::ManagedImagePreviewCatalog;
mod medal_rules;
mod mod_slimming;
mod semantic_history;
mod scenario_area_brush;
mod scenario_area_batch;
mod scenario_area_enable;
mod scenario_dialogue_transaction;
mod scenario_lifecycle;
mod scenario_source_baseline;
mod scenario_tax;
mod scenario_tax_table;
mod session_restore;
mod string_tables;
mod tutorial_commander_references;
mod semantic_edit;
mod workspace_app_resources;
mod workspace_battle_resources;
mod workspace_conquest_resources;
mod workspace_deploy_apply;
mod map_deployment_baseline;
mod map_operation_drafts;
mod workspace_deploy_plan;
mod workspace_event_editing;
mod workspace_history;
mod workspace_import;
mod workspace_managed_resources;
mod workspace_map_editing;
mod map_resize_geometry;
mod workspace_map_resources;
mod game_map_exchange;
pub use game_map_exchange::{exchange_game_maps, GameMapExchangeRequest};
mod workspace_project;
mod workspace_retention;
mod project_export;
pub use project_export::{ExportGameProjectPayload, GameProjectExportSnapshot};
mod workspace_map_refresh;
pub use workspace_map_refresh::{RefreshProjectMapsPayload, RefreshProjectMapsResult};
mod workspace_queries;
mod workspace_restore_definitions;
mod workspace_restore_country_resources;
mod workspace_restore_event;
mod workspace_restore_map;
mod workspace_restore_presentation;
mod workspace_restore_scenario;
mod workspace_scenario_editing;
mod workspace_summary_validation;
mod deployment_support;
mod event_materialization;
mod map_history_support;
mod map_adjacency_runtime;
use map_adjacency_runtime::map_adjacency_deployment_blocker;
mod project_path_support;
mod project_cleanup;
pub use project_cleanup::ProjectCacheCleanupReceipt;
pub use workspace_retention::WorkspaceRetentionSnapshot;

use deployment_support::*;
use event_materialization::*;
use map_history_support::*;
use project_path_support::*;
pub use workspace_map_resources::{ManageProjectMapPayload, MapManagementBlocker, ProjectMapCatalog, ProjectMapCatalogEntry};
use semantic_edit::*;
pub use workspace_import::MapEditorHandoffImportIdentity;
pub use commander_bundle::{
    CommanderBundleImportEntry, CommanderBundleImportResult, CommanderBundleInspectPayload,
    CommanderBundleInspection,
};

use application_build_identity::{
    materialize_edit as materialize_app_build_identity_edit,
    verify_imported as verify_imported_app_build_identity, ImportedAppBuildIdentity,
    IMPORT_ID as APP_BUILD_IDENTITY_IMPORT_ID,
};
use application_identity::{
    materialize_app_icon_edit, materialize_app_name_edit, verify_imported_app_icons,
    verify_imported_app_names, ImportedAppIcons, ImportedAppNames, APP_ICONS_IMPORT_ID,
    APP_NAMES_IMPORT_ID,
};
use asset_library::{
    materialize_edit as materialize_asset_library_edit,
    prepare_item as prepare_asset_library_item, prepare_item_export as prepare_asset_library_item_export,
    verify_imported as verify_imported_asset_library,
    ImportedAssetLibrary, ASSET_LIBRARY_IMPORT_ID,
};
pub use asset_library::{
    AssetLibraryItemContent, PreparedAssetLibraryItem, PreparedAssetLibraryItemExport,
};
pub use artifact_importers::{
    ArtifactImportProviderDescriptor, ArtifactImportProviderOwnerToken,
    ArtifactImportProviderRegistration, ArtifactImportRoute, ArtifactImportSourceKind,
};
use artifact_importers::ArtifactImportProviderRegistry;
use battle_entry_candidates::{
    prepare_candidate_bundle, ImportedBattleEntryCandidates, BATTLE_ENTRY_CANDIDATES_FORMAT,
};
use battle_entry_atlases::{
    materialize_button_edit as materialize_battle_entry_button_edit,
    materialize_generated_title_edit as materialize_generated_battle_entry_title_edit,
    materialize_orphan_removal as materialize_battle_entry_orphan_removal,
    materialize_title_edit as materialize_battle_entry_title_edit,
    validate_generated_title_request as validate_generated_battle_entry_title_request,
    verify_imported as verify_imported_battle_entry_atlases, ImportedBattleEntryAtlases,
    BATTLE_ENTRY_ATLASES_IMPORT_ID,
};
use battle_presentation::{
    materialize_battle_panel_cover_edit, materialize_battle_presentation_edit,
    verify_imported_battle_presentation, ImportedBattlePresentation, BATTLE_PRESENTATION_IMPORT_ID,
};
use campaign_card_atlases::{
    verify_imported as verify_imported_campaign_card_atlases, ImportedCampaignCardAtlases,
    CAMPAIGN_CARD_ATLASES_IMPORT_ID,
};
use campaign_card_composition::{
    compose_campaign_card_project, metadata_state_from_project,
    reserved_campaign_card_metadata_key, CampaignCardMetadataState,
};
use card_ui::{
    materialize_card_ui_edit, validate_card_ui_title_generation, verify_imported_card_ui,
    CardUiMutation, ImportedCardUi, CARD_UI_IMPORT_ID,
};
use commander_definitions::{
    materialize_mutation as materialize_commander_definition_mutation,
    verify_imported as verify_imported_commander_definitions, CommanderDefinitionMutation,
    ImportedCommanderDefinitions, COMMANDER_DEFINITIONS_IMPORT_ID,
};
use conquest_list::{
    materialize_conquest_country_select_style_edit, materialize_conquest_display_order_edit,
    materialize_conquest_global_rules_edit,
    verify_imported_conquest_list, ImportedConquestList, CONQUEST_LIST_IMPORT_ID,
};
use country_definitions::{
    army_definition_resolves_for_runtime, inspect_army_definition_catalog, inspect_card_definition_catalog,
    inspect_country_definition_contracts, materialize_army_definition_edit,
    materialize_card_definition_edit, verify_imported_country_definitions,
    CountryDefinitionContracts, ImportedCountryDefinitions, RelatedCountryDefinitionEdit,
    COUNTRY_DEFINITIONS_IMPORT_ID,
};
use country_profiles::{
    materialize_country_profile_edit, verify_imported_country_profiles,
    ImportedCountryProfiles, COUNTRY_PROFILES_IMPORT_ID,
};
use country_visuals::{
    country_visual_project, materialize_country_visual_sprite_edits,
    materialize_country_visual_sprite_removal, verify_imported_country_visuals,
    ImportedCountryVisuals, MaterializedCountryVisualEdit, RelatedCountryVisualEdit,
    COUNTRY_VISUALS_IMPORT_ID,
};
use deployment_targets::{
    capture_target_baselines, index_event_target_bindings, index_scenario_target_bindings,
    verify_target_baselines, DeploymentTargetBaseline,
};
use event_deployment::{collect_event_deployment_inventory, EventDeploymentInventory};
use general_portraits::{
    materialize_edit as materialize_general_portrait_edit,
    verify_imported as verify_imported_general_portraits, GeneralPortraitMutation,
    ImportedGeneralPortraits, GENERAL_PORTRAITS_IMPORT_ID,
};
use interface_assets::{
    materialize_battle_music_edit, materialize_battle_music_removal,
    materialize_battle_music_restore, materialize_main_menu_background_edit,
    materialize_scoped_battle_music_edit, materialize_scoped_battle_music_removal,
    verify_imported_battle_music, verify_imported_main_menu_backgrounds, ImportedBattleMusic,
    ImportedMainMenuBackgrounds, MaterializedBattleMusicEdit, BATTLE_MUSIC_IMPORT_ID,
    MAIN_MENU_BACKGROUNDS_IMPORT_ID,
};
use main_hud::{
    materialize_main_hud_edit, verify_imported_main_hud, ImportedMainHud, MainHudMutation,
    MAIN_HUD_IMPORT_ID,
};
use main_menu_title_atlases::{
    materialize_edit as materialize_main_menu_title_atlas_edit,
    verify_imported as verify_imported_main_menu_title_atlases, ImportedMainMenuTitleAtlases,
    MainMenuTitleAtlasMutation, MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
};
use map_display::{
    materialize_map_display_edit, verify_imported_map_display, ImportedMapDisplay,
    MAP_DISPLAY_IMPORT_ID,
};
use map_object_scale::{
    materialize_map_object_scale_edit, verify_imported_map_object_scale, ImportedMapObjectScale,
    MAP_OBJECT_SCALE_IMPORT_ID,
};
use managed_resources::{
    deployment_relative_path, prepare_registered_resources_with_control, ManagedDeploymentInventory,
    ManagedResourceProviderRegistration, ManagedResourceRegistry,
};
pub use managed_resources::{
    PreparedManagedAudioPreview, PreparedManagedImagePreview, PreparedManagedImagePreviewExport,
};
use medal_rules::{
    materialize_medal_rules_edit, verify_imported_medal_rules, ImportedMedalRules,
    MEDAL_RULES_IMPORT_ID,
};
use semantic_history::{resource_state_map, session_started_payload, SemanticHistoryOperation};
pub use scenario_tax_table::PreparedScenarioTaxTableQuery;
use session_restore::{build_session_overview, prepare_session_restore_with_control};
use string_tables::{
    materialize_string_table_edit, materialize_string_table_key_renames,
    verify_imported_string_tables, ImportedStringTables, STRING_TABLES_IMPORT_ID,
};
use tutorial_commander_references::{
    materialize_identity_rename as materialize_tutorial_commander_identity_rename,
    verify_imported as verify_imported_tutorial_commander_references,
    ImportedTutorialCommanderReferences,
    IMPORT_ID as TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID,
};

const MAX_RASTER_RUNS: usize = 4_096;
const MAX_RASTER_CELLS: usize = 65_536;
const MAP_AREA_MASK_CACHE_DIRECTORY: &str = "map-render-cache";
const MAP_AREA_MASK_CACHE_VERSION: u32 = 5;
const MAP_AREA_MASK_LEGACY_CACHE_VERSION: u32 = 2;
const MAP_AREA_MASK_CACHE_MAX_ENTRIES: usize = 12;
const MAP_AREA_MASK_CACHE_MAX_BYTES: u64 = 256 * 1024 * 1024;
const MAP_AREA_MASK_MAX_BYTES: usize = 128 * 1024 * 1024;
const MAP_AREA_MASK_REGION_MAX_BYTES: usize = 16 * 1024 * 1024;
const SEMANTIC_HISTORY_RESIDENT_PER_STACK: usize = 24;

#[derive(Debug, Clone)]
struct VerifiedWorkingCopyIdentity {
    path: PathBuf,
    sha256: String,
}

#[derive(Debug, Clone)]
struct ImportedPackage {
    source_path: PathBuf,
    source_artifact_sha256: Option<String>,
    working_copy_path: PathBuf,
    verified_working_copy_identity: Option<VerifiedWorkingCopyIdentity>,
    saved_working_copy_path: PathBuf,
    deployed_working_copy_path: PathBuf,
    native_source_cache_verified: bool,
    contract: ProjectArtifactContract,
    maps: BTreeMap<u32, CanonicalMap>,
    viewport_indexes: BTreeMap<u32, ViewportIndex>,
    migration_report: Option<ArtifactMigrationReport>,
}

pub struct PreparedViewportQuery {
    patch: PreparedViewportPatch,
}

pub struct PreparedMapVisualManifest {
    working_copy_path: PathBuf,
    source: PreparedMapVisualSource,
}

pub struct PreparedMapVisualAsset {
    working_copy_path: PathBuf,
    source: PreparedMapVisualSource,
    asset_key: String,
}

enum PreparedMapVisualSource {
    NativeRoot(NativeMapVisualMetadata),
    Retained(adapters::Wc2NativeVisualBackground),
    Wc2WithoutSource(NativeMapVisualMetadata),
}

impl PreparedMapVisualSource {
    fn from_contract(contract: &ProjectArtifactContract, map: &CanonicalMap) -> Result<Self, CommandError> {
        if let ProjectArtifactContract::Wc2(contract) = contract {
            if let Some(source) = contract.prepare_native_visual_background(map)? {
                return Ok(Self::Retained(source));
            }
            return Ok(Self::Wc2WithoutSource(NativeMapVisualMetadata::from(map)));
        }
        Ok(Self::NativeRoot(NativeMapVisualMetadata::from(map)))
    }
}

pub struct PreparedMapAnnotationAsset {
    working_copy_path: PathBuf,
    relative_path: String,
}

pub struct PreparedMapVisualAreaMask {
    cache_root: PathBuf,
    working_copy_path: PathBuf,
    verified_working_copy_sha256: Option<String>,
    map: NativeMapVisualGeometry,
    region: Option<MapVisualAreaMaskRegion>,
    cache_only: bool,
    prefetched: Option<std::thread::JoinHandle<Result<(), CommandError>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MapAreaMaskPrefetchKey {
    import_id: String,
    working_copy_path: PathBuf,
    verified_working_copy_sha256: Option<String>,
    map_id: u32,
    map_width: u32,
    map_height: u32,
}

pub(crate) struct MapAreaMaskPrefetch {
    key: MapAreaMaskPrefetchKey,
    task: std::thread::JoinHandle<Result<(), CommandError>>,
}

fn take_map_area_mask_prefetch(
    slot: &mut Option<MapAreaMaskPrefetch>,
    expected_key: &MapAreaMaskPrefetchKey,
) -> Option<std::thread::JoinHandle<Result<(), CommandError>>> {
    let prefetch = slot.take()?;
    if prefetch.key == *expected_key {
        return Some(prefetch.task);
    }
    #[cfg(debug_assertions)]
    eprintln!(
        "[map-area-mask-prefetch] discarded stale import={} map={} expected-import={} expected-map={}",
        prefetch.key.import_id,
        prefetch.key.map_id,
        expected_key.import_id,
        expected_key.map_id
    );
    None
}

pub struct PreparedCountryVisualAtlasTexture {
    working_copy_path: PathBuf,
    contract: adapters::CountryVisualResourceContract,
    descriptor_file: String,
}

#[derive(Debug, Clone)]
pub struct SimulationResourceOverlay {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub remove: bool,
}

impl PreparedViewportQuery {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        self.patch.encode()
    }
}

impl PreparedMapVisualManifest {
    pub fn run(self) -> Result<MapVisualManifest, CommandError> {
        match self.source {
            PreparedMapVisualSource::NativeRoot(map) => inspect_native_map_visual_manifest(&self.working_copy_path, &map),
            PreparedMapVisualSource::Retained(source) => source.manifest(),
            PreparedMapVisualSource::Wc2WithoutSource(map) => Ok(MapVisualManifest {
                display_bounds: None,
                texture_dimensions: Default::default(),
                map_id: map.map_id,
                width: map.width,
                height: map.height,
                overview: None,
                background_tiles: Vec::new(),
                area_atlases: Vec::new(),
                retained_background: None,
            }),
        }
    }
}

impl PreparedMapVisualAsset {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        match self.source {
            PreparedMapVisualSource::NativeRoot(map) => read_native_map_visual_asset(&self.working_copy_path, &map, &self.asset_key),
            PreparedMapVisualSource::Retained(source) => source.read_asset(&self.working_copy_path, &self.asset_key),
            PreparedMapVisualSource::Wc2WithoutSource(_) => Err(CommandError::new(
                "WC2_NATIVE_VISUAL_ASSET_UNKNOWN",
                "当前 WC2 地图未声明原生视觉来源，不能读取根目录视觉资源",
                false,
            )),
        }
    }
}

impl PreparedMapAnnotationAsset {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        let path = self.working_copy_path.join(&self.relative_path);
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            CommandError::new(
                "MAP_ANNOTATION_ASSET_READ_FAILED",
                format!("无法读取地图图标素材：{error}"),
                true,
            )
        })?;
        if metadata.file_type().is_symlink()
            || !metadata.is_file()
            || metadata.len() == 0
            || metadata.len() > 16 * 1024 * 1024
        {
            return Err(CommandError::new(
                "MAP_ANNOTATION_ASSET_READ_FAILED",
                "地图图标素材不是有效的受控普通文件",
                false,
            ));
        }
        let canonical_root = fs::canonicalize(&self.working_copy_path).map_err(|error| {
            CommandError::new(
                "MAP_ANNOTATION_ASSET_READ_FAILED",
                format!("无法解析地图工作副本：{error}"),
                true,
            )
        })?;
        let canonical_path = fs::canonicalize(&path).map_err(|error| {
            CommandError::new(
                "MAP_ANNOTATION_ASSET_READ_FAILED",
                format!("无法解析地图图标素材：{error}"),
                true,
            )
        })?;
        if !canonical_path.starts_with(canonical_root) {
            return Err(CommandError::new(
                "MAP_ANNOTATION_ASSET_READ_FAILED",
                "地图图标素材越过受控工作副本目录",
                false,
            ));
        }
        fs::read(canonical_path).map_err(|error| {
            CommandError::new(
                "MAP_ANNOTATION_ASSET_READ_FAILED",
                format!("无法读取地图图标素材：{error}"),
                true,
            )
        })
    }
}

impl PreparedMapVisualAreaMask {
    pub fn run(mut self) -> Result<Vec<u8>, CommandError> {
        if let Some(prefetched) = self.prefetched.take() {
            #[cfg(debug_assertions)]
            let wait_started = std::time::Instant::now();
            match prefetched.join() {
                Ok(Ok(())) => {
                    #[cfg(debug_assertions)]
                    eprintln!(
                        "[map-area-mask-prefetch] cache-ready wait={}ms",
                        wait_started.elapsed().as_millis()
                    );
                }
                Ok(Err(_error)) => {
                    #[cfg(debug_assertions)]
                    eprintln!(
                        "[map-area-mask-prefetch] unavailable code={} wait={}ms",
                        _error.code,
                        wait_started.elapsed().as_millis()
                    );
                }
                Err(_) => {
                    #[cfg(debug_assertions)]
                    eprintln!(
                        "[map-area-mask-prefetch] worker-panicked wait={}ms",
                        wait_started.elapsed().as_millis()
                    );
                }
            }
        }
        self.run_direct()
    }

    fn run_direct(self) -> Result<Vec<u8>, CommandError> {
        if u64::from(self.map.metadata.width) * u64::from(self.map.metadata.height)
            > (MAP_AREA_MASK_MAX_BYTES / 2) as u64
        {
            if let Some(sha256) = self.verified_working_copy_sha256.as_deref() {
                let identity = verified_working_copy_source_identity(sha256)?;
                let cache_key = map_area_mask_cache_path(&self.cache_root, &self.working_copy_path, &self.map, &identity);
                let cache_key = cache_key.to_string_lossy();
                if let Some(region) = self.region.as_ref() {
                    validate_map_area_mask_region(&self.map, region)?;
                    let columns = region.width.div_ceil(region.sample_step) as usize;
                    let rows = region.height.div_ceil(region.sample_step) as usize;
                    let expected_bytes = columns.checked_mul(rows).and_then(|pixels| pixels.checked_mul(2))
                        .ok_or_else(|| CommandError::internal("地图蒙版区域尺寸溢出"))?;
                    let region_path = map_area_mask_region_cache_path(&self.cache_root, &cache_key, region);
                    if let Ok(Some(bytes)) = read_cached_map_area_mask(&region_path, expected_bytes) {
                        return Ok(bytes);
                    }
                    let bytes = adapters::render_cached_native_map_area_mask_region(&self.working_copy_path, &self.map, region, &cache_key)?;
                    if let Err(error) = write_cached_map_area_mask(&self.cache_root, &region_path, &bytes) {
                        eprintln!("[map-area-mask-cache] region-write-unavailable code={}", error.code);
                    }
                    return Ok(bytes);
                }
                if self.cache_only {
                    adapters::prepare_native_map_area_mask_cache(&self.working_copy_path, &self.map, &cache_key)?;
                    return Ok(Vec::new());
                }
            }
            if let Some(region) = self.region.as_ref() {
                validate_map_area_mask_region(&self.map, region)?;
                return render_native_map_visual_area_mask_region(
                    &self.working_copy_path,
                    &self.map,
                    region,
                );
            }
            
            if self.cache_only {
                return Ok(Vec::new());
            }
        }
        #[cfg(debug_assertions)]
        let request_started = std::time::Instant::now();
        #[cfg(debug_assertions)]
        let identity_started = std::time::Instant::now();
        let (source_identity, _source_kind) = match self.verified_working_copy_sha256.as_deref() {
            Some(sha256) => (
                verified_working_copy_source_identity(sha256)?,
                "verified-working-copy",
            ),
            None => (
                native_map_visual_area_source_identity(
                    &self.working_copy_path,
                    &self.map.metadata,
                )?,
                "visual",
            ),
        };
        #[cfg(debug_assertions)]
        eprintln!(
            "[map-area-mask-cache] source-identity kind={_source_kind} elapsed={}ms",
            identity_started.elapsed().as_millis()
        );
        let cache_path = map_area_mask_cache_path(
            &self.cache_root,
            &self.working_copy_path,
            &self.map,
            &source_identity,
        );
        let expected_bytes = map_area_mask_byte_length(&self.map)?;
        if let Some(region) = self.region.as_ref() {
            validate_map_area_mask_region(&self.map, region)?;
        }
        #[cfg(debug_assertions)]
        let cache_read_started = std::time::Instant::now();
        let cached = if self.cache_only {
            validate_cached_map_area_mask(&cache_path, expected_bytes)
                .map(|valid| valid.then(Vec::new))
        } else {
            read_cached_map_area_mask_response(
                &cache_path,
                expected_bytes,
                self.map.metadata.width,
                self.region.as_ref(),
            )
        };
        match cached {
            Ok(Some(bytes)) => {
                #[cfg(debug_assertions)]
                eprintln!(
                    "[map-area-mask-cache] hit bytes={} read={}ms total={}ms",
                    bytes.len(),
                    cache_read_started.elapsed().as_millis(),
                    request_started.elapsed().as_millis()
                );
                return Ok(bytes);
            }
            Ok(None) => {}
            Err(_error) => {
                #[cfg(debug_assertions)]
                eprintln!("[map-area-mask-cache] rejected code={}", _error.code);
            }
        }

        if self.verified_working_copy_sha256.is_some() && !self.map.wrap_x {
            let legacy_identity =
                native_map_visual_area_source_identity(
                    &self.working_copy_path,
                    &self.map.metadata,
                )?;
            let legacy_cache_path = map_area_mask_cache_path_for_version(
                &self.cache_root,
                &self.working_copy_path,
                &self.map,
                MAP_AREA_MASK_LEGACY_CACHE_VERSION,
                &legacy_identity,
            );
            if let Ok(Some(bytes)) = read_cached_map_area_mask(&legacy_cache_path, expected_bytes) {
                if let Err(_error) =
                    write_cached_map_area_mask(&self.cache_root, &cache_path, &bytes)
                {
                    #[cfg(debug_assertions)]
                    eprintln!(
                        "[map-area-mask-cache] migration-write-unavailable code={}",
                        _error.code
                    );
                }
                #[cfg(debug_assertions)]
                eprintln!(
                    "[map-area-mask-cache] migrated v{}-to-v{} bytes={} total={}ms",
                    MAP_AREA_MASK_LEGACY_CACHE_VERSION,
                    MAP_AREA_MASK_CACHE_VERSION,
                    bytes.len(),
                    request_started.elapsed().as_millis()
                );
                return if self.cache_only {
                    Ok(Vec::new())
                } else {
                    map_area_mask_response(bytes, self.map.metadata.width, self.region.as_ref())
                };
            }
        }

        let bytes = render_native_map_visual_area_mask(&self.working_copy_path, &self.map)?;
        if let Err(_error) = write_cached_map_area_mask(&self.cache_root, &cache_path, &bytes) {
            #[cfg(debug_assertions)]
            eprintln!(
                "[map-area-mask-cache] write-unavailable code={}",
                _error.code
            );
        }
        if self.cache_only {
            Ok(Vec::new())
        } else {
            map_area_mask_response(bytes, self.map.metadata.width, self.region.as_ref())
        }
    }
}

fn spawn_map_area_mask_prefetch(
    cache_root: PathBuf,
    imported_packages: &BTreeMap<String, ImportedPackage>,
    active_map_id: u32,
) -> Option<MapAreaMaskPrefetch> {
    let (import_id, imported) = imported_packages
        .iter()
        .find(|(_, imported)| imported.maps.contains_key(&active_map_id))?;
    spawn_package_map_area_mask_prefetch(cache_root, import_id, imported, active_map_id)
}

fn spawn_package_map_area_mask_prefetch(
    cache_root: PathBuf,
    import_id: &str,
    imported: &ImportedPackage,
    active_map_id: u32,
) -> Option<MapAreaMaskPrefetch> {
    let map = imported.maps.get(&active_map_id)?;
    let verified_working_copy_sha256 = imported
        .verified_working_copy_identity
        .as_ref()
        .filter(|identity| identity.path == imported.working_copy_path)
        .map(|identity| identity.sha256.clone());
    let key = MapAreaMaskPrefetchKey {
        import_id: import_id.to_owned(),
        working_copy_path: imported.working_copy_path.clone(),
        verified_working_copy_sha256: verified_working_copy_sha256.clone(),
        map_id: map.map_id,
        map_width: map.width,
        map_height: map.height,
    };
    
    
    let mut sample_step = 16u32;
    while u64::from(map.width.div_ceil(sample_step)) * u64::from(map.height.div_ceil(sample_step)) * 2
        > MAP_AREA_MASK_REGION_MAX_BYTES as u64 {
        sample_step *= 2;
    }
    let prepared = PreparedMapVisualAreaMask {
        cache_root,
        working_copy_path: imported.working_copy_path.clone(),
        verified_working_copy_sha256,
        map: NativeMapVisualGeometry::from(map),
        region: Some(MapVisualAreaMaskRegion {
            left: 0, top: 0, width: map.width, height: map.height, sample_step,
        }),
        cache_only: false,
        prefetched: None,
    };
    let task = match std::thread::Builder::new()
        .name("map-area-mask-prefetch".into())
        .spawn(move || prepared.run_direct().map(drop))
    {
        Ok(task) => task,
        Err(_error) => {
            #[cfg(debug_assertions)]
            eprintln!("[map-area-mask-prefetch] spawn-unavailable error={_error}");
            return None;
        }
    };
    #[cfg(debug_assertions)]
    eprintln!(
        "[map-area-mask-prefetch] started import={} map={}",
        key.import_id, key.map_id
    );
    Some(MapAreaMaskPrefetch { key, task })
}

fn map_area_mask_byte_length(map: &NativeMapVisualGeometry) -> Result<usize, CommandError> {
    usize::try_from(map.metadata.width)
        .ok()
        .and_then(|width| {
            usize::try_from(map.metadata.height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(2))
        .filter(|bytes| *bytes <= MAP_AREA_MASK_MAX_BYTES)
        .ok_or_else(|| {
            CommandError::new(
                "MAP_AREA_MASK_TOO_LARGE",
                "地图真实地块蒙版超过 128 MiB 安全上限",
                false,
            )
        })
}

fn validate_map_area_mask_region(
    map: &NativeMapVisualGeometry,
    region: &MapVisualAreaMaskRegion,
) -> Result<usize, CommandError> {
    let right = region.left.checked_add(region.width);
    let bottom = region.top.checked_add(region.height);
    let bytes = map_area_mask_sampled_dimension(region.width, region.sample_step)
        .and_then(|width| {
            map_area_mask_sampled_dimension(region.height, region.sample_step)
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(2));
    if region.width == 0
        || region.height == 0
        || region.sample_step == 0
        || !region.sample_step.is_power_of_two()
        || region.sample_step > 16
        || right.is_none_or(|value| value > map.metadata.width)
        || bottom.is_none_or(|value| value > map.metadata.height)
        || bytes.is_none_or(|value| value > MAP_AREA_MASK_REGION_MAX_BYTES)
    {
        return Err(CommandError::new(
            "MAP_AREA_MASK_REGION_INVALID",
            "地图真实地块蒙版区域无效或超过 16 MiB 响应上限",
            false,
        ));
    }
    Ok(bytes.unwrap_or_default())
}

fn map_area_mask_sampled_dimension(length: u32, sample_step: u32) -> Option<usize> {
    if length == 0 || sample_step == 0 {
        return None;
    }
    usize::try_from((length - 1) / sample_step + 1).ok()
}

fn map_area_mask_response(
    bytes: Vec<u8>,
    map_width: u32,
    region: Option<&MapVisualAreaMaskRegion>,
) -> Result<Vec<u8>, CommandError> {
    let Some(region) = region else {
        return Ok(bytes);
    };
    let sampled_width = map_area_mask_sampled_dimension(region.width, region.sample_step)
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域宽度无效"))?;
    let sampled_height = map_area_mask_sampled_dimension(region.height, region.sample_step)
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域高度无效"))?;
    let response_bytes = sampled_width
        .checked_mul(sampled_height)
        .and_then(|pixels| pixels.checked_mul(2))
        .ok_or_else(|| {
            CommandError::new(
                "MAP_AREA_MASK_REGION_INVALID",
                "地图真实地块蒙版区域尺寸溢出",
                false,
            )
        })?;
    let source_stride = usize::try_from(map_width)
        .ok()
        .and_then(|width| width.checked_mul(2))
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版行跨度溢出"))?;
    let target_stride = sampled_width
        .checked_mul(2)
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域行跨度溢出"))?;
    let left_bytes = usize::try_from(region.left)
        .ok()
        .and_then(|left| left.checked_mul(2))
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域偏移溢出"))?;
    let top = usize::try_from(region.top)
        .map_err(|_| CommandError::internal("地图真实地块蒙版区域偏移溢出"))?;
    let mut response = vec![0u8; response_bytes];
    let sample_step = usize::try_from(region.sample_step)
        .map_err(|_| CommandError::internal("地图真实地块蒙版采样步长溢出"))?;
    for target_y in 0..sampled_height {
        let source_start = target_y
            .checked_mul(sample_step)
            .and_then(|row| top.checked_add(row))
            .and_then(|value| value.checked_mul(source_stride))
            .and_then(|value| value.checked_add(left_bytes))
            .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域偏移溢出"))?;
        let target_start = target_y * target_stride;
        if sample_step == 1 {
            let source_end = source_start
                .checked_add(target_stride)
                .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域偏移溢出"))?;
            response[target_start..target_start + target_stride]
                .copy_from_slice(bytes.get(source_start..source_end).ok_or_else(|| {
                    CommandError::internal("地图真实地块蒙版缓存尺寸与区域不一致")
                })?);
            continue;
        }
        for target_x in 0..sampled_width {
            let source = source_start
                .checked_add(target_x * sample_step * 2)
                .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域偏移溢出"))?;
            let target = target_start + target_x * 2;
            response[target..target + 2]
                .copy_from_slice(bytes.get(source..source + 2).ok_or_else(|| {
                    CommandError::internal("地图真实地块蒙版缓存尺寸与区域不一致")
                })?);
        }
    }
    Ok(response)
}

#[cfg(test)]
mod loading_cache_tests;

fn map_area_mask_region_cache_path(cache_root: &Path, source_key: &str, region: &MapVisualAreaMaskRegion) -> PathBuf {
    let mut digest = Sha256::new();
    digest.update(source_key.as_bytes());
    for value in [region.left, region.top, region.width, region.height, region.sample_step] {
        digest.update(value.to_le_bytes());
    }
    cache_root.join(format!("area-mask-v5-region1-{:x}.rg16", digest.finalize()))
}

fn map_area_mask_cache_path(
    cache_root: &Path,
    working_copy_path: &Path,
    map: &NativeMapVisualGeometry,
    source_identity: &[u8; 32],
) -> PathBuf {
    map_area_mask_cache_path_for_version(
        cache_root,
        working_copy_path,
        map,
        MAP_AREA_MASK_CACHE_VERSION,
        source_identity,
    )
}

fn map_area_mask_cache_path_for_version(
    cache_root: &Path,
    working_copy_path: &Path,
    map: &NativeMapVisualGeometry,
    version: u32,
    source_identity: &[u8; 32],
) -> PathBuf {
    let mut digest = Sha256::new();
    digest.update(b"conquering-editor-map-area-mask");
    digest.update(version.to_le_bytes());
    digest.update(working_copy_path.to_string_lossy().as_bytes());
    digest.update(map.metadata.map_id.to_le_bytes());
    digest.update(map.metadata.width.to_le_bytes());
    digest.update(map.metadata.height.to_le_bytes());
    if version >= 5 {
        digest.update([u8::from(map.wrap_x)]);
    }
    digest.update(source_identity);
    for (area_id, bounds) in &map.area_bounds {
        digest.update(area_id.to_le_bytes());
        digest.update(bounds.x.to_bits().to_le_bytes());
        digest.update(bounds.y.to_bits().to_le_bytes());
        digest.update(bounds.width.to_bits().to_le_bytes());
        digest.update(bounds.height.to_bits().to_le_bytes());
    }
    let identity = format!("{:x}", digest.finalize());
    cache_root.join(format!("area-mask-v{version}-{identity}.rg16"))
}

fn verified_working_copy_source_identity(sha256: &str) -> Result<[u8; 32], CommandError> {
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(CommandError::internal(
            "已验证地图工作副本的 SHA-256 身份无效",
        ));
    }
    let mut digest = Sha256::new();
    digest.update(b"conquering-editor-map-area-mask-working-copy");
    digest.update(sha256.to_ascii_lowercase().as_bytes());
    Ok(digest.finalize().into())
}

fn read_cached_map_area_mask(
    cache_path: &Path,
    expected_bytes: usize,
) -> Result<Option<Vec<u8>>, CommandError> {
    let Some(expected_sha256) = read_cached_map_area_mask_checksum(cache_path, expected_bytes)?
    else {
        return Ok(None);
    };
    let bytes = fs::read(cache_path)
        .map_err(|error| map_area_mask_cache_error("无法读取地图蒙版缓存", error))?;
    if sha256_hex(&bytes) != expected_sha256 {
        return Ok(None);
    }
    Ok(Some(bytes))
}

fn read_cached_map_area_mask_response(
    cache_path: &Path,
    expected_bytes: usize,
    map_width: u32,
    region: Option<&MapVisualAreaMaskRegion>,
) -> Result<Option<Vec<u8>>, CommandError> {
    let Some(region) = region else {
        return read_cached_map_area_mask(cache_path, expected_bytes);
    };
    let Some(expected_sha256) = read_cached_map_area_mask_checksum(cache_path, expected_bytes)?
    else {
        return Ok(None);
    };
    let sampled_width = map_area_mask_sampled_dimension(region.width, region.sample_step)
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域宽度无效"))?;
    let sampled_height = map_area_mask_sampled_dimension(region.height, region.sample_step)
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域高度无效"))?;
    let response_bytes = sampled_width
        .checked_mul(sampled_height)
        .and_then(|pixels| pixels.checked_mul(2))
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域尺寸溢出"))?;
    let source_stride = usize::try_from(map_width)
        .ok()
        .and_then(|width| width.checked_mul(2))
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版行跨度溢出"))?;
    let target_stride = sampled_width
        .checked_mul(2)
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域行跨度溢出"))?;
    let left_bytes = usize::try_from(region.left)
        .ok()
        .and_then(|left| left.checked_mul(2))
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版区域偏移溢出"))?;
    let top = usize::try_from(region.top)
        .map_err(|_| CommandError::internal("地图真实地块蒙版区域偏移溢出"))?;
    let source_height = usize::try_from(region.height)
        .map_err(|_| CommandError::internal("地图真实地块蒙版区域高度溢出"))?;
    let sample_step = usize::try_from(region.sample_step)
        .map_err(|_| CommandError::internal("地图真实地块蒙版采样步长溢出"))?;
    let map_height = expected_bytes
        .checked_div(source_stride)
        .ok_or_else(|| CommandError::internal("地图真实地块蒙版高度无效"))?;
    let file = fs::File::open(cache_path)
        .map_err(|error| map_area_mask_cache_error("无法打开地图蒙版缓存", error))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut digest = Sha256::new();
    let mut source_row = vec![0u8; source_stride];
    let mut response = vec![0u8; response_bytes];
    for source_y in 0..map_height {
        reader
            .read_exact(&mut source_row)
            .map_err(|error| map_area_mask_cache_error("无法读取地图蒙版缓存", error))?;
        digest.update(&source_row);
        if source_y < top || source_y >= top + source_height {
            continue;
        }
        let relative_y = source_y - top;
        if relative_y % sample_step != 0 {
            continue;
        }
        let target_start = relative_y / sample_step * target_stride;
        if sample_step == 1 {
            response[target_start..target_start + target_stride].copy_from_slice(
                &source_row[left_bytes..left_bytes + target_stride]
            );
            continue;
        }
        for target_x in 0..sampled_width {
            let source = left_bytes + target_x * sample_step * 2;
            let target = target_start + target_x * 2;
            response[target..target + 2].copy_from_slice(&source_row[source..source + 2]);
        }
    }
    if format!("{:x}", digest.finalize()) != expected_sha256 {
        return Ok(None);
    }
    Ok(Some(response))
}

fn validate_cached_map_area_mask(
    cache_path: &Path,
    expected_bytes: usize,
) -> Result<bool, CommandError> {
    let Some(expected_sha256) = read_cached_map_area_mask_checksum(cache_path, expected_bytes)?
    else {
        return Ok(false);
    };
    let mut file = fs::File::open(cache_path)
        .map_err(|error| map_area_mask_cache_error("无法打开地图蒙版缓存", error))?;
    let mut digest = Sha256::new();
    let mut block = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut block)
            .map_err(|error| map_area_mask_cache_error("无法校验地图蒙版缓存", error))?;
        if read == 0 {
            break;
        }
        digest.update(&block[..read]);
    }
    Ok(format!("{:x}", digest.finalize()) == expected_sha256)
}

fn read_cached_map_area_mask_checksum(
    cache_path: &Path,
    expected_bytes: usize,
) -> Result<Option<String>, CommandError> {
    let checksum_path = cache_path.with_extension("sha256");
    let payload_metadata = match fs::symlink_metadata(cache_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(map_area_mask_cache_error("无法检查地图蒙版缓存", error)),
    };
    let checksum_metadata = match fs::symlink_metadata(&checksum_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(map_area_mask_cache_error("无法检查地图蒙版摘要", error)),
    };
    if payload_metadata.file_type().is_symlink()
        || checksum_metadata.file_type().is_symlink()
        || !payload_metadata.is_file()
        || !checksum_metadata.is_file()
        || payload_metadata.len() != expected_bytes as u64
        || checksum_metadata.len() != 64
    {
        return Ok(None);
    }
    let expected_sha256 = fs::read_to_string(&checksum_path)
        .map_err(|error| map_area_mask_cache_error("无法读取地图蒙版摘要", error))?;
    if !expected_sha256
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Ok(None);
    }
    Ok(Some(expected_sha256))
}

fn write_cached_map_area_mask(
    cache_root: &Path,
    cache_path: &Path,
    bytes: &[u8],
) -> Result<(), CommandError> {
    ensure_map_area_mask_cache_root(cache_root)?;
    let checksum_path = cache_path.with_extension("sha256");
    for path in [cache_path, checksum_path.as_path()] {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                return Err(CommandError::new(
                    "MAP_RENDER_CACHE_UNSAFE",
                    "地图蒙版缓存目标不是普通文件",
                    false,
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(map_area_mask_cache_error("无法检查地图蒙版缓存目标", error));
            }
        }
    }
    let checksum = sha256_hex(bytes);
    write_atomic(cache_path, bytes)?;
    write_atomic(&checksum_path, checksum.as_bytes())?;
    prune_map_area_mask_cache(cache_root, cache_path)
}

fn ensure_map_area_mask_cache_root(cache_root: &Path) -> Result<(), CommandError> {
    fs::create_dir_all(cache_root)
        .map_err(|error| map_area_mask_cache_error("无法创建地图蒙版缓存目录", error))?;
    let metadata = fs::symlink_metadata(cache_root)
        .map_err(|error| map_area_mask_cache_error("无法检查地图蒙版缓存目录", error))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CommandError::new(
            "MAP_RENDER_CACHE_UNSAFE",
            "地图蒙版缓存目录不是普通目录",
            false,
        ));
    }
    Ok(())
}

fn prune_map_area_mask_cache(cache_root: &Path, protected_path: &Path) -> Result<(), CommandError> {
    let directory = fs::read_dir(cache_root)
        .map_err(|error| map_area_mask_cache_error("无法枚举地图蒙版缓存", error))?;
    let mut entries = Vec::new();
    for entry in directory {
        let entry =
            entry.map_err(|error| map_area_mask_cache_error("无法读取地图蒙版缓存条目", error))?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.starts_with("area-mask-v")
            || path.extension().and_then(|value| value.to_str()) != Some("rg16")
        {
            continue;
        }
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| map_area_mask_cache_error("无法检查地图蒙版缓存条目", error))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            continue;
        }
        entries.push((path, metadata.len(), metadata.modified().ok()));
    }
    entries.sort_by_key(|(_, _, modified)| *modified);
    let mut total_bytes = entries.iter().map(|(_, bytes, _)| *bytes).sum::<u64>();
    while entries.len() > MAP_AREA_MASK_CACHE_MAX_ENTRIES
        || total_bytes > MAP_AREA_MASK_CACHE_MAX_BYTES
    {
        let Some(index) = entries
            .iter()
            .position(|(path, _, _)| path != protected_path)
        else {
            break;
        };
        let (path, bytes, _) = entries.remove(index);
        fs::remove_file(&path)
            .map_err(|error| map_area_mask_cache_error("无法清理过期地图蒙版缓存", error))?;
        let checksum_path = path.with_extension("sha256");
        match fs::remove_file(checksum_path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(map_area_mask_cache_error("无法清理过期地图蒙版摘要", error));
            }
        }
        total_bytes = total_bytes.saturating_sub(bytes);
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn map_area_mask_cache_error(context: &str, error: std::io::Error) -> CommandError {
    CommandError::new(
        "MAP_RENDER_CACHE_UNAVAILABLE",
        format!("{context}：{error}"),
        true,
    )
}

impl PreparedCountryVisualAtlasTexture {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        read_country_visual_atlas_texture(
            &self.working_copy_path,
            &self.contract,
            &self.descriptor_file,
        )
    }
}

pub struct PreparedEventAssetPreview {
    working_copy_path: PathBuf,
    asset: EventAssetSummary,
}

pub struct PreparedEventRuntimePreview {
    source_assets_root: PathBuf,
    kind: EventRuntimePreviewKind,
}

pub const DEPLOY_TOTAL_STEPS: u64 = 7;
pub const IMPORT_TOTAL_STEPS: u64 = 5;
pub const EXPORT_TOTAL_STEPS: u64 = 5;
pub const OPEN_PROJECT_TOTAL_STEPS: u64 = 6;
pub const SESSION_RESTORE_TOTAL_STEPS: u64 = 6;

pub fn inspect_build_environment(
    environment_root: &Path,
) -> Result<BuildEnvironmentInspection, CommandError> {
    remake_build::inspect_build_environment(environment_root)
}

pub use remake_build::resolve_build_environment;

pub fn inspect_project_root(root_path: &str) -> Result<String, CommandError> {
    let root = resolve_remake_project_root(root_path)?;
    let _ = ensure_valid_remake_root(&root)?;
    Ok(native_path_string(&root))
}

pub fn inspect_project_map_resources(
    root_path: &str,
) -> Result<ProjectMapResourceState, CommandError> {
    let root = canonical_directory(root_path)?;
    inspect_project_map_resource_state(&root)
}

pub fn validate_project_map_resources(
    root_path: &str,
    expected_fingerprint: &str,
) -> Result<ProjectMapResourceState, CommandError> {
    let root = canonical_directory(root_path)?;
    let before = inspect_project_map_resource_state(&root)?;
    if let Some(issue) = before.issue.as_deref() {
        return Err(CommandError::new("INVALID_MAP_RESOURCES", issue, false).field("rootPath"));
    }
    if !expected_fingerprint.is_empty() && before.fingerprint != expected_fingerprint {
        return Err(CommandError::new(
            "MAP_RESOURCES_CHANGED",
            "地图资源在检测后再次发生变化，请等待外部写入完成后重试",
            true,
        )
        .field("rootPath"));
    }

    let staging = tempfile::Builder::new()
        .prefix("conquering-map-resource-validation-")
        .tempdir()
        .map_err(|error| {
            CommandError::new(
                "MAP_RESOURCE_VALIDATION_FAILED",
                format!("无法创建地图资源校验目录：{error}"),
                true,
            )
        })?;
    
    
    let extracted = extract_native_source(&root, staging.path());
    let after = inspect_project_map_resource_state(&root)?;
    if after.fingerprint != before.fingerprint {
        return Err(CommandError::new(
            "MAP_RESOURCES_CHANGED",
            "地图资源在完整性校验期间发生变化，请等待外部写入完成后重试",
            true,
        )
        .field("rootPath"));
    }
    if let Some(issue) = after.issue.as_deref() {
        return Err(CommandError::new("INVALID_MAP_RESOURCES", issue, false).field("rootPath"));
    }
    extracted?;
    Ok(after)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceOperationProgressUpdate {
    pub phase: &'static str,
    pub completed: u64,
    pub total: u64,
    pub message: &'static str,
    pub message_key: &'static str,
    pub message_params: BTreeMap<String, String>,
    pub cancelable: bool,
}

struct TransactionalOperationControl<'a> {
    total: u64,
    is_canceled: &'a dyn Fn() -> bool,
    begin_commit: &'a dyn Fn() -> bool,
    on_progress: &'a mut dyn FnMut(WorkspaceOperationProgressUpdate),
}

impl TransactionalOperationControl<'_> {
    fn checkpoint(
        &mut self,
        phase: &'static str,
        completed: u64,
        message: &'static str,
        message_key: &'static str,
    ) -> Result<(), CommandError> {
        if (self.is_canceled)() {
            return Err(operation_canceled());
        }
        (self.on_progress)(WorkspaceOperationProgressUpdate {
            phase,
            completed,
            total: self.total,
            message,
            message_key,
            message_params: BTreeMap::new(),
            cancelable: true,
        });
        Ok(())
    }

    fn checkpoint_with_params(
        &mut self,
        phase: &'static str,
        completed: u64,
        message: &'static str,
        message_key: &'static str,
        message_params: BTreeMap<String, String>,
    ) -> Result<(), CommandError> {
        if (self.is_canceled)() {
            return Err(operation_canceled());
        }
        (self.on_progress)(WorkspaceOperationProgressUpdate {
            phase,
            completed,
            total: self.total,
            message,
            message_key,
            message_params,
            cancelable: true,
        });
        Ok(())
    }

    fn enter_commit(
        &mut self,
        phase: &'static str,
        completed: u64,
        message: &'static str,
        message_key: &'static str,
    ) -> Result<(), CommandError> {
        if (self.is_canceled)() || !(self.begin_commit)() {
            return Err(operation_canceled());
        }
        (self.on_progress)(WorkspaceOperationProgressUpdate {
            phase,
            completed,
            total: self.total,
            message,
            message_key,
            message_params: BTreeMap::new(),
            cancelable: false,
        });
        Ok(())
    }

    fn report(
        &mut self,
        phase: &'static str,
        completed: u64,
        message: &'static str,
        message_key: &'static str,
        cancelable: bool,
    ) {
        self.report_with_params(phase, completed, message, message_key, BTreeMap::new(), cancelable);
    }

    fn report_with_params(
        &mut self,
        phase: &'static str,
        completed: u64,
        message: &'static str,
        message_key: &'static str,
        message_params: BTreeMap<String, String>,
        cancelable: bool,
    ) {
        (self.on_progress)(WorkspaceOperationProgressUpdate {
            phase,
            completed,
            total: self.total,
            message,
            message_key,
            message_params,
            cancelable,
        });
    }
}

impl PreparedEventAssetPreview {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        read_verified_scenario_event_asset(&self.working_copy_path, &self.asset)
    }
}

impl PreparedEventRuntimePreview {
    pub fn run(self) -> Result<Vec<u8>, CommandError> {
        match self.kind {
            EventRuntimePreviewKind::PopupBackground => {
                render_source_event_popup_board_preview(&self.source_assets_root)
            }
            EventRuntimePreviewKind::ConfirmButton => {
                render_source_event_popup_confirm_preview(&self.source_assets_root)
            }
        }
    }
}

fn operation_canceled() -> CommandError {
    CommandError::new(
        "OPERATION_CANCELED",
        "操作已取消",
        false,
    )
    .localized("core.command-error.operation-canceled")
}

#[allow(clippy::too_many_arguments)]
fn operation_checkpoint(
    is_canceled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(WorkspaceOperationProgressUpdate),
    phase: &'static str,
    completed: u64,
    total: u64,
    message: &'static str,
    message_key: &'static str,
) -> Result<(), CommandError> {
    if is_canceled() {
        return Err(operation_canceled());
    }
    on_progress(WorkspaceOperationProgressUpdate {
        phase,
        completed,
        total,
        message,
        message_key,
        message_params: BTreeMap::new(),
        cancelable: true,
    });
    Ok(())
}

#[derive(Debug, Clone)]
struct ImportedScenario {
    source_path: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    deployed_working_copy_path: PathBuf,
    source_baseline_sha256: Option<String>,
    contract: ScenarioXmlContract,
    scenario: CanonicalScenario,
    world_wrap_eligibility: ScenarioWorldWrapEligibility,
    area_enable_state: Option<ScenarioAreaEnableState>,
}

#[derive(Debug, Clone)]
struct ScenarioImportBaseline {
    source_path: PathBuf,
    working_copy_path: PathBuf,
    contract: ScenarioXmlContract,
    identity: ScenarioLifecycleIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScenarioStringTableDocumentIdentity {
    file_name: String,
    byte_length: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScenarioStringTablesIdentity {
    complete: bool,
    documents: Vec<ScenarioStringTableDocumentIdentity>,
    missing_file_names: Vec<String>,
}

impl ScenarioStringTablesIdentity {
    fn from_project(project: &CanonicalStringTableProject) -> Self {
        let mut documents = project
            .documents
            .iter()
            .map(|document| ScenarioStringTableDocumentIdentity {
                file_name: document.file_name.clone(),
                byte_length: document.byte_length,
                sha256: document.sha256.clone(),
            })
            .collect::<Vec<_>>();
        documents.sort_by(|left, right| left.file_name.cmp(&right.file_name));
        let mut missing_file_names = project.missing_file_names.clone();
        missing_file_names.sort();
        Self {
            complete: project.complete,
            documents,
            missing_file_names,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScenarioBattleCoverIdentity {
    series: String,
    level: u32,
    asset: Option<domain::CanonicalBattlePresentationCoverAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScenarioBattlePresentationIdentity {
    initialized: bool,
    file: Option<domain::CanonicalBattlePresentationFile>,
    covers: Vec<ScenarioBattleCoverIdentity>,
}

impl ScenarioBattlePresentationIdentity {
    fn from_project(project: &CanonicalBattlePresentationProject) -> Self {
        let mut covers = project
            .battles
            .iter()
            .map(|battle| ScenarioBattleCoverIdentity {
                series: battle.series.clone(),
                level: battle.level,
                asset: battle.cover_asset.clone(),
            })
            .collect::<Vec<_>>();
        covers.sort_by(|left, right| {
            left.series
                .cmp(&right.series)
                .then_with(|| left.level.cmp(&right.level))
        });
        Self {
            initialized: project.initialized,
            file: project.file.clone(),
            covers,
        }
    }
}

#[derive(Debug, Clone)]
struct ScenarioStringTablesBaseline {
    working_copy_path: PathBuf,
    identity: ScenarioStringTablesIdentity,
}

#[derive(Debug, Clone)]
struct ScenarioBattlePresentationBaseline {
    working_copy_path: PathBuf,
    identity: ScenarioBattlePresentationIdentity,
}

#[derive(Debug, Clone)]
struct ScenarioImportSnapshot {
    gameplay: Option<domain::ScenarioGameplayRules>,
    scenario: ScenarioImportBaseline,
    string_tables: Option<ScenarioStringTablesBaseline>,
    battle_presentation: Option<ScenarioBattlePresentationBaseline>,
    conquest_button_png: Option<Vec<u8>>,
    conquest_button_error: Option<String>,
    event_bindings: BTreeMap<String, Option<domain::CanonicalEventScenario>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScenarioLifecycleIdentity {
    scenario_id: String,
    file_name: String,
    mode: domain::CanonicalScenarioMode,
    map_id: u32,
    areas_enable: String,
}

impl ScenarioLifecycleIdentity {
    fn same_resource(&self, other: &Self) -> bool {
        self.scenario_id == other.scenario_id
            && self.file_name == other.file_name
            && self.mode == other.mode
            && self.areas_enable == other.areas_enable
    }

    fn from_scenario(scenario: &CanonicalScenario) -> Result<Self, CommandError> {
        let areas_enable = scenario.areas_enable.clone().ok_or_else(|| {
            CommandError::new(
                "SCENARIO_LIFECYCLE_BLOCKED",
                "场景生命周期要求场景明确引用唯一地块启用 BIN",
                false,
            )
        })?;
        Ok(Self {
            scenario_id: scenario.id.clone(),
            file_name: scenario.file_name.clone(),
            mode: scenario.mode,
            map_id: scenario.map_id,
            areas_enable,
        })
    }

    fn tombstone_metadata(&self) -> BTreeMap<String, String> {
        BTreeMap::from([
            ("scenarioLifecycleVersion".into(), "1".into()),
            ("scenarioId".into(), self.scenario_id.clone()),
            ("fileName".into(), self.file_name.clone()),
            (
                "mode".into(),
                match self.mode {
                    domain::CanonicalScenarioMode::Conquest => "conquest",
                    domain::CanonicalScenarioMode::Battle => "battle",
                }
                .into(),
            ),
            ("mapId".into(), self.map_id.to_string()),
            ("areasEnable".into(), self.areas_enable.clone()),
        ])
    }
}

#[derive(Debug, Clone)]
struct ImportedScenarioTombstone {
    source_path: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    deployed_working_copy_path: PathBuf,
    source_baseline_sha256: Option<String>,
    identity: ScenarioLifecycleIdentity,
}

#[derive(Debug, Clone)]
struct ImportedEventDocument {
    source_path: PathBuf,
    working_copy_path: PathBuf,
    saved_working_copy_path: PathBuf,
    deployed_working_copy_path: PathBuf,
    source_baseline_sha256: Option<String>,
    contract: ScenarioEventsXmlContract,
    document: CanonicalScenarioEvents,
    popup_layout: Option<CanonicalEventPopupLayout>,
}

#[derive(Debug)]
struct EventBundleExportReceipt {
    artifact_path: PathBuf,
    entry_count: u64,
    total_bytes: u64,
    retained_backup: Option<PathBuf>,
}

#[derive(Debug, Clone)]
struct SemanticEdit {
    edit_id: String,
    import_id: String,
    target: SemanticEditTarget,
    before_working_copy_path: PathBuf,
    after_working_copy_path: PathBuf,
}

#[derive(Debug, Clone)]
struct SemanticEditSlot {
    edit_id: String,
    resident: Option<Arc<SemanticEdit>>,
    pinned: bool,
    battle_entry_reference: BattleEntryHistoryReference,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceHistoryEntry {
    pub edit_id: String,
    pub steps_back: usize,
    pub descriptor: serde_json::Value,
    pub affected_entities: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceHistorySnapshot {
    pub revision: u64,
    pub total_undo: usize,
    pub total_redo: usize,
    pub entries: Vec<WorkspaceHistoryEntry>,
}

#[derive(Debug, Clone, Default)]
enum BattleEntryHistoryReference {
    #[default]
    None,
    All,
    Identities(BTreeSet<domain::BattlePresentationIdentity>),
}

impl BattleEntryHistoryReference {
    fn from_identities(identities: BTreeSet<domain::BattlePresentationIdentity>) -> Self {
        if identities.is_empty() {
            Self::None
        } else {
            Self::Identities(identities)
        }
    }

    fn references(&self, identity: &domain::BattlePresentationIdentity) -> bool {
        match self {
            Self::None => false,
            Self::All => true,
            Self::Identities(identities) => identities.contains(identity),
        }
    }
}

impl SemanticEditSlot {
    fn resident(edit: Arc<SemanticEdit>) -> Self {
        let battle_entry_reference = semantic_edit_battle_entry_history_reference(&edit);
        Self {
            edit_id: edit.edit_id.clone(),
            resident: Some(edit),
            pinned: false,
            battle_entry_reference,
        }
    }

    fn restored(
        edit_id: String,
        resident: Option<Arc<SemanticEdit>>,
        battle_entry_reference: BattleEntryHistoryReference,
    ) -> Self {
        Self {
            edit_id,
            resident,
            pinned: false,
            battle_entry_reference,
        }
    }

    fn release(&mut self) {
        if !self.pinned {
            self.resident = None;
        }
    }
}

#[derive(Debug, Clone)]
struct RelatedEventEdit {
    import_id: String,
    before_working_copy_path: PathBuf,
    after_working_copy_path: PathBuf,
    before_contract: ScenarioEventsXmlContract,
    after_contract: ScenarioEventsXmlContract,
    before: Box<CanonicalScenarioEvents>,
    after: Box<CanonicalScenarioEvents>,
    popup_layout: Option<Box<CanonicalEventPopupLayout>>,
}

#[derive(Debug, Clone)]
struct RelatedCountryProfileEdit {
    before_working_copy_path: PathBuf,
    after_working_copy_path: PathBuf,
    before: Box<CanonicalCountryProfileProject>,
    after: Box<CanonicalCountryProfileProject>,
}

#[derive(Debug, Clone)]
enum ScenarioLifecycleVersion {
    Present(Box<ImportedScenario>),
    Absent(Box<ImportedScenarioTombstone>),
}

#[derive(Debug, Clone)]
struct RelatedConquestListLifecycleEdit {
    before: Box<ImportedConquestList>,
    after: Box<ImportedConquestList>,
}

#[derive(Debug, Clone)]
struct RelatedBattlePresentationLifecycleEdit {
    before: Box<ImportedBattlePresentation>,
    after: Box<ImportedBattlePresentation>,
}

#[derive(Debug, Clone)]
struct RelatedBattleEntryAtlasLifecycleEdit {
    before: Box<ImportedBattleEntryAtlases>,
    after: Box<ImportedBattleEntryAtlases>,
}

#[derive(Debug, Clone)]
struct RelatedCampaignCardAtlasLifecycleEdit {
    before: Box<ImportedCampaignCardAtlases>,
    after: Box<ImportedCampaignCardAtlases>,
    before_metadata: campaign_card_composition::CampaignCardMetadataState,
    after_metadata: campaign_card_composition::CampaignCardMetadataState,
}

#[derive(Debug, Clone)]
struct RelatedStringTableLifecycleEdit {
    before: Box<ImportedStringTables>,
    after: Box<ImportedStringTables>,
}

#[derive(Debug, Clone)]
struct RelatedStringTableEdit {
    before_working_copy_path: PathBuf,
    after_working_copy_path: PathBuf,
    before: Box<adapters::StringTableInspection>,
    after: Box<adapters::StringTableInspection>,
}

#[derive(Debug, Clone)]
struct RelatedCommanderPortraitRename {
    before_working_copy_path: PathBuf,
    after_working_copy_path: PathBuf,
    before: Box<adapters::GeneralPortraitInspection>,
    after: Box<adapters::GeneralPortraitInspection>,
}

#[derive(Debug, Clone)]
struct RelatedCommanderScenarioRename {
    import_id: String,
    before_working_copy_path: PathBuf,
    after_working_copy_path: PathBuf,
    before_contract: ScenarioXmlContract,
    after_contract: ScenarioXmlContract,
    before: Box<CanonicalScenario>,
    after: Box<CanonicalScenario>,
}

#[derive(Debug, Clone)]
struct RelatedTutorialCommanderRename {
    before_working_copy_path: PathBuf,
    after_working_copy_path: PathBuf,
    before: Box<adapters::TutorialCommanderReferenceInspection>,
    after: Box<adapters::TutorialCommanderReferenceInspection>,
}

#[derive(Debug, Clone)]
struct RelatedScenarioEventLifecycleEdit {
    import_id: String,
    before: Box<ImportedEventDocument>,
    after: Box<ImportedEventDocument>,
}

struct PreparedRelatedCountryDefinitionRestore {
    target_path: PathBuf,
    target_contracts: CountryDefinitionContracts,
}

struct PreparedRelatedCountryVisualRestore {
    target_path: PathBuf,
    target_contract: adapters::CountryVisualResourceContract,
}

struct PreparedRelatedEventRestore {
    import_id: String,
    target_path: PathBuf,
    target_contract: ScenarioEventsXmlContract,
    inspection: ScenarioEventsXmlInspection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EventTriggerEditIdentity {
    scenario_index: u32,
    event_index: u32,
    event_id: String,
    before: CanonicalEventTriggerRules,
    after: CanonicalEventTriggerRules,
}

#[derive(Debug, Clone)]
enum SemanticEditTarget {
    Map {
        map_id: u32,
        before_contract: Box<ProjectArtifactContract>,
        after_contract: Box<ProjectArtifactContract>,
        dirty_chunks: Vec<DirtyChunk>,
        edit: MapSemanticEditTarget,
    },
    ScenarioLifecycle {
        identity: ScenarioLifecycleIdentity,
        before: ScenarioLifecycleVersion,
        after: ScenarioLifecycleVersion,
        related_conquest_list: Option<Box<RelatedConquestListLifecycleEdit>>,
        related_battle_presentation: Option<Box<RelatedBattlePresentationLifecycleEdit>>,
        related_battle_entry_atlases: Option<Box<RelatedBattleEntryAtlasLifecycleEdit>>,
        related_campaign_card_atlases: Option<Box<RelatedCampaignCardAtlasLifecycleEdit>>,
        related_string_tables: Option<Box<RelatedStringTableLifecycleEdit>>,
        related_events: Option<Box<RelatedScenarioEventLifecycleEdit>>,
        related_gameplay: Option<Box<gameplay_rules::RelatedGameplayEdit>>,
    },
    ScenarioArea {
        related_gameplay: Option<Box<gameplay_rules::RelatedGameplayEdit>>,
        scenario_id: String,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: Box<CanonicalScenarioArea>,
        after: Box<CanonicalScenarioArea>,
    },
    ScenarioAreaEnable {
        scenario_id: String,
        area_id: u32,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: Box<ScenarioAreaEnableState>,
        after: Box<ScenarioAreaEnableState>,
        before_eligibility: ScenarioWorldWrapEligibility,
        after_eligibility: ScenarioWorldWrapEligibility,
    },
    ScenarioAreaBrush {
        scenario_id: String,
        country_id: String,
        area_ids: Box<[u32]>,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before_areas: BTreeMap<u32, Option<CanonicalScenarioArea>>,
        after_areas: BTreeMap<u32, Option<CanonicalScenarioArea>>,
        before_area_enable: Box<ScenarioAreaEnableState>,
        after_area_enable: Box<ScenarioAreaEnableState>,
        before_eligibility: ScenarioWorldWrapEligibility,
        after_eligibility: ScenarioWorldWrapEligibility,
    },
    ScenarioAreaBatch {
        related_gameplay: Option<Box<gameplay_rules::RelatedGameplayEdit>>,
        scenario_id: String,
        operation: ScenarioAreaBatchOperation,
        area_ids: Box<[u32]>,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before_areas: BTreeMap<u32, Option<CanonicalScenarioArea>>,
        after_areas: BTreeMap<u32, Option<CanonicalScenarioArea>>,
        before_area_enable: Box<ScenarioAreaEnableState>,
        after_area_enable: Box<ScenarioAreaEnableState>,
        before_eligibility: ScenarioWorldWrapEligibility,
        after_eligibility: ScenarioWorldWrapEligibility,
    },
    ScenarioDialogues {
        scenario_id: String,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: Box<[CanonicalBattleDialogue]>,
        after: Box<[CanonicalBattleDialogue]>,
        related_string_tables: Option<Box<RelatedStringTableEdit>>,
    },
    ScenarioDiplomacy {
        scenario_id: String,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: Option<Box<CanonicalDiplomacyRules>>,
        after: Option<Box<CanonicalDiplomacyRules>>,
    },
    ScenarioMaintenance {
        scenario_id: String,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: CanonicalScenarioMaintenanceRules,
        after: CanonicalScenarioMaintenanceRules,
        before_inheritance: CanonicalScenarioRuleInheritance,
        after_inheritance: CanonicalScenarioRuleInheritance,
    },
    ScenarioTax {
        scenario_id: String,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: Box<CanonicalScenarioTaxRules>,
        after: Box<CanonicalScenarioTaxRules>,
    },
    ScenarioWorldWrap {
        scenario_id: String,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: bool,
        after: bool,
        before_inheritance: CanonicalScenarioRuleInheritance,
        after_inheritance: CanonicalScenarioRuleInheritance,
        eligibility: ScenarioWorldWrapEligibility,
    },
    ScenarioCountries {
        related_diplomacy: Option<Box<(Option<CanonicalDiplomacyRules>, Option<CanonicalDiplomacyRules>)>>,
        related_gameplay: Option<Box<gameplay_rules::RelatedGameplayEdit>>,
        scenario_id: String,
        before_contract: ScenarioXmlContract,
        after_contract: ScenarioXmlContract,
        before: Box<[CanonicalScenarioCountry]>,
        after: Box<[CanonicalScenarioCountry]>,
        before_areas: Box<[CanonicalScenarioArea]>,
        after_areas: Box<[CanonicalScenarioArea]>,
        affected_country_ids: Box<[String]>,
        related_event: Option<Box<RelatedEventEdit>>,
        related_definitions: Option<Box<RelatedCountryDefinitionEdit>>,
        related_visuals: Option<Box<RelatedCountryVisualEdit>>,
        related_profiles: Option<Box<RelatedCountryProfileEdit>>,
    },
    ArmyDefinitions {
        before_contracts: CountryDefinitionContracts,
        after_contracts: CountryDefinitionContracts,
        before: Box<CanonicalArmyDefinitionCatalog>,
        after: Box<CanonicalArmyDefinitionCatalog>,
        affected: Box<[ArmyDefinitionIdentity]>,
    },
    CardDefinitions {
        before_contracts: CountryDefinitionContracts,
        after_contracts: CountryDefinitionContracts,
        before: Box<CanonicalCardDefinitionCatalog>,
        after: Box<CanonicalCardDefinitionCatalog>,
        affected: Box<[CardDefinitionIdentity]>,
        related_visuals: Option<Box<RelatedCountryVisualEdit>>,
    },
    CardUi {
        before_contract: adapters::CardUiResourceContract,
        after_contract: adapters::CardUiResourceContract,
        before: Box<CanonicalCardUiProject>,
        after: Box<CanonicalCardUiProject>,
    },
    MainHud {
        before_contract: adapters::MainHudResourceContract,
        after_contract: adapters::MainHudResourceContract,
        before: Box<CanonicalMainHudProject>,
        after: Box<CanonicalMainHudProject>,
    },
    MainMenuBackgrounds {
        before: Box<adapters::MainMenuBackgroundInspection>,
        after: Box<adapters::MainMenuBackgroundInspection>,
    },
    MainMenuTitleAtlases {
        before: Box<adapters::MainMenuTitleAtlasInspection>,
        after: Box<adapters::MainMenuTitleAtlasInspection>,
    },
    GeneralPortraits {
        before: Box<adapters::GeneralPortraitInspection>,
        after: Box<adapters::GeneralPortraitInspection>,
    },
    CountryVisuals {
        before: Box<adapters::CountryVisualResourceContract>,
        after: Box<adapters::CountryVisualResourceContract>,
        before_project: Box<CanonicalCountryVisualProject>,
        after_project: Box<CanonicalCountryVisualProject>,
    },
    CommanderDefinitions {
        before: Box<CanonicalCommanderDefinitionProject>,
        after: Box<CanonicalCommanderDefinitionProject>,
    },
    CommanderIdentityRename {
        current_name: String,
        new_name: String,
        before: Box<CanonicalCommanderDefinitionProject>,
        after: Box<CanonicalCommanderDefinitionProject>,
        related_portrait: Box<RelatedCommanderPortraitRename>,
        related_scenarios: Box<[RelatedCommanderScenarioRename]>,
        related_tutorial: Option<Box<RelatedTutorialCommanderRename>>,
        related_string_tables: Option<Box<RelatedStringTableEdit>>,
    },
    CampaignCardAtlases {
        before: Box<adapters::CampaignCardAtlasInspection>,
        after: Box<adapters::CampaignCardAtlasInspection>,
        before_metadata: CampaignCardMetadataState,
        after_metadata: CampaignCardMetadataState,
        related_string_tables: Option<Box<RelatedStringTableEdit>>,
    },
    BattleEntryAtlases {
        before: Box<adapters::BattleEntryAtlasInspection>,
        after: Box<adapters::BattleEntryAtlasInspection>,
    },
    BattlePresentation {
        before: Box<CanonicalBattlePresentationProject>,
        after: Box<CanonicalBattlePresentationProject>,
    },
    ConquestList {
        before: Box<CanonicalConquestListProject>,
        after: Box<CanonicalConquestListProject>,
    },
    BattleMusic {
        before: Box<adapters::BattleMusicInspection>,
        after: Box<adapters::BattleMusicInspection>,
    },
    SoundEffects {
        before: sound_effects::SoundEffectInventory,
        after: sound_effects::SoundEffectInventory,
    },
    GameplayRules { before: Box<domain::GameplayRules>, after: Box<domain::GameplayRules> },
    MapDisplay {
        before: Box<CanonicalMapDisplayProject>,
        after: Box<CanonicalMapDisplayProject>,
    },
    CountryProfiles {
        before: Box<CanonicalCountryProfileProject>,
        after: Box<CanonicalCountryProfileProject>,
        preserve_scenario_alliances: bool,
        related_visuals: Option<Box<RelatedCountryVisualEdit>>,
        related_scenarios: Box<[country_profile_batch::RelatedCountryProfileScenarioEdit]>,
    },
    MapObjectScale {
        before: Box<CanonicalMapObjectScaleProject>,
        after: Box<CanonicalMapObjectScaleProject>,
    },
    AssetLibrary {
        before: Box<adapters::AssetLibraryInspection>,
        after: Box<adapters::AssetLibraryInspection>,
    },
    AppIcons {
        before: Box<adapters::AppIconInspection>,
        after: Box<adapters::AppIconInspection>,
    },
    AppNames {
        before: Box<adapters::AppNameInspection>,
        after: Box<adapters::AppNameInspection>,
    },
    AppBuildIdentity {
        before: Box<adapters::AppBuildIdentityInspection>,
        after: Box<adapters::AppBuildIdentityInspection>,
    },
    MedalRules {
        before: Box<CanonicalMedalRulesProject>,
        after: Box<CanonicalMedalRulesProject>,
    },
    StringTables {
        before_contract: adapters::StringTableResourceContract,
        after_contract: adapters::StringTableResourceContract,
        before: Box<CanonicalStringTableProject>,
        after: Box<CanonicalStringTableProject>,
    },
    EventDocument {
        before_contract: ScenarioEventsXmlContract,
        after_contract: ScenarioEventsXmlContract,
        before: Box<CanonicalScenarioEvents>,
        after: Box<CanonicalScenarioEvents>,
        before_popup_layout: Option<Box<CanonicalEventPopupLayout>>,
        after_popup_layout: Option<Box<CanonicalEventPopupLayout>>,
        affected_asset: Option<String>,
        affected_trigger: Option<Box<EventTriggerEditIdentity>>,
    },
}


enum PreparedViewportUpdate {
    Chunks(ChunkVersionUpdate),
    Raster(RasterIndexUpdate),
    Rebuilt(ViewportIndex),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeployFileMapping {
    source_path: String,
    target_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AssetsDeploymentStateFile {
    relative_path: String,
    bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ScenarioDeploymentInventory {
    import_ids: Vec<String>,
    tombstone_import_ids: Vec<String>,
    state_files: Vec<AssetsDeploymentStateFile>,
    file_names: Vec<String>,
    removed_asset_files: Vec<String>,
    external_target_paths: Vec<String>,
    target_bindings: Vec<ScenarioDeployTargetBinding>,
    blockers: Vec<String>,
    notices: Vec<String>,
}

#[derive(Clone, Copy)]
struct MapDeploymentContext<'a> {
    mappings: &'a [DeployFileMapping],
    target_slot: u32,
    deployed_area_count: u32,
}

#[derive(Clone, Copy)]
enum ResourceDeploymentSourceKind {
    Project(ProjectResourceDeploymentKind),
    Scenario(ScenarioResourceDeploymentKind),
}

enum DeploymentTransaction {
    Directory(DirectoryExchange),
    FileBatch(FileBatchExchange),
}

impl DeploymentTransaction {
    fn staging_root(&self) -> &Path {
        match self {
            Self::Directory(exchange) => exchange.staging_root(),
            Self::FileBatch(exchange) => exchange.staging_root(),
        }
    }

    fn stage_file(&mut self, relative: &Path, bytes: &[u8]) -> Result<(), CommandError> {
        match self {
            Self::Directory(exchange) => exchange.stage_file(relative, bytes),
            Self::FileBatch(exchange) => exchange.stage_file(relative, bytes),
        }
    }

    fn remove_file(&mut self, relative: &Path) -> Result<bool, CommandError> {
        match self {
            Self::Directory(exchange) => exchange.remove_staged_file(relative),
            Self::FileBatch(exchange) => exchange.stage_removal(relative),
        }
    }

    fn commit(self) -> Result<PathBuf, CommandError> {
        match self {
            Self::Directory(exchange) => exchange.commit().map(|result| result.backup_path),
            Self::FileBatch(exchange) => exchange.commit().map(|result| result.backup_path),
        }
    }
}

#[derive(Debug)]
pub struct PreparedRemakeBuild {
    operation_id: String,
    accepted: CommandResult<OperationAccepted>,
    plan: BuildPlan,
    output_directory: Option<PathBuf>,
    mumu_acceptance: Option<MumuAcceptancePlan>,
}

impl PreparedRemakeBuild {
    pub fn operation_id(&self) -> &str {
        &self.operation_id
    }

    pub fn accepted(&self) -> CommandResult<OperationAccepted> {
        self.accepted.clone()
    }

    pub fn total_steps(&self) -> u64 {
        if self.mumu_acceptance.is_some() {
            MUMU_ACCEPTANCE_TOTAL_STEPS
        } else {
            BUILD_TOTAL_STEPS
        }
    }

    pub fn mumu_target_name(&self) -> Option<&str> {
        self.mumu_acceptance
            .as_ref()
            .map(|plan| plan.target().name.as_str())
    }

    pub fn variant_name(&self) -> &'static str {
        self.plan.variant.request_name()
    }

    pub fn target_abi_name(&self) -> &'static str {
        self.plan.target_abi.request_name()
    }

    pub fn run<Cancel, Progress>(
        self,
        is_canceled: Cancel,
        on_progress: Progress,
    ) -> Result<BuildArtifact, CommandError>
    where
        Cancel: Fn() -> bool,
        Progress: FnMut(BuildProgressUpdate),
    {
        let total_steps = self.total_steps();
        let mut on_progress = on_progress;
        let mut outputs =
            remake_build::run_build_plan_with_output(&self.plan, self.output_directory.as_deref(), &is_canceled, |mut update| {
                update.total = total_steps;
                on_progress(update);
            })?;
        if let Some(plan) = &self.mumu_acceptance {
            let receipt = remake_build::run_mumu_acceptance_plan(
                plan,
                outputs.installation_artifact(),
                &is_canceled,
                &mut on_progress,
            ).map_err(|mut error| {
                let details = error.details.get_or_insert_with(|| serde_json::json!({}));
                if let Some(details) = details.as_object_mut() {
                    details.insert("artifactPath".into(), serde_json::json!(outputs.artifact.path.to_string_lossy()));
                }
                error
            })?;
            outputs.artifact.mumu_acceptance = Some(receipt);
        }
        Ok(outputs.artifact)
    }
}

#[derive(Debug)]
pub struct PreparedMumuDeviceDiscovery {
    operation_id: String,
    revision: u64,
    root: PathBuf,
    installation_directory: Option<PathBuf>,
}

pub fn inspect_mumu_installation(directory: &Path) -> Result<MumuDeviceList, CommandError> {
    remake_build::inspect_mumu_installation(directory)
}

impl PreparedMumuDeviceDiscovery {
    pub fn run(self) -> Result<CommandResult<MumuDeviceList>, CommandError> {
        let devices = match self.installation_directory {
            Some(directory) => remake_build::inspect_mumu_installation(&directory)?,
            None => remake_build::discover_mumu_devices(&self.root)?,
        };
        Ok(CommandResult {
            operation_id: self.operation_id,
            revision: self.revision,
            value: devices,
            warnings: Vec::new(),
        })
    }
}

#[derive(Debug, Clone)]
struct SemanticHistoryInterruption {
    operation_id: String,
    message: String,
}

#[derive(Debug, Clone)]
struct WorkingCopyRecoverySnapshot {
    working_copy_root: PathBuf,
    project_root: String,
    pending_batch_adoption_ids: BTreeSet<String>,
}

impl WorkingCopyRecoverySnapshot {
    fn include_checkpoint(overview: &mut WorkingCopyRecoveryOverview, checkpoint: &ProjectSessionCheckpoint) {
        let file_name = format!("{}.json", checkpoint.session_id);
        overview.checkpoint_issues.retain(|issue| issue.field.as_deref()
            .and_then(|field| field.strip_prefix("sessionCheckpoints."))
            .and_then(|path| Path::new(path).file_name())
            != Some(std::ffi::OsStr::new(&file_name)));
        for item in &mut overview.items {
            item.referenced_session_ids.retain(|id| id != &checkpoint.session_id);
            if item.operation_id.as_deref().is_some_and(|id| checkpoint_references_transaction(checkpoint, id)) {
                item.referenced_session_ids.push(checkpoint.session_id.clone());
                item.referenced_session_ids.sort();
                item.referenced_session_ids.dedup();
            }
            item.allowed_actions = recovery_item_actions(&item.status, &item.referenced_session_ids, item.in_use_by_current_session);
        }
    }

    fn build_overview(
        &self,
        revision: u64,
    ) -> Result<WorkingCopyRecoveryOverview, CommandError> {
        let recovery = scan_working_copy_recovery(&self.working_copy_root.join("transactions"))?;
        let checkpoints = scan_project_session_checkpoints(&self.working_copy_root)?;
        let valid_checkpoints = checkpoints
            .valid_checkpoints()
            .filter(|checkpoint| checkpoint.project_root == self.project_root)
            .collect::<Vec<_>>();
        let checkpoint_issues = checkpoints
            .entries
            .iter()
            .filter(|entry| entry.status == ProjectSessionCheckpointStatus::Invalid)
            .map(|entry| {
                let path = entry.path.to_string_lossy().into_owned();
                let mut issue =
                    ValidationIssue::warning("SESSION_CHECKPOINT_INVALID", entry.message.clone())
                        .localized("validation.issue.session-checkpoint-invalid")
                        .message_param("path", &path);
                issue.field = Some(format!("sessionCheckpoints.{path}"));
                issue
            })
            .collect::<Vec<_>>();
        let items = recovery
            .entries
            .into_iter()
            .filter(|entry| entry.status != WorkingCopyRecoveryStatus::Adopted)
            .map(|entry| {
                let entry_id = entry
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "invalid-entry".into());
                let operation_id = entry.operation_id.clone();
                let mut referenced_session_ids = operation_id
                    .as_deref()
                    .map(|operation_id| {
                        valid_checkpoints
                            .iter()
                            .filter(|checkpoint| {
                                checkpoint_references_transaction(checkpoint, operation_id)
                            })
                            .map(|checkpoint| checkpoint.session_id.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                referenced_session_ids.sort();
                referenced_session_ids.dedup();
                let in_use_by_current_session = operation_id.as_deref().is_some_and(|operation_id| {
                    self.pending_batch_adoption_ids.contains(operation_id)
                });
                let status = match entry.status {
                    WorkingCopyRecoveryStatus::PendingPartial => {
                        WorkingCopyRecoveryItemStatus::PendingPartial
                    }
                    WorkingCopyRecoveryStatus::PendingAdoption => {
                        WorkingCopyRecoveryItemStatus::PendingAdoption
                    }
                    WorkingCopyRecoveryStatus::Legacy => WorkingCopyRecoveryItemStatus::Legacy,
                    WorkingCopyRecoveryStatus::Invalid => WorkingCopyRecoveryItemStatus::Invalid,
                    WorkingCopyRecoveryStatus::Adopted => unreachable!(),
                };
                let allowed_actions = recovery_item_actions(&status, &referenced_session_ids, in_use_by_current_session);
                let path = entry.path.to_string_lossy().into_owned();
                let operation_label = operation_id.clone().unwrap_or_else(|| "unknown".into());
                let message_key = match status {
                    WorkingCopyRecoveryItemStatus::PendingPartial => {
                        "core-shell.recovery.item.pending-partial"
                    }
                    WorkingCopyRecoveryItemStatus::PendingAdoption => {
                        "core-shell.recovery.item.pending-adoption"
                    }
                    WorkingCopyRecoveryItemStatus::Legacy => "core-shell.recovery.item.legacy",
                    WorkingCopyRecoveryItemStatus::Invalid => "core-shell.recovery.item.invalid",
                };
                WorkingCopyRecoveryItem {
                    entry_id,
                    operation_id,
                    status,
                    path: path.clone(),
                    message: entry.message,
                    message_key: Some(message_key.into()),
                    message_params: BTreeMap::from([
                        ("operationId".into(), operation_label),
                        ("path".into(), path),
                    ]),
                    referenced_session_ids,
                    in_use_by_current_session,
                    allowed_actions,
                }
            })
            .collect();
        Ok(WorkingCopyRecoveryOverview {
            revision,
            items,
            checkpoint_issues,
        })
    }
}

fn recovery_item_actions(status: &WorkingCopyRecoveryItemStatus, sessions: &[String], in_use: bool) -> Vec<WorkingCopyRecoveryAction> {
    match status {
        WorkingCopyRecoveryItemStatus::PendingAdoption if !sessions.is_empty() => vec![WorkingCopyRecoveryAction::ConfirmAdoption],
        WorkingCopyRecoveryItemStatus::PendingPartial | WorkingCopyRecoveryItemStatus::PendingAdoption | WorkingCopyRecoveryItemStatus::Legacy
            if sessions.is_empty() && !in_use => vec![WorkingCopyRecoveryAction::Quarantine],
        _ => Vec::new(),
    }
}

pub struct PreparedWorkingCopyRecoveryQuery {
    operation_id: String,
    revision: u64,
    snapshot: WorkingCopyRecoverySnapshot,
}

impl PreparedWorkingCopyRecoveryQuery {
    pub fn run(self) -> Result<CommandResult<WorkingCopyRecoveryOverview>, CommandError> {
        Ok(CommandResult {
            operation_id: self.operation_id,
            revision: self.revision,
            value: self.snapshot.build_overview(self.revision)?,
            warnings: Vec::new(),
        })
    }
}

pub struct PreparedProjectSessionsQuery {
    operation_id: String,
    revision: u64,
    working_copy_root: PathBuf,
    project_root: PathBuf,
    current_session_id: Option<String>,
    semantic_history_interruption: Option<SemanticHistoryInterruption>,
}

impl PreparedProjectSessionsQuery {
    pub fn run(self) -> Result<CommandResult<ProjectSessionOverview>, CommandError> {
        let mut overview = build_session_overview(
            &self.working_copy_root,
            &self.project_root,
            self.current_session_id.as_deref(),
            self.revision,
        )?;
        let mut warnings = Vec::new();
        if let Some(interruption) = &self.semantic_history_interruption {
            let issue = semantic_history_interrupted_issue(interruption);
            if let Some(current) = overview.sessions.iter_mut().find(|session| session.current) {
                if !current
                    .issues
                    .iter()
                    .any(|candidate| candidate.code == issue.code)
                {
                    current.issues.push(issue.clone());
                }
                current.can_restore = false;
            }
            warnings.push(issue);
        }
        Ok(CommandResult {
            operation_id: self.operation_id,
            revision: self.revision,
            value: overview,
            warnings,
        })
    }
}

pub struct PreparedDeploymentRecoveryScan {
    operation_id: String,
    revision: u64,
    root: PathBuf,
}

impl PreparedDeploymentRecoveryScan {
    pub fn run(self) -> Result<CommandResult<DeploymentRecoveryOverview>, CommandError> {
        Ok(CommandResult {
            operation_id: self.operation_id,
            revision: self.revision,
            value: build_deployment_recovery_overview(&self.root)?,
            warnings: Vec::new(),
        })
    }
}

#[derive(Debug, Clone)]
struct MapDeploymentBaseline {
    source_tree_sha256: String,
    target_tree_sha256: String,
}

#[derive(Debug, Clone)]
struct StoredDeployPlan {
    public: DeployPlan,
    managed_inventory: ManagedDeploymentInventory,
    deployment_target_baselines: Vec<DeploymentTargetBaseline>,
    map_baseline: Option<MapDeploymentBaseline>,
}

#[derive(Default)]
pub struct WorkspaceService {
    detached_map_exchange: bool,
    working_copy_root: Option<PathBuf>,
    working_copy_lock: Option<WorkingCopyRootLock>,
    session_id: Option<String>,
    root: Option<PathBuf>,
    summary: Option<ProjectSummary>,
    history: History<SemanticEditSlot>,
    semantic_history: Option<SemanticHistoryWriter>,
    semantic_history_resources: BTreeMap<String, ProjectSessionResource>,
    semantic_history_revision: Option<u64>,
    semantic_history_interruption: Option<SemanticHistoryInterruption>,
    imported_packages: BTreeMap<String, ImportedPackage>,
    map_area_mask_prefetch: Option<MapAreaMaskPrefetch>,
    imported_scenarios: BTreeMap<String, ImportedScenario>,
    scenario_import_snapshots: BTreeMap<String, ScenarioImportSnapshot>,
    scenario_tombstones: BTreeMap<String, ImportedScenarioTombstone>,
    imported_event_documents: BTreeMap<String, ImportedEventDocument>,
    imported_battle_entry_candidates: BTreeMap<String, ImportedBattleEntryCandidates>,
    artifact_import_providers: ArtifactImportProviderRegistry,
    managed_resources: ManagedResourceRegistry,
    managed_resource_checkpoint_cache: Option<ManagedResourceCheckpointCache>,
    scenario_resources: Vec<ScenarioResourceDescriptor>,
    scenario_runtime_identity: Option<ScenarioRuntimeIdentityReport>,
    commander_reference_index: Option<CanonicalCommanderReferenceIndex>,
    deploy_plans: BTreeMap<String, StoredDeployPlan>,
    pending_batch_adoptions: BTreeMap<String, WorkingCopyBatch>,
    map_visual_compatibility_jobs: BTreeMap<String, Arc<map_visual_compatibility::PreparedMapVisualCompatibility>>,
}

fn managed_resource_providers() -> [ManagedResourceProviderRegistration; 26] {
    [
        country_definitions::provider_registration(),
        country_profiles::provider_registration(),
        gameplay_rules::provider_registration(),
        country_visuals::provider_registration(),
        card_ui::provider_registration(),
        main_hud::provider_registration(),
        interface_assets::main_menu_background_provider_registration(),
        main_menu_title_atlases::provider_registration(),
        general_portraits::provider_registration(),
        commander_definitions::provider_registration(),
        tutorial_commander_references::provider_registration(),
        campaign_card_atlases::provider_registration(),
        battle_entry_atlases::provider_registration(),
        interface_assets::battle_music_provider_registration(),
        sound_effects::provider_registration(),
        sound_effects::extra_provider_registration(),
        map_display::provider_registration(),
        map_object_scale::provider_registration(),
        asset_library::provider_registration(),
        application_identity::app_icon_provider_registration(),
        application_identity::app_name_provider_registration(),
        application_build_identity::provider_registration(),
        medal_rules::provider_registration(),
        string_tables::provider_registration(),
        battle_presentation::provider_registration(),
        conquest_list::provider_registration(),
    ]
}

fn scenario_identity_blocked_message(report: &ScenarioRuntimeIdentityReport) -> String {
    const DISPLAYED_BLOCKERS: usize = 3;
    if report.blockers.is_empty() {
        return "场景生命周期操作继续阻断：运行时身份报告未达到可操作状态".into();
    }
    let mut message = format!(
        "场景生命周期操作继续阻断：{}",
        report
            .blockers
            .iter()
            .take(DISPLAYED_BLOCKERS)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("；")
    );
    if report.blockers.len() > DISPLAYED_BLOCKERS {
        message.push_str(&format!(
            "；另有 {} 项阻断，请查看身份报告",
            report.blockers.len() - DISPLAYED_BLOCKERS
        ));
    }
    message
}

fn working_copy_recovery_issues(report: WorkingCopyRecoveryReport) -> Vec<ValidationIssue> {
    report
        .entries
        .into_iter()
        .filter_map(|entry| {
            if entry.status == WorkingCopyRecoveryStatus::Adopted {
                return None;
            }
            let operation_id = entry.operation_id.unwrap_or_else(|| "unknown".into());
            let path = entry.path.to_string_lossy().into_owned();
            let (code, message_key, info) = match entry.status {
                WorkingCopyRecoveryStatus::PendingPartial => (
                    "WORKING_COPY_PARTIAL_RECOVERY_PENDING",
                    "validation.issue.working-copy-partial-recovery-pending",
                    false,
                ),
                WorkingCopyRecoveryStatus::PendingAdoption => (
                    "WORKING_COPY_ADOPTION_RECOVERY_PENDING",
                    "validation.issue.working-copy-adoption-recovery-pending",
                    false,
                ),
                WorkingCopyRecoveryStatus::Legacy => (
                    "WORKING_COPY_LEGACY_RECOVERY_ENTRY",
                    "validation.issue.working-copy-legacy-recovery-entry",
                    true,
                ),
                WorkingCopyRecoveryStatus::Invalid => (
                    "WORKING_COPY_INVALID_RECOVERY_ENTRY",
                    "validation.issue.working-copy-invalid-recovery-entry",
                    false,
                ),
                WorkingCopyRecoveryStatus::Adopted => unreachable!(),
            };
            let issue = if info {
                ValidationIssue::info(code, entry.message)
            } else {
                ValidationIssue::warning(code, entry.message)
            };
            let mut issue = issue
                .localized(message_key)
                .message_param("operationId", &operation_id)
                .message_param("path", path);
            issue.field = Some(format!("workingCopyRecovery.{operation_id}"));
            Some(issue)
        })
        .collect()
}

struct ProjectSessionResourceInput<'a> {
    resource_id: &'a str,
    resource_kind: ProjectSessionResourceKind,
    format: String,
    source_path: Option<&'a Path>,
    current_version: &'a Path,
    saved_version: &'a Path,
    deployed_version: &'a Path,
    source_baseline_sha256: Option<&'a str>,
    migration_report: Option<&'a ArtifactMigrationReport>,
}

fn project_session_resource(
    working_copy_root: &Path,
    input: ProjectSessionResourceInput<'_>,
) -> Result<ProjectSessionResource, CommandError> {
    storage::validate_project_session_resource_id(input.resource_id)?;
    let source_path = input
        .source_path
        .map(|path| {
            path.to_str().map(str::to_owned).ok_or_else(|| {
                CommandError::new(
                    "SESSION_CHECKPOINT_FAILED",
                    "资源源路径不是有效 UTF-8，不能写入项目会话检查点",
                    true,
                )
            })
        })
        .transpose()?;
    Ok(ProjectSessionResource {
        resource_id: input.resource_id.to_owned(),
        resource_kind: input.resource_kind,
        format: input.format,
        source_path,
        source_artifact_sha256: None,
        current_version: working_copy_locator(working_copy_root, input.current_version)?,
        saved_version: working_copy_locator(working_copy_root, input.saved_version)?,
        deployed_version: Some(working_copy_locator(
            working_copy_root,
            input.deployed_version,
        )?),
        source_baseline_sha256: input.source_baseline_sha256.map(str::to_owned),
        migration_report: input.migration_report.cloned(),
    })
}

fn session_checkpoint_warning(operation_id: &str, error: CommandError) -> ValidationIssue {
    let mut issue = ValidationIssue::warning(
        "SESSION_CHECKPOINT_WRITE_FAILED",
        format!(
            "业务操作已经完成，但无法持久化项目会话检查点：{}",
            error.message
        ),
    )
    .localized("validation.issue.session-checkpoint-write-failed")
    .message_param("operationId", operation_id);
    issue.field = Some("sessionCheckpoint".into());
    issue
}

fn semantic_history_warning(operation_id: &str, error: CommandError) -> ValidationIssue {
    let mut issue = ValidationIssue::warning(
        "SEMANTIC_HISTORY_WRITE_FAILED",
        format!(
            "业务操作已经完成且工作副本状态已保留，但无法持久化跨重启语义历史：{}；会话检查点结果将独立报告",
            error.message
        ),
    )
    .localized("validation.issue.semantic-history-write-failed")
    .message_param("operationId", operation_id);
    issue.field = Some("semanticHistory".into());
    issue
}

fn semantic_history_interrupted_issue(
    interruption: &SemanticHistoryInterruption,
) -> ValidationIssue {
    let mut issue = ValidationIssue::warning(
        "SEMANTIC_HISTORY_INTERRUPTED",
        format!(
            "跨重启语义历史已在操作 {} 中断：{}；后续操作不会静默跳过该故障",
            interruption.operation_id, interruption.message
        ),
    )
    .localized("validation.issue.semantic-history-interrupted")
    .message_param("operationId", &interruption.operation_id);
    issue.field = Some("semanticHistory".into());
    issue
}

fn adoption_marker_warning(operation_id: &str, error: CommandError) -> ValidationIssue {
    let mut issue = ValidationIssue::warning(
        "WORKING_COPY_ADOPTION_MARKER_FAILED",
        format!(
            "批事务已经提交且会话检查点已持久化，但无法写入恢复接管标记：{}",
            error.message
        ),
    )
    .localized("validation.issue.working-copy-adoption-marker-failed")
    .message_param("operationId", operation_id);
    issue.field = Some(format!("workingCopyRecovery.{operation_id}"));
    issue
}

fn recovery_scan_warning(error: CommandError) -> ValidationIssue {
    let mut issue = ValidationIssue::warning(
        "WORKING_COPY_RECOVERY_SCAN_FAILED",
        format!(
            "工程已经打开，但无法生成工作副本恢复概览：{}",
            error.message
        ),
    )
    .localized("validation.issue.working-copy-recovery-scan-failed");
    issue.field = Some("workingCopyRecovery".into());
    issue
}

fn command_affects_commander_reference_index(command: &EditorCommand) -> bool {
    matches!(
        command,
        EditorCommand::DeleteScenario { .. }
            | EditorCommand::ResetScenarioToImportedSnapshot { .. }
            | EditorCommand::SwitchScenarioMap { .. }
            | EditorCommand::ReplaceScenarioDialogues { .. }
            | EditorCommand::ReplaceScenarioDialoguesAndLocalizations { .. }
            | EditorCommand::PatchStringTableValues { .. }
            | EditorCommand::ApplyScenarioCountryStructure { .. }
            | EditorCommand::PutScenarioCountry { .. }
            | EditorCommand::RemoveScenarioCountry { .. }
            | EditorCommand::ReplaceGeneralPortrait { .. }
            | EditorCommand::AddGeneralPortrait { .. }
            | EditorCommand::ReplaceCommanderDefinition { .. }
            | EditorCommand::AddCommanderDefinition { .. }
            | EditorCommand::RenameCommanderIdentity { .. }
    )
}

fn semantic_edit_affects_commander_reference_index(edit: &SemanticEdit) -> bool {
    matches!(
        &edit.target,
        SemanticEditTarget::ScenarioLifecycle { .. }
            | SemanticEditTarget::ScenarioDialogues { .. }
            | SemanticEditTarget::StringTables { .. }
            | SemanticEditTarget::ScenarioCountries { .. }
            | SemanticEditTarget::GeneralPortraits { .. }
            | SemanticEditTarget::CommanderDefinitions { .. }
            | SemanticEditTarget::CommanderIdentityRename { .. }
    )
}

fn scenario_runtime_identity_updates_for_edit(
    edit: &SemanticEdit,
    report: Option<&domain::ScenarioRuntimeIdentityReport>,
) -> Vec<domain::ScenarioRuntimeIdentityUpdate> {
    if !matches!(&edit.target, SemanticEditTarget::ScenarioLifecycle { .. }) {
        return Vec::new();
    }
    let report = report
        .cloned()
        .expect("场景生命周期恢复器必须在返回前发布运行时身份报告");
    vec![domain::ScenarioRuntimeIdentityUpdate { report }]
}

fn country_flag_sprite_mutations(
    contract: &adapters::CountryVisualResourceContract,
    country_id: &str,
    source_path: &Path,
) -> Result<Vec<CountryVisualSpriteMutation>, CommandError> {
    use adapters::CountryVisualSourceTransform::{CountrySelectButton, MapPoleFlag, Stretch};
    [
        ("flag_hd.xml", "flag", ["flag_de.png", "flag_am.png", "flag_gb.png", "flag_fr.png"], Stretch),
        ("flag.xml", "flag", ["flag_de.png", "flag_am.png", "flag_gb.png", "flag_fr.png"], Stretch),
        ("army_hd.xml", "flag", ["flag_de.png", "flag_am.png", "flag_gb.png", "flag_fr.png"], MapPoleFlag),
        ("selcountry_hd.xml", "button", ["button_de.png", "button_am.png", "button_gb.png", "button_fr.png"], CountrySelectButton),
        ("selcountry_hd.xml", "sflag", ["sflag_de.png", "sflag_am.png", "sflag_gb.png", "sflag_fr.png"], Stretch),
    ].into_iter().filter(|(descriptor, _, _, _)| {
        
        *descriptor != "flag.xml" || contract.atlases.contains_key(*descriptor)
    }).map(|(descriptor, prefix, templates, transform)| {
        country_flag_sprite_mutation(contract, descriptor, &format!("{prefix}_{country_id}.png"),
            &templates, source_path, transform)
    }).collect()
}

fn country_flag_sprite_mutation(
    contract: &adapters::CountryVisualResourceContract,
    descriptor_file: &str,
    sprite_name: &str,
    preferred_templates: &[&str],
    source_path: &Path,
    source_transform: adapters::CountryVisualSourceTransform,
) -> Result<CountryVisualSpriteMutation, CommandError> {
    let atlas = contract.atlases.get(descriptor_file).ok_or_else(|| {
        CommandError::new(
            "INVALID_COUNTRY_VISUAL_TARGET",
            format!("国家旗帜目标 Atlas {descriptor_file} 不存在"),
            false,
        )
    })?;
    let template_sprite_name = if atlas.sprites.contains_key(sprite_name) {
        None
    } else {
        let prefix = sprite_name.split('_').next().unwrap_or_default();
        Some(preferred_templates
            .iter()
            .find(|candidate| atlas.sprites.contains_key(**candidate))
            .map(|candidate| (*candidate).to_owned())
            .or_else(|| {
                atlas
                    .sprites
                    .keys()
                    .find(|candidate| {
                        candidate.starts_with(prefix)
                            && candidate.as_bytes().get(prefix.len()) == Some(&b'_')
                            && candidate.ends_with(".png")
                    })
                    .cloned()
            })
            .ok_or_else(|| {
                CommandError::new(
                    "INVALID_COUNTRY_VISUAL_TARGET",
                    format!("国家旗帜目标 Atlas {descriptor_file} 缺少可复用模板"),
                    false,
                )
            })?)
    };
    Ok(CountryVisualSpriteMutation {
        descriptor_file: descriptor_file.to_owned(),
        sprite_name: sprite_name.to_owned(),
        template_sprite_name,
        source_path: source_path.to_path_buf(),
        width: None,
        height: None,
        reference_x: None,
        reference_y: None,
        source_transform,
    })
}
