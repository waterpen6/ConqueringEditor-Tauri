<script setup lang="ts">
import { HardDrive, RefreshCw, Trash2 } from "@lucide/vue";
import { computed, onMounted } from "vue";
import { useEditorStorageStore } from "../../stores/editor-storage";
import { useLocaleStore } from "../../stores/locale";
import { isTauriRuntime } from "../../services/tauri-client";

const storage = useEditorStorageStore();
const locale = useLocaleStore();
const size = computed(() => {
  if (!storage.usage) return locale.t(storage.scanning ? "performance.storage.scanning" : "performance.value.none");
  let value = storage.usage.physicalBytes;
  const units = ["B", "KB", "MB", "GB", "TB"];
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit += 1; }
  const text = `${new Intl.NumberFormat(locale.locale, { maximumFractionDigits: unit === 0 ? 0 : 1 }).format(value)} ${units[unit]}`;
  return storage.usage.skippedEntries > 0 ? locale.t("performance.storage.at-least", { size: text }) : text;
});
const result = computed(() => {
  if (!storage.receipt || storage.cleaning) return "";
  if (storage.receipt.warnings.length) return locale.t("performance.storage.partial-cleanup");
  if (storage.receipt.moreWork) return locale.t("performance.storage.pending");
  return locale.t(storage.receipt.removedLogicalBytes > 0
    ? "performance.storage.cleaned" : "performance.storage.nothing");
});
onMounted(() => { void storage.refresh(); });
</script>

<template>
  <article class="performance-resource-card performance-resource-card--editor-disk" :aria-busy="storage.cleaning || storage.scanning">
    <header><HardDrive :size="17" aria-hidden="true" />{{ locale.t("performance.storage.title") }}</header>
    <strong :title="storage.usage?.directory">{{ size }}</strong>
    <span :title="storage.usage?.directory">{{ locale.t("performance.storage.scope") }}</span>
    <button class="button button--quiet" type="button" :disabled="storage.scanning || storage.cleaning || !isTauriRuntime()" @click="storage.refresh(true)">
      <RefreshCw :size="16" aria-hidden="true" />{{ locale.t(storage.scanning ? "performance.storage.scanning" : "performance.storage.refresh") }}
    </button>
    <button class="button button--quiet" type="button" :disabled="storage.cleaning || !isTauriRuntime()" :title="locale.t('performance.storage.protected')" @click="storage.cleanup()">
      <Trash2 :size="16" aria-hidden="true" />{{ locale.t(storage.cleaning ? "performance.storage.cleaning" : "performance.storage.cleanup") }}
    </button>
    <p v-if="storage.scanError || storage.cleanupError" class="performance-runtime-error" role="alert">{{ storage.cleanupError || storage.scanError }}</p>
    <p v-if="storage.usage?.skippedEntries" class="editor-storage-note">{{ locale.t("performance.storage.incomplete") }}</p>
    <p v-if="result" class="editor-storage-note" role="status" aria-live="polite">{{ result }}</p>
    <details v-if="storage.receipt?.warnings.length" class="editor-storage-note">
      <summary>{{ locale.t("performance.storage.details") }}</summary>
      <ul><li v-for="(warning, index) in storage.receipt.warnings" :key="index">{{ warning }}</li></ul>
    </details>
  </article>
</template>

<style scoped>
.editor-storage-note { margin: 0; color: var(--text-secondary); font-size: 0.75rem; line-height: 1.5; overflow-wrap: anywhere; }
.editor-storage-note ul { padding-left: 18px; }
.performance-runtime-error { margin: 0; overflow-wrap: anywhere; }
</style>
