import type { GameplayRules, ScenarioGameplayRules } from '../../types/gameplay-rules';

export function resourceVictoryReferences(scenarios: readonly ScenarioGameplayRules[], id: string): string[] {
  return scenarios.filter(s => [s.victory, s.greatVictory].some(g =>
    g?.conditions.some(c => c.kind === 'resources' && c.resources?.some(r => r.resource === id)))).map(s => s.file);
}

export function clearInactiveResourceTargets(scenarios: readonly ScenarioGameplayRules[], id: string): void {
  for (const scenario of scenarios) for (const group of [scenario.victory, scenario.greatVictory]) {
    for (const condition of group?.conditions ?? []) {
      if (condition.kind !== 'resources' && condition.resources?.some(value => value.resource === id)) {
        condition.resources = condition.resources.filter(value => value.resource !== id);
      }
    }
  }
}

export function resourceRemovalSummary(project: GameplayRules, id: string): string {
  const buildings = new Set(project.buildings?.filter(b => b.resource === id).map(b => b.id));
  const contains = (values?: { resource: string }[]) => values?.some(v => v.resource === id) ?? false;
  const incomes = (project.maps ?? []).reduce((n,m) => n + (m.areas?.filter(a => contains(a.values)).length ?? 0),0)
    + (project.scenarios ?? []).reduce((n,s) => n + (s.yields?.filter(a => contains(a.values)).length ?? 0),0);
  const stocks = (project.scenarios ?? []).reduce((n,s) => n + (s.stocks?.filter(c => contains(c.values)).length ?? 0),0);
  const placements = (project.scenarios ?? []).reduce((n,s) => n + (s.buildings?.filter(b => buildings.has(b.building)).length ?? 0),0);
  const costs = (project.cardCosts?.filter(c => contains(c.costs)).length ?? 0)
    + (project.buildings ?? []).reduce((n,b) => n + b.levels.filter(l => contains(l.costs)).length,0)
    + (project.constructionRules ?? []).reduce((n,b) => n + b.levels.filter(l => contains(l.costs)).length,0);
  return `将一并清除 ${buildings.size} 张关联建筑卡、${placements} 处建筑、${incomes} 项地块收益、${stocks} 项库存和 ${costs} 项费用引用。`;
}

export function removeResource(project: GameplayRules, id: string): void {
  if (resourceVictoryReferences(project.scenarios ?? [], id).length) throw new Error('请先修改引用此资源的胜利条件。');
  clearInactiveResourceTargets(project.scenarios ?? [], id);
  const buildings = new Set(project.buildings?.filter(b => b.resource === id).map(b => b.id));
  project.resources = project.resources?.filter(r => r.id !== id);
  project.buildings = project.buildings?.filter(b => !buildings.has(b.id));
  for (const map of project.maps ?? []) for (const area of map.areas ?? []) area.values = area.values?.filter(v => v.resource !== id);
  for (const scenario of project.scenarios ?? []) {
    scenario.enabledResources = scenario.enabledResources?.filter(r => r !== id);
    scenario.buildings = scenario.buildings?.filter(b => !buildings.has(b.building));
    for (const row of [...scenario.stocks ?? [], ...scenario.yields ?? []]) row.values = row.values?.filter(v => v.resource !== id);
  }
  for (const row of project.cardCosts ?? []) row.costs = row.costs?.filter(v => v.resource !== id);
  for (const building of project.buildings ?? []) for (const level of building.levels) level.costs = level.costs?.filter(v => v.resource !== id);
  for (const building of project.constructionRules ?? []) for (const level of building.levels) level.costs = level.costs?.filter(v => v.resource !== id);
}
