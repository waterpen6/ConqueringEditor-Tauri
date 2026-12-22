import { computed, toValue, type MaybeRefOrGetter, type Ref, type ShallowRef } from "vue";
import { queryManagedImagePreview } from "../services/tauri-client";
import { currentPreviewRevision, previewSessionIdentity, resourcePreviewVersion, stablePreviewJson as stableJson } from "../services/preview-revisions";
import { optimisticImagePreview } from "../services/optimistic-image-preview";
import { DecodedPreviewImage } from "../services/decoded-preview-image";
import type { ManagedImagePreviewPayload } from "../types/contracts";
import {
  useBinaryPreview,
  type BinaryPreviewContent,
  type BinaryPreviewStatus
} from "./use-binary-preview";

export type ManagedImagePreviewStatus = BinaryPreviewStatus;

export interface ManagedImagePreviewState {
  readonly url: Ref<string | null>;
  readonly status: Ref<ManagedImagePreviewStatus>;
  readonly error: ShallowRef<unknown | null>;
}

const MAX_CONCURRENT_PREVIEWS = 6;
const MAX_BACKGROUND_PREVIEWS = 2;
const MAX_CACHED_PREVIEW_BYTES = 96 * 1024 * 1024;
const MAX_CACHED_PREVIEW_ENTRIES = 512;
const MANAGED_PREVIEW_UNAVAILABLE = "MANAGED_RESOURCE_PREVIEW_UNAVAILABLE";

interface PreviewQueueEntry<T> {
  readonly priority: { background: boolean };
  readonly run: () => Promise<T>;
  readonly signal: AbortSignal;
  readonly resolve: (value: T) => void;
  readonly reject: (reason: unknown) => void;
  readonly abort: () => void;
}

interface CachedPreview {
  readonly content: BinaryPreviewContent;
  readonly byteLength: number;
}

interface SharedPreviewRequest {
  readonly priority: { background: boolean };
  readonly controller: AbortController;
  readonly promise: Promise<BinaryPreviewContent>;
  subscribers: number;
}

const previewQueue: PreviewQueueEntry<unknown>[] = [];
const previewCache = new Map<string, CachedPreview>();
const sharedPreviewRequests = new Map<string, SharedPreviewRequest>();
let activePreviewCount = 0;
let activeBackgroundCount = 0;
let cachedPreviewBytes = 0;
let previewCacheEnabled = true;
let cacheReleaseEpoch = 0;
let cacheSession = previewSessionIdentity();

function abortError(): DOMException {
  return new DOMException("受管图片预览请求已取消", "AbortError");
}

function schedulePreview<T>(run: () => Promise<T>, signal: AbortSignal, priority: { background: boolean }): Promise<T> {
  if (signal.aborted) return Promise.reject(abortError());
  return new Promise<T>((resolve, reject) => {
    let entry: PreviewQueueEntry<T>;
    const abort = (): void => {
      const index = previewQueue.indexOf(entry as PreviewQueueEntry<unknown>);
      if (index < 0) return;
      previewQueue.splice(index, 1);
      reject(abortError());
    };
    entry = { run, signal, priority, resolve, reject, abort };
    signal.addEventListener("abort", abort, { once: true });
    previewQueue.push(entry as PreviewQueueEntry<unknown>);
    drainPreviewQueue();
  });
}

function drainPreviewQueue(): void {
  while (activePreviewCount < MAX_CONCURRENT_PREVIEWS && previewQueue.length) {
    const foreground = previewQueue.findIndex((entry) => !entry.priority.background);
    if (foreground < 0 && activeBackgroundCount >= MAX_BACKGROUND_PREVIEWS) break;
    const entry = previewQueue.splice(foreground < 0 ? 0 : foreground, 1)[0]!;
    const background = entry.priority.background;
    entry.signal.removeEventListener("abort", entry.abort);
    if (entry.signal.aborted) {
      entry.reject(abortError());
      continue;
    }
    activePreviewCount += 1;
    if (background) activeBackgroundCount += 1;
    void entry.run()
      .then(entry.resolve, entry.reject)
      .finally(() => {
        activePreviewCount -= 1;
        if (background) activeBackgroundCount -= 1;
        drainPreviewQueue();
      });
  }
}

