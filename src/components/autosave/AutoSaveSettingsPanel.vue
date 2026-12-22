<script setup lang="ts">
import { Save } from "@lucide/vue";
import { computed } from "vue";
import { isTauriRuntime } from "../../services/tauri-client";
import { AUTO_SAVE_DELAY_OPTIONS, useAutoSaveStore } from "../../stores/autosave";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";

const autosave = useAutoSaveStore();
const locale = useLocaleStore();
const workspace = useWorkspaceStore();
autosave.initialize();

const manualSaveDisabled = computed(() => Boolean(
  !workspace.ready
  || !isTauriRuntime()
  || workspace.checkpointSaving
  || workspace.busyAction
  || workspace.backgroundOperationActive
));
const currentStatus = computed(() => locale.t(`autosave.status.${autosave.status}`));

async function saveNow(): Promise<void> {
  await workspace.save();
}

function formatTime(value: number | null): string {
  if (value === null) return locale.t("autosave.time.none");
  return new Intl.DateTimeFormat(locale.locale, {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit"
  }).format(new Date(value));
}
</script>

<template>
  <div class="settings-panel-content autosave-settings">
    <section class="settings-section" aria-labelledby="save-mode-title">
      <h2 id="save-mode-title">{{ locale.t('autosave.mode.label') }}</h2>
      <label class="settings-field">
        <span>{{ locale.t('autosave.mode.label') }}</span>
        <select :value="autosave.enabled ? 'auto' : 'manual'"
          @change="autosave.setEnabled(($event.target as HTMLSelectElement).value === 'auto')">
          <option value="manual">{{ locale.t('autosave.mode.manual') }}</option>
          <option value="auto">{{ locale.t('autosave.mode.auto') }}</option>
        </select>
      </label>
      <p>{{ locale.t(autosave.enabled ? 'autosave.mode.auto-description' : 'autosave.mode.manual-description') }}</p>
      <label v-if="autosave.enabled" class="settings-field">
        <span>{{ locale.t('autosave.delay.label') }}</span>
        <select :value="autosave.delaySeconds"
          @change="autosave.setDelaySeconds(Number(($event.target as HTMLSelectElement).value))">
          <option v-for="seconds in AUTO_SAVE_DELAY_OPTIONS" :key="seconds" :value="seconds">
            {{ locale.t('autosave.delay.seconds', { count: seconds }) }}
          </option>
        </select>
      </label>
    </section>
    <section class="settings-section" aria-labelledby="autosave-status-title">
      <div class="settings-section-heading">
        <Save :size="20" aria-hidden="true" />
        <div>
          <h2 id="autosave-status-title">{{ locale.t("autosave.checkpoint.title") }}</h2>
          <p>{{ locale.t("autosave.checkpoint.description") }}</p>
        </div>
      </div>
      <div class="autosave-status-panel" :class="`is-${autosave.status}`" role="status" aria-live="polite">
        <div>
          <strong>{{ currentStatus }}</strong>
          <span>{{ locale.t("autosave.last-saved", { time: formatTime(autosave.lastSavedAtUnixMs) }) }}</span>
          <span v-if="autosave.scheduledForUnixMs">
            {{ locale.t("autosave.next-attempt", { time: formatTime(autosave.scheduledForUnixMs) }) }}
          </span>
          <span v-if="autosave.lastError" class="autosave-status-error">{{ autosave.lastError }}</span>
        </div>
        <button
          class="button button--primary"
          type="button"
          :disabled="manualSaveDisabled"
          :aria-busy="workspace.checkpointSaving"
          @click="saveNow"
        >
          <Save :size="17" aria-hidden="true" />{{ locale.t(workspace.checkpointSaving ? 'autosave.manual.saving' : 'autosave.manual.save') }}
        </button>
      </div>
    </section>
  </div>
</template>
