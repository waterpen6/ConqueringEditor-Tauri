import { emptyGameplayRules, type GameplayRules } from '../../types/gameplay-rules';

type RecordValue = Record<string, unknown>;
const record = (value: unknown): value is RecordValue => value !== null && typeof value === 'object' && !Array.isArray(value);
const equal = (left: unknown, right: unknown): boolean => JSON.stringify(left) === JSON.stringify(right);

function identity(value: unknown): string | undefined {
  if (!record(value)) return typeof value === 'string' || typeof value === 'number' ? JSON.stringify(value) : undefined;
  if ('id' in value) return JSON.stringify(['id', value.id]);
  if ('file' in value) return JSON.stringify(['file', value.file]);
  if ('areaId' in value) return JSON.stringify(['area', value.areaId, value.building ?? null]);
  if ('country' in value) return JSON.stringify(['country', value.country, value.cardId ?? null]);
  if ('mapId' in value) return JSON.stringify(['map', value.mapId]);
  if ('resource' in value) return JSON.stringify(['resource', value.resource]);
  return undefined;
}



function merge(current: unknown, before: unknown, after: unknown, strict: boolean, field?: string): unknown {
  if (equal(before, after)) return current;
  if (Array.isArray(after) && (before === undefined || Array.isArray(before))) {
    const previous: unknown[] = before ?? [];
    const latest: unknown[] = Array.isArray(current) ? current : [];
    if (field === 'levels') {
      if (strict && after.length !== previous.length && latest.length !== previous.length) {
        throw new Error('建筑等级数量已改变，请检查保留的草稿后重试。');
      }
      const result = latest.slice();
      for (let index = 0; index < after.length; index++) {
        if (equal(previous[index], after[index])) continue;
        result[index] = merge(latest[index], previous[index], after[index], strict);
      }
      if (after.length < previous.length) result.length = after.length;
      return result;
    }
    const keyed = [previous, after, latest].every(rows => {
      const keys = rows.map(identity);
      return keys.every(key => key !== undefined) && new Set(keys).size === keys.length;
    });
    if (keyed) {
      const old = new Map(previous.map(row => [identity(row), row]));
      const next = new Map(after.map(row => [identity(row), row]));
      const live = new Map(latest.map(row => [identity(row), row]));
      for (const [key, value] of old) {
        if (!next.has(key)) live.delete(key);
        else if (!equal(value, next.get(key)) && strict && !live.has(key)) {
          throw new Error('资源规则的编辑目标已被删除，请检查保留的草稿后重试。');
        }
      }
      for (const [key, value] of next) {
        if (!old.has(key) || !equal(old.get(key), value)) live.set(key, merge(live.get(key), old.get(key), value, strict));
      }
      return [...live.values()];
    }
  }
  if (record(after) && (before === undefined || record(before))) {
    if (strict && before !== undefined && current === undefined) {
      throw new Error('资源规则的编辑目标已被删除，请检查保留的草稿后重试。');
    }
    const previous = before ?? {};
    const result: RecordValue = record(current) ? { ...current } : {};
    for (const key of new Set([...Object.keys(previous), ...Object.keys(after)])) {
      if (equal(previous[key], after[key])) continue;
      if (after[key] === undefined) delete result[key];
      else Object.defineProperty(result, key, { value: merge(result[key], previous[key], after[key], strict, key), enumerable: true, writable: true, configurable: true });
    }
    return result;
  }
  return after;
}

export function applyGameplayRuleEdits(current: GameplayRules | null, before: GameplayRules | null,
  after: GameplayRules, strict = false): GameplayRules {
  return merge(current ?? emptyGameplayRules(), before ?? emptyGameplayRules(), after, strict) as GameplayRules;
}
