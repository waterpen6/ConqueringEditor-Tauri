<script setup lang="ts">
import { onMounted, ref } from "vue";
import {
  FolderOpen,
  HardDrive,
  Languages,
  Minus,
  Plus,
  RefreshCw,
  RotateCcw,
  ScrollText,
  SlidersHorizontal,
  TriangleAlert
} from "@lucide/vue";
import ResetSettingsDialog from "./ResetSettingsDialog.vue";
import MumuSettingsPanel from "./MumuSettingsPanel.vue";
import { appLogger, type AppLogLevel, type AppLogStatus } from "../../services/app-logger";
import { resetAllApplicationSettings } from "../../services/settings-reset";
import {
  getAppStorageStatus,
  isTauriRuntime,
  revealNativePath,
  type AppStorageStatus
} from "../../services/tauri-client";
import { useLocaleStore } from "../../stores/locale";
import {
  MAX_FONT_SCALE_PERCENT,
  MIN_FONT_SCALE_PERCENT,
  useShellStore,
  type ShellRegion
} from "../../stores/shell";

const shell = useShellStore();
const locale = useLocaleStore();
const logLevels = Object.freeze<AppLogLevel[]>(["DEBUG", "INFO", "WARN", "ERROR"]);
const logLevel = ref(appLogger.getLevel());
const logStatus = ref<AppLogStatus | null>(null);
const logStatusBusy = ref(false);
const logFeedback = ref("");
const storageStatus = ref<AppStorageStatus | null>(null);
const storageStatusBusy = ref(false);
const storageFeedback = ref("");
const resetDialogOpen = ref(false);
const resetBusy = ref(false);
const resetError = ref("");
const nativeRuntime = isTauriRuntime();

function setFontFromInput(event: Event): void {
  shell.setFontScalePercent(Number((event.target as HTMLInputElement).value));
}

function toggleRegion(region: ShellRegion, event: Event): void {
  shell.setRegionExpanded(region, (event.target as HTMLInputElement).checked);
}

function regionExpanded(region: ShellRegion): boolean {
  if (region === "navigation") return !shell.navigationCollapsed;
  if (region === "inspector") return !shell.inspectorCollapsed;
  if (region === "toolbar") return shell.toolbarExpanded;
  return shell.statusDockExpanded;
}

function setLogLevel(nextLevel: AppLogLevel): void {
  logLevel.value = appLogger.setLevel(nextLevel);
  appLogger.audit("logging", "应用日志级别已更新", { level: nextLevel });
  logFeedback.value = locale.t("settings.logging.level-updated", { level: nextLevel });
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB"];
  let value = bytes / 1024;
  let unit = units[0]!;
  for (let index = 1; index < units.length && value >= 1024; index += 1) {
    value /= 1024;
    unit = units[index]!;
  }
  return `${new Intl.NumberFormat(locale.locale, { maximumFractionDigits: 1 }).format(value)} ${unit}`;
}

async function refreshLogStatus(): Promise<void> {
  if (!nativeRuntime || logStatusBusy.value) {
    if (!nativeRuntime) logFeedback.value = locale.t("settings.logging.preview-unavailable");
    return;
  }
  logStatusBusy.value = true;
  logFeedback.value = "";
  try {
    logStatus.value = await appLogger.getStatus();
  } catch (error) {
    logFeedback.value = locale.t("settings.logging.status-failed", {
      message: error instanceof Error ? error.message : String(error)
    });
  } finally {
    logStatusBusy.value = false;
  }
}

async function revealLogDirectory(): Promise<void> {
  if (logStatusBusy.value || !nativeRuntime) return;
  if (!logStatus.value) await refreshLogStatus();
  if (!logStatus.value) return;
  logStatusBusy.value = true;
  logFeedback.value = "";
  try {
    await appLogger.flush(true);
    await revealNativePath(logStatus.value.directoryPath);
    logFeedback.value = locale.t("settings.logging.directory-opened");
  } catch (error) {
    logFeedback.value = locale.t("settings.logging.directory-failed", {
      message: error instanceof Error ? error.message : String(error)
    });
  } finally {
    logStatusBusy.value = false;
  }
}

