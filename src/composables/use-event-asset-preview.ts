import type { MaybeRefOrGetter, Ref, ShallowRef } from "vue";
import { queryEventAssetPreview } from "../services/tauri-client";
import type {
  EventAssetKind,
  EventAssetPreviewPayload
} from "../types/contracts";
import { useBinaryPreview, type BinaryPreviewStatus } from "./use-binary-preview";
import { loadCachedImagePreview } from "./use-managed-image-preview";
import { previewSessionIdentity, stablePreviewJson } from "../services/preview-revisions";

export type EventAssetPreviewStatus = BinaryPreviewStatus;

export interface EventAssetPreviewRequest {
  payload: EventAssetPreviewPayload;
  kind: EventAssetKind;
}

export interface EventAssetPreviewState {
  readonly url: Ref<string | null>;
  readonly mimeType: Ref<string | null>;
  readonly status: Ref<EventAssetPreviewStatus>;
  readonly error: ShallowRef<unknown | null>;
}

export function useEventAssetPreview(
  request: MaybeRefOrGetter<EventAssetPreviewRequest | null>,
  revision: MaybeRefOrGetter<number | undefined>
): EventAssetPreviewState {
  const key = (version: number, value: EventAssetPreviewRequest): string =>
    `${previewSessionIdentity()}:event-asset:${version}:${stablePreviewJson(value)}`;
  return useBinaryPreview(request, revision, (nextRevision, nextRequest, signal) => {
    const read = async () => {
      const response = await queryEventAssetPreview(nextRevision, nextRequest.payload, nextRequest.kind);
      return { buffer: response.buffer, mimeType: response.mimeType };
    };
    if (nextRequest.kind === "media-audio") return read();
    const session = previewSessionIdentity();
    return loadCachedImagePreview(key(nextRevision, nextRequest), read, signal, () => session === previewSessionIdentity());
  }, key, undefined, (_, value) => `${previewSessionIdentity()}:${stablePreviewJson(value)}`);
}
