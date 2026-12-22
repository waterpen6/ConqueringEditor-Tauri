<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from "vue";
import { isTauriRuntime } from "../../services/tauri-client";
import { useAutoSaveStore } from "../../stores/autosave";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";

const BUSY_RETRY_DELAY_MS = 5_000;
const ERROR_RETRY_DELAY_MS = 30_000;

interface AutoSaveSnapshot {
  enabled: boolean;
  delaySeconds: number;
  ready: boolean;
  rootPath: string | null;
  revision: number | null;
  dirty: boolean;
  lastCheckpointAtUnixMs: number | null;
}

const workspace = useWorkspaceStore();
const autosave = useAutoSaveStore();
const locale = useLocaleStore();
autosave.initialize();

let timer: ReturnType<typeof setTimeout> | null = null;
let scheduleGeneration = 0;
let disposed = false;

const announcement = computed(() => {
  if (autosave.status === "saving") return locale.t("autosave.status.saving");
  if (autosave.status === "saved") return locale.t("autosave.status.saved");
  if (autosave.status === "error") return locale.t("autosave.status.error");
  return "";
});

const stopWatching = watch(
  snapshot,
  (next, previous) => {
    const generation = ++scheduleGeneration;
    clearTimer();
    if (
      next.rootPath !== previous?.rootPath
      || (previous?.lastCheckpointAtUnixMs !== null && next.lastCheckpointAtUnixMs === null)
    ) {
      autosave.resetForProject();
    }

    if (!next.enabled) {
      autosave.markDisabled();
      return;
    }
    if (!isTauriRuntime()) {
      autosave.markUnavailable();
      return;
    }
    if (!next.ready || !next.rootPath || next.revision === null) {
      autosave.markIdle();
      return;
    }
    if (!next.dirty) {
      const checkpointAt = next.lastCheckpointAtUnixMs;
      const checkpointChanged = checkpointAt !== null
        && checkpointAt !== previous?.lastCheckpointAtUnixMs;
      if (checkpointAt !== null && checkpointChanged) {
        autosave.markSaved(checkpointAt);
      } else if (autosave.status !== "saved") {
        autosave.markIdle();
      }
      return;
    }

    schedule(next, generation, next.delaySeconds * 1_000);
  },
  { immediate: true }
);

function snapshot(): AutoSaveSnapshot {
  const summary = workspace.summary;
  const receipt = workspace.lastCheckpointReceipt;
  return {
    enabled: autosave.enabled,
    delaySeconds: autosave.delaySeconds,
    ready: workspace.ready,
    rootPath: summary?.rootPath ?? null,
    revision: summary?.revision ?? null,
    dirty: Boolean(summary?.dirty),
    lastCheckpointAtUnixMs: receipt !== null
      && summary !== null
      && receipt.rootPath === summary.rootPath
      && receipt.revision === summary.revision
      ? receipt.savedAtUnixMs
      : null
  };
}

function schedule(
  expected: AutoSaveSnapshot,
  generation: number,
  delayMilliseconds: number
): void {
  const dueAt = Date.now() + delayMilliseconds;
  autosave.markScheduled(dueAt);
  timer = setTimeout(() => {
    timer = null;
    void saveWhenIdle(expected, generation);
  }, delayMilliseconds);
}

async function saveWhenIdle(
  expected: AutoSaveSnapshot,
  generation: number
): Promise<void> {
  if (disposed || generation !== scheduleGeneration || !matchesCurrent(expected)) return;

  if (workspace.busyAction || workspace.backgroundOperationActive) {
    const retryAt = Date.now() + BUSY_RETRY_DELAY_MS;
    autosave.markWaiting(retryAt);
    timer = setTimeout(() => {
      timer = null;
      void saveWhenIdle(expected, generation);
    }, BUSY_RETRY_DELAY_MS);
    return;
  }

  autosave.markSaving();
  const saved = await workspace.saveCheckpoint();
  if (disposed || generation !== scheduleGeneration) return;

  const current = snapshot();
  if (
    current.rootPath !== expected.rootPath
    || current.revision !== expected.revision
    || !current.ready
    || !current.enabled
  ) return;
  if (!current.dirty) {
    if (saved && workspace.lastCheckpointReceipt) {
      autosave.markSaved(workspace.lastCheckpointReceipt.savedAtUnixMs);
    } else {
      autosave.markIdle();
    }
    return;
  }

  const retryAt = Date.now() + ERROR_RETRY_DELAY_MS;
  autosave.markError(
    workspace.checkpointError || locale.t("autosave.error.unknown"),
    retryAt
  );
  timer = setTimeout(() => {
    timer = null;
    void saveWhenIdle(expected, generation);
  }, ERROR_RETRY_DELAY_MS);
}

function matchesCurrent(expected: AutoSaveSnapshot): boolean {
  const current = snapshot();
  return current.enabled
    && current.ready
    && current.dirty
    && current.rootPath === expected.rootPath
    && current.revision === expected.revision;
}

function clearTimer(): void {
  if (timer !== null) clearTimeout(timer);
  timer = null;
}

onBeforeUnmount(() => {
  disposed = true;
  scheduleGeneration += 1;
  clearTimer();
  stopWatching();
});
</script>

<template>
  <span v-if="announcement" class="visually-hidden" role="status" aria-live="polite">
    {{ announcement }}
  </span>
</template>
