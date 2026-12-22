<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  AlertTriangle,
  CheckCircle2,
  Clock3,
  History,
  RefreshCw,
  RotateCcw
} from "@lucide/vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { ProjectSessionDescriptor } from "../../types/contracts";
import ConfirmDialog from "../ui/ConfirmDialog.vue";

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const pendingSessionId = ref<string | null>(null);

const sessions = computed(() => workspace.projectSessions.sessions);
const pendingSession = computed(() => sessions.value.find((session) => session.sessionId === pendingSessionId.value) ?? null);
const restorableCount = computed(
  () => sessions.value.filter((session) => session.canRestore).length
);

function refresh(): void {
  pendingSessionId.value = null;
  void workspace.refreshProjectSessions();
}

function requestRestore(session: ProjectSessionDescriptor): void {
  if (!session.canRestore) return;
  pendingSessionId.value = session.sessionId;
}

function cancelRestore(): void {
  pendingSessionId.value = null;
}

async function confirmRestore(session: ProjectSessionDescriptor): Promise<void> {
  if (pendingSessionId.value !== session.sessionId) return;
  const restored = await workspace.restoreProjectSession(session.sessionId, true);
  if (restored) pendingSessionId.value = null;
}

function isBusy(session: ProjectSessionDescriptor): boolean {
  return workspace.sessionRestoreBusyId === session.sessionId;
}

function timestamp(value: number): string {
  if (!Number.isSafeInteger(value) || value <= 0) return locale.t("core-shell.sessions.unknown-time");
  return new Intl.DateTimeFormat(locale.locale, {
    dateStyle: "medium",
    timeStyle: "short"
  }).format(new Date(value));
}

function machineTimestamp(value: number): string | undefined {
  if (!Number.isSafeInteger(value) || value <= 0) return undefined;
  return new Date(value).toISOString();
}

onMounted(refresh);
</script>

<template>
  <div class="session-settings">
    <section class="settings-section session-summary" aria-labelledby="session-summary-title">
      <div class="settings-section-heading">
        <History :size="20" aria-hidden="true" />
        <div>
          <h2 id="session-summary-title">{{ locale.t("core-shell.sessions.title") }}</h2>
          <p>{{ locale.t("core-shell.sessions.description") }}</p>
        </div>
      </div>

      <div class="session-summary-actions">
        <dl class="session-metrics" :aria-label="locale.t('core-shell.sessions.summary')">
          <div>
            <dt>{{ locale.t("core-shell.sessions.total") }}</dt>
            <dd>{{ sessions.length }}</dd>
          </div>
          <div>
            <dt>{{ locale.t("core-shell.sessions.restorable") }}</dt>
            <dd>{{ restorableCount }}</dd>
          </div>
        </dl>
        <button
          class="settings-icon-button"
          type="button"
          :disabled="workspace.sessionRefreshing || Boolean(workspace.sessionRestoreBusyId)"
          :aria-busy="workspace.sessionRefreshing"
          :title="locale.t('core-shell.sessions.refresh')"
          :aria-label="locale.t('core-shell.sessions.refresh')"
          @click="refresh"
        >
          <RefreshCw
            :size="18"
            :class="{ 'is-spinning': workspace.sessionRefreshing }"
            aria-hidden="true"
          />
        </button>
      </div>
    </section>

    <p v-if="workspace.sessionError" class="session-error" role="alert">
      {{ workspace.sessionError }}
    </p>

    <section class="session-section" aria-labelledby="session-list-title">
      <header>
        <Clock3 :size="20" aria-hidden="true" />
        <div>
          <h2 id="session-list-title">{{ locale.t("core-shell.sessions.list") }}</h2>
          <p>{{ locale.t("core-shell.sessions.list-description") }}</p>
        </div>
      </header>

      <ol v-if="sessions.length" class="session-list" aria-live="polite" :aria-busy="workspace.sessionRefreshing">
        <li v-for="session in sessions" :key="session.sessionId">
          <div
            class="session-state"
            :data-state="session.current ? 'current' : session.canRestore ? 'restorable' : 'blocked'"
          >
            <CheckCircle2 v-if="session.current" :size="18" aria-hidden="true" />
            <History v-else-if="session.canRestore" :size="18" aria-hidden="true" />
            <AlertTriangle v-else :size="18" aria-hidden="true" />
            <span>
              {{
                locale.t(
                  session.current
                    ? "core-shell.sessions.state.current"
                    : session.canRestore
                      ? "core-shell.sessions.state.restorable"
                      : "core-shell.sessions.state.blocked"
                )
              }}
            </span>
          </div>

          <div class="session-content">
            <div class="session-identity">
              <strong>{{ session.sessionId }}</strong>
              <time :datetime="machineTimestamp(session.updatedAtUnixMs)">
                {{ timestamp(session.updatedAtUnixMs) }}
              </time>
            </div>
            <dl class="session-facts">
              <div>
                <dt>{{ locale.t("core-shell.sessions.revision") }}</dt>
                <dd>{{ session.revision }}</dd>
              </div>
              <div>
                <dt>{{ locale.t("core-shell.sessions.resources") }}</dt>
                <dd>{{ session.resourceCount }}</dd>
              </div>
              <div>
                <dt>{{ locale.t("core-shell.sessions.events") }}</dt>
                <dd>{{ session.historyEventCount }}</dd>
              </div>
            </dl>
            <ul v-if="session.issues.length" class="session-issues">
              <li v-for="issue in session.issues" :key="`${issue.code}:${issue.field ?? issue.message}`">
                <strong>{{ issue.code }}</strong>
                <span>{{ locale.localizeMessage(issue) }}</span>
              </li>
            </ul>
          </div>

          <div class="session-actions">
            <button
              v-if="session.canRestore"
              class="button button--quiet"
              type="button"
              :disabled="workspace.sessionRefreshing || Boolean(workspace.sessionRestoreBusyId) || pendingSessionId === session.sessionId"
              @click="requestRestore(session)"
            >
              <RotateCcw :size="17" aria-hidden="true" />
              <span>{{ locale.t("core-shell.sessions.restore") }}</span>
            </button>
            <span v-else class="session-action-blocked">
              {{
                locale.t(
                  session.current
                    ? "core-shell.sessions.current-hint"
                    : "core-shell.sessions.blocked-hint"
                )
              }}
            </span>
          </div>
        </li>
      </ol>

      <p v-else-if="workspace.sessionRefreshing" class="session-empty-state" role="status">
        <RefreshCw :size="18" aria-hidden="true" />
        {{ locale.t("core-shell.sessions.scanning") }}
      </p>
      <p v-else class="session-empty-state" role="status">
        <CheckCircle2 :size="18" aria-hidden="true" />
        {{ locale.t("core-shell.sessions.empty") }}
      </p>
    </section>
  </div>
  <ConfirmDialog
    v-if="pendingSession"
    :title="locale.t('core-shell.sessions.confirmation-title', {}, '恢复项目会话')"
    :description="locale.t('core-shell.sessions.confirmation', {}, '恢复这个版本会替换当前编辑内容，尚未保存的修改不会保留。')"
    :confirm-label="isBusy(pendingSession) ? locale.t('core-shell.sessions.restoring', {}, '恢复中') : locale.t('core-shell.sessions.confirm', {}, '恢复')"
    :cancel-label="locale.t('core-shell.sessions.cancel', {}, '取消')"
    :busy="isBusy(pendingSession)"
    :danger="false"
    @close="cancelRestore"
    @confirm="confirmRestore(pendingSession)"
  />
</template>
