use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Mutex,
};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use domain::CommandError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};

const HANDOFF_URI_PREFIX: &str = "conquering-editor://map-import/?payload=";
const LEGACY_HANDOFF_URI_PREFIX: &str = "conquering-editor://map-import?payload=";
const HANDOFF_FORMATS: [&str; 2] = ["native-package-v3", "native-package-v4"];
const MAX_ARTIFACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_ENCODED_PAYLOAD_BYTES: usize = 64 * 1024;
const MAX_PENDING_HANDOFFS: usize = 32;
const MAX_INGRESS_ERRORS: usize = 16;
const MAX_HANDOFF_AGE: Duration = Duration::minutes(10);
const MAX_FUTURE_SKEW: Duration = Duration::minutes(5);
const PENDING_TTL: Duration = Duration::hours(1);
const SEEN_TTL: Duration = Duration::days(1);
const REGISTRY_FILE_NAME: &str = "map-editor-handoffs-v1.json";
const REGISTRY_FILE_VERSION: u8 = 1;
const MAX_REGISTRY_BYTES: u64 = 512 * 1024;
const MAX_SEEN_HANDOFFS: usize = 4_096;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapEditorHandoffV1 {
    pub version: u8,
    pub request_id: String,
    pub created_at: String,
    pub artifact_path: String,
    pub artifact_bytes: u64,
    pub sha256: String,
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PendingMapEditorHandoffV1 {
    #[serde(flatten)]
    pub handoff: MapEditorHandoffV1,
    pub received_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapEditorHandoffIngressErrorV1 {
    pub code: String,
    pub message: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingEntry {
    snapshot: PendingMapEditorHandoffV1,
    received_at: OffsetDateTime,
}

#[derive(Debug, Clone, Default)]
struct RegistryState {
    pending: BTreeMap<String, PendingEntry>,
    seen: BTreeMap<String, OffsetDateTime>,
    in_flight: BTreeSet<String>,
    ingress_errors: VecDeque<MapEditorHandoffIngressErrorV1>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RegistryFileV1 {
    version: u8,
    pending: Vec<PendingMapEditorHandoffV1>,
    seen: BTreeMap<String, String>,
}

#[derive(Debug)]
pub struct HandoffRegistry {
    state: Mutex<RegistryState>,
    root: PathBuf,
    state_path: PathBuf,
}

impl HandoffRegistry {
    pub fn open(root: &Path) -> Result<Self, CommandError> {
        let metadata = fs::symlink_metadata(root).map_err(|error| {
            handoff_error(
                "HANDOFF_STATE_UNAVAILABLE",
                format!("无法读取地图交付状态目录：{error}"),
                true,
            )
        })?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(handoff_error(
                "HANDOFF_STATE_UNAVAILABLE",
                "地图交付状态目录必须是非链接普通目录",
                false,
            ));
        }
        let root = fs::canonicalize(root).map_err(|error| {
            handoff_error(
                "HANDOFF_STATE_UNAVAILABLE",
                format!("无法解析地图交付状态目录：{error}"),
                true,
            )
        })?;
        let state_path = root.join(REGISTRY_FILE_NAME);
        let (mut state, state_file_exists) = load_registry_state(&state_path)?;
        if !state_file_exists || prune(&mut state, OffsetDateTime::now_utc()) {
            persist_registry_state(&root, &state_path, &state)?;
        }
        Ok(Self {
            state: Mutex::new(state),
            root,
            state_path,
        })
    }

    pub fn register(
        &self,
        handoff: MapEditorHandoffV1,
    ) -> Result<PendingMapEditorHandoffV1, CommandError> {
        self.update_persistent(move |state, now| {
            prune(state, now);
            if state.seen.contains_key(&handoff.request_id) {
                return Err(handoff_error(
                    "HANDOFF_REPLAYED",
                    "该地图交付请求已处理，拒绝重复接收",
                    false,
                ));
            }
            if let Some(existing) = state.pending.get(&handoff.request_id) {
                if existing.snapshot.handoff == handoff {
                    return Ok(existing.snapshot.clone());
                }
                return Err(handoff_error(
                    "HANDOFF_REQUEST_COLLISION",
                    "相同 request ID 对应了不同地图制品",
                    false,
                ));
            }
            if state.pending.len() >= MAX_PENDING_HANDOFFS {
                return Err(handoff_error(
                    "HANDOFF_QUEUE_FULL",
                    "待确认地图交付请求过多，请先处理现有请求",
                    true,
                ));
            }
            let received_at = now.format(&Rfc3339).map_err(|error| {
                CommandError::internal(format!("无法记录 handoff 接收时间：{error}"))
            })?;
            let snapshot = PendingMapEditorHandoffV1 {
                handoff,
                received_at,
            };
            state.pending.insert(
                snapshot.handoff.request_id.clone(),
                PendingEntry {
                    snapshot: snapshot.clone(),
                    received_at: now,
                },
            );
            Ok(snapshot)
        })
    }

    pub fn list(&self) -> Result<Vec<PendingMapEditorHandoffV1>, CommandError> {
        self.update_persistent(|state, now| {
            prune(state, now);
            Ok(state
                .pending
                .values()
                .map(|entry| entry.snapshot.clone())
                .collect())
        })
    }

    pub fn claim(&self, request_id: &str) -> Result<MapEditorHandoffV1, CommandError> {
        validate_request_id(request_id)?;
        self.update_persistent(|state, now| {
            prune(state, now);
            if state.in_flight.contains(request_id) {
                return Err(handoff_error(
                    "HANDOFF_BUSY",
                    "地图交付请求正在导入，请等待当前操作完成",
                    true,
                ));
            }
            let handoff = state
                .pending
                .get(request_id)
                .map(|entry| entry.snapshot.handoff.clone())
                .ok_or_else(|| {
                    handoff_error(
                        "UNKNOWN_HANDOFF",
                        "地图交付请求不存在、已过期或已处理",
                        false,
                    )
                })?;
            ensure_replay_guard_capacity(state)?;
            state.in_flight.insert(request_id.to_owned());
            Ok(handoff)
        })
    }

    pub fn reject(&self, request_id: &str) -> Result<bool, CommandError> {
        validate_request_id(request_id)?;
        self.update_persistent(|state, now| {
            prune(state, now);
            if state.in_flight.contains(request_id) {
                return Err(handoff_error(
                    "HANDOFF_BUSY",
                    "地图交付请求正在导入，不能同时拒绝",
                    true,
                ));
            }
            if !state.pending.contains_key(request_id) {
                return Ok(false);
            }
            ensure_replay_guard_capacity(state)?;
            state.pending.remove(request_id);
            state.seen.insert(request_id.to_owned(), now);
            Ok(true)
        })
    }

    pub fn complete(&self, request_id: &str) -> Result<(), CommandError> {
        validate_request_id(request_id)?;
        self.update_persistent(|state, now| {
            if !state.in_flight.contains(request_id) {
                return Err(handoff_error(
                    "HANDOFF_NOT_CLAIMED",
                    "地图交付请求没有有效的导入占用",
                    false,
                ));
            }
            if !state.pending.contains_key(request_id) {
                return Err(handoff_error(
                    "UNKNOWN_HANDOFF",
                    "地图交付请求已不在待确认队列中",
                    false,
                ));
            }
            state.in_flight.remove(request_id);
            state.pending.remove(request_id);
            state.seen.insert(request_id.to_owned(), now);
            prune(state, now);
            Ok(())
        })
    }

    pub fn release(&self, request_id: &str) -> Result<(), CommandError> {
        validate_request_id(request_id)?;
        let mut state = self.lock()?;
        if !state.in_flight.remove(request_id) {
            return Err(handoff_error(
                "HANDOFF_NOT_CLAIMED",
                "地图交付请求没有可解除的导入占用",
                false,
            ));
        }
        Ok(())
    }

    pub fn record_ingress_error(
        &self,
        code: String,
        message: String,
    ) -> Result<MapEditorHandoffIngressErrorV1, CommandError> {
        let occurred_at = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(|error| {
                CommandError::internal(format!("无法记录 handoff 错误时间：{error}"))
            })?;
        let entry = MapEditorHandoffIngressErrorV1 {
            code,
            message,
            occurred_at,
        };
        let mut state = self.lock()?;
        state.ingress_errors.push_back(entry.clone());
        while state.ingress_errors.len() > MAX_INGRESS_ERRORS {
            state.ingress_errors.pop_front();
        }
        Ok(entry)
    }

    pub fn take_ingress_errors(&self) -> Result<Vec<MapEditorHandoffIngressErrorV1>, CommandError> {
        let mut state = self.lock()?;
        Ok(state.ingress_errors.drain(..).collect())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, RegistryState>, CommandError> {
        self.state
            .lock()
            .map_err(|_| CommandError::internal("地图交付注册表锁已损坏"))
    }

    fn update_persistent<T>(
        &self,
        mutate: impl FnOnce(&mut RegistryState, OffsetDateTime) -> Result<T, CommandError>,
    ) -> Result<T, CommandError> {
        let mut state = self.lock()?;
        let previous = state.clone();
        let result = mutate(&mut state, OffsetDateTime::now_utc());
        let persistent_changed = state.pending != previous.pending || state.seen != previous.seen;
        if persistent_changed {
            if let Err(error) = persist_registry_state(&self.root, &self.state_path, &state) {
                *state = previous;
                return Err(error);
            }
        }
        if result.is_err() {
            state.in_flight = previous.in_flight;
            state.ingress_errors = previous.ingress_errors;
        }
        result
    }
}

pub fn is_map_editor_handoff_uri(value: &str) -> bool {
    encoded_handoff_payload(value).is_some()
}

pub fn parse_and_verify_handoff_uri(uri: &str) -> Result<MapEditorHandoffV1, CommandError> {
    let encoded = encoded_handoff_payload(uri).ok_or_else(|| {
        handoff_error("INVALID_HANDOFF_URI", "深链不是受支持的地图交付入口", false)
    })?;
    if encoded.is_empty()
        || encoded.len() > MAX_ENCODED_PAYLOAD_BYTES
        || encoded.contains(['&', '#', '?'])
    {
        return Err(handoff_error(
            "INVALID_HANDOFF_URI",
            "地图交付深链 payload 长度或结构无效",
            false,
        ));
    }
    let bytes = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| {
        handoff_error(
            "INVALID_HANDOFF_URI",
            "地图交付深链 payload 不是有效 base64url",
            false,
        )
    })?;
    if bytes.is_empty() || bytes.len() > MAX_ENCODED_PAYLOAD_BYTES {
        return Err(handoff_error(
            "INVALID_HANDOFF",
            "地图交付 JSON 超出安全预算",
            false,
        ));
    }
    let handoff: MapEditorHandoffV1 = serde_json::from_slice(&bytes).map_err(|error| {
        handoff_error(
            "INVALID_HANDOFF",
            format!("地图交付 JSON 无效：{error}"),
            false,
        )
    })?;
    validate_handoff(&handoff, true)?;
    verify_handoff_file(&handoff)?;
    Ok(handoff)
}

fn encoded_handoff_payload(uri: &str) -> Option<&str> {
    uri.strip_prefix(HANDOFF_URI_PREFIX)
        .or_else(|| uri.strip_prefix(LEGACY_HANDOFF_URI_PREFIX))
}

pub fn verify_handoff_file(handoff: &MapEditorHandoffV1) -> Result<(), CommandError> {
    validate_handoff(handoff, false)?;
    let path = PathBuf::from(&handoff.artifact_path);
    if !path.is_absolute() {
        return Err(handoff_error(
            "INVALID_HANDOFF_PATH",
            "地图交付路径必须是绝对路径",
            false,
        ));
    }
    let path_metadata = fs::symlink_metadata(&path).map_err(|error| {
        handoff_error(
            "HANDOFF_FILE_UNAVAILABLE",
            format!("无法检查地图交付文件：{error}"),
            true,
        )
    })?;
    validate_artifact_metadata(&path_metadata, handoff)?;
    let canonical = fs::canonicalize(&path).map_err(|error| {
        handoff_error(
            "HANDOFF_FILE_UNAVAILABLE",
            format!("无法解析地图交付文件：{error}"),
            true,
        )
    })?;
    if canonical != path {
        return Err(handoff_error(
            "INVALID_HANDOFF_PATH",
            "地图交付路径不是规范绝对路径",
            false,
        ));
    }
    let metadata = fs::symlink_metadata(&canonical).map_err(|error| {
        handoff_error(
            "HANDOFF_FILE_UNAVAILABLE",
            format!("无法读取地图交付文件：{error}"),
            true,
        )
    })?;
    validate_artifact_metadata(&metadata, handoff)?;
    if !same_file_snapshot(&path_metadata, &metadata) {
        return Err(handoff_error(
            "HANDOFF_FILE_CHANGED",
            "地图交付文件在路径解析期间发生变化",
            true,
        ));
    }
    let mut file = File::open(&canonical).map_err(|error| {
        handoff_error(
            "HANDOFF_FILE_UNAVAILABLE",
            format!("无法打开地图交付文件：{error}"),
            true,
        )
    })?;
    let opened_metadata = file.metadata().map_err(|error| {
        handoff_error(
            "HANDOFF_FILE_UNAVAILABLE",
            format!("无法复核已打开的地图交付文件：{error}"),
            true,
        )
    })?;
    validate_artifact_metadata(&opened_metadata, handoff)?;
    if !same_file_snapshot(&metadata, &opened_metadata) {
        return Err(handoff_error(
            "HANDOFF_FILE_CHANGED",
            "地图交付文件在打开期间发生变化",
            true,
        ));
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            handoff_error(
                "HANDOFF_FILE_UNAVAILABLE",
                format!("无法复核地图交付文件：{error}"),
                true,
            )
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let final_opened_metadata = file.metadata().map_err(|error| {
        handoff_error(
            "HANDOFF_FILE_UNAVAILABLE",
            format!("无法完成地图交付文件身份复检：{error}"),
            true,
        )
    })?;
    let final_path_metadata = fs::symlink_metadata(&canonical).map_err(|error| {
        handoff_error(
            "HANDOFF_FILE_UNAVAILABLE",
            format!("无法完成地图交付路径复检：{error}"),
            true,
        )
    })?;
    validate_artifact_metadata(&final_opened_metadata, handoff)?;
    validate_artifact_metadata(&final_path_metadata, handoff)?;
    if !same_file_snapshot(&opened_metadata, &final_opened_metadata)
        || !same_file_snapshot(&final_opened_metadata, &final_path_metadata)
    {
        return Err(handoff_error(
            "HANDOFF_FILE_CHANGED",
            "地图交付文件在哈希复核期间发生变化",
            true,
        ));
    }
    let actual = format!("{:x}", hasher.finalize());
    if actual != handoff.sha256 {
        return Err(handoff_error(
            "HANDOFF_FILE_CHANGED",
            "地图交付文件 SHA-256 与声明不一致",
            false,
        ));
    }
    Ok(())
}

fn validate_handoff(
    handoff: &MapEditorHandoffV1,
    enforce_freshness: bool,
) -> Result<(), CommandError> {
    if handoff.version != 1 || !HANDOFF_FORMATS.contains(&handoff.format.as_str()) {
        return Err(handoff_error(
            "INVALID_HANDOFF",
            "地图交付协议版本或格式无效",
            false,
        ));
    }
    validate_request_id(&handoff.request_id)?;
    if handoff.created_at.len() > 64
        || handoff.artifact_path.len() < 3
        || handoff.artifact_path.len() > 32_767
        || handoff.artifact_bytes == 0
        || handoff.artifact_bytes > MAX_ARTIFACT_BYTES
        || handoff.sha256.len() != 64
        || !handoff
            .sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(handoff_error(
            "INVALID_HANDOFF",
            "地图交付字段超出协议约束",
            false,
        ));
    }
    let created_at = OffsetDateTime::parse(&handoff.created_at, &Rfc3339).map_err(|_| {
        handoff_error(
            "INVALID_HANDOFF_TIME",
            "地图交付时间不是有效 RFC3339",
            false,
        )
    })?;
    if enforce_freshness {
        let now = OffsetDateTime::now_utc();
        if created_at < now - MAX_HANDOFF_AGE || created_at > now + MAX_FUTURE_SKEW {
            return Err(handoff_error(
                "EXPIRED_HANDOFF",
                "地图交付请求已过期或来源时钟偏差过大",
                false,
            ));
        }
    }
    Ok(())
}

fn validate_request_id(request_id: &str) -> Result<(), CommandError> {
    if !(16..=128).contains(&request_id.len())
        || !request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(handoff_error(
            "INVALID_HANDOFF_REQUEST_ID",
            "地图交付 request ID 不符合协议约束",
            false,
        ));
    }
    Ok(())
}

fn load_registry_state(path: &Path) -> Result<(RegistryState, bool), CommandError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok((RegistryState::default(), false));
        }
        Err(error) => {
            return Err(handoff_error(
                "HANDOFF_STATE_UNAVAILABLE",
                format!("无法读取地图交付状态文件：{error}"),
                true,
            ));
        }
    };
    validate_registry_file_metadata(&metadata)?;
    let mut file = File::open(path).map_err(|error| {
        handoff_error(
            "HANDOFF_STATE_UNAVAILABLE",
            format!("无法打开地图交付状态文件：{error}"),
            true,
        )
    })?;
    let opened_metadata = file.metadata().map_err(|error| {
        handoff_error(
            "HANDOFF_STATE_UNAVAILABLE",
            format!("无法复核地图交付状态文件：{error}"),
            true,
        )
    })?;
    validate_registry_file_metadata(&opened_metadata)?;
    if !same_file_snapshot(&metadata, &opened_metadata) {
        return Err(handoff_error(
            "HANDOFF_STATE_CHANGED",
            "地图交付状态文件在打开期间发生变化",
            true,
        ));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.by_ref()
        .take(MAX_REGISTRY_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            handoff_error(
                "HANDOFF_STATE_UNAVAILABLE",
                format!("无法读取地图交付状态文件：{error}"),
                true,
            )
        })?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_REGISTRY_BYTES {
        return Err(handoff_error(
            "INVALID_HANDOFF_STATE",
            "地图交付状态文件为空或超出安全预算",
            false,
        ));
    }
    let final_opened_metadata = file.metadata().map_err(|error| {
        handoff_error(
            "HANDOFF_STATE_UNAVAILABLE",
            format!("无法完成地图交付状态文件复检：{error}"),
            true,
        )
    })?;
    let final_path_metadata = fs::symlink_metadata(path).map_err(|error| {
        handoff_error(
            "HANDOFF_STATE_UNAVAILABLE",
            format!("无法完成地图交付状态路径复检：{error}"),
            true,
        )
    })?;
    validate_registry_file_metadata(&final_opened_metadata)?;
    validate_registry_file_metadata(&final_path_metadata)?;
    if bytes.len() as u64 != final_opened_metadata.len()
        || !same_file_snapshot(&opened_metadata, &final_opened_metadata)
        || !same_file_snapshot(&final_opened_metadata, &final_path_metadata)
    {
        return Err(handoff_error(
            "HANDOFF_STATE_CHANGED",
            "地图交付状态文件在读取期间发生变化",
            true,
        ));
    }

    let stored: RegistryFileV1 = serde_json::from_slice(&bytes).map_err(|error| {
        handoff_error(
            "INVALID_HANDOFF_STATE",
            format!("地图交付状态文件不是有效合同：{error}"),
            false,
        )
    })?;
    if stored.version != REGISTRY_FILE_VERSION
        || stored.pending.len() > MAX_PENDING_HANDOFFS
        || stored.seen.len() > MAX_SEEN_HANDOFFS
    {
        return Err(handoff_error(
            "INVALID_HANDOFF_STATE",
            "地图交付状态版本或条目数量无效",
            false,
        ));
    }

    let now = OffsetDateTime::now_utc();
    let mut state = RegistryState::default();
    for snapshot in stored.pending {
        validate_handoff(&snapshot.handoff, false).map_err(|error| {
            invalid_registry_state(format!("pending handoff 无效：{}", error.message))
        })?;
        let received_at = parse_registry_time(&snapshot.received_at, "pending 接收时间")?;
        let created_at = OffsetDateTime::parse(&snapshot.handoff.created_at, &Rfc3339)
            .map_err(|_| invalid_registry_state("pending 创建时间无效"))?;
        let creation_offset = created_at - received_at;
        if received_at > now + MAX_FUTURE_SKEW || creation_offset > MAX_FUTURE_SKEW {
            return Err(invalid_registry_state("pending 时间关系超出 handoff 合同"));
        }
        let request_id = snapshot.handoff.request_id.clone();
        if state
            .pending
            .insert(
                request_id,
                PendingEntry {
                    snapshot,
                    received_at,
                },
            )
            .is_some()
        {
            return Err(invalid_registry_state(
                "地图交付状态包含重复 pending request ID",
            ));
        }
    }
    for (request_id, completed_at) in stored.seen {
        validate_request_id(&request_id).map_err(|error| {
            invalid_registry_state(format!("seen request ID 无效：{}", error.message))
        })?;
        let completed_at = parse_registry_time(&completed_at, "seen 完成时间")?;
        if completed_at > now + MAX_FUTURE_SKEW {
            return Err(invalid_registry_state("seen 完成时间超出允许的未来偏差"));
        }
        state.seen.insert(request_id, completed_at);
    }
    if state
        .pending
        .keys()
        .any(|request_id| state.seen.contains_key(request_id))
    {
        return Err(invalid_registry_state("pending 与 seen request ID 冲突"));
    }
    Ok((state, true))
}

