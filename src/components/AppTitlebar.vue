<script setup lang="ts">
import { version as displayVersion } from "../../package.json";
import { Maximize2, Minus, X } from "@lucide/vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import appLogoUrl from "../assets/conquering-editor-logo.png";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";

defineProps<{ showBrand: boolean }>();

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const appWindow = getCurrentWindow();

async function runWindowAction(
  actionKey: "minimize" | "maximize" | "close",
  action: () => Promise<void>
): Promise<void> {
  try {
    await action();
  } catch (cause) {
    workspace.errorMessage = locale.t("app.window.action-failed", {
      action: locale.t(`app.window.${actionKey}`),
      message: cause instanceof Error ? cause.message : String(cause)
    });
  }
}
</script>

<template>
  <header class="app-titlebar">
    <div
      class="app-titlebar__drag-region"
      data-tauri-drag-region
      @dblclick="runWindowAction('maximize', () => appWindow.toggleMaximize())"
    >
      <div
        v-if="showBrand"
        class="app-titlebar__brand"
        :aria-label="locale.t('app.window.title')"
      >
        <img :src="appLogoUrl" alt="" />
        <span>{{ locale.t("app.window.title") }}</span>
      </div>
      <div class="app-titlebar__version-group" data-tauri-drag-region>
        <span class="app-titlebar__version">{{ displayVersion }}</span>
        <span v-if="workspace.summary" class="app-titlebar__game-version">
          <span :title="`${workspace.summary.rootPath}\nGAME_PROJECT_VERSION`" data-tauri-drag-region>
            {{ locale.locale === 'en-US' ? 'Game' : '游戏工程' }} {{ workspace.summary.gameProjectVersion || (locale.locale === 'en-US' ? 'Unknown' : '未知') }}
          </span>
        </span>
      </div>
    </div>
    <div class="app-titlebar__controls">
      <button
        type="button"
        :aria-label="locale.t('app.window.minimize')"
        :title="locale.t('app.window.minimize')"
        @click="runWindowAction('minimize', () => appWindow.minimize())"
      >
        <Minus :size="16" aria-hidden="true" />
      </button>
      <button
        type="button"
        :aria-label="locale.t('app.window.maximize')"
        :title="locale.t('app.window.maximize')"
        @click="runWindowAction('maximize', () => appWindow.toggleMaximize())"
      >
        <Maximize2 :size="14" aria-hidden="true" />
      </button>
      <button
        class="app-titlebar__close"
        type="button"
        :aria-label="locale.t('app.window.close')"
        :title="locale.t('app.window.close')"
        @click="runWindowAction('close', () => appWindow.close())"
      >
        <X :size="16" aria-hidden="true" />
      </button>
    </div>
  </header>
</template>
