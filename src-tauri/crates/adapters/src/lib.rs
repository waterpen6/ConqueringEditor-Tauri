#![recursion_limit = "256"]

use std::path::Path;

mod application_build_identity;
mod application_identity;
mod army_definitions;
mod artifact;
mod asset_library;
mod audio;
mod battle_entry_atlases;
mod battle_presentation;
mod campaign_card_atlases;
mod canonical_map;
mod native_area_tax_extensions;
pub use native_area_tax_extensions::restore_native_area_type_tokens;
pub use artifact::encode_project_area_type_selection;
mod card_definitions;
mod card_ui;
mod commander_definitions;
mod commander_references;
mod conquest_list;
mod country_profiles;
mod gameplay_rules;
pub use gameplay_rules::*;
mod gameplay_migration;
pub use gameplay_migration::*;
mod country_resources;
mod country_visuals;
mod editor_map_sidecar;
pub use editor_map_sidecar::{editor_map_sidecar_name, encode_editor_map_sidecar, encode_editor_map_name_update};
pub use editor_map_sidecar::inspect_editor_map_descriptor;
pub use canonical_map::load_verified_native_package_selected_maps;
pub use native_source::{native_source_report_after_replacement, NativeSourceFileChanges};
pub use editor_map_sidecar::{encode_editor_map_sidecar_with_areas, remap_editor_map_descriptor, restore_editor_map_sidecar};
pub use native_source::{encode_native_map_name_update, read_native_map_names};
pub use native_source::load_map_migration_source;
mod event_popup_layout;
mod general_portraits;
mod interface_assets;
mod main_hud;
mod country_select_content;
pub use country_select_content::{read_country_select_source_content, render_country_select_source_portrait, CountrySelectSourceContent};
mod main_menu_title_atlases;
mod managed_image_preview;
mod map_display;
mod map_object_scale;
mod map_object_placement_migration;
pub use map_object_placement_migration::{migrate_map_object_placements, import_map_object_placements};
mod map_migration;
mod map_history;
mod map_victory_migration;
pub use map_victory_migration::migrate_battlelist_map_targets;
pub use map_history::{MapHistoryManifest, MapHistoryRevision, MapHistoryFile, read_map_history, encode_map_history};
pub use map_migration::{MapAreaMigration, map_geometry_sha256, create_map_roundtrip,
    read_map_roundtrip, validate_map_roundtrip, plan_map_area_migration,
    area_at as migration_area_at, transform_point as migration_transform_point, distribute_map_income};
mod medal_rules;
mod native_atlas_packing;
mod native_adjacency;
pub use native_adjacency::canonicalize_native_adjacency_padding;
mod native_map;
mod native_map_metadata;
mod native_package;
mod native_package_legacy;
mod native_raster;
mod native_source;
mod map_webp;
mod native_visual_source;
mod map_visual_compatibility;
pub use map_visual_compatibility::{map_visual_compatibility_needed, map_visual_compatibility_versions, write_map_visual_compatibility_input,
    prepare_map_visual_compatibility_files, same_authored_files_after_visual_compatibility, MapVisualUpgradeFile, MapVisualUpgradeFiles, MAP_VISUAL_COMPATIBILITY_VERSION};
mod resource_parallel;
mod xml_resource_cleanup;
pub use xml_resource_cleanup::remove_xml_resource_entries;
mod scenario_event_assets;
mod scenario_events_xml;
mod scenario_identity;
mod scenario_runtime;
mod scenario_xml;
mod source_game_ui_preview;
mod string_tables;
mod wc2_presentation;
mod wc2_project;

