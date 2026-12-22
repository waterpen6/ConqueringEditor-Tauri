

export function sameRenderData(left: unknown, right: unknown): boolean {
  if (left === right) return true;
  if (left === null || right === null || typeof left !== 'object' || typeof right !== 'object') return false;
  if (Array.isArray(left)) {
    return Array.isArray(right) && left.length === right.length
      && left.every((value, index) => sameRenderData(value, right[index]));
  }
  if (left instanceof Set) {
    return right instanceof Set && left.size === right.size && [...left].every(value => right.has(value));
  }
  if (Object.getPrototypeOf(left) !== Object.prototype || Object.getPrototypeOf(right) !== Object.prototype) return false;
  const before = left as Record<string, unknown>, after = right as Record<string, unknown>;
  const keys = Object.keys(before);
  return keys.length === Object.keys(after).length
    && keys.every(key => Object.prototype.hasOwnProperty.call(after, key) && sameRenderData(before[key], after[key]));
}
