import type { MaybeRefOrGetter, Ref, ShallowRef } from "vue";
import { queryEventRuntimePreview } from "../services/tauri-client";
import type { EventRuntimePreviewPayload } from "../types/contracts";
import { useBinaryPreview, type BinaryPreviewStatus } from "./use-binary-preview";
import { loadCachedImagePreview } from "./use-managed-image-preview";
import { previewSessionIdentity } from "../services/preview-revisions";

export interface EventRuntimePreviewState {
  readonly url: Ref<string | null>;
  readonly status: Ref<BinaryPreviewStatus>;
  readonly error: ShallowRef<unknown | null>;
}

export function useEventRuntimePreview(
  request: MaybeRefOrGetter<EventRuntimePreviewPayload | null>,
  revision: MaybeRefOrGetter<number | undefined>
): EventRuntimePreviewState {
  const key = (version: number, value: EventRuntimePreviewPayload): string =>
    `${previewSessionIdentity()}:event-runtime:${version}:${value.importId}:${value.kind}`;
  const state = useBinaryPreview(
    request,
    revision,
    (nextRevision, nextRequest, signal) => {
      const session = previewSessionIdentity();
      return loadCachedImagePreview(key(nextRevision, nextRequest), async () => {
        const response = await queryEventRuntimePreview(nextRevision, nextRequest);
        return { buffer: response.buffer, mimeType: response.mimeType };
      }, signal, () => session === previewSessionIdentity());
    },
    key,
    undefined,
    (_, value) => `${previewSessionIdentity()}:${value.importId}:${value.kind}`
  );
  return {
    url: state.url,
    status: state.status,
    error: state.error
  };
}