pub use application_build_identity::{
    runtime_build_contract,
    generate_app_build_identity_update, inspect_app_build_identity, read_app_build_identity_files,
    AppBuildIdentityInspection, AppBuildIdentityStateFile, GeneratedAppBuildIdentity,
    APP_BUILD_IDENTITY_FILES, APP_BUILD_IDENTITY_FORMAT, APP_BUILD_IDENTITY_IMPORT_ID,
};
pub use application_identity::{
    generate_app_icons, generate_app_name_update, generate_app_name_migration, inspect_app_icons, inspect_app_names,
    read_app_icon_files, read_app_name_files, render_app_icon_preview, AppIconInspection,
    AppNameInspection, ApplicationIdentityFileContract, ApplicationIdentityStateFile,
    GeneratedAppIcons, GeneratedAppNames, APP_ICON_FILES, APP_NAME_FILES,
};
pub use army_definitions::{
    encode_army_definition_mutation, inspect_army_definitions, ArmyDefinitionMutation,
    ArmyDefinitionXmlStateFile,
};
pub use artifact::{
    encode_project_annotation_asset_state, encode_project_annotation_state,
    encode_project_area_map_state, encode_project_area_state, encode_project_map_resize_state,
    encode_project_map_wrap_x_state, encode_project_presentation_asset_state,
    encode_project_presentation_state, encode_project_raster_state, encode_project_topology_state,
    extract_project_artifact_archive, inspect_project_artifact_archive,
    inspect_project_artifact_working_copy, inspect_project_presentation_asset,
    load_project_artifact_working_copy, load_verified_project_artifact_working_copy,
    project_artifact_changed_files, refresh_project_artifact_contract, refresh_project_artifact_contract_and_maps,
    refresh_project_artifact_contract_for_map_resize, write_project_artifact_archive,
    ArtifactStateFile, ProjectAnnotationAssetState, ProjectArtifactArchiveInspection,
    ProjectArtifactContract, ProjectPresentationAssetEvidence, ProjectPresentationAssetState,
};
mod map_resize_assets;
mod background_texture;
pub use map_resize_assets::materialize_project_map_resize_assets;
pub use asset_library::{
    inspect_asset_library, mutate_asset_library, migrate_asset_library_contents, read_asset_library_state_files,
    read_frozen_asset_library_item, read_verified_asset_library_item, render_asset_library_image_preview, validate_asset_library_import_request,
    AssetLibraryFileContract, AssetLibraryInspection,
    AssetLibraryStateFile, ASSET_LIBRARY_DIRECTORY, ASSET_LIBRARY_FILES_DIRECTORY,
    ASSET_LIBRARY_MANIFEST, ASSET_LIBRARY_PROTOCOL, MAX_ASSET_LIBRARY_BATCH,
    MAX_ASSET_LIBRARY_ITEMS, MAX_ASSET_LIBRARY_ITEM_BYTES, MAX_ASSET_LIBRARY_TOTAL_BYTES,
};
pub use audio::{inspect_audio, inspect_preview_audio, inspect_mp3, AudioInspection, Mp3FrameInspection, Mp3Inspection};
pub use battle_entry_atlases::{
    generate_battle_entry_atlas_addition_files, generate_battle_entry_atlas_removal_files,
    generate_battle_entry_button_file, generate_battle_entry_title_file, generate_battle_entry_sprite_edit_files,
    generate_battle_entry_title_raster_files, inspect_battle_entry_atlases,
    read_battle_entry_atlas_files, read_battle_entry_candidate_file,
    render_battle_entry_sprite_preview, BattleEntryAtlasAdditionCandidate,
    BattleEntryAtlasFileContract, BattleEntryAtlasInspection, BattleEntryAtlasStateFile,
    BattleEntryCandidateFile, BATTLE_ENTRY_ATLAS_FILES, BATTLE_ENTRY_ATLAS_XML_FILES,
};
pub use battle_presentation::{
    generate_battle_global_rules_update, generate_battle_panel_cover_update,
    generate_battle_presentation_addition, generate_battle_presentation_removal,
    generate_battle_presentation_update, inspect_battle_presentation,
    read_verified_battle_presentation_file, read_verified_battle_presentation_files,
    render_battle_panel_cover_preview, validate_battle_presentation, GeneratedBattleListMutation,
    GeneratedBattlePanelCover, GeneratedBattlePresentation, BATTLE_PANEL_COVER_HEIGHT,
    BATTLE_PANEL_COVER_WIDTH, BATTLE_PRESENTATION_FILE,
};
pub use campaign_card_atlases::{
    generate_campaign_card_complete_image_files, generate_campaign_card_embedded_files,
    generate_campaign_card_managed_text_files, generate_conquest_background_file,
    generate_conquest_button_visual_files, generate_main_menu_element_visual_files,
    inspect_campaign_card_atlases, read_campaign_card_atlas_files,
    render_campaign_card_composition_preview, render_campaign_card_sprite_preview,
    render_conquest_background_preview, render_conquest_button_preview,
    render_main_menu_sprite_preview, CampaignCardAtlasFileContract, CampaignCardAtlasInspection,
    CampaignCardAtlasStateFile, CampaignCardManagedTextInput, CampaignCardPreviewLayer,
    MainMenuPreviewSprite, CAMPAIGN_CARD_ATLAS_FILES, CAMPAIGN_CARD_TIME_RASTER_HEIGHT,
    CAMPAIGN_CARD_TIME_RASTER_WIDTH, CAMPAIGN_CARD_TITLE_RASTER_HEIGHT,
    CAMPAIGN_CARD_TITLE_RASTER_WIDTH, CONQUEST_BUTTON_EXTENDED_ATLAS_FILES,
    MAIN_MENU_AUX_ATLAS_FILES,
};
pub use canonical_map::{
    encode_zero_native_area_tax,
    encode_native_annotation_state, encode_native_area_map_state, encode_native_area_state,
    encode_native_label_state, encode_native_topology_state,
    load_native_package_contract_working_copy, load_native_package_working_copy,
    load_verified_native_package_contract_working_copy, load_verified_native_package_working_copy,
    native_area_binaries_match_geometry, native_area_binary_identity, native_area_binary_matches_geometry,
    validate_native_package_working_copy, NativeAnnotationStateFile,
    NativeAreaBinaryIdentity, NativeAreaStateFiles, NativeLabelStateFile, NativeTopologyStateFiles,
};
pub use card_definitions::{
    encode_card_definition_mutation, inspect_card_definitions, CardDefinitionMutation,
    CardDefinitionXmlStateFile,
};
pub use card_ui::{
    asset_references, card_ui_inspection_fingerprint, card_ui_title_asset_path,
    encode_card_ui_layout_files, generate_transparent_card_ui_title_background,
    inspect_card_ui_resource, inspect_external_card_ui_asset,
    inspect_external_card_ui_title_assets, inspect_generated_card_ui_title_text,
    materialize_original_card_ui_asset, read_card_ui_state_files, render_card_ui_asset_preview,
    render_card_ui_decoration_preview, render_card_ui_title_asset_preview, set_asset_reference,
    validate_card_ui_layout, CardUiExternalAsset, CardUiExternalTitleAssets, CardUiFileContract,
    CardUiInspection, CardUiPreviewDecoration, CardUiResourceContract, CardUiStateFile,
    CARD_UI_BOARD_HEIGHT, CARD_UI_BOARD_WIDTH, CARD_UI_DIRECTORY, CARD_UI_JSON_PATH,
    CARD_UI_TITLE_HEIGHT, CARD_UI_TITLE_MAX_ID, CARD_UI_TITLE_WIDTH, CARD_UI_XML_PATH,
};
pub use commander_definitions::{
    generate_commander_definition_addition, generate_commander_definition_identity_rename,
    generate_commander_definition_update, inspect_commander_definitions,
    read_verified_commander_definition_file, validate_commander_definition,
    GeneratedCommanderDefinitionUpdate, COMMANDER_DEFINITIONS_FILE,
};
pub use commander_references::{
    battle_dialogue_string_key, commander_references_from_scenario,
    encode_scenario_commander_identity_rename, encode_tutorial_commander_identity_rename,
    inspect_scenario_for_commander_references, inspect_tutorial_commander_reference_document,
    inspect_tutorial_commander_references, read_tutorial_commander_reference_state_file,
    GeneratedTutorialCommanderReferenceRename, TutorialCommanderReferenceContract,
    TutorialCommanderReferenceInspection, TutorialCommanderReferenceStateFile,
    TUTORIAL_SCENARIO_FILE,
};
pub use conquest_list::{
    generate_conquest_country_select_style_update, generate_conquest_display_order_update,
    generate_conquest_global_rules_update,
    generate_conquest_list_addition, generate_conquest_list_removal, inspect_conquest_list,
    inspect_conquest_list_for_map_replacement, read_verified_conquest_list_files,
    ConquestListMapReferenceSafety, ConquestListMapReplacementInspection, GeneratedConquestList,
    CONQUEST_LIST_FILE,
};
pub use country_profiles::{
    preserve_scenario_country_profiles,
    inspect_country_profile_reference_ids,
    verify_country_display_names_projection,
    generate_country_display_names, COUNTRY_DISPLAY_NAMES_FILE,
    generate_country_profiles, inspect_country_profiles, read_verified_country_profiles_file,
    GeneratedCountryProfiles, COUNTRY_PROFILES_FILE, MAX_COUNTRY_PROFILES_BYTES,
};
pub use country_resources::{
    encode_country_definition_group, inspect_country_definition_xml,
    inspect_country_resource_inventory, inspect_country_resource_inventory_with_definitions,
    CountryDefinitionGroupMutation, CountryDefinitionKind, CountryDefinitionXmlContract,
    CountryDefinitionXmlStateFile, CountryResourceInventory,
};
pub use country_visuals::{
    canonical_country_visual_project, country_visual_resources_present,
    encode_country_visual_aliases, encode_country_visual_animation_clones,
    generate_country_visual_sprite_removal, generate_country_visual_sprite_update,
    inspect_country_visual_resources,
    inspect_country_visual_resources_for_checkpoint_restore, read_country_visual_atlas_texture,
    read_country_visual_state_files, render_card_visual_composition_preview,
    render_complete_card_visual_preview, render_country_visual_sprite_preview, AtlasSpriteContract,
    CountryVisualAliasMutation, CountryVisualAnimationCloneMutation, CountryVisualAtlasContract,
    CountryVisualFileContract, CountryVisualResourceContract, CountryVisualSourceTransform,
    CountryVisualSpriteMutation, CountryVisualSpriteRemoval, CountryVisualStateFile,
    GeneratedCountryVisualSpriteUpdate,
    CARD_VISUAL_FILES, COUNTRY_VISUAL_CORE_DESCRIPTORS, MEDAL_VISUAL_FILES,
};
pub use event_popup_layout::{
    default_event_popup_layout, encode_event_popup_layout, load_event_popup_layout,
    parse_event_popup_layout, validate_event_popup_layout, EVENT_POPUP_BOARD_HEIGHT,
    EVENT_POPUP_BOARD_WIDTH, EVENT_POPUP_LAYOUT_PATH,
};
pub use general_portraits::{
    general_portrait_reference_file_names,
    general_portrait_inspection_fingerprint, generate_general_portrait_addition,
    generate_general_portrait_identity_rename, generate_general_portrait_update,
    inspect_general_portraits, inspect_general_portraits_for_checkpoint_restore,
    read_general_portrait_state_files, render_general_portrait_preview,
    GeneralPortraitFileContract, GeneralPortraitInspection, GeneralPortraitResourceContract,
    GeneralPortraitStateFile, GeneratedGeneralPortraitAddition, GeneratedGeneralPortraitUpdate,
    GENERAL_PORTRAITS_CONFIG_FILE,
};
pub use interface_assets::{
    encode_battle_music_config, generate_main_menu_backgrounds, inspect_battle_music,
    inspect_external_battle_music, inspect_external_scoped_battle_music,
    inspect_main_menu_backgrounds, inspect_main_menu_backgrounds_for_checkpoint_restore,
    read_battle_music_files, read_battle_music_preview, read_main_menu_background_files,
    read_scoped_battle_music_preview, render_main_menu_background_preview, BattleMusicInspection,
    ExternalBattleMusic, ExternalScopedBattleMusic, GeneratedMainMenuBackgrounds,
    InterfaceAssetFileContract, InterfaceAssetStateFile, MainMenuBackgroundInspection,
    BATTLE_MUSIC_CONFIG_FILE, BATTLE_MUSIC_CUSTOM_DIRECTORY, BATTLE_MUSIC_FILES,
    MAIN_MENU_BACKGROUND_FILES, MAX_BATTLE_MUSIC_BYTES,
};
pub use main_hud::{
    country_content_asset_references, validate_country_content_target,
    asset_references as main_hud_asset_references, default_main_hud_layout,
    encode_main_hud_layout_files, inspect_external_main_hud_asset, inspect_main_hud_resource,
    read_main_hud_state_files, render_main_hud_asset_preview,
    render_victory_result_preview_decoration,
    set_asset_reference as set_main_hud_asset_reference, validate_main_hud_layout,
    MainHudExternalAsset, MainHudFileContract, MainHudInspection, MainHudResourceContract,
    MainHudStateFile, VictoryResultPreviewDecoration, MAIN_HUD_DIRECTORY, MAIN_HUD_JSON_PATH,
    MAIN_HUD_NORMAL_HEIGHT,
    MAIN_HUD_NORMAL_WIDTH, MAIN_HUD_WIDE_HEIGHT, MAIN_HUD_WIDE_WIDTH, MAIN_HUD_XML_PATH,
};
pub use main_menu_title_atlases::{
    generate_main_menu_layout_file, generate_main_menu_title_atlas_files,
    inspect_main_menu_title_atlases, read_main_menu_title_atlas_files,
    render_main_menu_title_atlas_preview, MainMenuTitleAtlasFileContract,
    MainMenuTitleAtlasInspection, MainMenuTitleAtlasStateFile, MAIN_MENU_LAYOUT_PATH,
    MAIN_MENU_TITLE_ATLAS_FILES,
};
pub use map_display::{
    generate_map_display, inspect_map_display, read_verified_map_display_file, GeneratedMapDisplay,
    MAP_DISPLAY_FILE,
};
pub use map_object_scale::{
    patch_map_object_placements,
    generate_map_object_scale_with_visibility,
    generate_map_object_scale, inspect_map_object_scale, read_verified_map_object_scale_file, preserve_map_object_scale_extensions,
    GeneratedMapObjectScale, MAP_OBJECT_SCALE_FILE,
};
pub use medal_rules::{
    copy_medal_rule_extensions, generate_medal_rules, inspect_medal_rules,
    medal_rule_extensions_equal, read_verified_medal_rules_file, validate_medal_rules,
    GeneratedMedalRules, MEDAL_RULES_FILE,
};
pub use native_map::{
    inspect_native_map_visual_manifest, native_map_visual_area_source_identity,
    read_native_map_visual_asset, render_native_map_visual_area_mask,
    render_native_map_visual_area_mask_region, validate_native_map_files,
    prepare_native_map_area_mask_cache, render_cached_native_map_area_mask_region,
    NativeMapVisualGeometry, NativeMapVisualMetadata,
};
pub use native_map_metadata::{remap_native_map_metadata, validate_native_map_metadata_source};
mod native_map_annotations;
pub use native_map_annotations::remap_native_map_annotations;
mod native_zone_atlas;
pub use native_zone_atlas::remap_native_zone_atlas;
pub use native_package::{
    encode_native_package_resize_manifest, extract_native_package_archive,
    extract_native_package_archive_any, inspect_native_package_archive,
    inspect_native_package_archive_any, parse_native_package_manifest_v3,
    probe_native_package_archive, validate_native_package_manifest_v3,
    write_native_package_archive, write_native_package_contract_archive,
    write_native_package_map_selection_archive, write_native_package_map_selection_with_gameplay, NativePackageArchiveInspection,
    NativePackageArchiveSummary, NativePackageContract, NativePackageFileInventoryV3,
    NativePackageManifestV3, NativePackageMapCompatibilityV4, NativePackageMapManifestV3,
    NativePackageMapSelectionWrite, NativePackageRuntimeVisualsModeV4, NativePackageWriteSummary,
};
pub use native_package_legacy::NativePackageLegacyManifest;
pub use native_raster::{
    encode_native_map_resize_state, encode_native_raster_state, native_map_requires_scaled_visuals, NativeRasterAtlasStateFile,
    NativeRasterStateFiles,
};
pub use native_source::{
    encode_native_map_list_for_manifests, encode_native_map_list_update, extract_native_source,
    extract_native_source_with_progress, native_source_matches_migration_report, native_source_report_after_append,
    native_source_report_requires_overview_upgrade, native_source_report_supports_fast_restore,
    render_native_map_overview, upgrade_native_source_report, NativeSourceImport,
    NativeSourceProgress, NativeSourceProgressPhase,
};
pub use scenario_event_assets::{
    event_asset_path, inspect_scenario_event_assets, normalize_event_asset_path,
    read_external_scenario_event_asset, read_verified_scenario_event_asset,
};
pub use scenario_events_xml::{
    encode_migrated_event_scenarios,
    encode_disabled_map_events,
    encode_event_scenario_removal_batch,
    encode_event_removal_batch,
    encode_event_country_reference_rename, encode_event_scenario_append_batch,
    encode_event_scenario_state, encode_event_trigger_state, event_scenario_matches_state,
    inspect_scenario_events_xml, is_scenario_events_xml_file_name,
    load_scenario_events_xml_working_copy, load_verified_scenario_events_xml_inspection,
    load_verified_scenario_events_xml_working_copy, parse_event_trigger_rules,
    parse_scenario_events_xml, refresh_scenario_events_xml_contract,
    scenario_events_source_fingerprint, validate_event_scenario_shape,
    validate_event_trigger_rules, ScenarioEventsXmlContract, ScenarioEventsXmlInspection,
    ScenarioEventsXmlStateFile, SCENARIO_EVENTS_FILE_NAME,
};
pub use scenario_identity::inspect_scenario_runtime_identity;
pub use scenario_runtime::{
    scenario_runtime_dependency_names,
    encode_scenario_area_enable_state, encode_scenario_area_enable_states,
    inspect_scenario_area_enable_state_file, inspect_scenario_runtime, read_scenario_map_area_evidence,
    read_scenario_runtime_state_files, ScenarioMapAreaEvidence, ScenarioRuntimeEvidenceContract,
    ScenarioRuntimeFileContract, ScenarioRuntimeInspection, ScenarioRuntimeStateFile,
};
pub use scenario_xml::{
    encode_migrated_scenario,
    encode_legacy_reference_migration,
    encode_scenario_map_switch, encode_scenario_map_reset,
    encode_legacy_scenario_map_reset, encode_detached_tutorial_commands,
    encode_scenario_area_state, encode_scenario_areas_state,
    encode_scenario_country_alliance_state, encode_scenario_country_reassignment_removal,
    encode_scenario_country_removal, encode_scenario_country_state, encode_scenario_countries_state,
    encode_scenario_dialogues_state, encode_scenario_diplomacy_state,
    encode_scenario_maintenance_state, encode_scenario_tax_state, encode_scenario_world_wrap_state,
    generate_scenario_template_v1, inspect_conquest_country_bindings_xml,
    inspect_legacy_map_scenario_xml, inspect_legacy_tutorial_script_xml, inspect_scenario_xml,
    inspect_scenario_profile_countries,
    inspect_scenario_xml_for_map_compatibility, is_legacy_map_scenario_file_name,
    is_legacy_tutorial_script_file_name, is_scenario_xml_file_name, load_scenario_xml_working_copy,
    load_verified_scenario_xml_inspection, load_verified_scenario_xml_working_copy,
    validate_scenario_army_morale,
    normalize_scenario_area_for_xml, parse_scenario_xml, refresh_scenario_xml_contract,
    scenario_owned_source_fingerprint,
    validate_battle_dialogues, validate_scenario_area, validate_scenario_country,
    validate_scenario_diplomacy, validate_scenario_maintenance, validate_scenario_tax_rules,
    GeneratedScenarioTemplate, LegacyMapScenarioInspection, ScenarioXmlContract,
    ScenarioXmlInspection, ScenarioXmlStateFile, SCENARIO_TEMPLATE_VERSION,
};
pub use source_game_ui_preview::{
    render_source_battle_intro_board_preview, render_source_battle_intro_confirm_preview,
    render_source_battle_panel_map_preview, render_source_battle_panel_marker_preview,
    render_source_event_popup_board_preview, render_source_event_popup_confirm_preview,
};
pub use string_tables::{
    encode_string_table_key_renames, encode_string_table_removals, encode_string_table_updates,
    inspect_string_tables, read_string_table_state_files, string_table_file_name,
    EncodedStringTableUpdates, StringTableFileIdentity, StringTableInspection,
    StringTableResourceContract, StringTableStateFile, STRING_TABLE_FILE_IDENTITIES,
};
pub use wc2_presentation::{
    encode_wc2_presentation_state, validate_map_presentation,
    validate_wc2_presentation_edit_support, Wc2PresentationStateFile,
};
pub use wc2_project::{
    encode_wc2_area_state, encode_wc2_map_resize_state, encode_wc2_map_wrap_x_state,
    encode_wc2_raster_state, encode_wc2_topology_state, extract_wc2_project_archive,
    inspect_wc2_project_archive, load_verified_wc2_project_working_copy,
    load_wc2_project_working_copy, refresh_wc2_project_contract,
    refresh_wc2_project_contract_for_map_resize, validate_wc2_project_working_copy,
    wc2_raster_edit_blocker, write_wc2_project_archive, Wc2AreaStateFile, Wc2MapWrapXStateFile,
    Wc2ProjectArchiveInspection, Wc2ProjectContract, Wc2ProjectMapDescriptor, Wc2RasterStateFiles,
    Wc2TopologyStateFile, Wc2NativeVisualBackground,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactKind {
    Wc2Project,
    NativePackage,
    NativeLooseFile,
    ScenarioXml,
    ScenarioEventsXml,
    RemakeProject,
    Unknown,
}

pub fn detect_artifact(path: &Path) -> ArtifactKind {
    if path.is_dir()
        && path.join("gradlew.bat").is_file()
        && path.join("app/build.gradle").is_file()
    {
        return ArtifactKind::RemakeProject;
    }
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(is_scenario_events_xml_file_name)
    {
        return ArtifactKind::ScenarioEventsXml;
    }
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(is_scenario_xml_file_name)
    {
        return ArtifactKind::ScenarioXml;
    }
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("wc2map") => ArtifactKind::Wc2Project,
        Some("zip") => ArtifactKind::NativePackage,
        Some("bin") | Some("raw") | Some("xml") => ArtifactKind::NativeLooseFile,
        _ => ArtifactKind::Unknown,
    }
}
