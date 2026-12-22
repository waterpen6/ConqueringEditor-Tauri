use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use serde_json::{json, Value};
use storage::{
    ProjectSessionResource, SemanticHistoryAction, SemanticHistoryEventPayload,
    SemanticHistoryResourceChange,
};

use super::{
    semantic_edit_battle_entry_history_reference, CommandEnvelope, CommandError, CommandResult,
    MapSemanticEditTarget, SemanticEdit, SemanticEditSlot, SemanticEditTarget,
    WorkspaceHistoryEntry, WorkspaceHistorySnapshot, WorkspaceService,
    SEMANTIC_HISTORY_RESIDENT_PER_STACK,
};
use crate::country_visuals::changed_country_visual_sprites;

const HISTORY_OVERVIEW_LIMIT: usize = 100;

pub(super) enum SemanticHistoryOperation {
    Import,
    Save,
    PendingRecord,
    Record { edit_id: String, descriptor: Value },
    Undo { edit_id: String },
    Redo { edit_id: String },
    Deploy,
    StateTransition,
    ExternalRefresh,
}

impl SemanticHistoryOperation {
    pub(super) fn record(edit: &SemanticEdit) -> Self {
        Self::Record {
            edit_id: edit.edit_id.clone(),
            descriptor: edit_descriptor(edit),
        }
    }
}

