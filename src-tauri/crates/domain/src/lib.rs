use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

mod canonical_application_build_identity;
mod canonical_application_identity;
mod canonical_army;
mod canonical_asset_library;
mod canonical_battle_entry_atlases;
mod canonical_battle_presentation;
mod canonical_campaign_cards;
mod canonical_card;
mod canonical_card_ui;
mod canonical_commander_definitions;
mod canonical_commander_references;
mod canonical_conquest_list;
mod canonical_country_profiles;
mod canonical_country_visuals;
mod canonical_events;
mod canonical_general_portraits;
mod canonical_interface_assets;
mod canonical_main_hud;
mod canonical_main_menu_title;
mod canonical_map;
mod map_migration;
pub use map_migration::*;
mod canonical_map_display;
mod canonical_map_object_scale;
mod canonical_medal_rules;
mod canonical_presentation;
mod canonical_scenario;
mod canonical_string_tables;
mod scenario_lifecycle;
mod scenario_runtime_identity;
mod scenario_tax_table;

pub use canonical_application_build_identity::*;
pub use canonical_application_identity::*;
pub use canonical_army::*;
pub use canonical_asset_library::*;
pub use canonical_battle_entry_atlases::*;
pub use canonical_battle_presentation::*;
pub use canonical_campaign_cards::*;
pub use canonical_card::*;
pub use canonical_card_ui::*;
pub use canonical_commander_definitions::*;
pub use canonical_commander_references::*;
pub use canonical_conquest_list::*;
pub use canonical_country_profiles::*;
mod gameplay_rules;
pub use gameplay_rules::*;
pub use canonical_country_visuals::*;
pub use canonical_events::*;
pub use canonical_general_portraits::*;
pub use canonical_interface_assets::*;
pub use canonical_main_hud::*;
pub use canonical_main_menu_title::*;
pub use canonical_map::*;
pub use canonical_map_display::*;
pub use canonical_map_object_scale::*;
pub use canonical_medal_rules::*;
pub use canonical_presentation::*;
pub use canonical_scenario::*;
pub use canonical_string_tables::*;
pub use scenario_lifecycle::*;
pub use scenario_runtime_identity::*;
pub use scenario_tax_table::*;

pub const API_VERSION: u16 = 1;
pub type ProjectRevision = u64;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandEnvelope<T> {
    pub api_version: u16,
    pub operation_id: String,
    pub expected_revision: Option<u64>,
    pub payload: T,
}

impl<T> CommandEnvelope<T> {
    pub fn validate_api_version(&self) -> Result<(), CommandError> {
        if self.api_version != API_VERSION {
            return Err(CommandError::new(
                "UNSUPPORTED_API_VERSION",
                format!("不支持的 API 版本 {}", self.api_version),
                false,
            )
            .localized("core.command-error.unsupported-api-version")
            .message_param("actual", self.api_version)
            .message_param("expected", API_VERSION)
            .field("apiVersion"));
        }
        validate_operation_id(&self.operation_id)?;
        Ok(())
    }
}

pub fn validate_operation_id(value: &str) -> Result<(), CommandError> {
    if value.is_empty()
        || value.len() > 72
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(CommandError::new(
            "INVALID_COMMAND",
            "操作 ID 必须为 1 到 72 位 ASCII 字母、数字、连字符或下划线",
            false,
        )
        .localized("core.command-error.invalid-operation-id")
        .field("operationId"));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandResult<T> {
    pub operation_id: String,
    pub revision: u64,
    pub value: T,
    pub warnings: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_key: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub message_params: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl CommandError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            message_key: None,
            message_params: BTreeMap::new(),
            field: None,
            retryable,
            details: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("INTERNAL_ERROR", message, true).localized("core.command-error.internal")
    }

    pub fn localized(mut self, message_key: impl Into<String>) -> Self {
        self.message_key = Some(message_key.into());
        self
    }

    pub fn message_param(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.message_params.insert(name.into(), value.to_string());
        self
    }

    pub fn field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }

    pub fn details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub code: String,
    pub level: IssueLevel,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_key: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub message_params: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