fn persist_registry_state(
    root: &Path,
    state_path: &Path,
    state: &RegistryState,
) -> Result<(), CommandError> {
    let root_metadata = fs::symlink_metadata(root).map_err(|error| {
        handoff_error(
            "HANDOFF_STATE_UNAVAILABLE",
            format!("无法检查地图交付状态目录：{error}"),
            true,
        )
    })?;
    if is_link_like(&root_metadata) || !root_metadata.is_dir() {
        return Err(handoff_error(
            "HANDOFF_STATE_UNAVAILABLE",
            "地图交付状态目录已被替换为链接或非目录",
            false,
        ));
    }
    if state_path.parent() != Some(root)
        || state_path.file_name().and_then(|value| value.to_str()) != Some(REGISTRY_FILE_NAME)
    {
        return Err(handoff_error(
            "HANDOFF_STATE_UNAVAILABLE",
            "地图交付状态文件不在受管目录中",
            false,
        ));
    }
    if state.pending.len() > MAX_PENDING_HANDOFFS || state.seen.len() > MAX_SEEN_HANDOFFS {
        return Err(invalid_registry_state("地图交付状态条目超过持久化上限"));
    }

    let mut pending = Vec::with_capacity(state.pending.len());
    for (request_id, entry) in &state.pending {
        if request_id != &entry.snapshot.handoff.request_id || state.seen.contains_key(request_id) {
            return Err(invalid_registry_state("地图交付内存状态身份不一致"));
        }
        validate_handoff(&entry.snapshot.handoff, false)?;
        let parsed_received_at =
            parse_registry_time(&entry.snapshot.received_at, "pending 接收时间")?;
        if parsed_received_at != entry.received_at {
            return Err(invalid_registry_state("pending 接收时间快照不一致"));
        }
        pending.push(entry.snapshot.clone());
    }
    let mut seen = BTreeMap::new();
    for (request_id, completed_at) in &state.seen {
        validate_request_id(request_id)?;
        let completed_at = completed_at.format(&Rfc3339).map_err(|error| {
            CommandError::internal(format!("无法编码 handoff 完成时间：{error}"))
        })?;
        seen.insert(request_id.clone(), completed_at);
    }
    let stored = RegistryFileV1 {
        version: REGISTRY_FILE_VERSION,
        pending,
        seen,
    };
    let mut bytes = serde_json::to_vec_pretty(&stored)
        .map_err(|error| CommandError::internal(format!("无法编码 handoff 状态：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_REGISTRY_BYTES {
        return Err(invalid_registry_state("地图交付状态序列化结果超出安全预算"));
    }
    match fs::symlink_metadata(state_path) {
        Ok(metadata) => validate_registry_file_metadata(&metadata)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(handoff_error(
                "HANDOFF_STATE_UNAVAILABLE",
                format!("无法检查地图交付状态目标：{error}"),
                true,
            ));
        }
    }
    storage::write_atomic(state_path, &bytes).map_err(|error| {
        handoff_error(
            "HANDOFF_STATE_WRITE_FAILED",
            format!(
                "无法原子保存地图交付状态（{}）：{}",
                error.code, error.message
            ),
            true,
        )
    })
}

fn validate_registry_file_metadata(metadata: &fs::Metadata) -> Result<(), CommandError> {
    if is_link_like(metadata)
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > MAX_REGISTRY_BYTES
    {
        return Err(invalid_registry_state(
            "地图交付状态必须是大小受限的非链接普通文件",
        ));
    }
    Ok(())
}

fn validate_artifact_metadata(
    metadata: &fs::Metadata,
    handoff: &MapEditorHandoffV1,
) -> Result<(), CommandError> {
    if is_link_like(metadata)
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > MAX_ARTIFACT_BYTES
        || metadata.len() != handoff.artifact_bytes
    {
        return Err(handoff_error(
            "HANDOFF_FILE_CHANGED",
            "地图交付文件类型、大小或安全预算不符合声明",
            false,
        ));
    }
    Ok(())
}

fn parse_registry_time(value: &str, label: &str) -> Result<OffsetDateTime, CommandError> {
    if value.is_empty() || value.len() > 64 {
        return Err(invalid_registry_state(format!("{label}长度无效")));
    }
    OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| invalid_registry_state(format!("{label}不是有效 RFC3339")))
}

