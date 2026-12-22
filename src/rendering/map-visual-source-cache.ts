import { ChunkTextureCache } from "./chunk-texture-cache";


const maxBytes = 64 * 1024 * 1024;
const sources = new ChunkTextureCache<ArrayBuffer>({ maxEntries: 16, maxBytes }, () => {});
const pending = new Map<string, Promise<ArrayBuffer>>();
let generation = 0;

export function resetMapVisualSourceCache(): void {
  generation += 1;
  sources.clear();
  pending.clear();
}

export async function cachedVisualSource(key: string, read: () => Promise<ArrayBuffer>): Promise<ArrayBuffer> {
  const cached = sources.get(key);
  if (cached) return cached;
  const existing = pending.get(key);
  if (existing) return existing;
  const requestGeneration = generation;
  const promise = read().then(buffer => {
    if (requestGeneration === generation && buffer.byteLength > 0 && buffer.byteLength <= maxBytes) {
      sources.set(key, buffer, buffer.byteLength);
      sources.prune(new Set());
    }
    return buffer;
  }).finally(() => { if (pending.get(key) === promise) pending.delete(key); });
  pending.set(key, promise);
  return promise;
}
