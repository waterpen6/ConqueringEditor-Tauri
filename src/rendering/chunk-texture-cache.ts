export interface ChunkTextureCacheLimits {
  maxEntries: number;
  maxBytes: number;
}

interface CacheEntry<T> {
  value: T;
  bytes: number;
}

export interface AreaTextureIdentity {
  namespace: string;
  mapId: number;
  chunkVersion: number;
  chunkX: number;
  chunkY: number;
  renderScale: number;
}

export function areaTextureCacheKey(identity: AreaTextureIdentity): string {
  return [
    identity.namespace,
    identity.mapId,
    identity.chunkVersion,
    identity.chunkX,
    identity.chunkY,
    identity.renderScale
  ].join(":");
}

export class ChunkTextureCache<T> {
  private readonly entries = new Map<string, CacheEntry<T>>();
  private totalBytes = 0;

  constructor(
    private readonly limits: ChunkTextureCacheLimits,
    private readonly dispose: (value: T) => void
  ) {
    if (!Number.isInteger(limits.maxEntries) || limits.maxEntries <= 0) {
      throw new Error("分块纹理缓存条目上限必须为正整数");
    }
    if (!Number.isSafeInteger(limits.maxBytes) || limits.maxBytes <= 0) {
      throw new Error("分块纹理缓存字节上限必须为正安全整数");
    }
  }

  get size(): number {
    return this.entries.size;
  }

  get bytes(): number {
    return this.totalBytes;
  }

  get(key: string): T | undefined {
    const entry = this.entries.get(key);
    if (!entry) return undefined;
    this.entries.delete(key);
    this.entries.set(key, entry);
    return entry.value;
  }

  set(key: string, value: T, bytes: number): void {
    if (!Number.isSafeInteger(bytes) || bytes <= 0) {
      throw new Error("分块纹理缓存权重必须为正安全整数");
    }
    const existing = this.entries.get(key);
    if (existing) {
      this.entries.delete(key);
      this.totalBytes -= existing.bytes;
      if (existing.value !== value) this.dispose(existing.value);
    }
    this.entries.set(key, { value, bytes });
    this.totalBytes += bytes;
  }

  prune(protectedKeys: ReadonlySet<string>): void {
    while (this.entries.size > this.limits.maxEntries || this.totalBytes > this.limits.maxBytes) {
      let candidate: string | undefined;
      for (const key of this.entries.keys()) {
        if (protectedKeys.has(key)) continue;
        candidate = key;
        break;
      }
      if (candidate === undefined) return;
      this.remove(candidate);
    }
  }

  retain(keys: ReadonlySet<string>): void {
    for (const key of [...this.entries.keys()]) {
      if (!keys.has(key)) this.remove(key);
    }
  }

  clear(): void {
    const entries = [...this.entries.values()];
    this.entries.clear();
    this.totalBytes = 0;
    let firstError: unknown;
    let failed = false;
    for (const entry of entries) {
      try {
        this.dispose(entry.value);
      } catch (error) {
        if (!failed) {
          failed = true;
          firstError = error;
        }
      }
    }
    if (failed) throw firstError;
  }

  private remove(key: string): void {
    const entry = this.entries.get(key);
    if (!entry) return;
    this.entries.delete(key);
    this.totalBytes -= entry.bytes;
    this.dispose(entry.value);
  }
}
