import { emptyGameplayRules, type GameplayRules, type ResourceAmount } from '../../types/gameplay-rules';

export function cardResourceCosts(project: GameplayRules | null, country: string, cardId: number): ResourceAmount[] {
  const rows = project?.cardCosts ?? [];
  return (rows.find(row => row.country === country && row.cardId === cardId)
    ?? rows.find(row => row.country === 'others' && row.cardId === cardId))?.costs ?? [];
}

export function withCardResourceCosts(project: GameplayRules | null, country: string, cardId: number,
  costs: ResourceAmount[] | null): GameplayRules {
  const current = project ?? emptyGameplayRules();
  const cardCosts = (current.cardCosts ?? []).filter(row => row.country !== country || row.cardId !== cardId);
  if (costs !== null) cardCosts.push({ country, cardId, costs: costs.map(cost => ({ ...cost })) });
  return { ...current, cardCosts };
}
