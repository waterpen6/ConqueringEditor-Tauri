import type { GameplayRules, ResourceDisplayId, ResourceDisplayLayout } from '../../types/gameplay-rules';

export const resourceDisplayNames: Record<ResourceDisplayId, string> = {
  stock: '地图资源库存', income: '地块收益', roundIncome: '回合收入',
  cardStock: '卡牌页资源库存', cardCosts: '卡牌费用', cardTitle: '说明标题', cardBody: '说明正文'
};
const defaults: Record<ResourceDisplayId, Omit<ResourceDisplayLayout, 'id'>> = {
  stock: { x: 104, y: 3, width: 124, height: 12, fontSize: 12, iconSize: 12, gap: 3, columns: 0 },
  cardStock: { x: 104, y: 3, width: 124, height: 12, fontSize: 12, iconSize: 12, gap: 3, columns: 0 },
  income: { x: 15, y: 64, width: 36, height: 40, fontSize: 12, iconSize: 10, gap: 2, columns: 1, rowHeight: 20, numberAlign: 'right' },
  roundIncome: { x: 73, y: 164, width: 44, height: 40, fontSize: 16, iconSize: 12, gap: 2, columns: 1, rowHeight: 20, numberAlign: 'left' },
  cardCosts: { x: 3, y: 144, width: 86, height: 10, fontSize: 9, iconSize: 8, gap: 2, columns: 2, rowHeight: 10, numberAlign: 'right' },
  cardTitle: { x: 0, y: 0, width: 280, height: 18, fontSize: 14, iconSize: 12, gap: 0, columns: 0 },
  cardBody: { x: 0, y: 21, width: 280, height: 47, fontSize: 11, iconSize: 12, gap: 3, columns: 0 }
};
export function resourceDisplayLayout(rules: GameplayRules | null, id: ResourceDisplayId): ResourceDisplayLayout {
  const saved = rules?.resourceDisplays?.find(value => value.id === id);
  return saved ? { ...saved, rowHeight: saved.rowHeight ?? 0, numberAlign: saved.numberAlign ?? 'left' }
    : { id, ...defaults[id] };
}

export function scaleResourceDisplay(source: ResourceDisplayLayout, requested: number): ResourceDisplayLayout {
  if (!Number.isFinite(requested) || requested <= 0) return { ...source };
  const minimum = Math.max(16 / source.width, 8 / source.height, 6 / source.fontSize, 6 / source.iconSize,
    source.rowHeight ? 8 / source.rowHeight : 0);
  const maximum = Math.min(1100 / source.width, 700 / source.height, 48 / source.fontSize, 48 / source.iconSize,
    source.gap ? 32 / source.gap : Infinity, source.rowHeight ? 700 / source.rowHeight : Infinity);
  const factor = Math.max(minimum, Math.min(maximum, requested));
  return { ...source, width: Math.round(source.width * factor), height: Math.round(source.height * factor),
    fontSize: Math.round(source.fontSize * factor), iconSize: Math.round(source.iconSize * factor),
    gap: Math.round(source.gap * factor),
    ...(source.rowHeight ? { rowHeight: Math.round(source.rowHeight * factor) } : {}) };
}