impl ValidationIssue {
    pub fn info(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            level: IssueLevel::Info,
            message: message.into(),
            message_key: None,
            message_params: BTreeMap::new(),
            field: None,
        }
    }

    pub fn warning(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            level: IssueLevel::Warning,
            message: message.into(),
            message_key: None,
            message_params: BTreeMap::new(),
            field: None,
        }
    }

    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            level: IssueLevel::Error,
            message: message.into(),
            message_key: None,
            message_params: BTreeMap::new(),
            field: None,
        }
    }

    pub fn localized(mut self, message_key: impl Into<String>) -> Self {
        self.message_key = Some(message_key.into());
        self
    }

    pub fn message_param(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.message_params.insert(name.into(), value.to_string());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IssueLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenProjectPayload {
    pub root_path: String,
    #[serde(default)]
    pub fresh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportArtifactPayload {
    pub artifact_path: String,
    pub format_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactFileMigration {
    pub source_path: String,
    pub target_path: String,
    pub operation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactMigrationReport {
    pub protocol: String,
    pub source_kind: String,
    pub source_root: String,
    pub source_fingerprint: String,
    pub selected_files: Vec<String>,
    pub generated_files: Vec<String>,
    pub converted_files: Vec<ArtifactFileMigration>,
    pub ignored_file_count: usize,
    pub ignored_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManagedImagePreviewPayload {
    pub resource_id: String,
    pub selector: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportManagedImagePreviewPayload {
    pub resource_id: String,
    pub selector: Value,
    pub target_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManagedAudioPreviewPayload {
    pub resource_id: String,
    pub selector: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapVisualManifestPayload {
    pub import_id: String,
    pub map_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapAreaAnchorPayload {
    pub import_id: String,
    pub map_id: u32,
    pub area_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapVisualAreaMaskRegion {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub sample_step: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapVisualAreaMaskPayload {
    pub import_id: String,
    pub map_id: u32,
    pub region: MapVisualAreaMaskRegion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapVisualAssetPayload {
    pub import_id: String,
    pub map_id: u32,
    pub asset_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapAnnotationAssetPayload {
    pub import_id: String,
    pub map_id: u32,
    pub asset_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountryVisualAtlasTexturePayload {
    pub descriptor_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapVisualBackgroundTile {
    pub asset_key: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub texture_x: u32,
    pub texture_y: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapVisualAreaFrame {
    pub area_id: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub reference_x: i32,
    pub reference_y: i32,
    #[serde(default = "default_map_visual_scale_units")]
    pub render_scale_units: u64,
}

pub const MAP_VISUAL_SCALE_UNITS: u64 = 100_000_000;

fn default_map_visual_scale_units() -> u64 { MAP_VISUAL_SCALE_UNITS }

impl MapVisualAreaFrame {
    pub fn render_scale(&self) -> f64 {
        self.render_scale_units as f64 / MAP_VISUAL_SCALE_UNITS as f64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapVisualAreaAtlas {
    pub asset_key: String,
    pub frames: Vec<MapVisualAreaFrame>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapVisualOverview {
    pub asset_key: String,
    pub pixel_width: u32,
    pub pixel_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapVisualManifest {
    pub map_id: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_bounds: Option<[u32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overview: Option<MapVisualOverview>,
    pub background_tiles: Vec<MapVisualBackgroundTile>,
    pub area_atlases: Vec<MapVisualAreaAtlas>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texture_dimensions: BTreeMap<String, [u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retained_background: Option<MapVisualRetainedBackground>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapVisualRetainedBackground {
    pub source_identity: String,
    pub baked_label_ids: Vec<String>,
    pub baked_annotation_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventAssetPreviewPayload {
    pub import_id: String,
    pub relative_path: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum EventRuntimePreviewKind {
    PopupBackground,
    ConfirmButton,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventRuntimePreviewPayload {
    pub import_id: String,
    pub kind: EventRuntimePreviewKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub import_id: String,
    pub artifact_path: String,
    pub artifact_kind: String,
    pub working_copy_path: String,
    pub map_ids: Vec<u32>,
    pub grid_sizes: Vec<u8>,
    pub map_count: usize,
    pub maps: Vec<ImportedMapSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<CanonicalScenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_world_wrap_eligibility: Option<ScenarioWorldWrapEligibility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_area_enable_state: Option<ScenarioAreaEnableState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_events: Option<CanonicalScenarioEvents>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_assets: Vec<EventAssetSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_popup_layout: Option<CanonicalEventPopupLayout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_report: Option<ArtifactMigrationReport>,
    pub capabilities: Vec<CapabilityEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportedMapSummary {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub movement_rules: BTreeMap<u32, AreaMovementRules>,
    pub map_id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub grid_size: u8,
    pub area_count: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub adjacency: BTreeMap<u32, Vec<u32>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_edges: Vec<CanonicalBlockedEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub one_way_edges: Vec<CanonicalDirectedEdge>,
    #[serde(default)]
    pub wrap_x: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<CanonicalMapPresentation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annotations: Vec<CanonicalAnnotation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annotation_assets: Vec<CanonicalAnnotationAsset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<CapabilityEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MapResizeUpdate {
    pub import_id: String,
    pub map: ImportedMapSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub revision: u64,
    pub name: String,
    pub root_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_project_version: Option<String>,
    pub mode: ProjectMode,
    pub active_scenario: String,
    pub active_map_id: u32,
    pub map_count: usize,
    pub area_count: u32,
    pub country_count: usize,
    pub army_count: usize,
    pub dirty: bool,
    #[serde(default)]
    pub dirty_import_ids: Vec<String>,
    #[serde(default)]
    pub pending_deployment_import_ids: Vec<String>,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMapResourceState {
    pub root_path: String,
    pub fingerprint: String,
    pub file_count: usize,
    pub total_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectMode {
    Conquest,
    Campaign,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioCountryResourceSummary {
    pub country: CanonicalScenarioCountry,
    pub area_count: usize,
    pub army_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioResourceDescriptor {
    pub resource_id: String,
    pub relative_path: String,
    pub artifact_path: String,
    pub file_name: String,
    pub mode: CanonicalScenarioMode,
    #[serde(default)]
    pub countries: Vec<ScenarioCountryResourceSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_preview: Option<ScenarioCatalogPreview>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioCatalogPreview {
    pub scenario: ScenarioCatalogSummary,
    pub world_wrap_eligibility: ScenarioWorldWrapEligibility,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioCatalogSummary {
    pub file_name: String,
    pub map_id: u32,
    pub world_wrap: bool,
    pub rule_inheritance: CanonicalScenarioRuleInheritance,
    pub maintenance: CanonicalScenarioMaintenanceRules,
    pub area_count: usize,
    pub army_labels: BTreeMap<String, String>,
}

impl From<&CanonicalScenario> for ScenarioCatalogSummary {
    fn from(scenario: &CanonicalScenario) -> Self {
        let mut army_labels = BTreeMap::new();
        for army in scenario.areas.values().flat_map(|area| &area.armies) {
            army_labels.entry(army.instance_id.clone()).or_insert_with(|| {
                army.display_name.as_ref().filter(|name| !name.is_empty())
                    .unwrap_or(&army.unit_type).clone()
            });
        }
        Self {
            file_name: scenario.file_name.clone(),
            map_id: scenario.map_id,
            world_wrap: scenario.world_wrap,
            rule_inheritance: scenario.rule_inheritance,
            maintenance: scenario.maintenance.clone(),
            area_count: scenario.areas.len(),
            army_labels,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioEventsResourceDescriptor {
    pub resource_id: String,
    pub relative_path: String,
    pub artifact_path: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManagedProjectResourceDescriptor {
    pub resource_id: String,
    pub import_id: String,
    pub kind: String,
    pub format: String,
    pub file_names: Vec<String>,
    #[serde(default = "default_true")]
    pub exportable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_blocked_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_blocked_reason_key: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeployTargetScope {
    #[default]
    Assets,
    Main,
    App,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeploymentRecoveryKind {
    FileBatch,
    Directory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectOpenResult {
    pub summary: ProjectSummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_map_resource_state: Option<ProjectMapResourceState>,
    #[serde(default)]
    pub scenario_resources: Vec<ScenarioResourceDescriptor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_events_resource: Option<ScenarioEventsResourceDescriptor>,
    #[serde(default)]
    pub managed_resources: Vec<ManagedProjectResourceDescriptor>,
    #[serde(default)]
    pub cached_artifacts: Vec<ImportPreview>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub army_definitions: Option<CanonicalArmyDefinitionCatalog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_definitions: Option<CanonicalCardDefinitionCatalog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_ui: Option<CanonicalCardUiProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_hud: Option<CanonicalMainHudProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_menu_backgrounds: Option<CanonicalMainMenuBackgroundProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_menu_title_atlases: Option<CanonicalMainMenuTitleAtlasProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub general_portraits: Option<CanonicalGeneralPortraitProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_visuals: Option<CanonicalCountryVisualProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_profiles: Option<CanonicalCountryProfileProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gameplay_rules: Option<GameplayRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commander_definitions: Option<CanonicalCommanderDefinitionProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commander_reference_index: Option<CanonicalCommanderReferenceIndex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_card_atlases: Option<CanonicalCampaignCardAtlasProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_entry_atlases: Option<CanonicalBattleEntryAtlasProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_presentation: Option<CanonicalBattlePresentationProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conquest_list: Option<CanonicalConquestListProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_runtime_identity: Option<ScenarioRuntimeIdentityReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_music: Option<CanonicalBattleMusicProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_display: Option<CanonicalMapDisplayProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_object_scale: Option<CanonicalMapObjectScaleProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_library: Option<CanonicalAssetLibraryProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_icons: Option<CanonicalAppIconProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_names: Option<CanonicalAppNameProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_build_identity: Option<CanonicalAppBuildIdentityProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medal_rules: Option<CanonicalMedalRulesProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_tables: Option<CanonicalStringTableProject>,
    pub recovery: WorkingCopyRecoveryOverview,
    pub deployment_recovery: DeploymentRecoveryOverview,
    pub capabilities: Vec<CapabilityEntry>,
    pub warnings: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSessionDescriptor {
    pub session_id: String,
    pub revision: ProjectRevision,
    pub updated_at_unix_ms: u64,
    pub resource_count: usize,
    pub history_event_count: usize,
    pub current: bool,
    pub can_restore: bool,
    #[serde(default)]
    pub issues: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSessionOverview {
    pub revision: ProjectRevision,
    #[serde(default)]
    pub sessions: Vec<ProjectSessionDescriptor>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RestoreProjectSessionPayload {
    pub session_id: String,
    pub confirm_replace_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSessionRestoreResult {
    pub summary: ProjectSummary,
    #[serde(default)]
    pub imported_artifacts: Vec<ImportPreview>,
    #[serde(default)]
    pub scenario_resources: Vec<ScenarioResourceDescriptor>,
    #[serde(default)]
    pub managed_resources: Vec<ManagedProjectResourceDescriptor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub army_definitions: Option<CanonicalArmyDefinitionCatalog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_definitions: Option<CanonicalCardDefinitionCatalog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_ui: Option<CanonicalCardUiProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_hud: Option<CanonicalMainHudProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_menu_backgrounds: Option<CanonicalMainMenuBackgroundProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_menu_title_atlases: Option<CanonicalMainMenuTitleAtlasProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub general_portraits: Option<CanonicalGeneralPortraitProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_visuals: Option<CanonicalCountryVisualProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_profiles: Option<CanonicalCountryProfileProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gameplay_rules: Option<GameplayRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commander_definitions: Option<CanonicalCommanderDefinitionProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commander_reference_index: Option<CanonicalCommanderReferenceIndex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_card_atlases: Option<CanonicalCampaignCardAtlasProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_entry_atlases: Option<CanonicalBattleEntryAtlasProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_presentation: Option<CanonicalBattlePresentationProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conquest_list: Option<CanonicalConquestListProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_runtime_identity: Option<ScenarioRuntimeIdentityReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_music: Option<CanonicalBattleMusicProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_display: Option<CanonicalMapDisplayProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_object_scale: Option<CanonicalMapObjectScaleProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_library: Option<CanonicalAssetLibraryProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_icons: Option<CanonicalAppIconProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_names: Option<CanonicalAppNameProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_build_identity: Option<CanonicalAppBuildIdentityProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medal_rules: Option<CanonicalMedalRulesProject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_tables: Option<CanonicalStringTableProject>,
    pub recovered_undo_count: usize,
    pub recovered_redo_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WorkingCopyRecoveryItemStatus {
    PendingPartial,
    PendingAdoption,
    Legacy,
    Invalid,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WorkingCopyRecoveryAction {
    ConfirmAdoption,
    Quarantine,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkingCopyRecoveryItem {
    pub entry_id: String,
    pub operation_id: Option<String>,
    pub status: WorkingCopyRecoveryItemStatus,
    pub path: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_key: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub message_params: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub referenced_session_ids: Vec<String>,
    #[serde(default)]
    pub in_use_by_current_session: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_actions: Vec<WorkingCopyRecoveryAction>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkingCopyRecoveryOverview {
    pub revision: ProjectRevision,
    #[serde(default)]
    pub items: Vec<WorkingCopyRecoveryItem>,
    #[serde(default)]
    pub checkpoint_issues: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolveWorkingCopyRecoveryPayload {
    pub entry_id: String,
    pub action: WorkingCopyRecoveryAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScanDeploymentRecoveryPayload {
    pub root_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecoverDeploymentPayload {
    pub root_path: String,
    pub transaction_operation_id: String,
    pub transaction_kind: DeploymentRecoveryKind,
    pub target_scope: DeployTargetScope,
    pub manifest_sha256: String,
    pub confirm_recovery: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentRecoveryItem {
    pub operation_id: String,
    pub transaction_path: String,
    pub target_root: String,
    pub transaction_kind: DeploymentRecoveryKind,
    pub target_scope: DeployTargetScope,
    pub state: String,
    pub file_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_sha256: Option<String>,
    pub recoverable: bool,
    pub requires_attention: bool,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentRecoveryOverview {
    pub root_path: String,
    #[serde(default)]
    pub entries: Vec<DeploymentRecoveryItem>,
    pub requires_attention: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentRecoveryReceipt {
    pub transaction_operation_id: String,
    pub transaction_kind: DeploymentRecoveryKind,
    pub target_scope: DeployTargetScope,
    pub restored_file_count: usize,
    pub manifest_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentRecoveryReloadError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentRecoveryResult {
    pub receipt: DeploymentRecoveryReceipt,
    pub overview: DeploymentRecoveryOverview,
    pub reload_attempted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reloaded_project: Option<ProjectOpenResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reload_error: Option<DeploymentRecoveryReloadError>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityEntry {
    pub capability: String,
    pub status: CapabilityStatus,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CapabilityStatus {
    Supported,
    Migrated,
    Preserved,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirtyChunk {
    pub map_id: u32,
    pub chunk_x: i32,
    pub chunk_y: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AreaPropertyPatch {
    pub entry_cost: Option<AreaEntryCostPatch>,
    pub name: Option<String>,
    pub color: Option<String>,
    pub uses_global_color: Option<bool>,
    pub terrain: Option<CanonicalTerrain>,
    pub area_type: Option<CanonicalAreaType>,
    pub tax: Option<i32>,
    pub industry: Option<i32>,
    pub bounds: Option<CanonicalRect>,
    pub anchors: Option<CanonicalAreaAnchors>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AreaEntryCostPatch {
    pub from_area_id: u32,
    pub cost: Option<u16>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RasterCellRun {
    pub start: u32,
    pub length: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterCellChange {
    pub index: u32,
    pub before: i16,
    pub after: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountryCreationScenarioTarget {
    pub import_id: String,
    pub scenario_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_from: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountryVisualReferenceAlignment {
    #[serde(rename = "visibleCenterX")]
    VisibleCenterX,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountryVisualSpriteSourceKind {
    #[serde(rename = "file")]
    File,
    
    #[serde(rename = "currentSprite")]
    CurrentSprite,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum EditorCommand {
    SaveCheckpoint,
    SaveImportCheckpoint {
        #[serde(rename = "importId")]
        import_id: String,
    },
    UpdateArea {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "areaId")]
        area_id: u32,
        patch: AreaPropertyPatch,
    },
    SetAreaLink {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "fromAreaId")]
        from_area_id: u32,
        #[serde(rename = "toAreaId")]
        to_area_id: u32,
        mode: Option<AreaPassageMode>,
    },
    SetAreaPassage {
        #[serde(rename = "importId", alias = "import_id")]
        import_id: String,
        #[serde(rename = "mapId", alias = "map_id")]
        map_id: u32,
        #[serde(rename = "fromAreaId", alias = "from_area_id")]
        from_area_id: u32,
        #[serde(rename = "toAreaId", alias = "to_area_id")]
        to_area_id: u32,
        mode: AreaPassageMode,
    },
    SetAreaEdgeBlocked {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "leftAreaId")]
        left_area_id: u32,
        #[serde(rename = "rightAreaId")]
        right_area_id: u32,
        blocked: bool,
    },
    SetAreaPhysicalEdge {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "leftAreaId")]
        left_area_id: u32,
        #[serde(rename = "rightAreaId")]
        right_area_id: u32,
        connected: bool,
    },
    ReassignAreaCells {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "targetAreaId")]
        target_area_id: u32,
        runs: Vec<RasterCellRun>,
    },
    ResizeMap {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        width: u32,
        height: u32,
    },
    SetMapWrapX {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "wrapX")]
        wrap_x: bool,
    },
    ReplaceMapPresentation {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        presentation: Box<CanonicalMapPresentation>,
    },
    ReplaceMapAnnotations {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        annotations: Vec<CanonicalAnnotation>,
    },
    PutMapAnnotationAsset {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    ReplaceMapPresentationAsset {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        target: MapPresentationAssetTarget,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    CreateScenario {
        mode: CanonicalScenarioMode,
        #[serde(rename = "mapId")]
        map_id: u32,
        title: String,
        series: Option<String>,
        #[serde(rename = "thumbnailSourcePath")]
        thumbnail_source_path: Option<String>,
    },
    CreateBattleScenario {
        #[serde(rename = "mapId")]
        map_id: u32,
        title: String,
        series: String,
        #[serde(rename = "entryAssetImportId")]
        entry_asset_import_id: Option<String>,
    },
    DeleteScenario {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        confirm: bool,
    },
    ResetScenarioToImportedSnapshot {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        confirm: bool,
    },
    SwitchScenarioMap {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        confirm: bool,
    },
    ReplaceScenarioAreaObjects {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "areaId")]
        area_id: u32,
        state: ScenarioAreaObjectState,
    },
    ApplyScenarioAreaBatch {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        operation: ScenarioAreaBatchOperation,
    },
    SetScenarioAreaCountry {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "areaId")]
        area_id: u32,
        #[serde(rename = "countryId")]
        country_id: String,
    },
    SetScenarioAreaEnabled {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "areaId")]
        area_id: u32,
        enabled: bool,
    },
    PaintScenarioAreas {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "areaIds")]
        area_ids: Vec<u32>,
        #[serde(rename = "countryId")]
        country_id: String,
    },
    ReplaceScenarioDialogues {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        dialogues: Vec<CanonicalBattleDialogue>,
    },
    ReplaceScenarioDialoguesAndLocalizations {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        dialogues: Vec<CanonicalBattleDialogue>,
        #[serde(rename = "localizationUpdates")]
        localization_updates: Vec<StringTableValuePatch>,
    },
    ReplaceScenarioDiplomacy {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        diplomacy: Option<CanonicalDiplomacyRules>,
    },
    SetScenarioMaintenance {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        maintenance: Box<CanonicalScenarioMaintenanceRules>,
        #[serde(default, rename = "inheritMoney")]
        inherit_money: bool,
        #[serde(default, rename = "inheritIndustry")]
        inherit_industry: bool,
    },
    SetScenarioTaxRules {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "taxRules")]
        tax_rules: Box<CanonicalScenarioTaxRules>,
    },
    ApplyScenarioTaxBatch {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "mapImportId")]
        map_import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        selector: ScenarioTaxBatchSelector,
        operation: ScenarioTaxBatchOperation,
    },
    ApplyMapEconomyBatch {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "mapId")]
        map_id: u32,
        #[serde(rename = "scenarioImportId")]
        scenario_import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        selector: ScenarioTaxBatchSelector,
        operation: MapEconomyBatchOperation,
    },
    SetScenarioWorldWrap {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        enabled: bool,
        #[serde(default)]
        inherit: bool,
    },
    PlanScenarioCountryStructure {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        change: Box<ScenarioCountryStructureChange>,
    },
    ApplyScenarioCountryStructure {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        change: Box<ScenarioCountryStructureChange>,
    },
    PutScenarioCountry {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "originalId")]
        original_id: Option<String>,
        country: Box<CanonicalScenarioCountry>,
    },
    SetScenarioCountriesAlliance {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "countryIds")]
        country_ids: Vec<String>,
        alliance: String,
    },
    RemoveScenarioCountry {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioId")]
        scenario_id: String,
        #[serde(rename = "countryId")]
        country_id: String,
        #[serde(rename = "clearOwnedAreas")]
        clear_owned_areas: bool,
    },
    PutArmyDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        original: Option<ArmyDefinitionIdentity>,
        placement: Box<CanonicalArmyDefinitionPlacement>,
    },
    SetArmyCombatRules {
        #[serde(rename = "importId")]
        import_id: String,
        rules: ArmyCombatRules,
    },
    CloneArmyDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        source: ArmyDefinitionIdentity,
        target: ArmyDefinitionIdentity,
    },
    RemoveArmyCountry {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "countryId")]
        country_id: String,
    },
    RemoveArmyDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        identity: ArmyDefinitionIdentity,
    },
    SetArmyDefinitionCountries {
        #[serde(rename = "importId")]
        import_id: String,
        source: ArmyDefinitionIdentity,
        #[serde(rename = "countryIds")]
        country_ids: Vec<String>,
    },
    PutCardDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        original: Option<CardDefinitionIdentity>,
        placement: Box<CanonicalCardDefinitionPlacement>,
    },
    CloneCardDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        source: CardDefinitionIdentity,
        target: CardDefinitionIdentity,
    },
    RemoveCardDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        identity: CardDefinitionIdentity,
    },
    SetCardDefinitionCountries {
        #[serde(rename = "importId")]
        import_id: String,
        source: CardDefinitionIdentity,
        #[serde(rename = "countryIds")]
        country_ids: Vec<String>,
    },
    ReorderCardDefinitions {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "countryId")]
        country_id: String,
        #[serde(rename = "orderedIdentities")]
        ordered_identities: Vec<CardDefinitionIdentity>,
    },
    PutCardVisual {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "cardIdentity")]
        card_identity: CardDefinitionIdentity,
        #[serde(rename = "sourcePath")]
        source_path: String,
        #[serde(default, rename = "completeCard")]
        complete_card: bool,
    },
    ReplaceCardUiLayout {
        #[serde(rename = "importId")]
        import_id: String,
        layout: Box<CanonicalCardUiLayout>,
    },
    PutCardUiAsset {
        #[serde(rename = "importId")]
        import_id: String,
        slot: CardUiAssetSlot,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    RemoveCardUiAsset {
        #[serde(rename = "importId")]
        import_id: String,
        slot: CardUiAssetSlot,
    },
    PutCardUiTitleAssets {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "cardId")]
        card_id: u8,
        #[serde(rename = "backgroundSourcePath")]
        background_source_path: String,
        #[serde(rename = "textSourcePath")]
        text_source_path: String,
    },
    GenerateCardUiTitleAssets {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "cardIdentity")]
        card_identity: CardDefinitionIdentity,
        source: CardUiTitleTextSource,
        #[serde(rename = "titleText")]
        title_text: String,
        style: CanonicalCardUiTitle,
        #[serde(rename = "rendererIdentity")]
        renderer_identity: String,
        #[serde(rename = "textPngBytes")]
        text_png_bytes: Vec<u8>,
    },
    RemoveCardUiTitleAssets {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "cardId")]
        card_id: u8,
    },
    ReplaceMainHudLayout {
        #[serde(rename = "importId")]
        import_id: String,
        layout: Box<CanonicalMainHudLayout>,
    },
    PutMainHudAsset {
        #[serde(rename = "importId")]
        import_id: String,
        element: MainHudElementId,
        #[serde(rename = "sourcePath")]
        source_path: String,
        #[serde(rename = "countryTarget", default, skip_serializing_if = "Option::is_none")]
        country_target: Option<CountrySelectContentTarget>,
    },
    RemoveMainHudAsset {
        #[serde(rename = "importId")]
        import_id: String,
        element: MainHudElementId,
        #[serde(rename = "countryTarget", default, skip_serializing_if = "Option::is_none")]
        country_target: Option<CountrySelectContentTarget>,
    },
    ReplaceMainMenuBackgrounds {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    RestoreMainMenuBackgrounds {
        #[serde(rename = "importId")]
        import_id: String,
    },
    ReplaceMainMenuTitleAtlases {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    RestoreMainMenuTitleAtlases {
        #[serde(rename = "importId")]
        import_id: String,
    },
    SetMainMenuLayout {
        #[serde(rename = "importId")]
        import_id: String,
        layout: CanonicalMainMenuLayout,
    },
    PutMainMenuElementVisual {
        #[serde(rename = "importId")]
        import_id: String,
        element: MainMenuElementId,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    RestoreMainMenuElementVisual {
        #[serde(rename = "importId")]
        import_id: String,
        element: MainMenuElementId,
    },
    ReplaceGeneralPortrait {
        #[serde(rename = "importId")]
        import_id: String,
        name: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    AddGeneralPortrait {
        #[serde(rename = "importId")]
        import_id: String,
        name: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    PutCountryVisualSprite {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "descriptorFile")]
        descriptor_file: String,
        #[serde(rename = "spriteName")]
        sprite_name: String,
        #[serde(default, rename = "templateSpriteName")]
        template_sprite_name: Option<String>,
        
        #[serde(default, rename = "sourcePath")]
        source_path: Option<String>,
        #[serde(default, rename = "sourceKind")]
        source_kind: Option<CountryVisualSpriteSourceKind>,
        #[serde(default)]
        width: Option<u32>,
        #[serde(default)]
        height: Option<u32>,
        #[serde(default, rename = "referenceX")]
        reference_x: Option<i32>,
        #[serde(default, rename = "referenceY")]
        reference_y: Option<i32>,
        
        #[serde(default, rename = "referenceAlignment")]
        reference_alignment: Option<CountryVisualReferenceAlignment>,
    },
    RemoveCountryVisualSprite {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "descriptorFile")]
        descriptor_file: String,
        #[serde(rename = "spriteName")]
        sprite_name: String,
    },
    PutCountryFlagVisual {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "countryId")]
        country_id: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    ReplaceCommanderDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        definition: Box<CanonicalCommanderDefinition>,
    },
    AddCommanderDefinition {
        #[serde(rename = "importId")]
        import_id: String,
        definition: Box<CanonicalCommanderDefinition>,
    },
    RenameCommanderIdentity {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "currentName")]
        current_name: String,
        #[serde(rename = "newName")]
        new_name: String,
    },
    ReplaceCampaignCardCompleteImage {
        #[serde(rename = "importId")]
        import_id: String,
        series: CampaignCardSeries,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    PutConquestButtonVisual {
        #[serde(rename = "importId")]
        import_id: String,
        index: u32,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    PutConquestBackground {
        #[serde(rename = "importId")]
        import_id: String,
        index: u32,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    SetCampaignCardComposition {
        #[serde(rename = "importId")]
        import_id: String,
        series: CampaignCardSeries,
        title: String,
        #[serde(rename = "timeText")]
        time_text: String,
        #[serde(rename = "textMode")]
        text_mode: CampaignCardTextMode,
        #[serde(rename = "rendererIdentity")]
        renderer_identity: Option<String>,
        #[serde(rename = "titlePngBytes", default)]
        title_png_bytes: Vec<u8>,
        #[serde(rename = "timePngBytes", default)]
        time_png_bytes: Vec<u8>,
        #[serde(rename = "cleanBasePath")]
        clean_base_path: Option<String>,
    },
    SaveCampaignCardCompositionCheckpoint {
        #[serde(rename = "importId")]
        import_id: String,
    },
    ReplaceBattleEntryButton {
        #[serde(rename = "importId")]
        import_id: String,
        identity: BattlePresentationIdentity,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    ReplaceBattleEntryTitle {
        #[serde(rename = "importId")]
        import_id: String,
        identity: BattlePresentationIdentity,
        locale: BattleEntryTitleLocale,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    GenerateBattleEntryTitle {
        #[serde(rename = "importId")]
        import_id: String,
        identity: BattlePresentationIdentity,
        locale: BattleEntryTitleLocale,
        source: BattleEntryTitleTextSource,
        #[serde(rename = "titleText")]
        title_text: String,
        #[serde(rename = "expectedSprite")]
        expected_sprite: Box<CanonicalBattleEntrySprite>,
        #[serde(rename = "templateSprite")]
        template_sprite: Box<CanonicalBattleEntrySprite>,
        #[serde(rename = "rendererIdentity")]
        renderer_identity: String,
        #[serde(rename = "pngBytes", default)]
        png_bytes: Vec<u8>,
    },
    RemoveOrphanBattleEntrySprites {
        #[serde(rename = "importId")]
        import_id: String,
        identity: BattlePresentationIdentity,
    },
    ReplaceBattlePresentation {
        #[serde(rename = "importId")]
        import_id: String,
        battle: Box<CanonicalBattlePresentation>,
    },
    ReplaceBattleGlobalRules {
        #[serde(rename = "importId")]
        import_id: String,
        rules: CanonicalBattleGlobalRules,
    },
    ReplaceConquestGlobalRules {
        #[serde(rename = "importId")]
        import_id: String,
        rules: CanonicalScenarioGlobalRules,
    },
    ReplaceConquestDisplayOrder {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "displayIndex")]
        display_index: u32,
        #[serde(rename = "displayOrder")]
        display_order: String,
    },
    ReplaceConquestCountrySelectStyle {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "displayIndex")]
        display_index: u32,
        #[serde(rename = "style")]
        style: CanonicalConquestCountrySelectStyle,
    },
    ReplaceBattlePanelCover {
        #[serde(rename = "importId")]
        import_id: String,
        identity: BattlePresentationIdentity,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    PutSoundEffect {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "fileName")]
        file_name: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    PutBattleMusic {
        #[serde(rename = "importId")]
        import_id: String,
        slot: BattleMusicSlot,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    RemoveBattleMusic {
        #[serde(rename = "importId")]
        import_id: String,
        slot: Option<BattleMusicSlot>,
    },
    RestoreBattleMusic {
        #[serde(rename = "importId")]
        import_id: String,
    },
    PutScopedBattleMusic {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scopeKind")]
        scope_kind: BattleMusicScopeKind,
        #[serde(rename = "scopeId")]
        scope_id: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    RemoveScopedBattleMusic {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scopeKind")]
        scope_kind: BattleMusicScopeKind,
        #[serde(rename = "scopeId")]
        scope_id: String,
    },
    ReplaceMapDisplay {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "globalScalePercent")]
        global_scale_percent: u16,
        #[serde(rename = "scenarioOverrides", default)]
        scenario_overrides: Vec<CanonicalMapDisplayOverride>,
        #[serde(rename = "fogOverrides", default)]
        fog_overrides: Vec<CanonicalFogOfWarOverride>,
    },
    ReplaceGameplayRules { project: Box<GameplayRules>, #[serde(default)] icon: Option<GameplayIconUpload> },
    ReplaceCountryProfiles {
        #[serde(rename = "importId")]
        import_id: String,
        project: Box<CanonicalCountryProfileProject>,
        #[serde(rename = "materializeScenarios", default)]
        materialize_scenarios: bool,
    },
    CreateCountry {
        #[serde(rename = "countryId")]
        country_id: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
        project: Box<CanonicalCountryProfileProject>,
        #[serde(default)]
        scenario: Option<CountryCreationScenarioTarget>,
    },
    ReplaceMapObjectScale {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "armyScalePercent")]
        army_scale_percent: u16,
        #[serde(rename = "buildingScalePercent")]
        building_scale_percent: u16,
        #[serde(rename = "constructionScalePercent", default)]
        construction_scale_percent: Option<u16>,
        #[serde(rename = "flagScalePercent")]
        flag_scale_percent: u16,
        #[serde(rename = "flagsOnlyWithArmies", default)]
        flags_only_with_armies: Option<bool>,
        #[serde(default)]
        placements: Option<std::collections::BTreeMap<String, Option<MapObjectTransform>>>,
    },
    MutateAssetLibrary {
        #[serde(rename = "importId")]
        import_id: String,
        mutation: AssetLibraryMutation,
    },
    ReplaceAppIcons {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
    },
    ReplaceAppNames {
        #[serde(rename = "importId")]
        import_id: String,
        value: String,
    },
    ReplaceAppBuildIdentity {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "packageName")]
        package_name: String,
        #[serde(rename = "versionCode")]
        version_code: u32,
        #[serde(rename = "versionName")]
        version_name: String,
    },
    ReplaceMedalRules {
        #[serde(rename = "importId")]
        import_id: String,
        rules: Box<CanonicalMedalRules>,
    },
    ResetMedalRules {
        #[serde(rename = "importId")]
        import_id: String,
    },
    PatchStringTableValues {
        #[serde(rename = "importId")]
        import_id: String,
        updates: Vec<StringTableValuePatch>,
    },
    CreateEventDocument {
        states: Vec<EventScenarioState>,
    },
    ReplaceEventScenario {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioIndex")]
        scenario_index: Option<u32>,
        state: Option<EventScenarioState>,
    },
    AppendEventScenarios {
        #[serde(rename = "importId")]
        import_id: String,
        states: Vec<EventScenarioState>,
    },
    SetEventTrigger {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "scenarioIndex")]
        scenario_index: u32,
        #[serde(rename = "eventIndex")]
        event_index: u32,
        rules: Box<CanonicalEventTriggerRules>,
    },
    PutEventAsset {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "sourcePath")]
        source_path: String,
        #[serde(rename = "targetPath")]
        target_path: String,
        replace: bool,
    },
    RemoveEventAsset {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "targetPath")]
        target_path: String,
    },
    ReplaceEventPopupLayout {
        #[serde(rename = "importId")]
        import_id: String,
        layout: Box<CanonicalEventPopupLayout>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSet {
    pub revision: ProjectRevision,
    pub dirty: bool,
    #[serde(default)]
    pub dirty_import_ids: Vec<String>,
    #[serde(default)]
    pub pending_deployment_import_ids: Vec<String>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub affected_entities: Vec<String>,
    pub dirty_chunks: Vec<DirtyChunk>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_wrap_x_updates: Vec<MapWrapXUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_topology_updates: Vec<MapTopologyUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_resize_updates: Vec<MapResizeUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_presentation_updates: Vec<MapPresentationUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_annotation_updates: Vec<MapAnnotationUpdate>,
    pub invalidated_validation_scopes: Vec<String>,
    
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub managed_resources: Vec<ManagedProjectResourceDescriptor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_resource_catalog: Option<Vec<ScenarioResourceDescriptor>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_area_updates: Vec<ScenarioAreaUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_area_removals: Vec<ScenarioAreaRemoval>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_area_enable_updates: Vec<ScenarioAreaEnableUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_country_updates: Vec<ScenarioCountryRosterUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_dialogue_updates: Vec<ScenarioDialogueUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_diplomacy_updates: Vec<ScenarioDiplomacyUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_maintenance_updates: Vec<ScenarioMaintenanceUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_tax_updates: Vec<ScenarioTaxUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_world_wrap_updates: Vec<ScenarioWorldWrapUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_lifecycle_updates: Vec<ScenarioLifecycleUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_runtime_identity_updates: Vec<ScenarioRuntimeIdentityUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub country_structure_plans: Vec<ScenarioCountryStructurePlan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_artifact_updates: Vec<ImportPreview>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_document_updates: Vec<EventDocumentUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_trigger_updates: Vec<EventTriggerUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_asset_updates: Vec<EventAssetInventoryUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_popup_layout_updates: Vec<EventPopupLayoutUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub army_definition_updates: Vec<ArmyDefinitionUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_definition_updates: Vec<CardDefinitionUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_ui_updates: Vec<CardUiProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub main_hud_updates: Vec<MainHudProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub main_menu_background_updates: Vec<MainMenuBackgroundProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub main_menu_title_atlas_updates: Vec<MainMenuTitleAtlasProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub general_portrait_updates: Vec<GeneralPortraitProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub country_visual_updates: Vec<CountryVisualProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commander_definition_updates: Vec<CommanderDefinitionProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commander_reference_index_updates: Vec<CommanderReferenceIndexUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub campaign_card_atlas_updates: Vec<CampaignCardAtlasProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub battle_entry_atlas_updates: Vec<BattleEntryAtlasProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub battle_presentation_updates: Vec<BattlePresentationProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conquest_list_updates: Vec<ConquestListProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub battle_music_updates: Vec<BattleMusicProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_display_updates: Vec<MapDisplayProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub country_profile_updates: Vec<CountryProfileProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gameplay_rules_updates: Vec<GameplayRules>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_object_scale_updates: Vec<MapObjectScaleProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asset_library_updates: Vec<AssetLibraryProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub app_icon_updates: Vec<AppIconProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub app_name_updates: Vec<AppNameProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub app_build_identity_updates: Vec<AppBuildIdentityProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub medal_rule_updates: Vec<MedalRulesProjectUpdate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub string_table_updates: Vec<StringTableProjectUpdate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapTopologyUpdate {
    #[serde(default)]
    pub movement_rules: BTreeMap<u32, AreaMovementRules>,
    pub import_id: String,
    pub map_id: u32,
    pub adjacency: BTreeMap<u32, Vec<u32>>,
    pub blocked_edges: Vec<CanonicalBlockedEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub one_way_edges: Vec<CanonicalDirectedEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewportQuery {
    pub operation_id: String,
    pub import_id: String,
    pub map_id: u32,
    pub revision: u64,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub zoom: f64,
    pub layers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub import_id: String,
    pub format: String,
    pub target_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrepareProjectMapReplacementPayload {
    pub import_id: String,
    pub map_ids: Vec<u32>,
    pub remove_scenarios: bool,
    pub remove_events: bool,
    #[serde(default = "default_preserve_country_resources")]
    pub preserve_country_resources: bool,
}

fn default_preserve_country_resources() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyProjectMapReplacementPayload {
    pub import_id: String,
    pub map_ids: Vec<u32>,
    pub plan_token: String,
    pub confirm_cleanup: bool,
    pub remove_scenarios: bool,
    pub remove_events: bool,
    #[serde(default = "default_preserve_country_resources")]
    pub preserve_country_resources: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportProjectMapResourcesPayload {
    pub target_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportImportedMapResourcesPayload {
    pub import_id: String,
    pub map_ids: Vec<u32>,
    pub target_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMapReplacementPlan {
    pub import_id: String,
    pub plan_token: String,
    pub revision: ProjectRevision,
    pub artifact_kind: String,
    pub map_ids: Vec<u32>,
    pub replacement_file_count: usize,
    pub existing_map_file_count: usize,
    pub scenario_file_count: usize,
    pub event_file_count: usize,
    pub related_file_count: usize,
    pub cleanup_file_count: usize,
    pub cleanup_samples: Vec<String>,
    pub remove_scenarios: bool,
    pub remove_events: bool,
    pub preserve_country_resources: bool,
    pub preserved_scenario_file_count: usize,
    pub preserved_event_file_count: usize,
    pub conflicting_scenario_count: usize,
    pub conflicting_event_count: usize,
    pub conflict_samples: Vec<String>,
    pub notices: Vec<String>,
    #[serde(default)]
    pub migration_reports: Vec<MapMigrationReport>,
    pub blocked: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMapReplacementResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata_update: Option<ProjectMapMetadataUpdate>,
    pub import_id: String,
    pub root_path: String,
    pub backup_path: String,
    pub map_ids: Vec<u32>,
    pub replaced_file_count: usize,
    pub removed_map_file_count: usize,
    pub removed_scenario_file_count: usize,
    pub removed_event_file_count: usize,
    pub removed_related_file_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reloaded_project: Option<Box<ProjectOpenResult>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reload_error: Option<DeploymentRecoveryReloadError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMapMetadataUpdate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_set: Option<ChangeSet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ImportPreview>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retired_import_ids: Vec<String>,
    pub resource_state: ProjectMapResourceState,
    pub summary: ProjectSummary,
    pub map_id: u32,
    pub name: Option<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub import_id: String,
    pub format: String,
    pub artifact_path: String,
    pub entry_count: u64,
    pub archive_bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectResourceDeploymentKind {
    ProjectResources,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioResourceDeploymentKind {
    ScenarioResources,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioDeployTargetBinding {
    pub import_id: String,
    pub scenario_path: String,
    pub areas_enable_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct EventDeployTargetBinding {
    pub import_id: String,
    pub document_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DeployPlanRequest {
    Map {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "sourceMapId")]
        source_map_id: u32,
        #[serde(rename = "targetSlot")]
        target_slot: u32,
    },
    ProjectResources {
        kind: ProjectResourceDeploymentKind,
    },
    ScenarioResourcesWithTargets {
        kind: ScenarioResourceDeploymentKind,
        #[serde(rename = "targetBindingVersion")]
        target_binding_version: u8,
        #[serde(default, rename = "scenarioTargets")]
        scenario_targets: Vec<ScenarioDeployTargetBinding>,
        #[serde(default, rename = "eventTargets")]
        event_targets: Vec<EventDeployTargetBinding>,
    },
    ScenarioResources {
        kind: ScenarioResourceDeploymentKind,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DeployPlanSource {
    Map {
        #[serde(rename = "importId")]
        import_id: String,
        #[serde(rename = "sourceMapId")]
        source_map_id: u32,
        #[serde(rename = "targetSlot")]
        target_slot: u32,
        #[serde(rename = "gridSize")]
        grid_size: u8,
    },
    ProjectResources {
        kind: ProjectResourceDeploymentKind,
        #[serde(rename = "managedResourceIds")]
        managed_resource_ids: Vec<String>,
    },
    ScenarioResources {
        kind: ScenarioResourceDeploymentKind,
        #[serde(rename = "scenarioImportIds")]
        scenario_import_ids: Vec<String>,
        #[serde(rename = "scenarioTombstoneImportIds")]
        scenario_tombstone_import_ids: Vec<String>,
        #[serde(rename = "eventImportIds")]
        event_import_ids: Vec<String>,
        #[serde(rename = "managedResourceIds")]
        managed_resource_ids: Vec<String>,
        #[serde(
            default,
            rename = "scenarioTargets",
            skip_serializing_if = "Vec::is_empty"
        )]
        scenario_targets: Vec<ScenarioDeployTargetBinding>,
        #[serde(
            default,
            rename = "eventTargets",
            skip_serializing_if = "Vec::is_empty"
        )]
        event_targets: Vec<EventDeployTargetBinding>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployPlan {
    pub plan_id: String,
    pub revision: ProjectRevision,
    pub target_scope: DeployTargetScope,
    pub blocked: bool,
    pub reasons: Vec<String>,
    pub managed_files: Vec<String>,
    pub planned_removals: Vec<String>,
    #[serde(flatten)]
    pub source: DeployPlanSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployApplyRequest {
    pub plan_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DeployResultSource {
    Map {
        #[serde(rename = "sourceMapId")]
        source_map_id: u32,
        #[serde(rename = "targetSlot")]
        target_slot: u32,
    },
    ProjectResources {
        kind: ProjectResourceDeploymentKind,
        #[serde(rename = "appliedResourceIds")]
        applied_resource_ids: Vec<String>,
    },
    ScenarioResources {
        kind: ScenarioResourceDeploymentKind,
        #[serde(rename = "deployedScenarioImportIds")]
        deployed_scenario_import_ids: Vec<String>,
        #[serde(rename = "deployedScenarioTombstoneImportIds")]
        deployed_scenario_tombstone_import_ids: Vec<String>,
        #[serde(rename = "deployedEventImportIds")]
        deployed_event_import_ids: Vec<String>,
        #[serde(rename = "appliedResourceIds")]
        applied_resource_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_resource_state: Option<ProjectMapResourceState>,
    pub plan_id: String,
    pub target_scope: DeployTargetScope,
    pub applied_files: Vec<String>,
    pub removed_files: Vec<String>,
    pub backup_path: String,
    #[serde(flatten)]
    pub source: DeployResultSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuildRequest {
    pub variant: String,
    #[serde(default = "default_build_target_abi")]
    pub target_abi: String,
    pub install_to_mumu: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mumu_target_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mumu_install_directory: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_directory: Option<String>,
}

fn default_build_target_abi() -> String {
    "universal".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuildEnvironmentInspection {
    pub root_path: String,
    pub java_home: String,
    pub android_sdk_root: String,
    pub android_ndk_root: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModOrphanScanRequest {}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ModOrphanResourceCategory {
    Image,
    Audio,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModOrphanResourceCandidate {
    pub relative_path: String,
    pub byte_length: u64,
    pub sha256: String,
    pub category: ModOrphanResourceCategory,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModOrphanResourceScan {
    pub scan_id: String,
    pub candidates: Vec<ModOrphanResourceCandidate>,
    pub candidate_bytes: u64,
    pub scanned_media_files: u64,
    pub referenced_media_files: u64,
    pub protected_dynamic_files: u64,
    pub scanned_reference_files: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoveModOrphanResourcesRequest {
    pub scan_id: String,
    pub relative_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModOrphanRemovalReceipt {
    pub scan_id: String,
    pub removed_files: Vec<String>,
    pub removed_bytes: u64,
    pub backup_path: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MumuDeviceState {
    Stopped,
    Starting,
    Ready,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MumuDeviceDescriptor {
    pub target_id: String,
    pub instance_index: u32,
    pub name: String,
    pub android_version: String,
    pub state: MumuDeviceState,
    pub error_code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MumuDeviceList {
    pub devices: Vec<MumuDeviceDescriptor>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MumuDeviceQuery {
    #[serde(default)]
    pub mumu_install_directory: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelOperationRequest {
    pub target_operation_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationAccepted {
    pub operation_id: String,
    pub accepted: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OperationState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuildSlimmingReport {
    pub baseline_path: String,
    pub baseline_bytes: u64,
    pub slim_bytes: u64,
    pub saved_bytes: i64,
    pub saved_basis_points: i32,
    pub baseline_sha256: String,
    pub slim_sha256: String,
    pub baseline_entry_count: u64,
    pub slim_entry_count: u64,
    pub removed_entry_count: u64,
    pub added_entry_count: u64,
    pub removed_entries: Vec<String>,
    pub added_entries: Vec<String>,
    pub removed_entries_truncated: bool,
    pub added_entries_truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OperationProgress {
    pub operation_id: String,
    pub state: OperationState,
    pub phase: String,
    pub completed: u64,
    pub total: u64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_key: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub message_params: BTreeMap<String, String>,
    pub cancelable: bool,
    pub output_path: Option<String>,
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_details: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_report: Option<BuildSlimmingReport>,
}
