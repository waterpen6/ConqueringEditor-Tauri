use std::collections::{BTreeMap, BTreeSet};

use adapters::ArtifactKind;
use domain::CommandError;

const CORE_OWNER_ID: &str = "core.artifact-importers";
const AUTO_FORMAT_HINT: &str = "auto";

const NATIVE_PACKAGE_HINTS: &[&str] = &["native-v1", "native-v2", "native-v3", "native-v4"];
const WC2_PROJECT_HINTS: &[&str] = &[
    "wc2map-v1",
    "wc2map-v2",
    "wc2map-v3",
    "wc2map-v4",
    "wc2map-v5",
    "wc2map-v6",
    "wc2map-v7",
    "wc2map-v8",
];
const NATIVE_SOURCE_HINTS: &[&str] = &["native-source"];
const SCENARIO_HINTS: &[&str] = &["scenario-xml"];
const SCENARIO_EVENTS_HINTS: &[&str] = &["scenario-events-xml"];
const BATTLE_ENTRY_CANDIDATE_HINTS: &[&str] = &["battle-entry-candidates-v1"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactImportSourceKind {
    File,
    Directory,
    FileOrDirectory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactImportRoute {
    NativePackage,
    Wc2Project,
    NativeSource,
    ScenarioXml,
    ScenarioEventsXml,
    BattleEntryCandidates,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactImportProviderRegistration {
    pub provider_id: String,
    pub source_kind: ArtifactImportSourceKind,
    pub route: ArtifactImportRoute,
    pub detected_kind: Option<ArtifactKind>,
    pub format_hints: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactImportProviderOwnerToken {
    owner_id: String,
    generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactImportProviderDescriptor {
    pub provider_id: String,
    pub owner_id: String,
    pub generation: u64,
    pub source_kind: ArtifactImportSourceKind,
    pub route: ArtifactImportRoute,
    pub detected_kind: Option<ArtifactKind>,
    pub format_hints: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ArtifactImportResolution {
    pub(super) route: ArtifactImportRoute,
    pub(super) detected_kind: Option<ArtifactKind>,
    pub(super) requested_hint: String,
}

#[derive(Debug, Clone)]
struct ProviderEntry {
    owner_id: String,
    generation: u64,
    registration: ArtifactImportProviderRegistration,
}

#[derive(Debug, Clone)]
pub(super) struct ArtifactImportProviderRegistry {
    entries: BTreeMap<String, ProviderEntry>,
    next_generation: u64,
}

impl Default for ArtifactImportProviderRegistry {
    fn default() -> Self {
        let mut registry = Self {
            entries: BTreeMap::new(),
            next_generation: 1,
        };
        registry
            .replace_owner(CORE_OWNER_ID, &core_provider_registrations())
            .expect("内置制品导入 Provider 必须满足静态注册约束");
        registry
    }
}

impl ArtifactImportProviderRegistry {
    pub(super) fn source_kind_for_hint(
        &self,
        format_hint: Option<&str>,
    ) -> Result<ArtifactImportSourceKind, CommandError> {
        let requested = format_hint.unwrap_or(AUTO_FORMAT_HINT);
        if requested == AUTO_FORMAT_HINT {
            return Ok(ArtifactImportSourceKind::File);
        }
        self.entry_for_hint(requested)
            .map(|entry| entry.registration.source_kind)
            .ok_or_else(|| self.unsupported_hint(requested))
    }

    pub(super) fn resolve(
        &self,
        format_hint: Option<&str>,
        detected_kind: Option<ArtifactKind>,
    ) -> Result<ArtifactImportResolution, CommandError> {
        let requested = format_hint.unwrap_or(AUTO_FORMAT_HINT);
        if requested == AUTO_FORMAT_HINT {
            let detected = detected_kind.ok_or_else(|| {
                CommandError::new(
                    "UNSUPPORTED_CAPABILITY",
                    "自动导入要求可识别的普通文件；原版/MOD 目录、ZIP 或散文件请显式选择 native-source",
                    false,
                )
                .field("artifactPath")
            })?;
            let entry = self.entry_for_detected_kind(detected).ok_or_else(|| {
                CommandError::new(
                    "UNSUPPORTED_CAPABILITY",
                    "当前路径不是已注册的 native v1-v4 ZIP、.wc2map v1-v8、WC2 场景 XML 或 scenario_events.xml；APK、游戏工程和原版/MOD 资源必须显式选择 native-source 模式",
                    false,
                )
                .field("artifactPath")
            })?;
            return Ok(ArtifactImportResolution {
                route: entry.registration.route,
                detected_kind: entry.registration.detected_kind,
                requested_hint: AUTO_FORMAT_HINT.into(),
            });
        }

        let entry = self
            .entry_for_hint(requested)
            .ok_or_else(|| self.unsupported_hint(requested))?;
        if entry.registration.detected_kind != detected_kind {
            return Err(CommandError::new(
                "FORMAT_HINT_MISMATCH",
                format!(
                    "格式提示 {requested} 与实际路径类型 {} 不一致",
                    detected_kind_label(detected_kind)
                ),
                false,
            )
            .field("formatHint"));
        }
        let requested_hint = entry
            .registration
            .format_hints
            .iter()
            .find(|hint| hint.as_str() == requested)
            .cloned()
            .ok_or_else(|| CommandError::internal("导入 Provider 格式提示索引漂移"))?;
        Ok(ArtifactImportResolution {
            route: entry.registration.route,
            detected_kind: entry.registration.detected_kind,
            requested_hint,
        })
    }

    pub(super) fn replace_owner(
        &mut self,
        owner_id: &str,
        registrations: &[ArtifactImportProviderRegistration],
    ) -> Result<ArtifactImportProviderOwnerToken, CommandError> {
        validate_owner_id(owner_id)?;
        if registrations.is_empty() {
            return Err(registry_error("制品导入 Provider owner 不能注册空批次"));
        }
        for registration in registrations {
            if !provider_belongs_to_owner(&registration.provider_id, owner_id) {
                return Err(registry_error(format!(
                    "制品导入 Provider {} 必须位于 owner {owner_id} 的命名空间",
                    registration.provider_id
                )));
            }
        }
        let mut candidate = self.clone();
        candidate
            .entries
            .retain(|_, entry| entry.owner_id != owner_id);
        let generation = candidate.next_generation;
        candidate.next_generation = candidate
            .next_generation
            .checked_add(1)
            .ok_or_else(|| registry_error("制品导入 Provider generation 已耗尽"))?;
        candidate.register_batch(owner_id, generation, registrations)?;
        *self = candidate;
        Ok(ArtifactImportProviderOwnerToken {
            owner_id: owner_id.into(),
            generation,
        })
    }

    pub(super) fn unregister_owner(&mut self, token: &ArtifactImportProviderOwnerToken) -> bool {
        let matching_count = self
            .entries
            .values()
            .filter(|entry| entry.owner_id == token.owner_id)
            .count();
        if matching_count == 0
            || self.entries.values().any(|entry| {
                entry.owner_id == token.owner_id && entry.generation != token.generation
            })
        {
            return false;
        }
        self.entries
            .retain(|_, entry| entry.owner_id != token.owner_id);
        true
    }

    pub(super) fn descriptors(&self) -> Vec<ArtifactImportProviderDescriptor> {
        self.entries
            .values()
            .map(|entry| ArtifactImportProviderDescriptor {
                provider_id: entry.registration.provider_id.clone(),
                owner_id: entry.owner_id.clone(),
                generation: entry.generation,
                source_kind: entry.registration.source_kind,
                route: entry.registration.route,
                detected_kind: entry.registration.detected_kind,
                format_hints: entry.registration.format_hints.clone(),
            })
            .collect()
    }

    fn register_batch(
        &mut self,
        owner_id: &str,
        generation: u64,
        registrations: &[ArtifactImportProviderRegistration],
    ) -> Result<(), CommandError> {
        let mut batch_ids = BTreeSet::new();
        let mut batch_hints = BTreeSet::new();
        let mut batch_detected_kinds = Vec::new();
        for registration in registrations {
            validate_registration(registration)?;
            if !batch_ids.insert(registration.provider_id.as_str()) {
                return Err(registry_error(format!(
                    "制品导入 Provider owner {owner_id} 重复声明 {}",
                    registration.provider_id
                )));
            }
            for hint in &registration.format_hints {
                if !batch_hints.insert(hint.as_str()) {
                    return Err(registry_error(format!(
                        "制品导入 Provider owner {owner_id} 重复声明格式提示 {hint}"
                    )));
                }
            }
            if let Some(kind) = registration.detected_kind {
                if batch_detected_kinds.contains(&kind) {
                    return Err(registry_error(format!(
                        "制品导入 Provider owner {owner_id} 重复接管探测类型 {}",
                        detected_kind_label(Some(kind))
                    )));
                }
                batch_detected_kinds.push(kind);
            }
        }

        for registration in registrations {
            if let Some(existing) = self.entries.get(&registration.provider_id) {
                return Err(registry_error(format!(
                    "制品导入 Provider {} 已由 {} 注册，{owner_id} 无权接管",
                    registration.provider_id, existing.owner_id
                )));
            }
            for hint in &registration.format_hints {
                if let Some(existing) = self.entry_for_hint(hint) {
                    return Err(registry_error(format!(
                        "格式提示 {hint} 已由 {} 的 {} 接管",
                        existing.owner_id, existing.registration.provider_id
                    )));
                }
            }
            if let Some(kind) = registration.detected_kind {
                if let Some(existing) = self.entry_for_detected_kind(kind) {
                    return Err(registry_error(format!(
                        "探测类型 {} 已由 {} 的 {} 接管",
                        detected_kind_label(Some(kind)),
                        existing.owner_id,
                        existing.registration.provider_id
                    )));
                }
            }
        }

        for registration in registrations {
            self.entries.insert(
                registration.provider_id.clone(),
                ProviderEntry {
                    owner_id: owner_id.into(),
                    generation,
                    registration: registration.clone(),
                },
            );
        }
        Ok(())
    }

    fn entry_for_hint(&self, hint: &str) -> Option<&ProviderEntry> {
        self.entries
            .values()
            .find(|entry| {
                entry
                    .registration
                    .format_hints
                    .iter()
                    .any(|candidate| candidate == hint)
            })
    }

    fn entry_for_detected_kind(&self, kind: ArtifactKind) -> Option<&ProviderEntry> {
        self.entries
            .values()
            .find(|entry| entry.registration.detected_kind == Some(kind))
    }

    fn unsupported_hint(&self, hint: &str) -> CommandError {
        let mut supported = self
            .entries
            .values()
            .flat_map(|entry| entry.registration.format_hints.iter().map(String::as_str))
            .collect::<Vec<_>>();
        supported.push(AUTO_FORMAT_HINT);
        supported.sort_unstable();
        supported.dedup();
        CommandError::new(
            "UNSUPPORTED_CAPABILITY",
            format!(
                "工程导入格式提示 {hint} 没有已注册 Provider；当前接受 {}",
                supported.join("、")
            ),
            false,
        )
        .field("formatHint")
    }
}

fn core_provider_registrations() -> [ArtifactImportProviderRegistration; 6] {
    [
        ArtifactImportProviderRegistration {
            provider_id: "core.artifact-importers.native-package".into(),
            source_kind: ArtifactImportSourceKind::File,
            route: ArtifactImportRoute::NativePackage,
            detected_kind: Some(ArtifactKind::NativePackage),
            format_hints: owned_hints(NATIVE_PACKAGE_HINTS),
        },
        ArtifactImportProviderRegistration {
            provider_id: "core.artifact-importers.wc2-project".into(),
            source_kind: ArtifactImportSourceKind::File,
            route: ArtifactImportRoute::Wc2Project,
            detected_kind: Some(ArtifactKind::Wc2Project),
            format_hints: owned_hints(WC2_PROJECT_HINTS),
        },
        ArtifactImportProviderRegistration {
            provider_id: "core.artifact-importers.native-source".into(),
            source_kind: ArtifactImportSourceKind::FileOrDirectory,
            route: ArtifactImportRoute::NativeSource,
            detected_kind: None,
            format_hints: owned_hints(NATIVE_SOURCE_HINTS),
        },
        ArtifactImportProviderRegistration {
            provider_id: "core.artifact-importers.scenario-xml".into(),
            source_kind: ArtifactImportSourceKind::File,
            route: ArtifactImportRoute::ScenarioXml,
            detected_kind: Some(ArtifactKind::ScenarioXml),
            format_hints: owned_hints(SCENARIO_HINTS),
        },
        ArtifactImportProviderRegistration {
            provider_id: "core.artifact-importers.scenario-events-xml".into(),
            source_kind: ArtifactImportSourceKind::File,
            route: ArtifactImportRoute::ScenarioEventsXml,
            detected_kind: Some(ArtifactKind::ScenarioEventsXml),
            format_hints: owned_hints(SCENARIO_EVENTS_HINTS),
        },
        ArtifactImportProviderRegistration {
            provider_id: "core.artifact-importers.battle-entry-candidates".into(),
            source_kind: ArtifactImportSourceKind::Directory,
            route: ArtifactImportRoute::BattleEntryCandidates,
            detected_kind: None,
            format_hints: owned_hints(BATTLE_ENTRY_CANDIDATE_HINTS),
        },
    ]
}

fn owned_hints(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
}

fn validate_registration(
    registration: &ArtifactImportProviderRegistration,
) -> Result<(), CommandError> {
    if !valid_id(&registration.provider_id) {
        return Err(registry_error(format!(
            "制品导入 Provider ID {} 必须使用点分 kebab-case",
            registration.provider_id
        )));
    }
    if registration.format_hints.is_empty() {
        return Err(registry_error(format!(
            "制品导入 Provider {} 没有声明格式提示",
            registration.provider_id
        )));
    }
    for hint in &registration.format_hints {
        if hint == AUTO_FORMAT_HINT || !valid_id(hint) {
            return Err(registry_error(format!(
                "制品导入 Provider {} 的格式提示 {hint} 无效；auto 由宿主保留",
                registration.provider_id
            )));
        }
    }
    let expected = match registration.route {
        ArtifactImportRoute::NativePackage => (
            ArtifactImportSourceKind::File,
            Some(ArtifactKind::NativePackage),
        ),
        ArtifactImportRoute::Wc2Project => (
            ArtifactImportSourceKind::File,
            Some(ArtifactKind::Wc2Project),
        ),
        ArtifactImportRoute::NativeSource => (ArtifactImportSourceKind::FileOrDirectory, None),
        ArtifactImportRoute::ScenarioXml => (
            ArtifactImportSourceKind::File,
            Some(ArtifactKind::ScenarioXml),
        ),
        ArtifactImportRoute::ScenarioEventsXml => (
            ArtifactImportSourceKind::File,
            Some(ArtifactKind::ScenarioEventsXml),
        ),
        ArtifactImportRoute::BattleEntryCandidates => {
            (ArtifactImportSourceKind::Directory, None)
        }
    };
    if (registration.source_kind, registration.detected_kind) != expected {
        return Err(registry_error(format!(
            "制品导入 Provider {} 的来源类型、探测类型与路由不一致",
            registration.provider_id
        )));
    }
    Ok(())
}

fn validate_owner_id(owner_id: &str) -> Result<(), CommandError> {
    if valid_id(owner_id) {
        return Ok(());
    }
    Err(registry_error(format!(
        "制品导入 Provider owner {} 无效",
        if owner_id.is_empty() {
            "<empty>"
        } else {
            owner_id
        }
    )))
}

fn provider_belongs_to_owner(provider_id: &str, owner_id: &str) -> bool {
    provider_id == owner_id
        || provider_id
            .strip_prefix(owner_id)
            .is_some_and(|suffix| suffix.starts_with('.'))
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value
            .split('.')
            .all(|segment| !segment.is_empty() && valid_id_segment(segment))
}

fn valid_id_segment(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    bytes.first().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.last().is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-'
        })
}

fn detected_kind_label(kind: Option<ArtifactKind>) -> &'static str {
    match kind {
        Some(ArtifactKind::NativePackage) => "native ZIP",
        Some(ArtifactKind::Wc2Project) => ".wc2map",
        Some(ArtifactKind::ScenarioXml) => "scenario XML",
        Some(ArtifactKind::ScenarioEventsXml) => "scenario_events.xml",
        Some(ArtifactKind::NativeLooseFile) => "原生散文件",
        Some(ArtifactKind::RemakeProject) => "WC2 工程目录",
        Some(ArtifactKind::Unknown) => "未知文件",
        None => "原版/MOD 文件或目录",
    }
}

fn registry_error(message: impl Into<String>) -> CommandError {
    CommandError::new("ARTIFACT_IMPORT_PROVIDER_INVALID", message, false)
}
