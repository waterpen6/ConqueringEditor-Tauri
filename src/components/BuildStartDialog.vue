<script setup lang="ts">
import { Blocks, MonitorSmartphone, Play, RefreshCw, X } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";
import ToggleSwitch from "./ui/ToggleSwitch.vue";
import { useMumuSettingsStore } from "../stores/mumu-settings";

const props = defineProps<{ disabled: boolean }>();
const emit = defineEmits<{
  close: [];
  start: [];
}>();

const workspace = useWorkspaceStore();
const mumuSettings = useMumuSettingsStore();
const locale = useLocaleStore();
const dialog = ref<HTMLElement | null>(null);
const cancelButton = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialog, () => cancelButton.value);
const startLabel = computed(() => locale.t(
  workspace.mumuAcceptanceEnabled
    ? "deployment.build.start-action-mumu"
    : "deployment.build.start-action"
));
const startDisabled = computed(() =>
  props.disabled
  || (
    workspace.mumuAcceptanceEnabled
    && (workspace.mumuDiscoveryPending || !workspace.selectedMumuTargetId)
  )
);

async function setMumuAcceptanceEnabled(enabled: boolean): Promise<void> {
  workspace.setMumuAcceptanceEnabled(enabled);
  if (enabled) await workspace.refreshMumuDevices();
}

function requestClose(): void {
  emit("close");
}
</script>

<template>
  <Teleport to="body">
    <div class="build-start-dialog-backdrop" @click.self="requestClose">
      <section
        ref="dialog"
        class="build-start-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="build-start-dialog-title"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="requestClose"
      >
        <header class="build-start-dialog__header">
          <span class="build-start-dialog__mark" aria-hidden="true">
            <Blocks :size="21" />
          </span>
          <div>
            <h2 id="build-start-dialog-title">{{ locale.t("deployment.build.title") }}</h2>
          </div>
          <button
            class="icon-button"
            type="button"
            data-tooltip-disabled="true"
            aria-label="关闭构建确认"
            @click="requestClose"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <div class="build-start-dialog__body">
          <section class="build-start-dialog__section" aria-labelledby="mumu-acceptance-title">
            <div class="build-start-dialog__section-heading build-start-dialog__section-heading--mumu">
              <div>
                <h3 id="mumu-acceptance-title">{{ locale.t("deployment.build.mumu.section") }}</h3>
                <p>{{ locale.t(workspace.mumuAcceptanceEnabled
                  ? "deployment.build.mumu.note-acceptance"
                  : "deployment.build.mumu.note-build") }}</p>
              </div>
              <ToggleSwitch
                :model-value="workspace.mumuAcceptanceEnabled"
                :disabled="disabled"
                :label="locale.t('deployment.build.mumu.toggle')"
                @update="setMumuAcceptanceEnabled"
              />
            </div>

            <template v-if="workspace.mumuAcceptanceEnabled">
              <p class="build-start-dialog__device-empty">
                MuMu 目录：{{ mumuSettings.installDirectory || '自动查找，可在设置中指定' }}
              </p>
              <div class="build-start-dialog__device-heading">
                <span>{{ locale.t("deployment.build.mumu.target") }}</span>
                <button
                  class="icon-button"
                  type="button"
                  :disabled="disabled || workspace.mumuDiscoveryPending"
                  :aria-label="locale.t(workspace.mumuDiscoveryPending
                    ? 'deployment.build.mumu.refreshing'
                    : 'deployment.build.mumu.refresh')"
                  :title="locale.t(workspace.mumuDiscoveryPending
                    ? 'deployment.build.mumu.refreshing'
                    : 'deployment.build.mumu.refresh')"
                  @click="workspace.refreshMumuDevices"
                >
                  <RefreshCw
                    :size="17"
                    :class="{ 'build-start-dialog__spinner': workspace.mumuDiscoveryPending }"
                    aria-hidden="true"
                  />
                </button>
              </div>

              <p v-if="workspace.mumuDeviceError" class="build-start-dialog__error" role="alert">
                {{ workspace.mumuDeviceError }}
              </p>
              <p
                v-if="workspace.mumuDiscoveryPending && !workspace.mumuDevices.length"
                class="build-start-dialog__device-empty"
                role="status"
              >
                {{ locale.t("deployment.build.mumu.refreshing") }}
              </p>
              <div v-else-if="workspace.mumuDevices.length" class="build-start-dialog__devices">
                <button
                  v-for="device in workspace.mumuDevices"
                  :key="device.targetId"
                  type="button"
                  class="build-start-dialog__device"
                  :class="{
                    'is-selected': workspace.selectedMumuTargetId === device.targetId,
                    'is-unavailable': device.state === 'unavailable'
                  }"
                  :disabled="disabled || device.state === 'unavailable'"
                  :aria-pressed="workspace.selectedMumuTargetId === device.targetId"
                  @click="workspace.selectMumuTarget(device.targetId)"
                >
                  <MonitorSmartphone :size="19" aria-hidden="true" />
                  <span>
                    <strong>{{ device.name }}</strong>
                    <small>{{ locale.t("deployment.build.mumu.device", {
                      index: device.instanceIndex,
                      version: device.androidVersion
                    }) }}</small>
                  </span>
                  <em>{{ locale.t(`deployment.build.mumu.state.${device.state}`) }}</em>
                </button>
              </div>
              <p v-else-if="!workspace.mumuDeviceError" class="build-start-dialog__device-empty" role="status">
                {{ locale.t("deployment.build.mumu.empty") }}
              </p>
              <p
                v-if="!workspace.mumuDiscoveryPending && !workspace.mumuDeviceError
                  && workspace.mumuDevices.some(device => device.state !== 'unavailable')
                  && !workspace.selectedMumuTargetId"
                class="build-start-dialog__selection-required"
              >
                {{ locale.t("deployment.build.mumu.select-required") }}
              </p>
            </template>
          </section>
        </div>

        <footer class="build-start-dialog__actions">
          <button
            ref="cancelButton"
            class="button button--quiet"
            type="button"
            @click="requestClose"
          >
            取消
          </button>
          <button
            class="button button--primary"
            type="button"
            :disabled="startDisabled"
            @click="emit('start')"
          >
            <Play :size="17" aria-hidden="true" />{{ startLabel }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.build-start-dialog-backdrop {
  position: fixed;
  z-index: 270;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 20px;
  background: var(--overlay-backdrop);
}

.build-start-dialog {
  width: min(620px, 100%);
  max-height: calc(100dvh - 40px);
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  overflow: hidden;
  border-radius: 8px;
  box-shadow: var(--shadow-modal);
}

.build-start-dialog__header {
  min-width: 0;
  display: grid;
  grid-template-columns: 40px minmax(0, 1fr) 44px;
  align-items: center;
  gap: 12px;
  padding: 18px;
  border-bottom: 1px solid var(--border-subtle);
}

.build-start-dialog__mark {
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-inset);
  color: var(--accent-strong);
}

