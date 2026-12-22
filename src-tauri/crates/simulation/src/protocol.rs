use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SIMULATION_PROTOCOL: &str = "editor-simulation/v1";
pub const ENGINE_PROTOCOL: &str = "remake-sim/v1";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum SimulationBackend {
    #[default]
    Mumu,
    WindowsSidecar,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineProbeRequest {
    pub project_root: String,
    #[serde(default)]
    pub backend: SimulationBackend,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mumu_install_directory: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EngineAvailability {
    Ready,
    Missing,
    Incompatible,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineCapabilities {
    pub protocol: String,
    pub engine_version: String,
    pub build_id: String,
    pub headless: bool,
    pub deterministic_seeds: bool,
    pub supported_events: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_parallelism: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationEngineStatus {
    pub protocol: String,
    pub expected_engine_protocol: String,
    pub backend: SimulationBackend,
    pub availability: EngineAvailability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<EngineCapabilities>,
    pub suggested_parallelism: u16,
    #[serde(default)]
    pub devices: Vec<SimulationEngineDevice>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationEngineDevice {
    pub target_id: String,
    pub name: String,
    pub state: String,
    pub instance_index: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum EngineChoicePolicy {
    EngineDefault,
    FirstAvailable,
    #[default]
    SeededRandom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineScenarioInput {
    pub resource_id: String,
    pub relative_path: String,
    pub source_path: String,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationAssetOverlay {
    pub relative_path: String,
    pub bytes: Vec<u8>,
    #[serde(default)]
    pub remove: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationStartRequest {
    pub project_root: String,
    pub asset_root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_root: Option<String>,
    #[serde(default)]
    pub backend: SimulationBackend,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mumu_install_directory: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mumu_target_ids: Vec<String>,
    pub scenario: EngineScenarioInput,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asset_overlays: Vec<SimulationAssetOverlay>,
    pub run_count: u32,
    pub concurrency: u16,
    pub max_rounds: u32,
    pub root_seed: String,
    #[serde(default = "default_run_timeout_seconds")]
    pub run_timeout_seconds: u32,
    #[serde(default = "default_heartbeat_timeout_seconds")]
    pub heartbeat_timeout_seconds: u32,
    #[serde(default)]
    pub choice_policy: EngineChoicePolicy,
}

fn default_run_timeout_seconds() -> u32 {
    300
}

fn default_heartbeat_timeout_seconds() -> u32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationAccepted {
    pub protocol: String,
    pub job_id: String,
    pub run_count: u32,
    pub concurrency: u16,
    pub result_directory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_fingerprint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationAttachment {
    pub accepted: SimulationAccepted,
    pub recovered_after_restart: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SimulationJobState {
    Succeeded,
    Partial,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationEvent {
    pub protocol: String,
    pub job_id: String,
    pub sequence: u64,
    pub emitted_at_ms: u64,
    #[serde(flatten)]
    pub payload: SimulationEventPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SimulationEventPayload {
    JobQueued {
        run_count: u32,
        concurrency: u16,
    },
    PipelineProgress {
        stage: String,
        completed: u64,
        total: u64,
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        build_fingerprint: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        apk_sha256: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cache_hit: Option<bool>,
    },
    RecoverySnapshot {
        completed_runs: u32,
        failed_runs: u32,
        canceled_runs: u32,
    },
    DeviceState {
        worker_index: u16,
        target_id: String,
        name: String,
        state: String,
        message: String,
    },
    RunStarted {
        run_id: String,
        run_index: u32,
        seed: String,
        worker_index: u16,
    },
    EngineEvent {
        run_index: u32,
        event: EngineEventEnvelope,
    },
    RunFinished {
        run_id: String,
        run_index: u32,
        state: SimulationJobState,
        elapsed_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error_code: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    JobFinished {
        state: SimulationJobState,
        completed_runs: u32,
        failed_runs: u32,
        canceled_runs: u32,
        result_directory: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineEventEnvelope {
    pub protocol: String,
    pub run_id: String,
    pub sequence: u64,
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<u32>,
    pub payload: Value,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum EngineRunResult {
    Completed,
    MaximumRoundsReached,
    Canceled,
    LoadFailed,
    EngineFailed,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CountrySnapshotPayload {
    country_id: String,
    faction_id: String,
    money: i64,
    #[serde(default)]
    industry: i64,
    #[serde(default)]
    tech: u32,
    #[serde(default)]
    custom_resources: Vec<CustomResourceSnapshotPayload>,
    #[serde(default)]
    objective_status: i8,
    round_income: i64,
    maintenance: i64,
    tax_rate_basis_points: i32,
    army_count: u32,
    total_strength: u64,
    territory_count: u32,
    defeated: bool,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CustomResourceSnapshotPayload {
    resource_id: String,
    name: String,
    stock: u32,
    income: u32,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RunStartedPayload {
    scenario_resource_id: String,
    scenario_mode: String,
    seed: String,
    #[serde(default)]
    map_id: i32,
    #[serde(default)]
    areas: Vec<MapAreaPayload>,
    countries: Vec<CountrySnapshotPayload>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapAreaPayload {
    area_id: u32,
    x: i32,
    y: i32,
    initial_country_id: String,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RoundCompletedPayload {
    countries: Vec<CountrySnapshotPayload>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CombatResolvedPayload {
    area_id: u32,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    attacker_runtime_id: String,
    defender_runtime_id: String,
    attacker_country_id: String,
    defender_country_id: String,
    attacker_unit_type: String,
    defender_unit_type: String,
    attacker_damage: u64,
    defender_damage: u64,
    attacker_kill_value: u64,
    defender_kill_value: u64,
    attacker_loss_value: u64,
    defender_loss_value: u64,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TerritoryChangedPayload {
    area_id: u32,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    previous_country_id: String,
    current_country_id: String,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CountryDefeatedPayload {
    country_id: String,
    faction_id: String,
    defeated_by_country_id: String,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HistoricalEventTriggeredPayload {
    event_id: String,
    branch_id: String,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UnitLifecyclePayload {
    runtime_id: String,
    country_id: String,
    unit_type: String,
    kind: UnitLifecycleKind,
    purchase_cost: u64,
    maintenance_cost: u64,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum UnitLifecycleKind {
    Spawned,
    Defeated,
    Disbanded,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HeartbeatPayload {}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RunCompletedPayload {
    result: EngineRunResult,
    final_round: u32,
    winning_faction_ids: Vec<String>,
    winning_country_ids: Vec<String>,
}

pub(crate) fn validate_engine_event_payload(
    event: &EngineEventEnvelope,
) -> Result<Option<EngineRunResult>, String> {
    if event.round.is_some_and(|round| round > 100_000) {
        return Err(format!("{} 事件的 round 超过协议上限", event.event_type));
    }
    if event.event_type.is_empty()
        || event.event_type.len() > 80
        || !event
            .event_type
            .bytes()
            .enumerate()
            .all(|(index, byte)| {
                if index == 0 {
                    byte.is_ascii_lowercase()
                } else {
                    byte.is_ascii_alphanumeric()
                }
            })
    {
        return Err("事件 type 必须为 1 到 80 位 lowerCamelCase ASCII 标识".into());
    }
    let require_round = || {
        event
            .round
            .ok_or_else(|| format!("{} 事件缺少 round", event.event_type))
    };
    match event.event_type.as_str() {
        "runStarted" => {
            let payload = decode_payload::<RunStartedPayload>(event)?;
            if payload.scenario_resource_id.trim().is_empty()
                || payload.scenario_resource_id.len() > 512
                || !matches!(payload.scenario_mode.as_str(), "conquest" | "battle")
                || !is_canonical_u64(&payload.seed)
                || payload.map_id < 0
            {
                return Err("runStarted payload 的剧本身份、模式、seed 或 mapId 无效".into());
            }
            validate_map_areas(&payload.areas)?;
            validate_country_snapshots(&payload.countries, true)?;
            Ok(None)
        }
        "roundCompleted" => {
            require_round()?;
            let payload = decode_payload::<RoundCompletedPayload>(event)?;
            validate_country_snapshots(&payload.countries, false)?;
            Ok(None)
        }
        "combatResolved" => {
            require_round()?;
            let payload = decode_payload::<CombatResolvedPayload>(event)?;
            validate_runtime_id(&payload.attacker_runtime_id)?;
            validate_runtime_id(&payload.defender_runtime_id)?;
            if payload.attacker_unit_type.trim().is_empty()
                || payload.attacker_unit_type.len() > 128
                || payload.defender_unit_type.trim().is_empty()
                || payload.defender_unit_type.len() > 128
                || payload.attacker_country_id.len() > 128
                || payload.defender_country_id.len() > 128
            {
                return Err("combatResolved payload 的国家或兵种身份无效".into());
            }
            Ok(None)
        }
        "territoryChanged" => {
            require_round()?;
            let payload = decode_payload::<TerritoryChangedPayload>(event)?;
            if payload.previous_country_id.len() > 128
                || payload.current_country_id.len() > 128
            {
                return Err("territoryChanged payload 的国家身份过长".into());
            }
            Ok(None)
        }
        "countryDefeated" => {
            require_round()?;
            let payload = decode_payload::<CountryDefeatedPayload>(event)?;
            if payload.country_id.trim().is_empty()
                || payload.country_id.len() > 128
                || payload.faction_id.len() > 128
                || payload.defeated_by_country_id.len() > 128
            {
                return Err("countryDefeated payload 的国家或阵营身份无效".into());
            }
            Ok(None)
        }
        "historicalEventTriggered" => {
            require_round()?;
            let payload = decode_payload::<HistoricalEventTriggeredPayload>(event)?;
            if payload.event_id.trim().is_empty()
                || payload.event_id.len() > 256
                || payload.branch_id.len() > 256
            {
                return Err("historicalEventTriggered payload 的事件或分支身份无效".into());
            }
            Ok(None)
        }
        "unitLifecycle" => {
            require_round()?;
            let payload = decode_payload::<UnitLifecyclePayload>(event)?;
            validate_runtime_id(&payload.runtime_id)?;
            if payload.unit_type.trim().is_empty()
                || payload.unit_type.len() > 128
                || payload.country_id.len() > 128
            {
                return Err("unitLifecycle payload 的国家或兵种身份无效".into());
            }
            Ok(None)
        }
        "heartbeat" => {
            require_round()?;
            decode_payload::<HeartbeatPayload>(event)?;
            Ok(None)
        }
        "runCompleted" => {
            let payload = decode_payload::<RunCompletedPayload>(event)?;
            if payload.final_round > 100_000 {
                return Err("runCompleted payload 的 finalRound 超过协议上限".into());
            }
            validate_identity_list(
                &payload.winning_faction_ids,
                "winningFactionIds",
                4096,
                128,
            )?;
            validate_identity_list(
                &payload.winning_country_ids,
                "winningCountryIds",
                4096,
                128,
            )?;
            Ok(Some(payload.result))
        }
        _ => Ok(None),
    }
}

fn decode_payload<T: for<'de> Deserialize<'de>>(event: &EngineEventEnvelope) -> Result<T, String> {
    serde_json::from_value(event.payload.clone())
        .map_err(|error| format!("{} payload 不符合 v1 合同：{error}", event.event_type))
}

fn validate_country_snapshots(
    countries: &[CountrySnapshotPayload],
    allow_empty: bool,
) -> Result<(), String> {
    if countries.is_empty() && !allow_empty {
        return Err("国家回合快照不能为空".into());
    }
    if countries.len() > 4096 {
        return Err("国家回合快照超过 4096 个国家的协议上限".into());
    }
    let mut identities = BTreeSet::new();
    for country in countries {
        let mut resource_ids = BTreeSet::new();
        if country.custom_resources.len() > 32 || !(-1..=1).contains(&country.objective_status) || country.custom_resources.iter().any(|r| r.resource_id.is_empty() || r.resource_id.len() > 48 || r.name.len() > 128 || r.stock > 999999 || r.income > 999999 || !resource_ids.insert(&r.resource_id)) {
            return Err("推演资源或胜利状态无效".into());
        }
        if country.country_id.trim().is_empty()
            || country.country_id.len() > 128
            || country.faction_id.trim().is_empty()
            || country.faction_id.len() > 128
        {
            return Err("国家回合快照的 countryId 或 factionId 无效".into());
        }
        if !identities.insert(country.country_id.as_str()) {
            return Err(format!(
                "国家回合快照包含重复 countryId：{}",
                country.country_id
            ));
        }
    }
    Ok(())
}

fn validate_map_areas(areas: &[MapAreaPayload]) -> Result<(), String> {
    if areas.len() > 100_000 {
        return Err("runStarted payload 的地图地块超过协议上限".into());
    }
    let mut identities = BTreeSet::new();
    for area in areas {
        if !identities.insert(area.area_id) {
            return Err(format!("runStarted payload 包含重复 areaId：{}", area.area_id));
        }
        if area.initial_country_id.len() > 128 {
            return Err(format!(
                "runStarted payload 的 areaId {} 初始国家身份过长",
                area.area_id
            ));
        }
    }
    Ok(())
}

fn validate_runtime_id(value: &str) -> Result<(), String> {
    if is_canonical_u64(value) {
        Ok(())
    } else {
        Err("runtimeId 必须是规范的 u64 十进制字符串".into())
    }
}

fn validate_identity_list(
    values: &[String],
    label: &str,
    maximum_items: usize,
    maximum_length: usize,
) -> Result<(), String> {
    if values.len() > maximum_items {
        return Err(format!("runCompleted payload 的 {label} 超过协议上限"));
    }
    let mut identities = BTreeSet::new();
    for value in values {
        if value.trim().is_empty()
            || value.len() > maximum_length
            || !identities.insert(value.as_str())
        {
            return Err(format!(
                "runCompleted payload 的 {label} 包含空值、超长值或重复值"
            ));
        }
    }
    Ok(())
}

fn is_canonical_u64(value: &str) -> bool {
    value
        .parse::<u64>()
        .is_ok_and(|parsed| parsed.to_string() == value)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineSimulationRequest {
    pub protocol: &'static str,
    pub run_id: String,
    pub seed: String,
    pub project: EngineProjectInput,
    pub scenario: EngineScenarioInput,
    pub limits: EngineLimits,
    pub policies: EnginePolicies,
    pub runtime: EngineRuntimeOptions,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineProjectInput {
    pub project_root: String,
    pub asset_root: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineLimits {
    pub max_rounds: u32,
    pub wall_clock_timeout_seconds: u32,
    pub heartbeat_timeout_seconds: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EnginePolicies {
    pub choice_policy: EngineChoicePolicy,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineRuntimeOptions {
    pub rendering: bool,
    pub audio: bool,
    pub telemetry: &'static str,
    pub flush_each_round: bool,
}
