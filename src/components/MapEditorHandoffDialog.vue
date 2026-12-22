<script setup lang="ts">
import { FileArchive, FolderOpen, ShieldCheck, X } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../composables/use-exclusive-body-dialog";
import { useLocaleStore } from "../stores/locale";
import { useMapEditorHandoffStore } from "../stores/map-editor-handoff";
import { useWorkspaceStore } from "../stores/workspace";

const locale = useLocaleStore();
const handoffs = useMapEditorHandoffStore();
const workspace = useWorkspaceStore();
const backdropRef = ref<HTMLElement | null>(null);
const dialogRef = ref<HTMLElement | null>(null);
const primaryButtonRef = ref<HTMLButtonElement | null>(null);
const current = computed(() => handoffs.currentHandoff);
const processing = computed(() => handoffs.processingRequestId === current.value?.requestId);
const accepting = computed(() => processing.value && handoffs.processingAction === "accept");
const rejecting = computed(() => processing.value && handoffs.processingAction === "reject");
const blockedByTask = computed(() => Boolean(workspace.busyAction) || workspace.backgroundOperationActive);
const canAccept = computed(() => workspace.ready && !blockedByTask.value && !processing.value);
const queueCount = computed(() => handoffs.pending.length);
const { trapFocus } = useDialogFocus(dialogRef, () => primaryButtonRef.value);

useExclusiveBodyDialog(backdropRef);

function fileName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

function formatBytes(bytes: number): string {
  const units = ["B", "KiB", "MiB", "GiB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value >= 10 || unit === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[unit]}`;
}

function primaryAction(): void {
  const entry = current.value;
  if (!entry) return;
  if (!workspace.ready || blockedByTask.value) {
    handoffs.defer(entry.requestId);
    return;
  }
  void handoffs.accept(entry.requestId);
}

function reject(): void {
  const entry = current.value;
  if (entry) void handoffs.reject(entry.requestId);
}
</script>

<template>
  <Teleport to="body">
    <div v-if="current" ref="backdropRef" class="module-leave-backdrop map-handoff-backdrop">
      <section
        ref="dialogRef"
        class="module-leave-dialog map-handoff-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="map-handoff-title"
        aria-describedby="map-handoff-description"
        :aria-busy="processing"
        tabindex="-1"
        @keydown="trapFocus"
      >
        <ShieldCheck :size="24" aria-hidden="true" />
        <div class="module-leave-copy">
          <span class="map-handoff-eyebrow">{{ locale.t("handoff.eyebrow") }}</span>
          <h2 id="map-handoff-title">{{ locale.t("handoff.title") }}</h2>
          <p id="map-handoff-description">{{ locale.t("handoff.description") }}</p>
        </div>

        <dl class="map-handoff-details">
          <div>
            <dt>{{ locale.t("handoff.file") }}</dt>
            <dd><FileArchive :size="16" aria-hidden="true" />{{ fileName(current.artifactPath) }}</dd>
          </div>
          <div>
            <dt>{{ locale.t("handoff.format") }}</dt>
            <dd>{{ current.format }}</dd>
          </div>
          <div>
            <dt>{{ locale.t("handoff.size") }}</dt>
            <dd>{{ formatBytes(current.artifactBytes) }}</dd>
          </div>
          <div class="map-handoff-details__wide">
            <dt>SHA-256</dt>
            <dd class="map-handoff-hash">{{ current.sha256 }}</dd>
          </div>
          <div class="map-handoff-details__wide">
            <dt>{{ locale.t("handoff.path") }}</dt>
            <dd class="map-handoff-path">{{ current.artifactPath }}</dd>
          </div>
        </dl>

        <p v-if="!workspace.ready" class="map-handoff-status" role="status">
          {{ locale.t("handoff.project-required") }}
        </p>
        <p v-else-if="blockedByTask" class="map-handoff-status" role="status">
          {{ locale.t("handoff.operation-busy") }}
        </p>
        <p v-if="queueCount > 1" class="map-handoff-queue" role="status">
          {{ locale.t("handoff.queue", { count: queueCount }) }}
        </p>
        <p v-if="handoffs.ingressError" class="module-leave-error" role="alert">
          {{ handoffs.ingressError }}
        </p>

        <div class="module-leave-actions map-handoff-actions">
          <button
            class="button button--quiet"
            type="button"
            :disabled="processing"
            @click="reject"
          >
            <X :size="17" aria-hidden="true" />
            <span>{{ locale.t(rejecting ? "handoff.rejecting" : "handoff.reject") }}</span>
          </button>
          <button
            ref="primaryButtonRef"
            class="button button--primary"
            type="button"
            :disabled="processing"
            @click="primaryAction"
          >
            <FolderOpen v-if="!canAccept" :size="17" aria-hidden="true" />
            <ShieldCheck v-else :size="17" aria-hidden="true" />
            <span>{{ locale.t(accepting
              ? "handoff.importing"
              : !workspace.ready
                ? "handoff.open-project"
                : blockedByTask
                  ? "handoff.wait-operation"
                  : "handoff.import") }}</span>
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>
