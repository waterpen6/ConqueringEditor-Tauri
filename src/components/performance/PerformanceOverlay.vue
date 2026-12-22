<script setup lang="ts">
import { Activity, X } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useLocaleStore } from "../../stores/locale";
import { usePerformanceTelemetryStore } from "../../stores/performance-telemetry";
import PerformanceDiagnosticsPanel from "./PerformanceDiagnosticsPanel.vue";

const telemetry = usePerformanceTelemetryStore();
const locale = useLocaleStore();
const dialog = ref<HTMLElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialog, () => closeButton.value);
</script>

<template>
  <div
    class="modal-backdrop performance-backdrop"
    role="presentation"
    @mousedown.self="telemetry.closeOverlay"
  >
    <section
      ref="dialog"
      class="performance-overlay glass-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="performance-overlay-title"
      tabindex="-1"
      @keydown="trapFocus"
      @keydown.esc.stop="telemetry.closeOverlay"
    >
      <header class="performance-overlay-header">
        <span class="performance-overlay-mark" aria-hidden="true">
          <Activity :size="21" />
        </span>
        <div>
          <h2 id="performance-overlay-title">{{ locale.t("performance.overlay.title") }}</h2>
        </div>
        <button
          ref="closeButton"
          class="icon-button"
          type="button"
          :aria-label="locale.t('performance.overlay.close')"
          :title="locale.t('performance.overlay.close')"
          @click="telemetry.closeOverlay"
        >
          <X :size="20" aria-hidden="true" />
        </button>
      </header>
      <div class="performance-overlay-body solid-surface">
        <PerformanceDiagnosticsPanel id-prefix="performance-overlay" />
      </div>
    </section>
  </div>
</template>
