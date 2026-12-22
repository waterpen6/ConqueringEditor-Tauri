import type { CanonicalScenarioArea, ScenarioAreaObjectState } from '../../types/contracts';
import type { GameplayRules, ResourceBuildingDefinition, ResourceBuildingState, ScenarioGameplayRules } from '../../types/gameplay-rules';
import { createScenarioAreaObjectState } from '../scenario-objects/model';


export function resourceBuildingLayoutIds(rules: GameplayRules | null, file: string | undefined): string[] {
  const enabled = new Set(rules?.scenarios?.find(s => s.file === file)?.enabledResources);
  return (rules?.buildings ?? []).filter(building => enabled.has(building.resource)).map(building => building.id).sort();
}



export function activeResourceBuilding(rules: GameplayRules | null, scenario: ScenarioGameplayRules | undefined, areaId: number) {
  for (const definition of rules?.buildings ?? []) {
    if (!scenario?.enabledResources?.includes(definition.resource)) continue;
    const state = scenario.buildings?.find(value => value.areaId === areaId && value.building === definition.id && value.level > 0);
    if (state) return { definition, state };
  }
  return undefined;
}

export function activeResourceBuildings(rules: GameplayRules | null, scenario: ScenarioGameplayRules | undefined) {
  const enabled = new Set(scenario?.enabledResources);
  const definitions = new Map((rules?.buildings ?? []).map((definition, priority) => [definition.id, { definition, priority }]));
  const selected = new Map<number, { definition: ResourceBuildingDefinition; state: ResourceBuildingState }>();
  for (const state of scenario?.buildings ?? []) {
    const candidate = definitions.get(state.building);
    if (!candidate || state.level < 1 || !enabled.has(candidate.definition.resource)) continue;
    const previous = selected.get(state.areaId);
    if (!previous || candidate.priority < definitions.get(previous.definition.id)!.priority) {
      selected.set(state.areaId, { definition: candidate.definition, state });
    }
  }
  return selected;
}

export function scenarioBuildingObjectState(area: CanonicalScenarioArea, rules: GameplayRules | null, file?: string): ScenarioAreaObjectState {
  const state = createScenarioAreaObjectState(area);
  const building = activeResourceBuilding(rules, rules?.scenarios?.find(s => s.file === file), area.id);
  if (building) {
    state.construction = { kind: 'none', level: 0 };
    state.resourceBuilding = { building: building.definition.id, level: building.state.level };
  }
  return state;
}

export function applyScenarioBuildingSelection(rules: GameplayRules | null, file: string, areaId: number, selection: NonNullable<ScenarioAreaObjectState['resourceBuilding']>): GameplayRules | null {
  if (!rules) return rules;
  return { ...rules, scenarios: rules.scenarios?.map(s => s.file !== file ? s : {
    ...s, buildings: [
      ...(s.buildings ?? []).filter(b => b.areaId !== areaId),
      ...(selection.building && selection.level > 0 ? [{ areaId, ...selection }] : [])
    ]
  }) };
}
