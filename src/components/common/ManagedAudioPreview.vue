<script setup lang="ts">
import { CircleAlert, Volume2 } from "@lucide/vue";
import { computed, onBeforeUnmount, onDeactivated, ref, watch } from "vue";
import { claimAudioPreview, isAudioPreviewRequestCurrent, playAudioPreview, stopAudioPreview } from "../../services/audio-playback";
import type { ManagedAudioPreviewStatus } from "../../composables/use-managed-audio-preview";

const props = withDefaults(defineProps<{
  src: string | null;
  status: ManagedAudioPreviewStatus;
  label: string;
  loadingLabel: string;
  unavailableLabel: string;
  errorLabel: string;
  errorDetail?: string;
  playRequest?: number;
  canPlayRequest?: boolean;
}>(), {
  errorDetail: "",
  playRequest: 0,
  canPlayRequest: true
});

const audio = ref<HTMLAudioElement | null>(null);
const playbackError = ref("");
const consumedRequest = ref(0);
const playing = ref(false);
const active = computed(() => playing.value || (
  (props.status === "loading" || props.status === "ready") &&
  consumedRequest.value !== props.playRequest && isAudioPreviewRequestCurrent(props.playRequest)
));
let playGeneration = 0;
watch(() => props.src, () => {
  playGeneration++;
  stopAudioPreview(audio.value);
  playing.value = false;
  playbackError.value = "";
}, { flush: "sync" });
watch(() => props.status, (status) => {
  if (status === "error" || status === "unavailable") stop();
});
watch([() => props.playRequest, () => props.src, () => props.status, () => props.canPlayRequest, audio], async () => {
  const player = audio.value;
  if (!player || !props.src || !props.canPlayRequest || props.status !== "ready" || !props.playRequest || consumedRequest.value === props.playRequest) return;
  consumedRequest.value = props.playRequest;
  const generation = ++playGeneration;
  playbackError.value = "";
  try {
    const playback = playAudioPreview(player, props.playRequest);
    syncPlaybackState();
    await playback;
  }
  catch (cause) {
    if (generation !== playGeneration || player !== audio.value) return;
    playing.value = false;
    if (cause instanceof DOMException && cause.name === "AbortError") return;
    playbackError.value = cause instanceof Error ? cause.message : String(cause);
  }
}, { flush: "post" });
watch(audio, (current, previous) => {
  if (previous && previous !== current) stopAudioPreview(previous);
});
function stop(): void {
  playGeneration++;
  consumedRequest.value = props.playRequest;
  stopAudioPreview(audio.value);
  if (audio.value && audio.value.readyState > 0) audio.value.currentTime = 0;
  playing.value = false;
}
function syncPlaybackState(): void {
  playing.value = Boolean(audio.value && !audio.value.paused && !audio.value.ended);
}
function onPlay(): void {
  if (audio.value && !audio.value.paused) claimAudioPreview(audio.value);
  syncPlaybackState();
}
function onPlaybackError(): void {
  if (!props.src || props.status !== "ready" || !audio.value?.error) return;
  stop();
  playbackError.value = props.errorLabel;
}
onBeforeUnmount(stop);
onDeactivated(stop);
defineExpose({ active, stop });

const stateLabel = computed(() => {
  if (props.status === "error") return props.errorLabel;
  return props.unavailableLabel;
});
</script>

<template>
  <div class="managed-audio-preview" :data-status="status" :aria-busy="status === 'loading'">
    <audio
      v-show="status === 'ready' || status === 'loading'"
      ref="audio"
      :src="src ?? undefined"
      :aria-label="label"
      :title="status === 'loading' ? loadingLabel : label"
      controls
      preload="metadata"
      @play="onPlay"
      @pause="syncPlaybackState"
      @ended="syncPlaybackState"
      @emptied="syncPlaybackState"
      @error="onPlaybackError"
    />
    <span v-if="status === 'loading'" class="visually-hidden" role="status">{{ loadingLabel }}</span>
    <div
      v-if="status === 'error' || status === 'unavailable'"
      class="managed-audio-preview__state"
      :role="status === 'error' ? 'alert' : 'status'"
    >
      <CircleAlert v-if="status === 'error'" :size="17" aria-hidden="true" />
      <Volume2 v-else :size="17" aria-hidden="true" />
      <span>
        <strong>{{ stateLabel }}</strong>
        <small v-if="status === 'error' && errorDetail">{{ errorDetail }}</small>
      </span>
    </div>
    <p v-if="playbackError" role="alert">{{ errorLabel }}：{{ playbackError }}</p>
  </div>
</template>