impl WorkspaceService {
    pub fn query_workspace_history(
        &self,
        request: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandResult<WorkspaceHistorySnapshot>, CommandError> {
        request.validate_api_version()?;
        self.check_revision(request.expected_revision)?;
        let summary = self.project_summary()?;
        let total_undo = self.history.undo_len();
        let entries = self
            .history
            .entries()
            .take(total_undo)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .take(HISTORY_OVERVIEW_LIMIT)
            .enumerate()
            .map(|(index, slot)| {
                let descriptor = slot.resident.as_ref().map_or_else(
                    || {
                        json!({
                            "schemaVersion": 1,
                            "kind": "unloaded-history-entry",
                            "operationId": slot.edit_id.as_str(),
                        })
                    },
                    |edit| edit_descriptor(edit),
                );
                let affected_entities = slot
                    .resident
                    .as_ref()
                    .map_or_else(Vec::new, |edit| edit.affected_entities());
                WorkspaceHistoryEntry {
                    edit_id: slot.edit_id.clone(),
                    steps_back: index + 1,
                    descriptor,
                    affected_entities,
                }
            })
            .collect();
        Ok(CommandResult {
            operation_id: request.operation_id,
            revision: summary.revision,
            value: WorkspaceHistorySnapshot {
                revision: summary.revision,
                total_undo,
                total_redo: self.history.redo_len(),
                entries,
            },
            warnings: Vec::new(),
        })
    }

    pub(super) fn record_semantic_edit(&mut self, edit: SemanticEdit) -> Arc<SemanticEdit> {
        let edit = Arc::new(edit);
        let mut slot = SemanticEditSlot::resident(Arc::clone(&edit));
        if self.semantic_history.is_none() {
            slot.pinned = true;
        }
        self.history.record(slot);
        self.compact_semantic_history_residency();
        edit
    }

    pub(super) fn pin_semantic_history_edit(&mut self, edit_id: &str) {
        if let Some(slot) = self
            .history
            .undo_entries_mut()
            .iter_mut()
            .find(|slot| slot.edit_id == edit_id)
        {
            slot.pinned = true;
            return;
        }
        if let Some(slot) = self
            .history
            .redo_entries_mut()
            .iter_mut()
            .find(|slot| slot.edit_id == edit_id)
        {
            slot.pinned = true;
        }
    }

    pub(super) fn undo_semantic_edit(&mut self) -> Result<Arc<SemanticEdit>, CommandError> {
        self.ensure_semantic_history_edge_resident(true)
    }

    pub(super) fn redo_semantic_edit(&mut self) -> Result<Arc<SemanticEdit>, CommandError> {
        self.ensure_semantic_history_edge_resident(false)
    }

    pub(super) fn compact_semantic_history_residency(&mut self) {
        release_dormant_history_entries(self.history.undo_entries_mut());
        release_dormant_history_entries(self.history.redo_entries_mut());
    }

    fn ensure_semantic_history_edge_resident(
        &mut self,
        undo: bool,
    ) -> Result<Arc<SemanticEdit>, CommandError> {
        let slot = if undo {
            self.history.peek_undo()
        } else {
            self.history.peek_redo()
        }
        .ok_or_else(|| {
            CommandError::new(
                if undo {
                    "NOTHING_TO_UNDO"
                } else {
                    "NOTHING_TO_REDO"
                },
                if undo {
                    "没有可撤销的操作"
                } else {
                    "没有可重做的操作"
                },
                false,
            )
        })?;
        if let Some(edit) = &slot.resident {
            return Ok(Arc::clone(edit));
        }
        let edit_ids = {
            let entries = if undo {
                self.history.undo_entries_mut()
            } else {
                self.history.redo_entries_mut()
            };
            entries
                .iter()
                .rev()
                .take(SEMANTIC_HISTORY_RESIDENT_PER_STACK)
                .filter(|slot| slot.resident.is_none())
                .map(|slot| slot.edit_id.clone())
                .collect::<Vec<_>>()
        };
        let working_copy_root = self
            .working_copy_root
            .clone()
            .ok_or_else(|| CommandError::internal("工作副本根目录尚未配置"))?;
        let session_id = self
            .session_id
            .clone()
            .ok_or_else(|| CommandError::internal("当前工程会话尚未配置"))?;
        let mut rebuilt = crate::session_restore::rebuild_semantic_history_edits(
            &working_copy_root,
            &session_id,
            &edit_ids,
        )?;
        let entries = if undo {
            self.history.undo_entries_mut()
        } else {
            self.history.redo_entries_mut()
        };
        let hydrate_start = entries
            .len()
            .saturating_sub(SEMANTIC_HISTORY_RESIDENT_PER_STACK);
        for slot in &mut entries[hydrate_start..] {
            let Some(edit) = rebuilt.remove(&slot.edit_id) else {
                continue;
            };
            if edit.edit_id != slot.edit_id {
                return Err(CommandError::internal("磁盘 History 编辑身份与栈条目不一致"));
            }
            slot.battle_entry_reference = semantic_edit_battle_entry_history_reference(&edit);
            slot.resident = Some(edit);
        }
        entries
            .last()
            .and_then(|slot| slot.resident.as_ref())
            .map(Arc::clone)
            .ok_or_else(|| CommandError::internal("磁盘 History 栈顶编辑重建失败"))
    }
}

fn release_dormant_history_entries(entries: &mut [SemanticEditSlot]) {
    let release_count = entries
        .len()
        .saturating_sub(SEMANTIC_HISTORY_RESIDENT_PER_STACK);
    for entry in &mut entries[..release_count] {
        entry.release();
    }
}

pub(super) fn resource_state_map(
    resources: Vec<ProjectSessionResource>,
) -> BTreeMap<String, ProjectSessionResource> {
    resources
        .into_iter()
        .map(|resource| (resource.resource_id.clone(), resource))
        .collect()
}

pub(super) fn session_started_payload(
    operation_id: &str,
    revision: u64,
    resources: &[ProjectSessionResource],
) -> SemanticHistoryEventPayload {
    SemanticHistoryEventPayload {
        operation_id: operation_id.into(),
        action: SemanticHistoryAction::SessionStarted,
        revision_before: revision,
        revision_after: revision,
        edit_id: None,
        descriptor: None,
        resource_changes: resources
            .iter()
            .cloned()
            .map(|resource| {
                SemanticHistoryResourceChange::pending(
                    resource.resource_id.clone(),
                    None,
                    Some(resource),
                )
            })
            .collect(),
    }
}

pub(super) fn operation_payload(
    operation_id: &str,
    revision_before: u64,
    revision_after: u64,
    operation: SemanticHistoryOperation,
    before: &BTreeMap<String, ProjectSessionResource>,
    after: &BTreeMap<String, ProjectSessionResource>,
) -> Option<SemanticHistoryEventPayload> {
    let resource_changes = resource_changes(before, after);
    let (action, edit_id, descriptor) = match operation {
        SemanticHistoryOperation::Import => (SemanticHistoryAction::Import, None, None),
        SemanticHistoryOperation::Save => (SemanticHistoryAction::Save, None, None),
        SemanticHistoryOperation::Record {
            edit_id,
            descriptor,
        } => (
            SemanticHistoryAction::Record,
            Some(edit_id),
            Some(descriptor),
        ),
        SemanticHistoryOperation::Undo { edit_id } => {
            (SemanticHistoryAction::Undo, Some(edit_id), None)
        }
        SemanticHistoryOperation::Redo { edit_id } => {
            (SemanticHistoryAction::Redo, Some(edit_id), None)
        }
        SemanticHistoryOperation::Deploy => (SemanticHistoryAction::Deploy, None, None),
        SemanticHistoryOperation::StateTransition => {
            (SemanticHistoryAction::StateTransition, None, None)
        }
        SemanticHistoryOperation::ExternalRefresh => (SemanticHistoryAction::ExternalRefresh, None, None),
        SemanticHistoryOperation::PendingRecord => {
            unreachable!("PendingRecord 必须在持久化前解析为具体 History 条目")
        }
    };
    if resource_changes.is_empty()
        && revision_before == revision_after
        && action == SemanticHistoryAction::StateTransition
    {
        return None;
    }
    Some(SemanticHistoryEventPayload {
        operation_id: operation_id.into(),
        action,
        revision_before,
        revision_after,
        edit_id,
        descriptor,
        resource_changes,
    })
}

fn resource_changes(
    before: &BTreeMap<String, ProjectSessionResource>,
    after: &BTreeMap<String, ProjectSessionResource>,
) -> Vec<SemanticHistoryResourceChange> {
    before
        .keys()
        .chain(after.keys())
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|resource_id| {
            let before = before.get(&resource_id).cloned();
            let after = after.get(&resource_id).cloned();
            (before != after)
                .then(|| SemanticHistoryResourceChange::pending(resource_id, before, after))
        })
        .collect()
}

