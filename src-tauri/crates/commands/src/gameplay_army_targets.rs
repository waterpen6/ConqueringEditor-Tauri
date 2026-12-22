use std::collections::BTreeMap;
use domain::{CanonicalScenario, CommandError, GameplayRules, ObjectiveKind, ScenarioAreaBatchOperation};
use super::{ImportedGameplayRules, RelatedGameplayEdit, GAMEPLAY_RULES_IMPORT_ID};
use crate::WorkspaceService;

pub(crate) type ArmyTargetMapping = BTreeMap<String, Option<String>>;

pub(crate) fn remap_army_targets(project: &mut GameplayRules, file: &str, mapping: &ArmyTargetMapping) -> Result<(), CommandError> {
    let Some(scenario) = project.scenarios.iter_mut().find(|s| s.file == file) else { return Ok(()); };
    for group in [&mut scenario.victory, &mut scenario.great_victory].into_iter().flatten() {
        for condition in group.conditions.iter_mut().filter(|c| c.kind == ObjectiveKind::DefeatArmy) {
            let ids = condition.target_army_ids().map(|id| match mapping.get(id) {
                Some(Some(next)) => Ok(next.clone()),
                Some(None) => Err(CommandError::new("VICTORY_ARMY_IN_USE", format!("部队 {id} 被胜利条件引用，请先在胜利条件中调整目标，再删除部队或关闭地块。原目标未改变。"), false)),
                None => Ok(id.to_owned()),
            }).collect::<Result<Vec<_>, _>>()?;
            let first = ids.first().ok_or_else(|| CommandError::new("INVALID_GAMEPLAY_RULES", "指定部队胜利条件缺少目标，请先选择目标部队。", false))?;
            if condition.army_ids.is_empty() { condition.army = first.clone(); }
            else {
                if !condition.army.is_empty() { condition.army = first.clone(); }
                condition.army_ids = ids;
            }
        }
    }
    project.validate()
}

pub(crate) fn batch_army_target_mapping(before: &CanonicalScenario, after: &CanonicalScenario, operation: &ScenarioAreaBatchOperation) -> ArmyTargetMapping {
    let mut mapping = BTreeMap::new();
    match operation {
        ScenarioAreaBatchOperation::MoveArmy { source_area_id, target_area_id, .. }
        | ScenarioAreaBatchOperation::MoveArmies { source_area_id, target_area_id, .. } if !before.stable_army_ids => {
            if let (Some(source), Some(source_after), Some(target_after)) = (before.areas.get(source_area_id), after.areas.get(source_area_id), after.areas.get(target_area_id)) {
                let moved = |index: usize, id: &String| match operation {
                    ScenarioAreaBatchOperation::MoveArmy { source_army_index, .. } => index == *source_army_index as usize,
                    ScenarioAreaBatchOperation::MoveArmies { source_army_instance_ids, .. } => source_army_instance_ids.contains(id),
                    _ => false,
                };
                let mut source_index = 0;
                let mut target_index = before.areas.get(target_area_id).map_or(0, |area| area.armies.len());
                for (index, army) in source.armies.iter().enumerate() {
                    let next = if moved(index, &army.instance_id) {
                        let next = target_after.armies.get(target_index); target_index += 1; next
                    } else {
                        let next = source_after.armies.get(source_index); source_index += 1; next
                    };
                    mapping.insert(army.instance_id.clone(), next.map(|a| a.instance_id.clone()));
                }
            }
        }
        ScenarioAreaBatchOperation::ClearObjects { armies: true, area_ids, .. } => {
            for id in area_ids {
                if let Some(area) = before.areas.get(id) {
                    for army in &area.armies { mapping.insert(army.instance_id.clone(), None); }
                }
            }
        }
        ScenarioAreaBatchOperation::ClearArmies => {
            for army in before.areas.values().flat_map(|a| &a.armies) { mapping.insert(army.instance_id.clone(), None); }
        }
        ScenarioAreaBatchOperation::SetEnabled { enabled: false, area_ids } => {
            for area in before.areas.values().filter(|a| area_ids.as_ref().is_none_or(|ids| ids.contains(&a.id))) {
                for army in &area.armies { mapping.insert(army.instance_id.clone(), None); }
            }
        }
        _ => {}
    }
    mapping
}

impl WorkspaceService {
    pub(crate) fn prepare_army_target_change(&self, file: &str, mapping: &ArmyTargetMapping, existing: Option<RelatedGameplayEdit>) -> Result<Option<RelatedGameplayEdit>, CommandError> {
        if mapping.iter().all(|(id, next)| next.as_ref() == Some(id)) { return Ok(existing); }
        let Some(before) = self.managed_resources.get_typed::<ImportedGameplayRules>(GAMEPLAY_RULES_IMPORT_ID) else { return Ok(existing); };
        let mut project = if let Some(change) = &existing { change.after.project.clone() } else { before.verify()? };
        remap_army_targets(&mut project, file, mapping)?;
        if project == before.project { return Ok(existing); }
        let mut after = before.clone(); after.project = project;
        Ok(Some(RelatedGameplayEdit { before: before.clone(), after }))
    }
}
