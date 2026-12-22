import type { MaybeRefOrGetter, Ref, ShallowRef } from "vue";
import { queryManagedAudioPreview } from "../services/tauri-client";
import type { ManagedAudioPreviewPayload } from "../types/contracts";
import { useBinaryPreview, type BinaryPreviewStatus } from "./use-binary-preview";

export type ManagedAudioPreviewStatus = BinaryPreviewStatus;

export interface ManagedAudioPreviewState {
  readonly loadedRevision: Ref<number | null>;
  readonly url: Ref<string | null>;
  readonly status: Ref<ManagedAudioPreviewStatus>;
  readonly error: ShallowRef<unknown | null>;
}

export function useManagedAudioPreview<TSelector extends object>(
  request: MaybeRefOrGetter<ManagedAudioPreviewPayload<TSelector> | null>,
  revision: MaybeRefOrGetter<number | undefined>
): ManagedAudioPreviewState {
  const state = useBinaryPreview(request, revision, async (nextRevision, nextRequest) => {
    const response = await queryManagedAudioPreview(nextRevision, nextRequest);
    return { buffer: response.buffer, mimeType: response.mimeType };
  });
  return { url: state.url, status: state.status, error: state.error, loadedRevision: state.loadedRevision };
}