fn ensure_replay_guard_capacity(state: &RegistryState) -> Result<(), CommandError> {
    if state.seen.len() + state.in_flight.len() >= MAX_SEEN_HANDOFFS {
        return Err(handoff_error(
            "HANDOFF_REPLAY_GUARD_FULL",
            "地图交付防重放记录已满，请等待旧记录过期后重试",
            true,
        ));
    }
    Ok(())
}

fn prune(state: &mut RegistryState, now: OffsetDateTime) -> bool {
    let seen_before = state.seen.len();
    state
        .seen
        .retain(|_, completed_at| now - *completed_at <= SEEN_TTL);
    let mut changed = state.seen.len() != seen_before;
    let mut expired_pending = state
        .pending
        .iter()
        .filter_map(|(request_id, entry)| {
            (!state.in_flight.contains(request_id) && now - entry.received_at > PENDING_TTL)
                .then_some((request_id.clone(), entry.received_at))
        })
        .collect::<Vec<_>>();
    expired_pending.sort_by_key(|(_, received_at)| *received_at);
    for (request_id, _) in expired_pending {
        if state.seen.len() + state.in_flight.len() >= MAX_SEEN_HANDOFFS {
            break;
        }
        state.pending.remove(&request_id);
        state.seen.insert(request_id, now);
        changed = true;
    }
    changed
}

#[cfg(unix)]
fn same_file_snapshot(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    left.dev() == right.dev()
        && left.ino() == right.ino()
        && left.mode() == right.mode()
        && left.len() == right.len()
        && left.mtime() == right.mtime()
        && left.mtime_nsec() == right.mtime_nsec()
}

#[cfg(windows)]
fn same_file_snapshot(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    left.file_attributes() == right.file_attributes()
        && left.creation_time() == right.creation_time()
        && left.last_write_time() == right.last_write_time()
        && left.file_size() == right.file_size()
}

#[cfg(unix)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn invalid_registry_state(message: impl Into<String>) -> CommandError {
    handoff_error("INVALID_HANDOFF_STATE", message, false)
}

fn handoff_error(code: &'static str, message: impl Into<String>, retryable: bool) -> CommandError {
    CommandError::new(code, message, retryable)
}
