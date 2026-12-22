use super::*;

impl WorkspaceService {
    pub(super) fn prepare_country_removal_event_import(&mut self, operation: &str, current: &ProjectSummary)
        -> Result<Option<domain::ImportPreview>, CommandError> {
        let root = self.root.as_ref().ok_or_else(|| CommandError::new("PROJECT_NOT_OPEN", "尚未打开工程", true))?;
        let source = root.join("app/src/main/assets/scenario_events.xml");
        if let Some((id, event)) = self.imported_event_documents.iter().find(|(_, event)| event.source_path == source) {
            return Ok(Some(crate::session_restore::event_preview(id, event)));
        }
        match fs::symlink_metadata(&source) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(reference_scan_error(error.to_string())),
            Ok(_) => {}
        }
        let working = self.working_copy_root.clone().ok_or_else(|| CommandError::internal("工作副本根目录缺失"))?;
        let mut prepared = WorkspaceService::new(working);
        prepared.root = Some(root.clone());
        prepared.summary = Some(current.clone());
        let mut control = crate::TransactionalOperationControl { total: crate::IMPORT_TOTAL_STEPS,
            is_canceled: &|| false, begin_commit: &|| true, on_progress: &mut |_| {} };
        let result = prepared.import_artifact_inner(domain::CommandEnvelope {
            api_version: domain::API_VERSION, operation_id: format!("{operation}-country-events"),
            expected_revision: Some(current.revision), payload: domain::ImportArtifactPayload {
                artifact_path: crate::native_path_string(&source), format_hint: Some("scenario-events-xml".into()) }
        }, None, &mut control)?;
        let event = prepared.imported_event_documents.remove(&result.value.import_id)
            .ok_or_else(|| CommandError::internal("事件预载入未返回工作副本"))?;
        self.imported_event_documents.insert(result.value.import_id.clone(), event);
        Ok(Some(result.value))
    }
}

fn attributes(event: &CanonicalEventDefinition) -> impl Iterator<Item = &domain::EventAttributes> {
    std::iter::once(&event.attributes).chain(std::iter::once(&event.trigger_attributes))
        .chain(event.conditions.iter().map(|node| &node.attributes))
        .chain(event.actions.iter().map(|node| &node.attributes))
        .chain(event.choices.iter().flat_map(|choice| &choice.actions).map(|node| &node.attributes))
}

fn depends_on(event: &CanonicalEventDefinition, ids: &BTreeSet<&str>) -> bool {
    let matches = |values: &domain::EventAttributes, keys: &[&str]| keys.iter()
        .any(|key| values.get(*key).is_some_and(|id| ids.contains(id.trim())));
    matches(&event.attributes, &["prerequisite", "prerequisiteId", "fallbackEventId", "eventId"])
        || matches(&event.trigger_attributes, &["eventId"])
        || event.conditions.iter().any(|node| node.attributes.get("type").is_some_and(|kind| kind == "eventChoice")
            && matches(&node.attributes, &["eventId", "event"]))
        || event.actions.iter().chain(event.choices.iter().flat_map(|choice| &choice.actions)).any(|node|
            node.attributes.get("type").is_some_and(|kind| ["disableEvent", "enableEvent", "resetEvent", "queueEvent", "cancelPendingEvent"].contains(&kind.as_str()))
                && matches(&node.attributes, &["eventId", "event"]))
}

pub(super) fn event_removals(
    document: &CanonicalScenarioEvents, scenario: &CanonicalScenario, country: &str,
) -> BTreeMap<u32, BTreeSet<u32>> {
    let mut result = BTreeMap::new();
    for binding in document.scenarios.iter().filter(|binding| event_binding_matches(binding, &scenario.file_name)) {
        let mut removed = binding.events.iter().enumerate().filter(|(_, event)| attributes(event).any(|values| {
            ["country", "sourceCountry", "targetCountry"].iter().any(|key| values.get(*key).is_some_and(|id| id == country))
        })).map(|(index, _)| index as u32).collect::<BTreeSet<_>>();
        
        loop {
            let ids = removed.iter().map(|index| binding.events[*index as usize].id())
                .filter(|id| !id.is_empty()).collect::<BTreeSet<_>>();
            let next = binding.events.iter().enumerate().filter(|(index, event)| !removed.contains(&(*index as u32))
                && depends_on(event, &ids))
                .map(|(index, _)| index as u32).collect::<Vec<_>>();
            if next.is_empty() { break; }
            removed.extend(next);
        }
        if !removed.is_empty() { result.insert(binding.source_index, removed); }
    }
    result
}