function previewCacheKey(
  revision: number,
  request: ManagedImagePreviewPayload<object>
): string {
  if (request.resourceId === "global-asset-library") {
    const content = "sha256" in request.selector ? request.selector.sha256 : revision;
    return `global-asset-library:${content}:${stableJson(request.selector)}`;
  }
  return `${resourcePreviewVersion(request.resourceId, revision)}:${request.resourceId}:${stableJson(request.selector)}`;
}

function isManagedPreviewUnavailable(error: unknown): boolean {
  return typeof error === "object"
    && error !== null
    && "code" in error
    && error.code === MANAGED_PREVIEW_UNAVAILABLE;
}

function cachedPreview(key: string): BinaryPreviewContent | null {
  const cached = previewCache.get(key);
  if (!cached) return null;
  previewCache.delete(key);
  previewCache.set(key, cached);
  return cached.content;
}

function storePreview(key: string, content: BinaryPreviewContent): void {
  const byteLength = content.buffer.byteLength + (content.image?.decodedBytes ?? 0);
  if (!previewCacheEnabled || byteLength === 0 || byteLength > MAX_CACHED_PREVIEW_BYTES) {
    content.image?.releaseCache();
    return;
  }
  const previous = previewCache.get(key);
  if (previous) {
    cachedPreviewBytes -= previous.byteLength;
    previewCache.delete(key);
    previous.content.image?.releaseCache();
  }
  previewCache.set(key, { content, byteLength });
  cachedPreviewBytes += byteLength;
  while (
    previewCache.size > MAX_CACHED_PREVIEW_ENTRIES
    || cachedPreviewBytes > MAX_CACHED_PREVIEW_BYTES
  ) {
    const oldestKey = previewCache.keys().next().value as string | undefined;
    if (oldestKey === undefined) break;
    const oldest = previewCache.get(oldestKey)!;
    previewCache.delete(oldestKey);
    cachedPreviewBytes -= oldest.byteLength;
    oldest.content.image?.releaseCache();
  }
}

export function configureManagedImagePreviewCache(enabled: boolean): void {
  previewCacheEnabled = enabled;
  if (!enabled) releaseManagedImagePreviewCache();
}

export function releaseManagedImagePreviewCache(): number {
  cacheReleaseEpoch += 1;
  for (const request of sharedPreviewRequests.values()) {
    if (request.priority.background) request.controller.abort();
  }
  const releasedBytes = cachedPreviewBytes;
  for (const cached of previewCache.values()) cached.content.image?.releaseCache();
  previewCache.clear();
  cachedPreviewBytes = 0;
  return releasedBytes;
}

function subscribeToPreview(
  request: SharedPreviewRequest,
  signal: AbortSignal
): Promise<BinaryPreviewContent> {
  if (signal.aborted) return Promise.reject(abortError());
  request.subscribers += 1;
  return new Promise((resolve, reject) => {
    let settled = false;
    const finish = (): boolean => {
      if (settled) return false;
      settled = true;
      signal.removeEventListener("abort", abort);
      request.subscribers -= 1;
      return true;
    };
    const abort = (): void => {
      if (!finish()) return;
      if (request.subscribers === 0) request.controller.abort();
      reject(abortError());
    };
    signal.addEventListener("abort", abort, { once: true });
    void request.promise.then(
      (content) => {
        if (!finish()) return;
        resolve(content);
      },
      (error) => {
        if (!finish()) return;
        reject(error);
      }
    );
  });
}

export function loadManagedImagePreview(
  revision: number,
  request: ManagedImagePreviewPayload<object>,
  signal: AbortSignal,
  background = false
): BinaryPreviewContent | Promise<BinaryPreviewContent> {
  const key = previewCacheKey(revision, request);
  return loadCachedImagePreview(key, async () => {
    const response = await queryManagedImagePreview(request.resourceId === "global-asset-library"
      ? revision : currentPreviewRevision(revision) ?? revision, request);
    return { buffer: response.buffer, mimeType: "image/png" };
  }, signal, () => key === previewCacheKey(revision, request), background);
}