fn edit_descriptor(edit: &SemanticEdit) -> Value {
    match &edit.target {
        SemanticEditTarget::Map {
            map_id,
            dirty_chunks,
            edit: target,
            ..
        } => match target {
            MapSemanticEditTarget::Area { area_id, .. } => json!({
                "schemaVersion": 1,
                "kind": "map-area",
                "importId": edit.import_id,
                "mapId": map_id,
                "areaId": area_id,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::AreaBatch { before, after } => json!({
                "schemaVersion": 1,
                "kind": if after.iter().any(|(id, area)| before.get(id).is_some_and(|previous| previous.terrain != area.terrain)) {
                    "map-area-terrain-batch"
                } else if after.iter().any(|(id, area)| before.get(id).is_some_and(|previous| previous.movement_cost != area.movement_cost)) {
                    "map-area-movement-cost-batch"
                } else if after.iter().any(|(id, area)| before.get(id).is_some_and(|previous| previous.unit_capacity != area.unit_capacity)) {
                    "map-area-unit-capacity-batch"
                } else if after.iter().any(|(id, area)| before.get(id).is_some_and(|previous| previous.attack_bonus != area.attack_bonus || previous.defense_bonus != area.defense_bonus)) {
                    "map-area-combat-bonus-batch"
                } else {
                    "map-area-economy-batch"
                },
                "importId": edit.import_id,
                "mapId": map_id,
                "affectedAreaIds": after.keys().copied().collect::<Vec<_>>(),
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::Passage { edge, .. } => json!({
                "schemaVersion": 1, "kind": "map-passage", "importId": edit.import_id,
                "mapId": map_id, "leftAreaId": edge.left, "rightAreaId": edge.right,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::BlockedEdge { edge, .. } => json!({
                "schemaVersion": 1,
                "kind": "map-blocked-edge",
                "importId": edit.import_id,
                "mapId": map_id,
                "leftAreaId": edge.left,
                "rightAreaId": edge.right,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::PhysicalEdge {
                edge,
                before_connected,
                after_connected,
                before_blocked,
                after_blocked,
                ..
            } => json!({
                "schemaVersion": 1,
                "kind": "map-physical-edge",
                "importId": edit.import_id,
                "mapId": map_id,
                "leftAreaId": edge.left,
                "rightAreaId": edge.right,
                "beforeConnected": before_connected,
                "afterConnected": after_connected,
                "beforeBlocked": before_blocked,
                "afterBlocked": after_blocked,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::RasterCells {
                changes,
                after_areas,
                ..
            } => json!({
                "schemaVersion": 1,
                "kind": "map-raster-cells",
                "importId": edit.import_id,
                "mapId": map_id,
                "changedCellCount": changes.len(),
                "affectedAreaIds": after_areas.keys().copied().collect::<Vec<_>>(),
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::Resize { before, after } => json!({
                "schemaVersion": 1,
                "kind": "map-dimensions",
                "importId": edit.import_id,
                "mapId": map_id,
                "beforeWidth": before.width,
                "beforeHeight": before.height,
                "afterWidth": after.width,
                "afterHeight": after.height,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::WrapX { before, after } => json!({
                "schemaVersion": 1,
                "kind": "map-wrap-x",
                "importId": edit.import_id,
                "mapId": map_id,
                "beforeWrapX": before,
                "afterWrapX": after,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::Presentation { .. } => json!({
                "schemaVersion": 1,
                "kind": "map-presentation",
                "importId": edit.import_id,
                "mapId": map_id,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::Annotations { .. } => json!({
                "schemaVersion": 1,
                "kind": "map-annotations",
                "importId": edit.import_id,
                "mapId": map_id,
                "dirtyChunks": dirty_chunks,
            }),
            MapSemanticEditTarget::PresentationAsset {
                target,
                relative_path,
                before_sha256,
                after_sha256,
            } => json!({
                "schemaVersion": 1,
                "kind": "map-presentation-asset",
                "importId": edit.import_id,
                "mapId": map_id,
                "target": target,
                "relativePath": relative_path,
                "beforeSha256": before_sha256,
                "afterSha256": after_sha256,
                "dirtyChunks": dirty_chunks,
            }),
        },
        SemanticEditTarget::ScenarioLifecycle {
            identity,
            before,
            after,
            related_conquest_list,
            related_battle_presentation,
            related_battle_entry_atlases,
            related_campaign_card_atlases,
            related_string_tables,
            related_events,
            related_gameplay,
        } => json!({
            "schemaVersion": if matches!((before, after),
                (super::ScenarioLifecycleVersion::Present(left), super::ScenarioLifecycleVersion::Present(right))
                    if left.scenario.map_id != right.scenario.map_id
                        || (left.scenario.mode == domain::CanonicalScenarioMode::Battle && related_events.is_some())) { 3 } else { 2 },
            "kind": "scenario-lifecycle",
            "importId": edit.import_id,
            "scenarioId": identity.scenario_id,
            "fileName": identity.file_name,
            "mode": identity.mode,
            "mapId": identity.map_id,
            "areasEnable": identity.areas_enable,
            "beforePresent": matches!(before, super::ScenarioLifecycleVersion::Present(_)),
            "afterPresent": matches!(after, super::ScenarioLifecycleVersion::Present(_)),
            "reset": matches!(before, super::ScenarioLifecycleVersion::Present(_))
                && matches!(after, super::ScenarioLifecycleVersion::Present(_)),
            "updatesConquestList": related_conquest_list.is_some(),
            "updatesGameplayRules": related_gameplay.is_some(),
            "updatesBattlePresentation": related_battle_presentation.is_some(),
            "updatesBattleEntryAtlases": related_battle_entry_atlases.is_some(),
            "updatesCampaignCardAtlases": related_campaign_card_atlases.is_some(),
            "beforeCampaignMetadata": related_campaign_card_atlases
                .as_ref()
                .map(|related| &related.before_metadata),
            "afterCampaignMetadata": related_campaign_card_atlases
                .as_ref()
                .map(|related| &related.after_metadata),
            "updatesStringTables": related_string_tables.is_some(),
            "relatedEventImportId": related_events
                .as_ref()
                .map(|related| related.import_id.as_str()),
        }),
        SemanticEditTarget::ScenarioArea {
            scenario_id, after, related_gameplay, ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-area",
            "updatesGameplayRules": related_gameplay.is_some(),
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "areaId": after.id,
        }),
        SemanticEditTarget::ScenarioAreaEnable {
            scenario_id,
            area_id,
            before,
            after,
            before_eligibility,
            after_eligibility,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-area-enable",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "areaId": area_id,
            "fileName": after.file_name,
            "beforeEnabled": before
                .is_enabled(*area_id)
                .expect("语义历史中的地块 ID 必须存在于修改前的启用表"),
            "afterEnabled": after
                .is_enabled(*area_id)
                .expect("语义历史中的地块 ID 必须存在于修改后的启用表"),
            "beforeEligibility": before_eligibility,
            "afterEligibility": after_eligibility,
        }),
        SemanticEditTarget::ScenarioAreaBrush {
            scenario_id,
            country_id,
            area_ids,
            before_areas,
            before_area_enable,
            after_area_enable,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-area-brush",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "countryId": country_id,
            "areaIds": area_ids,
            "createdAreaIds": before_areas
                .iter()
                .filter_map(|(&area_id, area)| area.is_none().then_some(area_id))
                .collect::<Vec<_>>(),
            "fileName": after_area_enable.file_name,
            "beforeEnabledAreaCount": before_area_enable.enabled_area_count,
            "afterEnabledAreaCount": after_area_enable.enabled_area_count,
        }),
        SemanticEditTarget::ScenarioAreaBatch {
            related_gameplay,
            scenario_id,
            operation,
            area_ids,
            before_areas,
            after_areas,
            before_area_enable,
            after_area_enable,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-area-batch",
            "updatesGameplayRules": related_gameplay.is_some(),
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "operation": operation,
            "areaIds": area_ids,
            "createdAreaIds": before_areas
                .iter()
                .filter_map(|(&area_id, area)| {
                    (area.is_none() && after_areas.get(&area_id).is_some_and(Option::is_some))
                        .then_some(area_id)
                })
                .collect::<Vec<_>>(),
            "fileName": after_area_enable.file_name,
            "beforeEnabledAreaCount": before_area_enable.enabled_area_count,
            "afterEnabledAreaCount": after_area_enable.enabled_area_count,
        }),
        SemanticEditTarget::ScenarioDialogues {
            scenario_id,
            before,
            after,
            related_string_tables,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-dialogues",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "beforeDialogueCount": before.len(),
            "afterDialogueCount": after.len(),
            "updatesStringTables": related_string_tables.is_some(),
        }),
        SemanticEditTarget::ScenarioDiplomacy {
            scenario_id,
            before,
            after,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-diplomacy",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "beforeConfigured": before.is_some(),
            "afterConfigured": after.is_some(),
            "beforeRelationCount": before.as_ref().map_or(0, |rules| rules.relations.len()),
            "afterRelationCount": after.as_ref().map_or(0, |rules| rules.relations.len()),
        }),
        SemanticEditTarget::ScenarioMaintenance {
            scenario_id,
            before,
            after,
            before_inheritance,
            after_inheritance,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-maintenance",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "before": before,
            "after": after,
            "beforeInheritance": before_inheritance,
            "afterInheritance": after_inheritance,
        }),
        SemanticEditTarget::ScenarioTax {
            scenario_id,
            before,
            after,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-tax",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "before": before,
            "after": after,
        }),
        SemanticEditTarget::ScenarioWorldWrap {
            scenario_id,
            before,
            after,
            before_inheritance,
            after_inheritance,
            eligibility,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-world-wrap",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "beforeEnabled": before,
            "afterEnabled": after,
            "beforeInheritance": before_inheritance,
            "afterInheritance": after_inheritance,
            "eligibility": eligibility,
        }),
        SemanticEditTarget::ScenarioCountries {
            scenario_id,
            affected_country_ids,
            related_event,
            related_definitions,
            related_visuals,
            related_profiles,
            related_gameplay,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "scenario-countries",
            "importId": edit.import_id,
            "scenarioId": scenario_id,
            "affectedCountryIds": affected_country_ids,
            "relatedEventImportId": related_event.as_ref().map(|related| related.import_id.as_str()),
            "updatesCountryDefinitions": related_definitions.is_some(),
            "updatesCountryVisuals": related_visuals.is_some(),
            "updatesCountryProfiles": related_profiles.is_some(),
            "updatesGameplayRules": related_gameplay.is_some(),
        }),
        SemanticEditTarget::ArmyDefinitions { affected, .. } => json!({
            "schemaVersion": 1,
            "kind": "army-definitions",
            "importId": edit.import_id,
            "affectedIdentities": affected,
        }),
        SemanticEditTarget::CardDefinitions {
            affected,
            related_visuals,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "card-definitions",
            "importId": edit.import_id,
            "affectedIdentities": affected,
            "updatesCountryVisuals": related_visuals.is_some(),
        }),
        SemanticEditTarget::CardUi { before, after, .. } => json!({
            "schemaVersion": 1,
            "kind": "card-ui",
            "importId": edit.import_id,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
        }),
        SemanticEditTarget::MainHud { before, after, .. } => json!({
            "schemaVersion": 1,
            "kind": "main-hud",
            "importId": edit.import_id,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
        }),
        SemanticEditTarget::MainMenuBackgrounds { before, after } => json!({
            "schemaVersion": 1,
            "kind": "main-menu-backgrounds",
            "importId": edit.import_id,
            "beforeComplete": before.project.complete,
            "afterComplete": after.project.complete,
        }),
        SemanticEditTarget::MainMenuTitleAtlases { before, after } => json!({
            "schemaVersion": 1,
            "kind": "main-menu-title-atlases",
            "importId": edit.import_id,
            "beforeComplete": before.project.complete,
            "afterComplete": after.project.complete,
            "beforeSynchronized": before.project.synchronized,
            "afterSynchronized": after.project.synchronized,
        }),
        SemanticEditTarget::GeneralPortraits { before, after } => json!({
            "schemaVersion": 1,
            "kind": "general-portraits",
            "importId": edit.import_id,
            "beforeComplete": before.project.complete,
            "afterComplete": after.project.complete,
            "beforePortraitCount": before.project.portraits.len(),
            "afterPortraitCount": after.project.portraits.len(),
        }),
        SemanticEditTarget::CountryVisuals {
            before_project,
            after_project,
            ..
        } => {
            let changed_sprites =
                changed_country_visual_sprites(before_project, after_project);
            json!({
                "schemaVersion": 1,
                "kind": "country-visuals",
                "importId": edit.import_id,
                "beforeAtlasCount": before_project.atlases.len(),
                "afterAtlasCount": after_project.atlases.len(),
                "beforeSpriteCount": before_project.atlases.iter().map(|atlas| atlas.sprites.len()).sum::<usize>(),
                "afterSpriteCount": after_project.atlases.iter().map(|atlas| atlas.sprites.len()).sum::<usize>(),
                "changedSprites": changed_sprites,
            })
        }
        SemanticEditTarget::CommanderDefinitions { before, after } => json!({
            "schemaVersion": 1,
            "kind": "commander-definitions",
            "importId": edit.import_id,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
            "beforeCommanderCount": before.commanders.len(),
            "afterCommanderCount": after.commanders.len(),
            "beforeFileSha256": before.file.as_ref().map(|file| file.sha256.as_str()),
            "afterFileSha256": after.file.as_ref().map(|file| file.sha256.as_str()),
        }),
        SemanticEditTarget::CommanderIdentityRename {
            current_name,
            new_name,
            before,
            after,
            related_scenarios,
            related_tutorial,
            related_string_tables,
            ..
        } => json!({
            "schemaVersion": 1,
            "kind": "commander-identity-rename",
            "importId": edit.import_id,
            "currentName": current_name,
            "newName": new_name,
            "beforeFileSha256": before.file.as_ref().map(|file| file.sha256.as_str()),
            "afterFileSha256": after.file.as_ref().map(|file| file.sha256.as_str()),
            "scenarioImportIds": related_scenarios.iter().map(|related| related.import_id.as_str()).collect::<Vec<_>>(),
            "updatesTutorial": related_tutorial.is_some(),
            "updatesStringTables": related_string_tables.is_some(),
        }),
        SemanticEditTarget::CampaignCardAtlases {
            before,
            after,
            before_metadata,
            after_metadata,
            related_string_tables,
        } => json!({
            "schemaVersion": 1,
            "kind": "campaign-card-atlases",
            "importId": edit.import_id,
            "beforeComplete": before.project.complete,
            "afterComplete": after.project.complete,
            "beforeMetadata": before_metadata,
            "afterMetadata": after_metadata,
            "updatesStringTables": related_string_tables.is_some(),
        }),
        SemanticEditTarget::BattleEntryAtlases { before, after } => json!({
            "schemaVersion": 1,
            "kind": "battle-entry-atlases",
            "importId": edit.import_id,
            "beforeComplete": before.project.complete,
            "afterComplete": after.project.complete,
            "beforeFiles": before.project.files,
            "afterFiles": after.project.files,
        }),
        SemanticEditTarget::BattlePresentation { before, after } => json!({
            "schemaVersion": 1,
            "kind": "battle-presentation",
            "importId": edit.import_id,
            "affectedBattles": super::battle_presentation_mutation_identities(before, after),
            "globalRulesChanged": before.global_rules != after.global_rules,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
            "beforeBattleCount": before.battles.len(),
            "afterBattleCount": after.battles.len(),
            "beforeFileSha256": before.file.as_ref().map(|file| file.sha256.as_str()),
            "afterFileSha256": after.file.as_ref().map(|file| file.sha256.as_str()),
            "beforeCoverAssets": battle_presentation_cover_evidence(before),
            "afterCoverAssets": battle_presentation_cover_evidence(after),
        }),
        SemanticEditTarget::ConquestList { before, after } => json!({
            "schemaVersion": 1,
            "kind": "conquest-list",
            "importId": edit.import_id,
            "globalRulesChanged": before.global_rules != after.global_rules,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
            "beforeEntryCount": before.entries.len(),
            "afterEntryCount": after.entries.len(),
            "beforeFileSha256": before.file.as_ref().map(|file| file.sha256.as_str()),
            "afterFileSha256": after.file.as_ref().map(|file| file.sha256.as_str()),
        }),
        SemanticEditTarget::SoundEffects { .. } => json!({
            "schemaVersion": 1, "kind": "sound-effects", "importId": edit.import_id,
        }),
        SemanticEditTarget::BattleMusic { before, after } => json!({
            "schemaVersion": 1,
            "kind": "battle-music",
            "importId": edit.import_id,
            "beforeComplete": before.project.complete,
            "afterComplete": after.project.complete,
        }),
        SemanticEditTarget::GameplayRules { .. } => json!({ "schemaVersion": 1, "kind": "gameplay-rules", "importId": edit.import_id }),
        SemanticEditTarget::MapDisplay { before, after } => json!({
            "schemaVersion": 1,
            "kind": "map-display",
            "importId": edit.import_id,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
            "beforeGlobalScalePercent": before.global_scale_percent,
            "afterGlobalScalePercent": after.global_scale_percent,
            "beforeOverrideCount": before.scenario_overrides.len(),
            "afterOverrideCount": after.scenario_overrides.len(),
        }),
        SemanticEditTarget::CountryProfiles { before, after, related_visuals, related_scenarios, preserve_scenario_alliances } => json!({
            "preserveScenarioAlliances": preserve_scenario_alliances,
            "schemaVersion": 1,
            "kind": "country-profiles",
            "scenarioImportIds": related_scenarios.iter().map(|related| related.import_id.as_str()).collect::<Vec<_>>(),
            "updatesCountryVisuals": related_visuals.is_some(),
            "importId": edit.import_id,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
            "beforeProfileCount": before.profiles.len(),
            "afterProfileCount": after.profiles.len(),
            "beforeOverrideCount": before.scenario_overrides.len(),
            "afterOverrideCount": after.scenario_overrides.len(),
        }),
        SemanticEditTarget::MapObjectScale { before, after } => json!({
            "schemaVersion": 1,
            "kind": "map-object-scale",
            "importId": edit.import_id,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
            "beforeArmyScalePercent": before.army_scale_percent,
            "afterArmyScalePercent": after.army_scale_percent,
            "beforeBuildingScalePercent": before.building_scale_percent,
            "afterBuildingScalePercent": after.building_scale_percent,
            "beforeFlagScalePercent": before.flag_scale_percent,
            "afterFlagScalePercent": after.flag_scale_percent,
            "beforeFlagsOnlyWithArmies": before.flags_only_with_armies,
            "afterFlagsOnlyWithArmies": after.flags_only_with_armies,
        }),
        SemanticEditTarget::AssetLibrary { before, after } => json!({
            "schemaVersion": 1,
            "kind": "asset-library",
            "importId": edit.import_id,
            "beforeInitialized": before.project.initialized,
            "afterInitialized": after.project.initialized,
            "beforeGroupCount": before.project.groups.len(),
            "afterGroupCount": after.project.groups.len(),
            "beforeItemCount": before.project.items.len(),
            "afterItemCount": after.project.items.len(),
            "beforeFingerprint": before.fingerprint,
            "afterFingerprint": after.fingerprint,
        }),
        SemanticEditTarget::AppIcons { before, after } => json!({
            "schemaVersion": 1,
            "kind": "app-icons",
            "importId": edit.import_id,
            "beforeComplete": before.project.complete,
            "afterComplete": after.project.complete,
        }),
        SemanticEditTarget::AppNames { before, after } => json!({
            "schemaVersion": 1,
            "kind": "app-names",
            "importId": edit.import_id,
            "beforeSynchronized": before.project.synchronized,
            "afterSynchronized": after.project.synchronized,
        }),
        SemanticEditTarget::AppBuildIdentity { before, after } => json!({
            "schemaVersion": 1,
            "kind": "app-build-identity",
            "importId": edit.import_id,
            "beforeSynchronized": before.project.synchronized,
            "afterSynchronized": after.project.synchronized,
            "beforeFiles": before.files,
            "afterFiles": after.files,
        }),
        SemanticEditTarget::MedalRules { before, after } => json!({
            "schemaVersion": 1,
            "kind": "medal-rules",
            "importId": edit.import_id,
            "beforeInitialized": before.initialized,
            "afterInitialized": after.initialized,
        }),
        SemanticEditTarget::StringTables { before, after, .. } => json!({
            "schemaVersion": 1,
            "kind": "string-tables",
            "importId": edit.import_id,
            "affectedCoordinates": super::changed_string_table_entities(before, after),
            "beforeComplete": before.complete,
            "afterComplete": after.complete,
            "beforeFileCount": before.documents.len(),
            "afterFileCount": after.documents.len(),
        }),
        SemanticEditTarget::EventDocument {
            before,
            after,
            before_popup_layout,
            after_popup_layout,
            affected_asset,
            affected_trigger,
            ..
        } => {
            if let Some(trigger) = affected_trigger {
                json!({
                    "schemaVersion": 1,
                    "kind": "event-trigger",
                    "importId": edit.import_id,
                    "scenarioIndex": trigger.scenario_index,
                    "eventIndex": trigger.event_index,
                    "eventId": trigger.event_id,
                    "before": trigger.before,
                    "after": trigger.after,
                })
            } else {
                let kind = if affected_asset.is_some() {
                    "event-asset"
                } else if before_popup_layout != after_popup_layout {
                    "event-popup-layout"
                } else {
                    "event-document"
                };
                json!({
                    "schemaVersion": 1,
                    "kind": kind,
                    "importId": edit.import_id,
                    "affectedAsset": affected_asset,
                    "beforeScenarioCount": before.scenarios.len(),
                    "afterScenarioCount": after.scenarios.len(),
                })
            }
        }
    }
}

fn battle_presentation_cover_evidence(
    project: &domain::CanonicalBattlePresentationProject,
) -> Vec<Value> {
    project
        .battles
        .iter()
        .filter_map(|battle| {
            battle.cover_asset.as_ref().map(|asset| {
                json!({
                    "identity": {
                        "series": battle.series,
                        "level": battle.level,
                    },
                    "asset": asset,
                })
            })
        })
        .collect()
}
