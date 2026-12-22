import type { CanonicalBattlePresentation, CanonicalScenario, ScenarioCatalogSummary } from '../../types/contracts';
import type { GameplayRules, VictoryConditionGroup, ResourceDefinition } from '../../types/gameplay-rules';
import { newVictoryCondition, victoryArmyIds } from '../../types/gameplay-rules';
import { battleVictoryTurns, battleGreatVictoryTurns, findScenarioArmy } from '../campaign-victory-conditions/model';

export function effectiveVictoryGroups(rules: GameplayRules | null, file: string, battle?: CanonicalBattlePresentation | null) {
  const configured = rules?.scenarios?.find(s => s.file === file);
  if (configured?.victory) return { victory: configured.victory, greatVictory: configured.greatVictory };
  const condition = { ...newVictoryCondition(), id: 'legacy-victory' };
  if (battle?.victoryCondition === 'occupyArea') Object.assign(condition, { kind: 'occupyAreas', terrain: 'any', areaIds: battle.victoryTarget ? [Number(battle.victoryTarget)] : [] });
  if (battle?.victoryCondition === 'defeatArmy') Object.assign(condition, { kind: 'defeatArmy', army: battle.victoryTarget ?? '' });
  const victory: VictoryConditionGroup = { mode: 'all', turnLimit: battle ? battleVictoryTurns(battle) : 0, conditions: [condition] };
  if (!battle) return { victory, greatVictory: undefined };
  const greatVictory: VictoryConditionGroup = JSON.parse(JSON.stringify(victory));
  greatVictory.turnLimit = battleGreatVictoryTurns(battle);
  if (battle.greatVictoryCondition !== 'turnLimit') {
    const great = { ...newVictoryCondition(), id: 'legacy-great-victory' };
    if (battle.greatVictoryCondition === 'occupyArea') Object.assign(great, { kind: 'occupyAreas', terrain: 'any', areaIds: battle.greatVictoryTarget ? [Number(battle.greatVictoryTarget)] : [] });
    if (battle.greatVictoryCondition === 'defeatArmy') Object.assign(great, { kind: 'defeatArmy', army: battle.greatVictoryTarget ?? '' });
    greatVictory.conditions = [great];
  }
  return { victory, greatVictory };
}

export function victoryGroupSummary(group: VictoryConditionGroup | undefined, resources: readonly ResourceDefinition[] = [], scenario?: CanonicalScenario | ScenarioCatalogSummary | null): string {
  if (!group) return '未设置';
  const names = new Map([['money', '金钱'], ['industry', '工业'], ['tech', '科技'], ...resources.map(r => [r.id, r.name] as [string,string])]);
  const conditions = group.conditions.map(c => {
    const terrain = c.terrain === 'land' ? '陆地' : c.terrain === 'sea' ? '海洋' : '海陆';
    const target = c.scope === 'allEnabled' ? `全部已开放${terrain}地块` : c.scope === 'initial' ? `初始${terrain}地块` : `地块 ${(c.areaIds ?? []).join('、') || '待选'}`;
    const armies = victoryArmyIds(c);
    const army = c.kind === 'defeatArmy' && scenario && !('armyLabels' in scenario)
      ? findScenarioArmy(scenario, armies[0] ?? '') : null;
    const armyLabel = scenario && 'armyLabels' in scenario
      ? scenario.armyLabels[armies[0] ?? ''] : army?.displayName || army?.unitType;
    const text = c.kind === 'eliminateEnemies' ? '击败所有敌对势力'
      : c.kind === 'occupyAreas' ? `占领${target}`
      : c.kind === 'holdAreas' ? `守住${target}`
      : c.kind === 'defeatArmy' ? armies.length > 1 ? `击败全部 ${armies.length} 支指定部队` : `击败${armyLabel || c.army || '待选部队'}`
      : (c.resources ?? []).map(r => `${names.get(r.resource) ?? r.resource}≥${r.amount}`).join(c.resourceMatch === 'all' ? '且' : '或') || '待选资源';
    return c.turnLimit ? `${text}（${c.turnLimit}回合${c.kind === 'holdAreas' ? '' : '内'}）` : text;
  });
  return `${group.mode === 'all' ? '全部满足' : '任一满足'}：${conditions.join('；')}；${group.turnLimit ? `${group.turnMode === 'minimum' ? '至少' : ''}${group.turnLimit}回合${group.turnMode === 'minimum' ? '' : '内'}` : '不限回合'}`;
}

export function victoryDisplayText(group: VictoryConditionGroup | undefined, great = false): string {
  if (!group) return '';
  if (group.displayText?.trim()) return group.displayText;
  const names = { occupyAreas: '占领目标地块', eliminateEnemies: '击败敌对势力', holdAreas: '守住目标地块', resources: '资源达标', defeatArmy: '击败指定部队' };
  const title = [...new Set(group.conditions.map(c => names[c.kind]))].join(group.mode === 'all' ? '、' : '或');
  const holdsOnly = group.conditions.every(c => c.kind === 'holdAreas');
  const durations = group.conditions.filter(c => c.turnLimit > 0).map(c => c.turnLimit);
  const holdTurns = holdsOnly && durations.length ? (group.mode === 'all' ? Math.max(...durations) : Math.min(...durations)) : 0;
  const minimum = group.turnMode === 'minimum' || holdTurns > 0;
  const turns = minimum ? Math.max(holdTurns, group.turnMode === 'minimum' ? group.turnLimit : 0)
    : group.turnLimit || (group.conditions.length === 1 ? group.conditions[0]!.turnLimit : 0);
  return `${great ? '重大胜利' : '胜利'}：【${title}】${turns ? `${minimum ? '至少' : ''}${turns}回合${minimum ? '' : '内'}` : '不限回合'}`;
}
