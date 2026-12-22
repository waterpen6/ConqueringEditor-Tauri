<script setup lang="ts">
import { computed, ref } from "vue";
import { useManagedAudioPreview } from "../../composables/use-managed-audio-preview";
import type { ManagedAudioPreviewPayload } from "../../types/contracts";
import ManagedAudioPreview from "./ManagedAudioPreview.vue";

const props = withDefaults(defineProps<{
  request: ManagedAudioPreviewPayload<object> | null;
  revision?: number;
  label: string;
  loadingLabel: string;
  unavailableLabel: string;
  errorLabel: string;
  playRequest?: number;
}>(), {
  revision: undefined,
  playRequest: 0
});

const { url, status, error, loadedRevision } = useManagedAudioPreview(
  () => props.request,
  () => props.revision
);
const preview = ref<InstanceType<typeof ManagedAudioPreview> | null>(null);
const active = computed(() => preview.value?.active ?? false);
function stop(): void { preview.value?.stop(); }
defineExpose({ active, stop });
const errorDetail = computed(() => {
  const cause = error.value;
  if (!cause) return "";
  if (cause instanceof Error) return cause.message;
  if (typeof cause === "object" && "message" in cause) {
    const message = (cause as { message?: unknown }).message;
    if (typeof message === "string") return message;
  }
  return String(cause);
});
</script>

<template>
  <ManagedAudioPreview
    ref="preview"
    :src="url"
    :play-request="playRequest"
    :can-play-request="loadedRevision === revision"
    :status="error ? 'error' : status"
    :label="label"
    :loading-label="loadingLabel"
    :unavailable-label="unavailableLabel"
    :error-label="errorLabel"
    :error-detail="errorDetail"
  />
</template>
