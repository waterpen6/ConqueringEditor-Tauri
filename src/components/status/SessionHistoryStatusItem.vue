<script setup lang="ts">
import { History, ShieldAlert } from "@lucide/vue";
import { computed, ref } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import WorkspaceHistoryDialog from "./WorkspaceHistoryDialog.vue";

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const dialogOpen = ref(false);

const issueMessage = computed(() => {
  const issue = workspace.semanticHistoryIssue;
  return issue ? locale.localizeMessage(issue) : "";
});
const accessibleLabel = computed(() => {
  const label = locale.t("core-shell.status.history.action", {}, "历史操作");
  return issueMessage.value ? `${label}。${issueMessage.value}` : label;
});
</script>

<template>
  <button
    v-if="workspace.summary"
    class="status-item status-item--session-history"
    :class="{ 'has-warning': workspace.semanticHistoryIssue }"
    type="button"
    data-tooltip-disabled="true"
    :aria-label="accessibleLabel"
    @click="dialogOpen = true"
  >
    <History :size="16" aria-hidden="true" />
    <span class="status-session-history-copy">
      {{ locale.t("core-shell.status.history.action", {}, "历史操作") }}
    </span>
    <ShieldAlert
      v-if="workspace.semanticHistoryIssue"
      class="status-session-history-warning"
      :size="15"
      aria-hidden="true"
    />
  </button>

  <WorkspaceHistoryDialog
    v-if="dialogOpen"
    :persistence-warning="issueMessage"
    @close="dialogOpen = false"
  />
</template>