export function loadCachedImagePreview(
  key: string,
  load: () => Promise<BinaryPreviewContent>,
  signal: AbortSignal,
  isCurrent: () => boolean,
  background = false
): BinaryPreviewContent | Promise<BinaryPreviewContent> {
  if (signal.aborted) return Promise.reject(abortError());
  const session = previewSessionIdentity();
  if (cacheSession !== session) {
    cacheSession = session;
    for (const [key, shared] of sharedPreviewRequests) {
      if (key.startsWith("global-asset-library:")) continue;
      shared.controller.abort();
      sharedPreviewRequests.delete(key);
    }
    for (const [key, cached] of previewCache) {
      if (key.startsWith("global-asset-library:")) continue;
      cachedPreviewBytes -= cached.byteLength;
      cached.content.image?.releaseCache();
      previewCache.delete(key);
    }
  }
  const cached = cachedPreview(key);
  if (cached) return cached;

  let shared = sharedPreviewRequests.get(key);
  if (shared?.controller.signal.aborted) {
    sharedPreviewRequests.delete(key);
    shared = undefined;
  }
  if (!shared) {
    const controller = new AbortController();
    const priority = { background };
    const promise = schedulePreview(async () => {
      const cachedBeforeRun = cachedPreview(key);
      if (cachedBeforeRun) return cachedBeforeRun;
      const response = await load();
      if (controller.signal.aborted || !isCurrent()) throw abortError();
      const image = new DecodedPreviewImage(response.buffer, response.mimeType);
      await image.prepare();
      const content: BinaryPreviewContent = {
        buffer: response.buffer,
        mimeType: response.mimeType,
        image
      };
      if (controller.signal.aborted || !isCurrent()) {
        image.releaseCache();
        throw abortError();
      }
      storePreview(key, content);
      return content;
    }, controller.signal, priority).finally(() => {
      if (sharedPreviewRequests.get(key)?.promise === promise) {
        sharedPreviewRequests.delete(key);
      }
    });
    shared = { controller, promise, priority, subscribers: 0 };
    sharedPreviewRequests.set(key, shared);
  }
  if (!background && shared.priority.background) {
    shared.priority.background = false;
    drainPreviewQueue();
  }
  return subscribeToPreview(shared, signal);
}

export function hasManagedImagePreview(revision: number | undefined, request: ManagedImagePreviewPayload<object> | null): boolean {
  return revision !== undefined && request !== null && previewCache.has(previewCacheKey(revision, request));
}

export async function prefetchManagedImagePreviews(
  revision: number,
  requests: readonly ManagedImagePreviewPayload<object>[],
  signal: AbortSignal
): Promise<void> {
  
  let epoch: number | undefined;
  for (let index = 0; index < requests.length && !signal.aborted; index += MAX_BACKGROUND_PREVIEWS) {
    if (!previewCacheEnabled || (epoch !== undefined && epoch !== cacheReleaseEpoch)) return;
    const batch = requests.slice(index, index + MAX_BACKGROUND_PREVIEWS).map(
      (request) => loadManagedImagePreview(revision, request, signal, true)
    );
    epoch = cacheReleaseEpoch;
    await Promise.allSettled(batch);
  }
}

export function useManagedImagePreview<TSelector extends object>(
  request: MaybeRefOrGetter<ManagedImagePreviewPayload<TSelector> | null>,
  revision: MaybeRefOrGetter<number | undefined>,
  optimisticKey?: MaybeRefOrGetter<string | undefined>
): ManagedImagePreviewState {
  const state = useBinaryPreview(
    request,
    () => toValue(request)?.resourceId === "global-asset-library" ? toValue(revision) : currentPreviewRevision(toValue(revision)),
    (nextRevision, nextRequest, signal) =>
      loadManagedImagePreview(nextRevision, nextRequest, signal),
    (nextRevision, nextRequest) =>
      previewCacheKey(nextRevision, nextRequest as ManagedImagePreviewPayload<object>),
    isManagedPreviewUnavailable,
    (_, nextRequest) => `${nextRequest.resourceId === "global-asset-library" ? "global" : previewSessionIdentity()}:${nextRequest.resourceId}:${stableJson(nextRequest.selector)}`
  );
  const optimistic = computed(() => {
    const pending = optimisticImagePreview(toValue(request), toValue(optimisticKey));
    return pending && (pending.revision === null || state.loadedRevision.value === null
      || state.loadedRevision.value < pending.revision) ? pending : null;
  });
  return {
    url: computed(() => optimistic.value?.url ?? state.url.value),
    status: computed(() => optimistic.value ? "ready" : state.status.value),
    error: state.error
  };
}
