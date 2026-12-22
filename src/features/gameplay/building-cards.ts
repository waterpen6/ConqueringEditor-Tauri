import type { GameplayRules, ResourceBuildingDefinition, ResourceDefinition } from '../../types/gameplay-rules';

export function addResourceBuilding(rules: GameplayRules, resource: ResourceDefinition, occupied: number[]): ResourceBuildingDefinition {
  const used = new Set([...occupied, ...(rules.buildings ?? []).map(b => b.cardId)]);
  const cardId = Array.from({ length: 96 }, (_, i) => i + 32).find(id => !used.has(id));
  if (cardId === undefined) throw new Error('建筑卡编号已用完（32–127）。请先移除不再使用的卡牌。');
  const building: ResourceBuildingDefinition = { id: `b-${crypto.randomUUID()}`, name: `${resource.name}设施`, resource: resource.id,
    cardId, terrain: 'land', icon: '', levels: [{ income: 3, money: 10, industry: 5 }, { income: 6, money: 20, industry: 10 }, { income: 10, money: 30, industry: 15 }, { income: 15, money: 40, industry: 20 }] };
  (rules.buildings ??= []).push(building);
  return building;
}
