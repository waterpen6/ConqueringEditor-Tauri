<script setup lang="ts">
import {
  Music2,
  RefreshCw,
  RotateCcw,
  Square,
  Volume2,
  VolumeX
} from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { selectBattleMusicFile } from "../../services/native-dialog";
import { requestAudioPreview } from "../../services/audio-playback";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  BattleMusicAudioPreviewPayload,
  BattleMusicSlot
} from "../../types/contracts";
import ManagedAudioPreviewSource from "../common/ManagedAudioPreviewSource.vue";
import SoundEffectsPanel from "./SoundEffectsPanel.vue";
import { BATTLE_MUSIC_IMPORT_ID, errorText } from "./resource-presenters";

const emit = defineEmits<{ error: [message: string] }>();
const musicSlots = ["battle1", "battle2", "battle3", "battle4"] as const;
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const music = computed(() => workspace.battleMusic);
const anyBusy = computed(() => Boolean(workspace.busyAction));
const musicBusy = computed(() => [
  "put-battle-music",
  "remove-battle-music",
  "remove-all-battle-music",
  "restore-battle-music"
].includes(workspace.busyAction ?? ""));
const selectedPreviewSlot = ref<BattleMusicSlot | null>(null);
const playRequest = ref(0);
const preview = ref<InstanceType<typeof ManagedAudioPreviewSource> | null>(null);
const selectedPreviewTrack = computed(() => {
  const slot = selectedPreviewSlot.value;
  return slot ? trackFor(slot) : null;
});
const previewRequest = computed<BattleMusicAudioPreviewPayload | null>(() => {
  const track = selectedPreviewTrack.value;
  return track
    ? {
        resourceId: BATTLE_MUSIC_IMPORT_ID,
        selector: { slot: track.slot }
      }
    : null;
});
const activeTrackCount = computed(() => music.value?.tracks.length ?? 0);

function trackFor(slot: BattleMusicSlot) {
  return music.value?.tracks.find((track) => track.slot === slot) ?? null;
}

watch(
  () => music.value?.tracks.map((track) => track.slot).join("|") ?? "",
  () => {
    const selected = selectedPreviewSlot.value;
    if (selected && trackFor(selected)) return;
    playRequest.value = 0;
    selectedPreviewSlot.value = music.value?.tracks[0]?.slot ?? null;
  },
  { immediate: true }
);

watch(() => workspace.summary?.rootPath, () => {
  playRequest.value = 0;
  selectedPreviewSlot.value = music.value?.tracks[0]?.slot ?? null;
});

function selectPreview(slot: BattleMusicSlot): void {
  if (trackFor(slot)) {
    if (isPreviewActive(slot)) {
      preview.value?.stop();
      return;
    }
    selectedPreviewSlot.value = slot;
    playRequest.value = requestAudioPreview();
  }
}
function isPreviewActive(slot: BattleMusicSlot): boolean {
  return selectedPreviewSlot.value === slot && Boolean(preview.value?.active);
}
function previewActionLabel(slot: BattleMusicSlot): string {
  return locale.t(isPreviewActive(slot) ? "interface.workspace.music.preview.stop" : "interface.workspace.music.preview.select");
}

async function chooseMusic(slot: BattleMusicSlot): Promise<void> {
  if (anyBusy.value || !workspace.battleMusicEditSupported) return;
  emit("error", "");
  try {
    const sourcePath = await selectBattleMusicFile(
      locale.t(`interface.workspace.music.slot.${slot}`)
    );
    if (sourcePath) await workspace.putBattleMusic(slot, sourcePath);
  } catch (error) {
    emit("error", errorText(error));
  }
}

async function closeMusic(slot: BattleMusicSlot | null): Promise<void> {
  if (anyBusy.value || !workspace.battleMusicEditSupported) return;
  emit("error", "");
  await workspace.removeBattleMusic(slot);
}

async function resetMusic(): Promise<void> {
  if (anyBusy.value || !workspace.battleMusicEditSupported) return;
  emit("error", "");
  await workspace.restoreBattleMusic();
}
</script>