async function refreshStorageStatus(): Promise<void> {
  if (!nativeRuntime || storageStatusBusy.value) return;
  storageStatusBusy.value = true;
  storageFeedback.value = "";
  try {
    storageStatus.value = await getAppStorageStatus();
  } catch (error) {
    storageFeedback.value = locale.t("settings.storage.status-failed", {
      message: error instanceof Error ? error.message : String(error)
    });
  } finally {
    storageStatusBusy.value = false;
  }
}

async function revealDataRoot(): Promise<void> {
  if (!nativeRuntime || storageStatusBusy.value) return;
  if (!storageStatus.value) await refreshStorageStatus();
  if (!storageStatus.value) return;
  storageStatusBusy.value = true;
  storageFeedback.value = "";
  try {
    await revealNativePath(storageStatus.value.dataRoot);
    storageFeedback.value = locale.t("settings.storage.directory-opened");
  } catch (error) {
    storageFeedback.value = locale.t("settings.storage.directory-failed", {
      message: error instanceof Error ? error.message : String(error)
    });
  } finally {
    storageStatusBusy.value = false;
  }
}

function openResetDialog(): void {
  resetError.value = "";
  resetDialogOpen.value = true;
}

function closeResetDialog(): void {
  if (resetBusy.value) return;
  resetDialogOpen.value = false;
  resetError.value = "";
}

async function confirmReset(): Promise<void> {
  if (resetBusy.value) return;
  resetBusy.value = true;
  resetError.value = "";
  try {
    const receipt = resetAllApplicationSettings();
    appLogger.audit("settings", "全局设置已恢复为当前版本默认值", {
      removedLocalStorageKeys: receipt.removedLocalStorageKeys,
      removedSessionStorageKeys: receipt.removedSessionStorageKeys
    });
    await appLogger.flush(true);
    window.location.reload();
  } catch (error) {
    resetError.value = locale.t("settings.reset.failed", {
      message: error instanceof Error ? error.message : String(error)
    });
    appLogger.error("settings", "全局设置重置失败", error);
    resetBusy.value = false;
  }
}

onMounted(() => {
  void refreshLogStatus();
  void refreshStorageStatus();
});
</script>