.build-start-dialog__header > div {
  min-width: 0;
}

.build-start-dialog__header h2 {
  margin: 0;
  font-size: 1.0625rem;
  letter-spacing: 0;
}

.build-start-dialog__header .icon-button {
  width: 44px;
  height: 44px;
}

.build-start-dialog__body {
  min-height: 0;
  overflow-y: auto;
  padding: 0 18px;
}

.build-start-dialog__section {
  padding: 16px 0;
  border-bottom: 1px solid var(--border-subtle);
}

.build-start-dialog__section:last-child {
  border-bottom: 0;
}

.build-start-dialog__section-heading {
  min-width: 0;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 14px;
}

.build-start-dialog__section-heading > div {
  min-width: 0;
}

.build-start-dialog__section-heading h3 {
  margin: 0;
  font-size: 0.8125rem;
  letter-spacing: 0;
}

.build-start-dialog__section-heading p {
  margin: 4px 0 0;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  line-height: 1.5;
}

.build-start-dialog__device-heading > span {
  color: var(--text-primary);
  font-size: 0.6875rem;
  font-weight: 700;
}

.build-start-dialog__section-heading--mumu {
  align-items: center;
  margin-bottom: 0;
}

.build-start-dialog__section-heading--mumu .toggle-switch {
  flex: 0 0 auto;
}

.build-start-dialog__device-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 12px;
}

.build-start-dialog__device-heading > span {
  margin-bottom: 0;
}

.build-start-dialog__device-heading .icon-button {
  width: 36px;
  height: 36px;
}

.build-start-dialog__devices {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.build-start-dialog__device {
  min-width: 0;
  min-height: 58px;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 9px;
  padding: 9px 10px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-inset);
  color: var(--text-primary);
  text-align: left;
}

.build-start-dialog__device:not(:disabled):hover {
  border-color: var(--border-strong);
  background: var(--surface-hover);
}

.build-start-dialog__device.is-selected {
  border-color: color-mix(in srgb, var(--success) 62%, var(--border-subtle));
  background: color-mix(in srgb, var(--success) 7%, var(--surface-raised));
}

.build-start-dialog__device.is-selected > svg,
.build-start-dialog__device.is-selected > em {
  color: var(--success);
}

.build-start-dialog__device.is-unavailable {
  opacity: 0.48;
}

.build-start-dialog__device > span {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.build-start-dialog__device strong,
.build-start-dialog__device small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.build-start-dialog__device strong {
  font-size: 0.75rem;
}

.build-start-dialog__device small,
.build-start-dialog__device em {
  color: var(--text-muted);
  font-size: 0.625rem;
  font-style: normal;
}

.build-start-dialog__device-empty,
.build-start-dialog__error,
.build-start-dialog__selection-required {
  margin: 8px 0 0;
  color: var(--text-muted);
  font-size: 0.6875rem;
  line-height: 1.5;
}

.build-start-dialog__error {
  color: var(--danger);
}

.build-start-dialog__selection-required {
  color: var(--warning);
}

.build-start-dialog__spinner {
  animation: build-start-dialog-spin 800ms linear infinite;
}

@keyframes build-start-dialog-spin {
  to { transform: rotate(360deg); }
}

.build-start-dialog__actions {
  min-height: 68px;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 18px;
  border-top: 1px solid var(--border-subtle);
}

.build-start-dialog__actions .button {
  min-height: 44px;
}

@media (max-width: 560px) {
  .build-start-dialog-backdrop {
    padding: 8px;
  }

  .build-start-dialog__header,
  .build-start-dialog__body,
  .build-start-dialog__actions {
    padding-right: 12px;
    padding-left: 12px;
  }

  .build-start-dialog__section-heading--mumu {
    align-items: stretch;
    flex-direction: column;
    gap: 6px;
  }

  .build-start-dialog__section-heading--mumu .toggle-switch {
    width: 100%;
  }

  .build-start-dialog__devices {
    grid-template-columns: minmax(0, 1fr);
  }
}

@media (prefers-reduced-motion: reduce) {
  .build-start-dialog__spinner {
    animation: none;
  }
}
</style>
