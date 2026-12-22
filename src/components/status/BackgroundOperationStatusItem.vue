<script setup lang="ts">
import { CircleStop, LoaderCircle } from "@lucide/vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
</script>

<template>
  <div v-if="workspace.backgroundOperationActive" class="status-operation" role="status" aria-live="polite">
    <LoaderCircle class="operation-spinner" :size="15" aria-hidden="true" />
    <span>{{ workspace.backgroundOperation ? locale.localizeMessage(workspace.backgroundOperation) : "" }}</span>
    <button
      v-if="workspace.backgroundOperation?.cancelable"
      class="status-operation-cancel"
      type="button"
      :title="locale.t('status.cancel-operation')"
      :disabled="workspace.backgroundCancelPending"
      :aria-label="workspace.backgroundCancelPending ? locale.t('status.cancelling-operation') : locale.t('status.cancel-operation')"
      @click="workspace.cancelBackgroundOperation"
    >
      <CircleStop :size="16" aria-hidden="true" />
    </button>
  </div>
</template>