<template>
  <div class="settings-panel-content settings-panel-content--general">
    <MumuSettingsPanel />
    <section class="settings-section" aria-labelledby="settings-language-title">
      <div class="settings-section-heading">
        <Languages :size="20" aria-hidden="true" />
        <div>
          <h2 id="settings-language-title">{{ locale.t("settings.language") }}</h2>
          <p>{{ locale.t("settings.language.description") }}</p>
        </div>
      </div>
      <div class="settings-segmented" role="group" :aria-label="locale.t('settings.language')">
        <button
          v-for="pack in locale.availableLocales"
          :key="pack.locale"
          type="button"
          :aria-pressed="locale.locale === pack.locale"
          :class="{ 'is-active': locale.locale === pack.locale }"
          @click="locale.setLocale(pack.locale)"
        >
          {{ pack.label }}
        </button>
      </div>
    </section>

    <section class="settings-section" aria-labelledby="settings-font-title">
      <div class="settings-section-heading">
        <SlidersHorizontal :size="20" aria-hidden="true" />
        <div>
          <h2 id="settings-font-title">{{ locale.t("settings.font-size") }}</h2>
          <p>{{ locale.t("settings.font-size.description") }}</p>
        </div>
      </div>
      <div class="font-scale-control">
        <button
          class="settings-icon-button"
          type="button"
          :disabled="shell.fontScalePercent <= MIN_FONT_SCALE_PERCENT"
          :aria-label="locale.t('settings.font-size.decrease')"
          :title="locale.t('settings.font-size.decrease')"
          @click="shell.adjustFontScale(-1)"
        >
          <Minus :size="18" aria-hidden="true" />
        </button>
        <label>
          <span>{{ locale.t("settings.font-size.value", { value: shell.fontScalePercent }) }}</span>
          <input
            type="range"
            :min="MIN_FONT_SCALE_PERCENT"
            :max="MAX_FONT_SCALE_PERCENT"
            step="5"
            :value="shell.fontScalePercent"
            @input="setFontFromInput"
          />
        </label>
        <button
          class="settings-icon-button"
          type="button"
          :disabled="shell.fontScalePercent >= MAX_FONT_SCALE_PERCENT"
          :aria-label="locale.t('settings.font-size.increase')"
          :title="locale.t('settings.font-size.increase')"
          @click="shell.adjustFontScale(1)"
        >
          <Plus :size="18" aria-hidden="true" />
        </button>
        <button class="button button--quiet" type="button" @click="shell.resetFontScale">
          <RotateCcw :size="17" aria-hidden="true" />
          {{ locale.t("settings.font-size.reset") }}
        </button>
      </div>
    </section>

    <section class="settings-section" aria-labelledby="settings-transparency-title">
      <div class="settings-section-heading">
        <SlidersHorizontal :size="20" aria-hidden="true" />
        <div>
          <h2 id="settings-transparency-title">{{ locale.t("settings.transparency") }}</h2>
          <p>{{ locale.t("settings.transparency.description") }}</p>
        </div>
      </div>
      <label class="settings-toggle-row">
        <span>{{ shell.reduceTransparency ? locale.t("settings.transparency.enabled") : locale.t("settings.transparency.disabled") }}</span>
        <input type="checkbox" :checked="shell.reduceTransparency" @change="shell.toggleTransparency" />
      </label>
    </section>

    <section class="settings-section" aria-labelledby="settings-regions-title">
      <div class="settings-section-heading">
        <SlidersHorizontal :size="20" aria-hidden="true" />
        <div>
          <h2 id="settings-regions-title">{{ locale.t("settings.shell-regions") }}</h2>
          <p>{{ locale.t("settings.shell-regions.description") }}</p>
        </div>
      </div>
      <div class="shell-region-settings">
        <label v-for="region in (['navigation', 'inspector', 'toolbar', 'status'] as ShellRegion[])" :key="region">
          <span>{{ locale.t(`settings.region.${region}`) }}</span>
          <small>{{ regionExpanded(region) ? locale.t("settings.expanded") : locale.t("settings.collapsed") }}</small>
          <input type="checkbox" :checked="regionExpanded(region)" @change="toggleRegion(region, $event)" />
        </label>
      </div>
    </section>

    <section class="settings-section" aria-labelledby="settings-logging-title">
      <div class="settings-section-heading">
        <ScrollText :size="20" aria-hidden="true" />
        <div>
          <h2 id="settings-logging-title">{{ locale.t("settings.logging") }}</h2>
          <p>{{ locale.t("settings.logging.description") }}</p>
        </div>
      </div>
      <div class="app-log-settings">
        <div
          class="settings-segmented app-log-levels"
          role="group"
          :aria-label="locale.t('settings.logging.level')"
        >
          <button
            v-for="candidate in logLevels"
            :key="candidate"
            type="button"
            :aria-pressed="logLevel === candidate"
            :class="{ 'is-active': logLevel === candidate }"
            @click="setLogLevel(candidate)"
          >
            {{ locale.t(`settings.logging.level.${candidate.toLowerCase()}`) }}
          </button>
        </div>

        <div v-if="logStatus" class="app-log-status">
          <div>
            <span>{{ locale.t("settings.logging.active-file") }}</span>
            <strong :title="logStatus.activeFilePath">{{ logStatus.activeFilePath }}</strong>
          </div>
          <dl>
            <div>
              <dt>{{ locale.t("settings.logging.current-size") }}</dt>
              <dd>{{ formatBytes(logStatus.currentFileBytes) }}</dd>
            </div>
            <div>
              <dt>{{ locale.t("settings.logging.retention") }}</dt>
              <dd>
                {{ locale.t("settings.logging.retention-value", {
                  files: logStatus.maxFiles,
                  size: formatBytes(logStatus.maxTotalBytes)
                }) }}
              </dd>
            </div>
          </dl>
        </div>

        <div class="app-log-actions">
          <button
            class="settings-icon-button"
            type="button"
            :disabled="logStatusBusy || !nativeRuntime"
            :aria-label="locale.t('settings.logging.refresh')"
            :title="locale.t('settings.logging.refresh')"
            @click="refreshLogStatus"
          >
            <RefreshCw :size="18" :class="{ 'is-spinning': logStatusBusy }" aria-hidden="true" />
          </button>
          <button
            class="button button--quiet"
            type="button"
            :disabled="logStatusBusy || !nativeRuntime"
            @click="revealLogDirectory"
          >
            <FolderOpen :size="17" aria-hidden="true" />
            {{ locale.t("settings.logging.open-directory") }}
          </button>
        </div>
        <p v-if="logFeedback" class="app-log-feedback" role="status">{{ logFeedback }}</p>
      </div>
    </section>

    <section class="settings-section" aria-labelledby="settings-storage-title">
      <div class="settings-section-heading">
        <HardDrive :size="20" aria-hidden="true" />
        <div>
          <h2 id="settings-storage-title">{{ locale.t("settings.storage") }}</h2>
          <p>{{ locale.t("settings.storage.description") }}</p>
        </div>
      </div>
      <div class="app-storage-content">
        <div v-if="storageStatus" class="app-storage-status">
          <dl>
            <div>
              <dt>{{ locale.t("settings.storage.install-directory") }}</dt>
              <dd :title="storageStatus.installDirectory">{{ storageStatus.installDirectory }}</dd>
            </div>
            <div>
              <dt>{{ locale.t("settings.storage.data-root") }}</dt>
              <dd :title="storageStatus.dataRoot">{{ storageStatus.dataRoot }}</dd>
            </div>
            <div>
              <dt>{{ locale.t("settings.storage.layout-version") }}</dt>
              <dd>v{{ storageStatus.dataLayoutVersion }}</dd>
            </div>
          </dl>
        </div>
        <div class="app-log-actions">
          <button
            class="settings-icon-button"
            type="button"
            :disabled="storageStatusBusy || !nativeRuntime"
            :aria-label="locale.t('settings.storage.refresh')"
            :title="locale.t('settings.storage.refresh')"
            @click="refreshStorageStatus"
          >
            <RefreshCw :size="18" :class="{ 'is-spinning': storageStatusBusy }" aria-hidden="true" />
          </button>
          <button
            class="button button--quiet"
            type="button"
            :disabled="storageStatusBusy || !nativeRuntime"
            @click="revealDataRoot"
          >
            <FolderOpen :size="17" aria-hidden="true" />
            {{ locale.t("settings.storage.open-directory") }}
          </button>
        </div>
        <p v-if="storageFeedback" class="app-log-feedback" role="status">{{ storageFeedback }}</p>
      </div>
    </section>

    <section class="settings-section settings-danger-zone" aria-labelledby="settings-reset-title">
      <div class="settings-section-heading">
        <TriangleAlert :size="20" aria-hidden="true" />
        <div>
          <h2 id="settings-reset-title">{{ locale.t("settings.reset") }}</h2>
          <p>{{ locale.t("settings.reset.description") }}</p>
        </div>
      </div>
      <button class="button button--danger" type="button" @click="openResetDialog">
        <RotateCcw :size="17" aria-hidden="true" />
        {{ locale.t("settings.reset.action") }}
      </button>
    </section>
  </div>

  <ResetSettingsDialog
    v-if="resetDialogOpen"
    :open="resetDialogOpen"
    :busy="resetBusy"
    :error="resetError"
    @cancel="closeResetDialog"
    @confirm="confirmReset"
  />
</template>
