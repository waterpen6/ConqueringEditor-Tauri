use std::{
    collections::BTreeSet,
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use domain::CommandError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{
    path_security::is_link_like,
    session_checkpoint::{
        canonical_regular_directory, path_text, validate_project_session_resource,
        ProjectSessionResource,
    },
    validate_operation_id, write_atomic,
};

const HISTORY_ROOT_DIRECTORY: &str = "semantic-history";
const EVENTS_DIRECTORY: &str = "events";
const MANIFEST_FILE_NAME: &str = "manifest.json";
const SESSION_KIND: &str = "semantic-history-session";
const EVENT_KIND: &str = "semantic-history-event";
const PROTOCOL_VERSION: u32 = 1;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

const MAX_EVENT_BYTES: u64 = crate::session_checkpoint::MAX_SESSION_CHECKPOINT_BYTES * 4;
const MAX_SESSION_EVENT_BYTES: u64 = 256 * 1024 * 1024;
const MAX_EVENTS: usize = 10_000;
const MAX_RESOURCE_CHANGES: usize = crate::session_checkpoint::MAX_SESSION_RESOURCES * 2;
const MAX_RESOURCE_HASH_FILES: usize = 50_000;


const MAX_RESOURCE_HASH_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const JSON_SAFE_INTEGER_MAX: u64 = 9_007_199_254_740_991;
const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SemanticHistoryAction {
    SessionStarted,
    Import,
    Record,
    Undo,
    Redo,
    Save,
    Deploy,
    StateTransition,
    ExternalRefresh,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticHistoryResourceContentHashes {
    pub current_version_hash: String,
    pub saved_version_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticHistoryResourceChange {
    pub resource_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<ProjectSessionResource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_content_hashes: Option<SemanticHistoryResourceContentHashes>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ProjectSessionResource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_content_hashes: Option<SemanticHistoryResourceContentHashes>,
}

impl SemanticHistoryResourceChange {
    pub fn pending(
        resource_id: impl Into<String>,
        before: Option<ProjectSessionResource>,
        after: Option<ProjectSessionResource>,
    ) -> Self {
        Self {
            resource_id: resource_id.into(),
            before,
            before_content_hashes: None,
            after,
            after_content_hashes: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticHistoryEventPayload {
    pub operation_id: String,
    pub action: SemanticHistoryAction,
    pub revision_before: u64,
    pub revision_after: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descriptor: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_changes: Vec<SemanticHistoryResourceChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticHistorySessionManifest {
    pub version: u32,
    pub kind: String,
    pub session_id: String,
    pub owner_pid: u32,
    pub project_root: String,
    pub working_copy_root: String,
    pub created_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemanticHistoryEvent {
    pub version: u32,
    pub kind: String,
    pub session_id: String,
    pub sequence: u64,
    pub recorded_at_unix_ms: u64,
    pub previous_hash: String,
    pub payload: SemanticHistoryEventPayload,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticHistoryIssue {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemanticHistoryScan {
    pub manifest: SemanticHistorySessionManifest,
    pub events: Vec<SemanticHistoryEvent>,
    pub issues: Vec<SemanticHistoryIssue>,
}

#[derive(Debug)]
pub struct SemanticHistoryWriter {
    session_id: String,
    events_root: PathBuf,
    working_copy_root: PathBuf,
    next_sequence: u64,
    previous_hash: String,
    current_revision: Option<u64>,
    event_bytes: u64,
}

#[derive(Debug)]
pub struct VerifiedSemanticHistoryHashes {
    working_copy_root: PathBuf,
    hashes: std::collections::BTreeMap<String, String>,
    directory_hashes: std::collections::BTreeMap<String, String>,
}

impl VerifiedSemanticHistoryHashes {
    pub fn hash_for_locator(&self, locator: &str) -> Option<&str> {
        self.hashes.get(locator).map(String::as_str)
    }

    pub fn directory_hash_for_locator(&self, locator: &str) -> Option<&str> {
        self.directory_hashes.get(locator).map(String::as_str)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticHistoryHashInput<'a> {
    version: u32,
    kind: &'a str,
    session_id: &'a str,
    sequence: u64,
    recorded_at_unix_ms: u64,
    previous_hash: &'a str,
    payload: &'a SemanticHistoryEventPayload,
}

pub fn create_semantic_history_session(
    working_copy_root: &Path,
    project_root: &Path,
    session_id: &str,
) -> Result<SemanticHistoryWriter, CommandError> {
    validate_operation_id(session_id).map_err(|_| history_error("语义历史会话 ID 无效"))?;
    let working_copy_root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    let project_root = canonical_regular_directory(project_root, "工程根目录")?;
    let history_root = ensure_direct_child_directory(
        &working_copy_root,
        HISTORY_ROOT_DIRECTORY,
        "语义历史根目录",
    )?;
    let session_root = history_root.join(session_id);
    match fs::symlink_metadata(&session_root) {
        Ok(_) => return Err(history_error("同名语义历史会话已经存在，拒绝混入旧事件链")),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(history_error(format!("无法检查语义历史会话目录：{error}"))),
    }
    fs::create_dir(&session_root)
        .map_err(|error| history_error(format!("无法创建语义历史会话目录：{error}")))?;
    let session_root = canonical_direct_child(&history_root, &session_root, "语义历史会话目录")?;
    let events_root =
        ensure_direct_child_directory(&session_root, EVENTS_DIRECTORY, "语义历史事件目录")?;
    let manifest = SemanticHistorySessionManifest {
        version: PROTOCOL_VERSION,
        kind: SESSION_KIND.into(),
        session_id: session_id.into(),
        owner_pid: std::process::id(),
        project_root: path_text(&project_root, "工程根目录")?,
        working_copy_root: path_text(&working_copy_root, "工作副本根目录")?,
        created_at_unix_ms: current_unix_ms()?,
    };
    validate_manifest(&manifest, &working_copy_root, session_id, true)?;
    let mut bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| history_error(format!("无法编码语义历史清单：{error}")))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(history_error("语义历史会话清单超过 64 KiB 安全上限"));
    }
    write_atomic(&session_root.join(MANIFEST_FILE_NAME), &bytes)
        .map_err(|error| history_error(format!("无法持久化语义历史清单：{}", error.message)))?;
    Ok(SemanticHistoryWriter {
        session_id: session_id.into(),
        events_root,
        working_copy_root,
        next_sequence: 1,
        previous_hash: GENESIS_HASH.into(),
        current_revision: None,
        event_bytes: 0,
    })
}

pub fn prehash_semantic_history_resources(
    working_copy_root: &Path,
    resources: &[ProjectSessionResource],
) -> Result<VerifiedSemanticHistoryHashes, CommandError> {
    prehash_semantic_history_resources_with_observer(working_copy_root, resources, &mut |_, _| {})
}



pub fn prehash_semantic_history_resources_with_observer(
    working_copy_root: &Path,
    resources: &[ProjectSessionResource],
    observe_directory: &mut dyn FnMut(&str, &str),
) -> Result<VerifiedSemanticHistoryHashes, CommandError> {
    let working_copy_root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    let mut hashes = std::collections::BTreeMap::new();
    let mut directory_hashes = std::collections::BTreeMap::new();
    for resource in resources {
        for locator in [&resource.current_version, &resource.saved_version] {
            if hashes.contains_key(locator) { continue; }
            let mut records = Vec::new();
            let hash = resource_tree_hash_with_records(&working_copy_root, locator, Some(&mut records))?;
            let directory = crate::directory_tree::contract_records(records, "SEMANTIC_HISTORY_INVALID")?;
            hashes.insert(locator.clone(), hash);
            observe_directory(locator, &directory.sha256);
            directory_hashes.insert(locator.clone(), directory.sha256);
        }
    }
    Ok(VerifiedSemanticHistoryHashes {
        working_copy_root,
        hashes,
        directory_hashes,
    })
}

#[cfg(test)]
mod prehash_loading_tests {
    use super::*;

    #[test]
    fn observer_reports_only_complete_directories_and_does_not_accept_a_partial_session() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("one")).unwrap();
        std::fs::write(root.path().join("one/map.bin"), b"original pixels").unwrap();
        let resource = |id: &str| ProjectSessionResource {
            resource_id: id.into(), resource_kind: crate::ProjectSessionResourceKind::ProjectArtifact,
            format: "native-v4".into(), source_path: None, source_artifact_sha256: None,
            current_version: id.into(), saved_version: id.into(), deployed_version: Some(id.into()),
            source_baseline_sha256: None, migration_report: None,
        };
        let resources = [resource("one")];
        let mut observed = Vec::new();
        let verified = prehash_semantic_history_resources_with_observer(root.path(), &resources,
            &mut |locator, hash| observed.push((locator.to_owned(), hash.to_owned()))).unwrap();
        assert_eq!(observed.len(), 1);
        assert_eq!(observed[0].0, "one");
        assert_eq!(Some(observed[0].1.as_str()), verified.directory_hash_for_locator("one"));
        assert_eq!(verified.hash_for_locator("one"),
            prehash_semantic_history_resources(root.path(), &resources).unwrap().hash_for_locator("one"));
        observed.clear();
        let result = prehash_semantic_history_resources_with_observer(root.path(), &[resource("one"), resource("missing")],
            &mut |locator, hash| observed.push((locator.to_owned(), hash.to_owned())));
        assert!(result.is_err());
        assert_eq!(observed.len(), 1);
        assert_eq!(observed[0].0, "one");
    }
}

impl SemanticHistoryWriter {
    pub fn resume(scan: &SemanticHistoryScan) -> Result<Self, CommandError> {
        if !scan.issues.is_empty() {
            return Err(history_error("包含损坏尾部的语义历史不能继续追加"));
        }
        let working_copy_root = canonical_regular_directory(
            Path::new(&scan.manifest.working_copy_root),
            "工作副本根目录",
        )?;
        let history_root = canonical_existing_child(
            &working_copy_root,
            &working_copy_root.join(HISTORY_ROOT_DIRECTORY),
            "语义历史根目录",
        )?;
        let session_root = canonical_existing_child(
            &history_root,
            &history_root.join(&scan.manifest.session_id),
            "语义历史会话目录",
        )?;
        let events_root = canonical_existing_child(
            &session_root,
            &session_root.join(EVENTS_DIRECTORY),
            "语义历史事件目录",
        )?;
        let next_sequence = u64::try_from(scan.events.len())
            .map_err(|_| history_error("语义历史事件数量超出 u64 范围"))?
            .checked_add(1)
            .ok_or_else(|| history_error("语义历史事件序号溢出"))?;
        let event_bytes = scan.events.iter().try_fold(0, |total, event| {
            let path = events_root.join(format!("{:020}.json", event.sequence));
            let metadata = fs::symlink_metadata(path)
                .map_err(|error| history_error(format!("无法读取历史容量：{error}")))?;
            if is_link_like(&metadata) || !metadata.is_file() {
                return Err(history_error("历史事件必须是非链接普通文件"));
            }
            checked_event_budget(total, metadata.len())
        })?;
        Ok(Self {
            session_id: scan.manifest.session_id.clone(),
            events_root,
            working_copy_root,
            next_sequence,
            previous_hash: scan
                .events
                .last()
                .map(|event| event.hash.clone())
                .unwrap_or_else(|| GENESIS_HASH.into()),
            current_revision: scan.events.last().map(|event| event.payload.revision_after),
            event_bytes,
        })
    }
}

impl SemanticHistoryWriter {
    pub fn append(
        &mut self,
        payload: SemanticHistoryEventPayload,
    ) -> Result<SemanticHistoryEvent, CommandError> {
        self.append_with_hash_cache(payload, &mut std::collections::BTreeMap::new())
    }

    pub fn append_session_started_with_verified_hashes(
        &mut self,
        payload: SemanticHistoryEventPayload,
        verified: &VerifiedSemanticHistoryHashes,
    ) -> Result<SemanticHistoryEvent, CommandError> {
        if self.next_sequence != 1 || payload.action != SemanticHistoryAction::SessionStarted {
            return Err(history_error(
                "预计算资源摘要只能用于语义历史的 session-started 首事件",
            ));
        }
        if self.working_copy_root != verified.working_copy_root {
            return Err(history_error(
                "预计算资源摘要与当前语义历史的工作副本根目录不一致",
            ));
        }
        let mut hash_cache = verified.hashes.clone();
        self.append_with_hash_cache(payload, &mut hash_cache)
    }

    fn append_with_hash_cache(
        &mut self,
        mut payload: SemanticHistoryEventPayload,
        hash_cache: &mut std::collections::BTreeMap<String, String>,
    ) -> Result<SemanticHistoryEvent, CommandError> {
        if self.next_sequence == 1 && payload.action != SemanticHistoryAction::SessionStarted {
            return Err(history_error("语义历史第一条事件必须是 session-started"));
        }
        if self.next_sequence > 1 && payload.action == SemanticHistoryAction::SessionStarted {
            return Err(history_error(
                "语义历史只能在第一条事件声明 session-started",
            ));
        }
        if self
            .current_revision
            .is_some_and(|revision| revision != payload.revision_before)
        {
            return Err(history_error("语义历史事件 revision 链不连续"));
        }
        payload
            .resource_changes
            .sort_by(|left, right| left.resource_id.cmp(&right.resource_id));
        populate_content_hashes(&self.working_copy_root, &mut payload, hash_cache)?;
        validate_payload(&self.working_copy_root, &payload, hash_cache)?;
        if self.next_sequence as usize > MAX_EVENTS {
            return Err(history_error(format!(
                "单个语义历史会话最多允许 {MAX_EVENTS} 条事件"
            )));
        }
        let recorded_at_unix_ms = current_unix_ms()?;
        let hash = event_hash(
            &self.session_id,
            self.next_sequence,
            recorded_at_unix_ms,
            &self.previous_hash,
            &payload,
        )?;
        let event = SemanticHistoryEvent {
            version: PROTOCOL_VERSION,
            kind: EVENT_KIND.into(),
            session_id: self.session_id.clone(),
            sequence: self.next_sequence,
            recorded_at_unix_ms,
            previous_hash: self.previous_hash.clone(),
            payload,
            hash,
        };
        let mut bytes = serde_json::to_vec(&event)
            .map_err(|error| history_error(format!("无法编码语义历史事件：{error}")))?;
        bytes.push(b'\n');
        let event_bytes = checked_event_budget(self.event_bytes, bytes.len() as u64)?;
        let path = self
            .events_root
            .join(format!("{:020}.json", self.next_sequence));
        reject_existing_event_target(&path)?;
        write_atomic(&path, &bytes)
            .map_err(|error| history_error(format!("无法持久化语义历史事件：{}", error.message)))?;
        self.next_sequence += 1;
        self.previous_hash = event.hash.clone();
        self.current_revision = Some(event.payload.revision_after);
        self.event_bytes = event_bytes;
        Ok(event)
    }
}

pub fn scan_semantic_history_session(
    working_copy_root: &Path,
    session_id: &str,
) -> Result<SemanticHistoryScan, CommandError> {
    scan_session(working_copy_root, session_id, true)
}

pub(crate) fn scan_semantic_history_for_retention(
    working_copy_root: &Path, session_id: &str,
) -> Result<SemanticHistoryScan, CommandError> {
    scan_session(working_copy_root, session_id, false)
}

fn scan_session(working_copy_root: &Path, session_id: &str, verify_resources: bool) -> Result<SemanticHistoryScan, CommandError> {
    validate_operation_id(session_id).map_err(|_| history_error("语义历史会话 ID 无效"))?;
    let working_copy_root = canonical_regular_directory(working_copy_root, "工作副本根目录")?;
    let history_root = canonical_existing_child(
        &working_copy_root,
        &working_copy_root.join(HISTORY_ROOT_DIRECTORY),
        "语义历史根目录",
    )?;
    let session_root = canonical_existing_child(
        &history_root,
        &history_root.join(session_id),
        "语义历史会话目录",
    )?;
    let manifest_path = session_root.join(MANIFEST_FILE_NAME);
    let manifest: SemanticHistorySessionManifest =
        read_bounded_json(&manifest_path, MAX_MANIFEST_BYTES, "语义历史会话清单")?;
    validate_manifest(&manifest, &working_copy_root, session_id, verify_resources)?;
    let events_root = canonical_existing_child(
        &session_root,
        &session_root.join(EVENTS_DIRECTORY),
        "语义历史事件目录",
    )?;
    let mut entries = fs::read_dir(&events_root)
        .map_err(|error| history_error(format!("无法枚举语义历史事件：{error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| history_error(format!("无法读取语义历史事件项：{error}")))?;
    if entries.len() > MAX_EVENTS {
        return Err(history_error(format!(
            "单个语义历史会话的事件数量不能超过 {MAX_EVENTS}"
        )));
    }
    entries.sort_by_key(|entry| entry.file_name());

    let mut events = Vec::new();
    let mut issues = Vec::new();
    let mut previous_hash = GENESIS_HASH.to_owned();
    let mut previous_revision = None;
    let mut resource_hash_cache = std::collections::BTreeMap::new();
    let mut event_bytes = 0;
    for (index, entry) in entries.into_iter().enumerate() {
        let expected_sequence = index as u64 + 1;
        let path = entry.path();
        let expected_name = format!("{expected_sequence:020}.json");
        if entry.file_name().to_str() != Some(expected_name.as_str()) {
            issues.push(SemanticHistoryIssue {
                path,
                message: "语义历史事件文件名或序号不连续".into(),
            });
            break;
        }
        let event =
            match read_bounded_json_with_size::<SemanticHistoryEvent>(&path,
                MAX_EVENT_BYTES.min(MAX_SESSION_EVENT_BYTES - event_bytes), "语义历史事件或会话剩余容量")
            {
                Ok((event, size)) => {
                    event_bytes += size;
                    event
                }
                Err(error) => {
                    issues.push(SemanticHistoryIssue {
                        path,
                        message: error.message,
                    });
                    break;
                }
            };
        if let Err(error) = validate_event(
            &working_copy_root,
            session_id,
            expected_sequence,
            &previous_hash,
            &event,
            &mut resource_hash_cache,
            verify_resources,
        ) {
            issues.push(SemanticHistoryIssue {
                path,
                message: error.message,
            });
            break;
        }
        if expected_sequence == 1 && event.payload.action != SemanticHistoryAction::SessionStarted {
            issues.push(SemanticHistoryIssue {
                path,
                message: "语义历史第一条事件必须是 session-started".into(),
            });
            break;
        }
        if expected_sequence > 1 && event.payload.action == SemanticHistoryAction::SessionStarted {
            issues.push(SemanticHistoryIssue {
                path,
                message: "语义历史只能在第一条事件声明 session-started".into(),
            });
            break;
        }
        if previous_revision.is_some_and(|revision| revision != event.payload.revision_before) {
            issues.push(SemanticHistoryIssue {
                path,
                message: "语义历史事件 revision 链不连续".into(),
            });
            break;
        }
        previous_hash = event.hash.clone();
        previous_revision = Some(event.payload.revision_after);
        events.push(event);
    }

    Ok(SemanticHistoryScan {
        manifest,
        events,
        issues,
    })
}

fn validate_manifest(
    manifest: &SemanticHistorySessionManifest,
    working_copy_root: &Path,
    session_id: &str,
    require_project: bool,
) -> Result<(), CommandError> {
    if manifest.version != PROTOCOL_VERSION || manifest.kind != SESSION_KIND {
        return Err(history_error("语义历史会话清单版本或类型不受支持"));
    }
    if manifest.session_id != session_id {
        return Err(history_error("语义历史会话 ID 与目录名不一致"));
    }
    validate_operation_id(&manifest.session_id)
        .map_err(|_| history_error("语义历史会话清单包含无效会话 ID"))?;
    if manifest.owner_pid == 0 {
        return Err(history_error("语义历史会话清单包含无效进程 ID"));
    }
    if manifest.created_at_unix_ms == 0 || manifest.created_at_unix_ms > JSON_SAFE_INTEGER_MAX {
        return Err(history_error("语义历史会话清单时间戳无效"));
    }
    if manifest.working_copy_root != path_text(working_copy_root, "工作副本根目录")? {
        return Err(history_error(
            "语义历史声明的工作副本根目录与当前受控根不一致",
        ));
    }
    let project_root = PathBuf::from(&manifest.project_root);
    if !project_root.is_absolute() || manifest.project_root.contains('\0') {
        return Err(history_error("语义历史工程根目录不是有效绝对路径"));
    }
    
    
    if !require_project { return Ok(()); }
    let canonical_project = canonical_regular_directory(&project_root, "语义历史工程根目录")?;
    if manifest.project_root != path_text(&canonical_project, "工程根目录")? {
        return Err(history_error("语义历史工程根目录不是规范路径"));
    }
    Ok(())
}

fn validate_event(
    working_copy_root: &Path,
    session_id: &str,
    expected_sequence: u64,
    expected_previous_hash: &str,
    event: &SemanticHistoryEvent,
    hash_cache: &mut std::collections::BTreeMap<String, String>,
    verify_resources: bool,
) -> Result<(), CommandError> {
    if event.version != PROTOCOL_VERSION || event.kind != EVENT_KIND {
        return Err(history_error("语义历史事件版本或类型不受支持"));
    }
    if event.session_id != session_id || event.sequence != expected_sequence {
        return Err(history_error("语义历史事件会话或序号不连续"));
    }
    if event.recorded_at_unix_ms == 0 || event.recorded_at_unix_ms > JSON_SAFE_INTEGER_MAX {
        return Err(history_error("语义历史事件时间戳无效"));
    }
    if event.previous_hash != expected_previous_hash || !is_sha256_hex(&event.hash) {
        return Err(history_error("语义历史事件哈希链不连续"));
    }
    let actual_hash = event_hash(
        session_id,
        event.sequence,
        event.recorded_at_unix_ms,
        &event.previous_hash,
        &event.payload,
    )?;
    if event.hash != actual_hash {
        return Err(history_error("语义历史事件内容与 SHA-256 摘要不一致"));
    }
    if verify_resources {
        validate_payload(working_copy_root, &event.payload, hash_cache)?;
    } else {
        for change in &event.payload.resource_changes {
            for resource in change.before.iter().chain(change.after.iter()) {
                for locator in std::iter::once(&resource.current_version)
                    .chain(std::iter::once(&resource.saved_version)).chain(resource.deployed_version.iter()) {
                    if locator.is_empty() || locator.contains(['\\', ':', '\0']) || locator.starts_with('/')
                        || locator.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
                        return Err(history_error("历史引用包含不安全的工作副本定位"));
                    }
                }
            }
        }
    }
    Ok(())
}

fn validate_payload(
    working_copy_root: &Path,
    payload: &SemanticHistoryEventPayload,
    hash_cache: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), CommandError> {
    validate_operation_id(&payload.operation_id)
        .map_err(|_| history_error("语义历史事件包含无效操作 ID"))?;
    if payload.revision_before == 0
        || payload.revision_after == 0
        || payload.revision_before > JSON_SAFE_INTEGER_MAX
        || payload.revision_after > JSON_SAFE_INTEGER_MAX
        || payload.revision_after < payload.revision_before
    {
        return Err(history_error("语义历史事件 revision 无效"));
    }
    match payload.action {
        SemanticHistoryAction::Record => {
            validate_edit_id(payload.edit_id.as_deref())?;
            if !payload.descriptor.as_ref().is_some_and(Value::is_object) {
                return Err(history_error("record 事件必须包含对象形式的稳定语义描述"));
            }
        }
        SemanticHistoryAction::Undo | SemanticHistoryAction::Redo => {
            validate_edit_id(payload.edit_id.as_deref())?;
            if payload.descriptor.is_some() {
                return Err(history_error("undo/redo 事件只能引用已有 edit ID"));
            }
        }
        SemanticHistoryAction::SessionStarted
        | SemanticHistoryAction::Import
        | SemanticHistoryAction::Save
        | SemanticHistoryAction::Deploy
        | SemanticHistoryAction::StateTransition
        | SemanticHistoryAction::ExternalRefresh => {
            if payload.edit_id.is_some() || payload.descriptor.is_some() {
                return Err(history_error("非编辑事件不能携带 edit ID 或语义描述"));
            }
        }
    }
    let increments_revision = matches!(
        payload.action,
        SemanticHistoryAction::Record
            | SemanticHistoryAction::Undo
            | SemanticHistoryAction::Redo
            | SemanticHistoryAction::Deploy
            | SemanticHistoryAction::ExternalRefresh
    );
    let expected_after = if increments_revision {
        payload
            .revision_before
            .checked_add(1)
            .ok_or_else(|| history_error("语义历史事件 revision 溢出"))?
    } else {
        payload.revision_before
    };
    if payload.revision_after != expected_after {
        return Err(history_error("语义历史事件 action 与 revision 迁移不一致"));
    }
    if payload.resource_changes.len() > MAX_RESOURCE_CHANGES {
        return Err(history_error(format!(
            "单条语义历史事件最多允许 {MAX_RESOURCE_CHANGES} 个资源迁移"
        )));
    }
    let mut resource_ids = BTreeSet::new();
    for change in &payload.resource_changes {
        validate_operation_id(&change.resource_id)
            .map_err(|_| history_error("语义历史事件包含无效资源 ID"))?;
        if !resource_ids.insert(change.resource_id.as_str()) {
            return Err(history_error("语义历史事件包含重复资源迁移"));
        }
        if change.before.is_none() && change.after.is_none() {
            return Err(history_error("资源迁移不能同时缺少前后状态"));
        }
        for (resource, declared_hashes) in [
            (
                change.before.as_ref(),
                change.before_content_hashes.as_ref(),
            ),
            (change.after.as_ref(), change.after_content_hashes.as_ref()),
        ] {
            if resource.is_none() != declared_hashes.is_none() {
                return Err(history_error(
                    "资源状态与 current/saved 内容摘要必须同时存在或同时缺失",
                ));
            }
            let Some(resource) = resource else {
                continue;
            };
            if resource.resource_id != change.resource_id {
                return Err(history_error("资源迁移身份与资源状态不一致"));
            }
            validate_project_session_resource(working_copy_root, resource)
                .map_err(|error| history_error(error.message))?;
            let declared_hashes = declared_hashes.expect("已验证资源与内容摘要同时存在");
            validate_declared_resource_hash(
                working_copy_root,
                &resource.resource_id,
                "currentVersion",
                &resource.current_version,
                &declared_hashes.current_version_hash,
                hash_cache,
            )?;
            validate_declared_resource_hash(
                working_copy_root,
                &resource.resource_id,
                "savedVersion",
                &resource.saved_version,
                &declared_hashes.saved_version_hash,
                hash_cache,
            )?;
        }
        if let (Some(before), Some(after)) = (&change.before, &change.after) {
            if before.resource_id != after.resource_id
                || before.resource_kind != after.resource_kind
                || before.format != after.format
                || before.source_path != after.source_path
            {
                return Err(history_error("资源迁移不能改变资源身份、种类、格式或来源"));
            }
        }
    }
    if payload
        .resource_changes
        .windows(2)
        .any(|changes| changes[0].resource_id >= changes[1].resource_id)
    {
        return Err(history_error("语义历史资源迁移必须按 ID 严格排序"));
    }
    Ok(())
}

fn populate_content_hashes(
    working_copy_root: &Path,
    payload: &mut SemanticHistoryEventPayload,
    cache: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), CommandError> {
    for change in &mut payload.resource_changes {
        change.before_content_hashes = change
            .before
            .as_ref()
            .map(|resource| resource_content_hashes(working_copy_root, resource, cache))
            .transpose()?;
        change.after_content_hashes = change
            .after
            .as_ref()
            .map(|resource| resource_content_hashes(working_copy_root, resource, cache))
            .transpose()?;
    }
    Ok(())
}

fn resource_content_hashes(
    working_copy_root: &Path,
    resource: &ProjectSessionResource,
    cache: &mut std::collections::BTreeMap<String, String>,
) -> Result<SemanticHistoryResourceContentHashes, CommandError> {
    Ok(SemanticHistoryResourceContentHashes {
        current_version_hash: cached_tree_hash(
            working_copy_root,
            &resource.current_version,
            cache,
        )?,
        saved_version_hash: cached_tree_hash(working_copy_root, &resource.saved_version, cache)?,
    })
}

fn validate_declared_resource_hash(
    working_copy_root: &Path,
    resource_id: &str,
    version_field: &str,
    locator: &str,
    declared_hash: &str,
    cache: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), CommandError> {
    if !is_sha256_hex(declared_hash) {
        return Err(history_error(format!(
            "语义历史资源 {resource_id} 的 {version_field} 摘要不是小写 SHA-256"
        )));
    }
    let actual_hash = cached_tree_hash(working_copy_root, locator, cache)?;
    if actual_hash != declared_hash {
        return Err(history_error(format!(
            "语义历史资源 {resource_id} 的 {version_field} 目录内容摘要不一致"
        )));
    }
    Ok(())
}

fn cached_tree_hash(
    working_copy_root: &Path,
    locator: &str,
    cache: &mut std::collections::BTreeMap<String, String>,
) -> Result<String, CommandError> {
    if let Some(hash) = cache.get(locator) {
        return Ok(hash.clone());
    }
    let hash = resource_tree_hash(working_copy_root, locator)?;
    cache.insert(locator.into(), hash.clone());
    Ok(hash)
}

fn resource_tree_hash(working_copy_root: &Path, locator: &str) -> Result<String, CommandError> {
    resource_tree_hash_with_records(working_copy_root, locator, None)
}

fn resource_tree_hash_with_records(
    working_copy_root: &Path,
    locator: &str,
    mut records: Option<&mut Vec<crate::directory_tree::TreeRecord>>,
) -> Result<String, CommandError> {
    let root = crate::session_checkpoint::resolve_working_copy_locator(working_copy_root, locator)?;
    let mut pending = vec![root.clone()];
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    while let Some(directory) = pending.pop() {
        let metadata = fs::symlink_metadata(&directory)
            .map_err(|error| history_error(format!("无法复检语义历史资源目录：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_dir() {
            return Err(history_error("语义历史资源目录在枚举期间发生变化"));
        }
        let mut entries = fs::read_dir(&directory)
            .map_err(|error| history_error(format!("无法枚举语义历史资源版本：{error}")))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| history_error(format!("无法读取语义历史资源条目：{error}")))?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let metadata = entry.metadata().map_err(|error| {
                history_error(format!("无法读取语义历史资源条目元数据：{error}"))
            })?;
            if is_link_like(&metadata) {
                return Err(history_error("语义历史资源版本不能包含链接或重解析点"));
            }
            if metadata.is_dir() {
                if let Some(records) = records.as_deref_mut() {
                    let relative = crate::directory_tree::normalized_relative_path(
                        &root, &path, "语义历史资源", "SEMANTIC_HISTORY_INVALID")?;
                    records.push(crate::directory_tree::TreeRecord::Directory(relative));
                }
                pending.push(path);
                continue;
            }
            if !metadata.is_file() {
                return Err(history_error("语义历史资源版本包含不支持的文件类型"));
            }
            total_bytes = total_bytes
                .checked_add(metadata.len())
                .ok_or_else(|| history_error("语义历史资源总体积计算溢出"))?;
            if total_bytes > MAX_RESOURCE_HASH_BYTES {
                return Err(history_error("语义历史资源总体积超过 2 GiB 摘要上限"));
            }
            let relative = path
                .strip_prefix(&root)
                .map_err(|_| history_error("语义历史资源条目越出版本目录"))?;
            let mut parts = Vec::new();
            for component in relative.components() {
                let std::path::Component::Normal(component) = component else {
                    return Err(history_error("语义历史资源包含无效相对路径"));
                };
                parts.push(
                    component
                        .to_str()
                        .ok_or_else(|| history_error("语义历史资源路径不是有效 UTF-8"))?,
                );
            }
            let relative = parts.join("/");
            if relative.is_empty() {
                return Err(history_error("语义历史资源文件相对路径不能为空"));
            }
            files.push((relative, path, metadata.len()));
            if files.len() > MAX_RESOURCE_HASH_FILES {
                return Err(history_error(format!(
                    "语义历史资源文件数量超过 {MAX_RESOURCE_HASH_FILES}"
                )));
            }
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    let mut hasher = Sha256::new();
    hasher.update(b"CE-RESOURCE-TREE-V1\0");
    for batch in files.chunks(128) {
      
      
      let opened = crate::file_batch_exchange::run_file_batch(batch, &|(_, path, size)| {
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| history_error(format!("无法复检语义历史资源文件：{error}")))?;
        if is_link_like(&metadata) || !metadata.is_file() || metadata.len() != *size {
            return Err(history_error("语义历史资源文件在校验期间发生变化"));
        }
        fs::File::open(path)
            .map_err(|error| history_error(format!("无法打开语义历史资源文件：{error}")))
      })?;
      for ((relative, _, size), mut file) in batch.iter().zip(opened) {
        let size = *size;
        let record_path = relative.clone();
        let relative = relative.as_bytes();
        let path_length = u32::try_from(relative.len())
            .map_err(|_| history_error("语义历史资源路径长度超出 u32"))?;
        hasher.update(path_length.to_le_bytes());
        hasher.update(relative);
        hasher.update(size.to_le_bytes());
        let mut buffer = [0u8; 64 * 1024];
        let mut file_hasher = records.as_ref().map(|_| Sha256::new());
        let mut observed = 0u64;
        loop {
            let read = file
                .read(&mut buffer)
                .map_err(|error| history_error(format!("无法读取语义历史资源文件：{error}")))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            observed += read as u64;
            if let Some(file_hasher) = file_hasher.as_mut() { file_hasher.update(&buffer[..read]); }
        }
        if observed != size { return Err(history_error("语义历史资源文件在校验期间发生变化")); }
        if let (Some(records), Some(file_hasher)) = (records.as_deref_mut(), file_hasher) {
            records.push(crate::directory_tree::TreeRecord::File {
                path: record_path, byte_length: size, sha256: file_hasher.finalize().into(),
            });
        }
      }
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn validate_edit_id(edit_id: Option<&str>) -> Result<(), CommandError> {
    let edit_id = edit_id.ok_or_else(|| history_error("编辑事件缺少 edit ID"))?;
    validate_operation_id(edit_id).map_err(|_| history_error("编辑事件包含无效 edit ID"))
}

fn event_hash(
    session_id: &str,
    sequence: u64,
    recorded_at_unix_ms: u64,
    previous_hash: &str,
    payload: &SemanticHistoryEventPayload,
) -> Result<String, CommandError> {
    if !is_sha256_hex(previous_hash) {
        return Err(history_error("语义历史前序哈希无效"));
    }
    let input = SemanticHistoryHashInput {
        version: PROTOCOL_VERSION,
        kind: EVENT_KIND,
        session_id,
        sequence,
        recorded_at_unix_ms,
        previous_hash,
        payload,
    };
    let bytes = serde_json::to_vec(&input)
        .map_err(|error| history_error(format!("无法编码语义历史哈希输入：{error}")))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn ensure_direct_child_directory(
    parent: &Path,
    name: &str,
    label: &str,
) -> Result<PathBuf, CommandError> {
    let path = parent.join(name);
    match fs::create_dir(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
        Err(error) => return Err(history_error(format!("无法创建{label}：{error}"))),
    }
    canonical_direct_child(parent, &path, label)
}

fn canonical_existing_child(
    parent: &Path,
    path: &Path,
    label: &str,
) -> Result<PathBuf, CommandError> {
    canonical_direct_child(parent, path, label)
}

fn canonical_direct_child(
    parent: &Path,
    path: &Path,
    label: &str,
) -> Result<PathBuf, CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| history_error(format!("无法读取{label}：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(history_error(format!("{label}必须是非符号链接目录")));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| history_error(format!("无法解析{label}：{error}")))?;
    if canonical.parent() != Some(parent) {
        return Err(history_error(format!("{label}越出受控父目录")));
    }
    Ok(canonical)
}

fn read_bounded_json<T: for<'de> Deserialize<'de>>(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<T, CommandError> {
    read_bounded_json_with_size(path, max_bytes, label).map(|(value, _)| value)
}

fn read_bounded_json_with_size<T: for<'de> Deserialize<'de>>(
    path: &Path,
    maximum_bytes: u64,
    label: &str,
) -> Result<(T, u64), CommandError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| history_error(format!("无法读取{label}元数据：{error}")))?;
    if is_link_like(&metadata) || !metadata.is_file() || metadata.len() > maximum_bytes {
        return Err(history_error(format!("{label}必须是非链接普通文件且不超过 {maximum_bytes} 字节")));
    }
    let mut bytes = Vec::new();
    fs::File::open(path).and_then(|file| file.take(maximum_bytes + 1).read_to_end(&mut bytes))
        .map_err(|error| history_error(format!("无法读取{label}：{error}")))?;
    if bytes.len() as u64 > maximum_bytes {
        return Err(history_error(format!("{label} 超过 {maximum_bytes} 字节安全上限")));
    }
    let value = serde_json::from_slice(&bytes)
        .map_err(|error| history_error(format!("{label} JSON 无效：{error}")))?;
    Ok((value, bytes.len() as u64))
}

fn checked_event_budget(current: u64, next: u64) -> Result<u64, CommandError> {
    if next > MAX_EVENT_BYTES {
        return Err(history_error(format!("语义历史事件为 {next} 字节，超过 {} MiB 安全上限",
            MAX_EVENT_BYTES / (1024 * 1024))));
    }
    current.checked_add(next).filter(|total| *total <= MAX_SESSION_EVENT_BYTES)
        .ok_or_else(|| history_error(format!("语义历史会话累计超过 {} MiB 安全上限，请保存工程后重新打开，建立新的历史会话",
            MAX_SESSION_EVENT_BYTES / (1024 * 1024))))
}

fn reject_existing_event_target(path: &Path) -> Result<(), CommandError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(history_error(
            "语义历史事件目标已经存在，拒绝覆盖不可变事件",
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(history_error(format!("无法检查语义历史事件目标：{error}"))),
    }
}

fn current_unix_ms() -> Result<u64, CommandError> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| history_error("系统时间早于 Unix Epoch"))?
        .as_millis();
    let millis = u64::try_from(millis).map_err(|_| history_error("系统时间戳超出 u64 范围"))?;
    if millis == 0 || millis > JSON_SAFE_INTEGER_MAX {
        return Err(history_error("系统时间戳超出 JSON 安全整数范围"));
    }
    Ok(millis)
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn history_error(message: impl Into<String>) -> CommandError {
    CommandError::new("SEMANTIC_HISTORY_FAILED", message, true)
}

#[cfg(test)]
mod capacity_tests {
    use super::*;

    #[test]
    fn supported_large_map_resources_hash_without_removing_the_upper_bound() {
        let temporary = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(temporary.path()).unwrap();
        let payload = root.join("payload.bin");
        fs::write(&payload, vec![0u8; 16 * 1024 * 1024]).unwrap();
        let version = root.join("version");
        fs::create_dir(&version).unwrap();
        
        
        for index in 0..65 {
            fs::hard_link(&payload, version.join(format!("{index:03}.bin"))).unwrap();
        }
        assert!(is_sha256_hex(&resource_tree_hash(&root, "version").unwrap()));
        for index in 65..129 {
            fs::hard_link(&payload, version.join(format!("{index:03}.bin"))).unwrap();
        }
        assert!(resource_tree_hash(&root, "version").unwrap_err().message.contains("2 GiB"));
    }

    #[test]
    fn event_and_session_budgets_remain_bounded() {
        assert!(checked_event_budget(0, 338_341).is_ok());
        assert_eq!(checked_event_budget(0, MAX_EVENT_BYTES).unwrap(), MAX_EVENT_BYTES);
        assert!(checked_event_budget(0, MAX_EVENT_BYTES + 1).is_err());
        assert!(checked_event_budget(MAX_SESSION_EVENT_BYTES - MAX_EVENT_BYTES, MAX_EVENT_BYTES).is_ok());
        assert!(checked_event_budget(MAX_SESSION_EVENT_BYTES, 1).is_err());
        assert!(checked_event_budget(u64::MAX, 1).is_err());
    }
}