<template>
  <section
    v-if="music"
    class="interface-resource-pane interface-music-pane"
    :aria-busy="musicBusy"
  >
    <header class="interface-pane-header">
      <span class="interface-pane-icon" aria-hidden="true"><Music2 :size="20" /></span>
      <div>
        <h2>{{ locale.t("interface.workspace.music.title") }}</h2>
        <p>{{ locale.t("interface.workspace.music.description") }}</p>
      </div>
      <span class="interface-state-badge" :class="{ 'is-complete': activeTrackCount > 0 }">
        {{ locale.t("interface.workspace.music.active-count", { count: activeTrackCount }) }}
      </span>
    </header>

    <div class="interface-music-toolbar">
      <span>{{ locale.t("interface.workspace.music.random") }}</span>
      <div>
        <button
          class="button button--quiet"
          type="button"
          :disabled="anyBusy || activeTrackCount === 0 || !workspace.battleMusicEditSupported"
          @click="closeMusic(null)"
        >
          <VolumeX :size="17" aria-hidden="true" />
          {{ locale.t("interface.workspace.music.close-all") }}
        </button>
        <button
          class="button button--quiet"
          type="button"
          :disabled="anyBusy || !workspace.battleMusicEditSupported"
          @click="resetMusic"
        >
          <RotateCcw :size="17" aria-hidden="true" />
          {{ locale.t("interface.workspace.music.reset") }}
        </button>
      </div>
    </div>

    <section
      v-if="selectedPreviewTrack"
      class="interface-audio-preview"
      aria-labelledby="battle-music-preview-title"
    >
      <header>
        <div>
          <span id="battle-music-preview-title">{{ locale.t("interface.workspace.music.preview.title") }}</span>
          <strong>{{ locale.t(`interface.workspace.music.slot.${selectedPreviewTrack.slot}`) }}</strong>
        </div>
      </header>
      <ManagedAudioPreviewSource
        ref="preview"
        :key="workspace.projectSessionGeneration"
        :request="previewRequest"
        :play-request="playRequest"
        :revision="workspace.summary?.revision"
        :label="locale.t('interface.workspace.music.preview.label', {
          slot: locale.t(`interface.workspace.music.slot.${selectedPreviewTrack.slot}`)
        })"
        :loading-label="locale.t('interface.workspace.music.preview.loading')"
        :unavailable-label="locale.t('interface.workspace.music.preview.unavailable')"
        :error-label="locale.t('interface.workspace.music.preview.failed')"
      />
    </section>

    <ul class="interface-slot-list interface-music-list">
      <li v-for="slot in musicSlots" :key="slot" :class="{ 'is-disabled': !trackFor(slot) }">
        <span class="interface-track-index" aria-hidden="true">{{ slot.slice(-1) }}</span>
        <div class="interface-slot-copy">
          <strong>{{ locale.t(`interface.workspace.music.slot.${slot}`) }}</strong>
        </div>
        <div v-if="trackFor(slot)" class="interface-slot-state is-present">
          <Volume2 :size="15" aria-hidden="true" />
          <span>{{ locale.t("interface.workspace.music.enabled") }}</span>
        </div>
        <div v-else class="interface-slot-state is-missing">
          <VolumeX :size="15" aria-hidden="true" />
          <span>{{ locale.t("interface.workspace.music.disabled") }}</span>
        </div>
        <div class="interface-music-actions">
          <button
            class="interface-slot-action"
            :class="{ 'is-active': isPreviewActive(slot) }"
            type="button"
            :disabled="!trackFor(slot)"
            :aria-pressed="isPreviewActive(slot)"
            :aria-label="`${previewActionLabel(slot)} · ${locale.t(`interface.workspace.music.slot.${slot}`)}`"
            :title="previewActionLabel(slot)"
            @click="selectPreview(slot)"
          >
            <Square v-if="isPreviewActive(slot)" :size="17" aria-hidden="true" />
            <Volume2 v-else :size="17" aria-hidden="true" />
          </button>
          <button
            class="interface-slot-action"
            type="button"
            :disabled="anyBusy || !workspace.battleMusicEditSupported"
            :aria-label="`${locale.t(trackFor(slot) ? 'interface.workspace.music.replace' : 'interface.workspace.music.choose')} · ${locale.t(`interface.workspace.music.slot.${slot}`)}`"
            :title="locale.t(trackFor(slot) ? 'interface.workspace.music.replace' : 'interface.workspace.music.choose')"
            @click="chooseMusic(slot)"
          >
            <RefreshCw v-if="trackFor(slot)" :size="17" aria-hidden="true" />
            <Music2 v-else :size="17" aria-hidden="true" />
          </button>
          <button
            v-if="trackFor(slot)"
            class="interface-slot-action"
            type="button"
            :disabled="anyBusy || !workspace.battleMusicEditSupported"
            :aria-label="`${locale.t('interface.workspace.music.close')} · ${locale.t(`interface.workspace.music.slot.${slot}`)}`"
            :title="locale.t('interface.workspace.music.close')"
            @click="closeMusic(slot)"
          >
            <VolumeX :size="17" aria-hidden="true" />
          </button>
        </div>
      </li>
    </ul>
  </section>
  <SoundEffectsPanel @error="emit('error', $event)" />
</template>
