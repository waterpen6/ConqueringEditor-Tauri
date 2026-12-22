import {
  nextTick,
  onScopeDispose,
  ref,
  shallowRef,
  toValue,
  watch,
  type MaybeRefOrGetter,
  type Ref,
  type ShallowRef
} from "vue";
import { isTauriRuntime } from "../services/tauri-client";
import type { DecodedPreviewImage } from "../services/decoded-preview-image";

export type BinaryPreviewStatus = "unavailable" | "loading" | "ready" | "error";

export interface BinaryPreviewContent {
  readonly buffer: ArrayBuffer;
  readonly mimeType: string;
  readonly image?: DecodedPreviewImage;
}

export interface BinaryPreviewState {
  readonly loadedRevision: Ref<number | null>;
  readonly url: Ref<string | null>;
  readonly mimeType: Ref<string | null>;
  readonly status: Ref<BinaryPreviewStatus>;
  readonly error: ShallowRef<unknown | null>;
}

export type BinaryPreviewLoader<TRequest> = (
  revision: number,
  request: TRequest,
  signal: AbortSignal
) => BinaryPreviewContent | Promise<BinaryPreviewContent>;

export type BinaryPreviewRequestKey<TRequest> = (
  revision: number,
  request: TRequest
) => string;

export type BinaryPreviewUnavailablePredicate = (error: unknown) => boolean;

export function useBinaryPreview<TRequest>(
  request: MaybeRefOrGetter<TRequest | null>,
  revision: MaybeRefOrGetter<number | undefined>,
  load: BinaryPreviewLoader<TRequest>,
  requestKey?: BinaryPreviewRequestKey<TRequest>,
  isUnavailable?: BinaryPreviewUnavailablePredicate,
  identityKey: BinaryPreviewRequestKey<TRequest> = (_, value) => JSON.stringify(value)
): BinaryPreviewState {
  const url = ref<string | null>(null);
  const loadedRevision = ref<number | null>(null);
  const mimeType = ref<string | null>(null);
  const status = ref<BinaryPreviewStatus>("unavailable");
  const error = shallowRef<unknown | null>(null);
  let requestGeneration = 0;
  let releaseCurrentImage: (() => void) | null = null;
  let currentRequestController: AbortController | null = null;
  let currentRequestKey: string | null = null;
  let currentIdentity: string | null = null;
  let currentContent: BinaryPreviewContent | null = null;
  let disposed = false;

  function releaseObjectUrl(): void {
    releaseCurrentImage?.();
    releaseCurrentImage = null;
    url.value = null;
    mimeType.value = null;
    currentContent = null;
    loadedRevision.value = null;
  }

  watch(
    [() => toValue(request), () => toValue(revision), () => {
      const value = toValue(request);
      const version = toValue(revision);
      return value != null && version !== undefined ? requestKey?.(version, value) : null;
    }],
    async ([nextRequest, nextRevision]) => {
      if (nextRequest != null && nextRevision !== undefined && isTauriRuntime()) {
        const nextRequestKey = requestKey?.(nextRevision, nextRequest) ?? null;
        if (
          nextRequestKey !== null &&
          nextRequestKey === currentRequestKey &&
          (status.value === "loading" || status.value === "ready")
        ) {
          return;
        }
        currentRequestKey = nextRequestKey;
      } else {
        currentRequestKey = null;
      }
      const generation = ++requestGeneration;
      currentRequestController?.abort();
      currentRequestController = null;
      error.value = null;

      if (nextRequest == null || nextRevision === undefined || !isTauriRuntime()) {
        releaseObjectUrl();
        currentIdentity = null;
        status.value = "unavailable";
        return;
      }

      const identity = identityKey(nextRevision, nextRequest);
      if (identity !== currentIdentity) releaseObjectUrl();
      currentIdentity = identity;
      if (!url.value) status.value = "loading";
      const controller = new AbortController();
      currentRequestController = controller;
      try {
        const loaded = load(nextRevision, nextRequest, controller.signal);
        const content = loaded instanceof Promise ? await loaded : loaded;
        if (disposed || generation !== requestGeneration) return;
        if (currentContent?.mimeType === content.mimeType
          && equalBytes(currentContent.buffer, content.buffer)) {
          status.value = "ready";
          loadedRevision.value = nextRevision;
          return;
        }
        const lease = content.image?.acquire();
        const nextUrl = lease?.url ?? URL.createObjectURL(
          new Blob([content.buffer], { type: content.mimeType })
        );
        const releaseNext = lease ? () => lease.release() : () => URL.revokeObjectURL(nextUrl);
        if (lease) {
          try {
            if (lease.ready) await lease.ready;
          } catch (cause) {
            releaseNext();
            throw cause;
          }
        } else if (content.mimeType.startsWith("image/")) {
          const image = new Image();
          image.src = nextUrl;
          try {
            await image.decode();
          } catch (cause) {
            releaseNext();
            throw cause;
          }
        }
        if (disposed || generation !== requestGeneration) {
          releaseNext();
          return;
        }
        const releasePrevious = releaseCurrentImage;
        releaseCurrentImage = releaseNext;
        currentContent = content;
        url.value = nextUrl;
        mimeType.value = content.mimeType;
        status.value = "ready";
        loadedRevision.value = nextRevision;
        if (releasePrevious) void nextTick(releasePrevious);
      } catch (cause) {
        if (disposed || generation !== requestGeneration) return;
        currentRequestKey = null;
        if (isUnavailable?.(cause)) {
          releaseObjectUrl();
          error.value = null;
          status.value = "unavailable";
        } else {
          error.value = cause;
          status.value = url.value ? "ready" : "error";
        }
      } finally {
        if (currentRequestController === controller) currentRequestController = null;
      }
    },
    { immediate: true, deep: true }
  );

  onScopeDispose(() => {
    disposed = true;
    requestGeneration += 1;
    currentRequestController?.abort();
    currentRequestController = null;
    currentRequestKey = null;
    releaseObjectUrl();
  });

  return { url, mimeType, status, error, loadedRevision };
}

function equalBytes(first: ArrayBuffer, second: ArrayBuffer): boolean {
  if (first === second) return true;
  if (first.byteLength !== second.byteLength) return false;
  const left = new Uint8Array(first);
  const right = new Uint8Array(second);
  return left.every((value, index) => value === right[index]);
}
