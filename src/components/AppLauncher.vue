<script setup lang="ts">
import {
  ArrowRight,
  AlertCircle,
  CheckCircle2,
  FolderOpen,
  List,
  LoaderCircle,
  Moon,
  Sun
} from "@lucide/vue";
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { commandErrorMessage } from "../i18n/command-error";
import type { LocalizableMessage } from "../i18n/contracts";
import { selectLocalDirectory } from "../services/native-dialog";
import { inspectProjectRoot, isTauriRuntime } from "../services/tauri-client";
import { useLocaleStore } from "../stores/locale";
import { useBuildEnvironmentStore } from "../stores/build-environment";
import { useRecentProjectsStore } from "../stores/recent-projects";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";
import ShellSurfaceHost from "./ShellSurfaceHost.vue";
import RecentProjectList from "./RecentProjectList.vue";
import RecentProjectsDialog from "./RecentProjectsDialog.vue";
import { shellContributionRegistry } from "../shell-contributions";
import appLogoUrl from "../assets/conquering-editor-logo.png";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const buildEnvironment = useBuildEnvironmentStore();
const recentProjects = useRecentProjectsStore();
const shell = useShellStore();
const projectPath = ref("");
const environmentPath = ref(buildEnvironment.selectedRootPath);
const copiedProjectPath = ref("");
const recentProjectsDialogOpen = ref(false);
const projectInspectionPath = ref("");
const projectInspectionStatus = ref<"idle" | "checking" | "ready" | "error">("idle");
const projectInspectionError = ref<LocalizableMessage | null>(null);
const nativeDirectoryPickerAvailable = isTauriRuntime();
let copiedResetTimer: ReturnType<typeof setTimeout> | null = null;
let lastEnvironmentInspectionPath = "";
let projectInspectionGeneration = 0;
const canInteractWithProjects = computed(
  () => !workspace.busyAction && !workspace.backgroundOperationActive
);
const environmentSelectionCurrent = computed(() =>
  samePath(environmentPath.value, buildEnvironment.selectedRootPath)
);
const environmentReady = computed(() =>
  buildEnvironment.ready
  && samePath(environmentPath.value, buildEnvironment.inspection?.rootPath ?? "")
);
const projectSelectionCurrent = computed(() =>
  samePath(projectPath.value, projectInspectionPath.value)
);
const projectReady = computed(() =>
  projectInspectionStatus.value === "ready" && projectSelectionCurrent.value
);
const canOpen = computed(
  () => projectPath.value.trim().length > 0
    && canInteractWithProjects.value
    && (
      !nativeDirectoryPickerAvailable
      || projectReady.value
    )
);
const environmentStatusKey = computed(() => {
  if (buildEnvironment.status === "checking") return "launcher.environment.checking";
  if (environmentReady.value) return "launcher.environment.passed";
  if (environmentSelectionCurrent.value && buildEnvironment.status === "error") {
    return "launcher.environment.failed";
  }
  return "launcher.environment.pending";
});
const environmentError = computed(() => environmentSelectionCurrent.value && buildEnvironment.error
  ? locale.localizeMessage(buildEnvironment.error)
  : "");
const projectStatusKey = computed(() => {
  if (projectInspectionStatus.value === "checking") return "launcher.project.checking";
  if (projectReady.value) return "launcher.project.passed";
  if (projectSelectionCurrent.value && projectInspectionStatus.value === "error") {
    return "launcher.project.failed";
  }
  return "launcher.project.pending";
});
const projectError = computed(() => projectSelectionCurrent.value && projectInspectionError.value
  ? locale.localizeMessage(projectInspectionError.value)
  : "");
const launcherPanels = computed(() => {
  void shellContributionRegistry.revision.value;
  return shellContributionRegistry.listLauncherPanels();
});
const visibleRecentProjects = computed(() => recentProjects.projects.slice(0, 3));
const hasMoreRecentProjects = computed(() => recentProjects.projects.length > 3);
const recentProjectOpenDisabled = computed(() =>
  !canInteractWithProjects.value
  || projectInspectionStatus.value === "checking"
);

onBeforeUnmount(() => {
  if (copiedResetTimer !== null) clearTimeout(copiedResetTimer);
});

watch(() => buildEnvironment.selectedRootPath, (rootPath) => {
  environmentPath.value = rootPath;
});

watch(projectPath, (rootPath) => {
  if (samePath(rootPath, projectInspectionPath.value)) return;
  projectInspectionGeneration += 1;
  projectInspectionStatus.value = "idle";
  projectInspectionError.value = null;
});

async function chooseEnvironmentDirectory(): Promise<void> {
  if (!nativeDirectoryPickerAvailable || !canInteractWithProjects.value) return;
  try {
    const selected = await selectLocalDirectory(locale.t("launcher.environment.choose"));
    if (selected) {
      environmentPath.value = selected;
      await inspectEnvironmentPath(true);
    }
  } catch {
    workspace.errorMessage = locale.t("launcher.environment.picker-failed");
  }
}

async function inspectEnvironmentPath(force = false): Promise<void> {
  const requestedPath = environmentPath.value.trim();
  if (
    !nativeDirectoryPickerAvailable
    || !requestedPath
    || !canInteractWithProjects.value
    || environmentReady.value
    || buildEnvironment.status === "checking"
    || (!force && samePath(requestedPath, lastEnvironmentInspectionPath))
  ) return;
  lastEnvironmentInspectionPath = requestedPath;
  await buildEnvironment.inspect(requestedPath);
  environmentPath.value = buildEnvironment.selectedRootPath;
}

async function chooseProjectDirectory(): Promise<void> {
  if (
    !nativeDirectoryPickerAvailable
    || !canInteractWithProjects.value
    || projectInspectionStatus.value === "checking"
  ) return;
  try {
    const selected = await selectLocalDirectory(locale.t("launcher.project.choose"));
    if (selected) {
      projectPath.value = selected;
      await inspectProjectPath();
    }
  } catch {
    workspace.errorMessage = locale.t("launcher.project.picker-failed");
  }
}

async function inspectProjectPath(rootPath = projectPath.value): Promise<boolean> {
  const requestedPath = rootPath.trim();
  if (
    !nativeDirectoryPickerAvailable
    || !requestedPath
    || !canInteractWithProjects.value
  ) return false;
  if (projectReady.value && samePath(requestedPath, projectInspectionPath.value)) return true;
  if (
    projectInspectionStatus.value === "checking"
    && samePath(requestedPath, projectInspectionPath.value)
  ) return false;

  const generation = ++projectInspectionGeneration;
  projectPath.value = requestedPath;
  projectInspectionPath.value = requestedPath;
  projectInspectionStatus.value = "checking";
  projectInspectionError.value = null;
  try {
    const inspectedRootPath = await inspectProjectRoot(requestedPath);
    if (generation !== projectInspectionGeneration) return false;
    projectInspectionPath.value = inspectedRootPath;
    projectPath.value = inspectedRootPath;
    projectInspectionStatus.value = "ready";
    void buildEnvironment.ensureReady(inspectedRootPath).catch(() => {
      
      
    });
    return true;
  } catch (cause) {
    if (generation !== projectInspectionGeneration) return false;
    projectInspectionStatus.value = "error";
    projectInspectionError.value = commandErrorMessage(cause);
    return false;
  }
}

async function openProject(rootPath = projectPath.value): Promise<void> {
  const requestedPath = rootPath.trim();
  if (
    !requestedPath
    || !canInteractWithProjects.value
    || projectInspectionStatus.value === "checking"
  ) return;
  projectPath.value = requestedPath;
  if (nativeDirectoryPickerAvailable && !projectReady.value) {
    const inspected = await inspectProjectPath(requestedPath);
    if (!inspected) return;
  }
  if (!canInteractWithProjects.value) return;
  await workspace.openProject(projectPath.value.trim());
  if (workspace.ready) shell.resetModuleNavigationHistory();
  const openedRootPath = workspace.connectionMode === "tauri"
    ? workspace.summary?.rootPath.trim()
    : "";
  if (openedRootPath) recentProjects.recordProject(openedRootPath);
}

async function copyProjectPath(rootPath: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(rootPath);
    copiedProjectPath.value = rootPath;
    if (copiedResetTimer !== null) clearTimeout(copiedResetTimer);
    copiedResetTimer = setTimeout(() => {
      copiedProjectPath.value = "";
      copiedResetTimer = null;
    }, 1800);
  } catch {
    workspace.errorMessage = locale.t("launcher.recent.copy-failed");
  }
}

function openRecentProjectsDialog(): void {
  recentProjectsDialogOpen.value = true;
}

function closeRecentProjectsDialog(): void {
  recentProjectsDialogOpen.value = false;
}

async function openProjectFromHistoryDialog(rootPath: string): Promise<void> {
  closeRecentProjectsDialog();
  await openProject(rootPath);
}

function samePath(left: string, right: string): boolean {
  const normalize = (value: string) => value.trim().replace(/[\\/]+$/u, "").toLowerCase();
  return Boolean(left.trim()) && normalize(left) === normalize(right);
}
</script>

<template>
  <main id="main-content" class="launcher" tabindex="-1">
    <section class="launcher-hero" aria-labelledby="launcher-brand-title">
      <div class="launcher-brand-lockup">
        <div class="brand-mark">
          <img :src="appLogoUrl" alt="" />
        </div>
        <h1 id="launcher-brand-title">{{ locale.t("launcher.product-name") }}</h1>
        <p class="launcher-product-subtitle">{{ locale.t("launcher.product-subtitle") }}</p>
        <p class="launcher-statement" :aria-label="locale.t('launcher.statement-label')">
          <span>{{ locale.t("launcher.statement-prefix") }}</span>
          <strong>{{ locale.t("launcher.statement-focus") }}</strong>
          <span>{{ locale.t("launcher.statement-suffix") }}</span>
        </p>
      </div>
    </section>

    <section class="launcher-panel glass-panel" aria-labelledby="setup-title">
      <div class="panel-heading">
        <div>
          <p class="eyebrow">{{ locale.t("launcher.setup.eyebrow") }}</p>
          <h2 id="setup-title">{{ locale.t("launcher.setup.title") }}</h2>
        </div>
        <div class="launcher-panel-meta">
          <div class="launcher-language-switch" role="group" :aria-label="locale.t('launcher.language')">
            <button
              v-for="pack in locale.availableLocales"
              :key="pack.locale"
              type="button"
              :aria-pressed="locale.locale === pack.locale"
              @click="locale.setLocale(pack.locale)"
            >
              {{ pack.locale === "zh-CN" ? "中" : "EN" }}
            </button>
          </div>
          <button
            class="launcher-theme-toggle icon-button"
            type="button"
            :aria-label="locale.t('toolbar.theme')"
            :title="locale.t('toolbar.theme')"
            :aria-pressed="shell.theme === 'dark'"
            @click="shell.toggleTheme"
          >
            <Sun v-if="shell.theme === 'dark'" :size="18" aria-hidden="true" />
            <Moon v-else :size="18" aria-hidden="true" />
          </button>
        </div>
      </div>

      <ol class="setup-steps">
        <li :class="{ 'setup-step--success': environmentReady }">
          <span class="step-index">1</span>
          <div class="launcher-environment-step">
            <strong>{{ locale.t("launcher.environment.title") }}</strong>
            <span>{{ locale.t("launcher.environment.description") }}</span>
            <div
              v-if="nativeDirectoryPickerAvailable"
              class="path-input-row"
              :class="{ 'path-input-row--success': environmentReady }"
            >
              <button
                class="path-picker-button"
                type="button"
                :disabled="!canInteractWithProjects || buildEnvironment.status === 'checking'"
                :aria-label="locale.t('launcher.environment.choose')"
                :title="locale.t('launcher.environment.choose')"
                @click="chooseEnvironmentDirectory"
              >
                <FolderOpen :size="22" :stroke-width="1.8" aria-hidden="true" />
              </button>
              <input
                v-model="environmentPath"
                type="text"
                :aria-label="locale.t('launcher.environment.path')"
                :placeholder="locale.t('launcher.environment.placeholder')"
                autocomplete="off"
                spellcheck="false"
                @change="inspectEnvironmentPath(false)"
                @keydown.enter.prevent="inspectEnvironmentPath(true)"
              />
            </div>
            <dl v-if="environmentReady && buildEnvironment.inspection" class="launcher-environment-paths">
              <div>
                <dt>JDK</dt>
                <dd>{{ buildEnvironment.inspection.javaHome }}</dd>
              </div>
              <div>
                <dt>Android SDK</dt>
                <dd>{{ buildEnvironment.inspection.androidSdkRoot }}</dd>
              </div>
              <div>
                <dt>NDK</dt>
                <dd>{{ buildEnvironment.inspection.androidNdkRoot }}</dd>
              </div>
            </dl>
            <p v-if="environmentError" class="launcher-environment-error" role="alert">
              {{ environmentError }}
            </p>
          </div>
          <LoaderCircle
            v-if="buildEnvironment.status === 'checking'"
            class="step-status step-status--checking"
            :size="20"
            :aria-label="locale.t(environmentStatusKey)"
          />
          <span
            v-else-if="environmentReady"
            class="step-success-status"
            role="status"
            :aria-label="locale.t(environmentStatusKey)"
          >
            <CheckCircle2 :size="23" :stroke-width="2.5" aria-hidden="true" />
            {{ locale.t(environmentStatusKey) }}
          </span>
          <AlertCircle
            v-else
            class="step-status step-status--pending"
            :class="{
              'step-status--error': environmentSelectionCurrent && buildEnvironment.status === 'error'
            }"
            :size="20"
            :aria-label="locale.t(environmentStatusKey)"
          />
        </li>
        <li :class="{ 'setup-step--success': projectReady }">
          <span class="step-index">2</span>
          <label for="project-path">
            <strong>{{ locale.t("launcher.project.title") }}</strong>
            <span>{{ locale.t("launcher.project.description") }}</span>
          </label>
          <LoaderCircle
            v-if="projectInspectionStatus === 'checking'"
            class="step-status step-status--checking"
            :size="20"
            :aria-label="locale.t(projectStatusKey)"
          />
          <span
            v-else-if="projectReady"
            class="step-success-status"
            role="status"
            :aria-label="locale.t(projectStatusKey)"
          >
            <CheckCircle2 :size="23" :stroke-width="2.5" aria-hidden="true" />
            {{ locale.t(projectStatusKey) }}
          </span>
          <AlertCircle
            v-else
            class="step-status step-status--pending"
            :class="{ 'step-status--error': projectInspectionStatus === 'error' }"
            :size="20"
            :aria-label="locale.t(projectStatusKey)"
          />
          <div class="path-input-row" :class="{ 'path-input-row--success': projectReady }">
            <button
              v-if="nativeDirectoryPickerAvailable"
              class="path-picker-button"
              type="button"
              :disabled="!canInteractWithProjects || projectInspectionStatus === 'checking'"
              :aria-label="locale.t('launcher.project.choose')"
              :title="locale.t('launcher.project.choose')"
              @click="chooseProjectDirectory"
            >
              <FolderOpen :size="22" :stroke-width="1.8" aria-hidden="true" />
            </button>
            <FolderOpen v-else :size="22" :stroke-width="1.8" aria-hidden="true" />
            <input
              id="project-path"
              v-model="projectPath"
              type="text"
              :aria-label="locale.t('launcher.project.title')"
              autocomplete="off"
              placeholder="F:\\...\\WC2"
              spellcheck="false"
              @change="inspectProjectPath()"
              @keydown.enter.prevent="projectReady ? openProject() : inspectProjectPath()"
            />
          </div>
          <p v-if="projectError" class="launcher-project-error" role="alert">
            {{ projectError }}
          </p>
        </li>
      </ol>

      <footer class="launcher-actions">
        <button
          class="button button--primary launcher-open-button"
          type="button"
          :disabled="!canOpen"
          :aria-busy="workspace.busyAction === 'open'"
          @click="openProject()"
        >
          <span>{{ workspace.busyAction === "open" ? locale.t("launcher.opening") : locale.t("launcher.open") }}</span>
          <ArrowRight :size="18" aria-hidden="true" />
        </button>
      </footer>

      <section
        v-if="recentProjects.projects.length"
        class="recent-projects"
        aria-labelledby="recent-projects-title"
      >
        <header class="recent-projects-header">
          <h3 id="recent-projects-title">{{ locale.t("launcher.recent.title") }}</h3>
          <button
            v-if="hasMoreRecentProjects"
            class="button button--quiet recent-projects-show-all"
            type="button"
            @click="openRecentProjectsDialog"
          >
            <List :size="16" aria-hidden="true" />
            {{ locale.t("launcher.recent.show-all") }}
          </button>
        </header>
        <RecentProjectList
          :projects="visibleRecentProjects"
          :copied-project-path="copiedProjectPath"
          :open-disabled="recentProjectOpenDisabled"
          :tools-disabled="!canInteractWithProjects"
          labelledby="recent-projects-title"
          @open="openProject"
          @copy="copyProjectPath"
          @remove="recentProjects.removeProject"
        />
      </section>

      <div v-if="launcherPanels.length" class="launcher-contribution-panels">
        <ShellSurfaceHost
          v-for="panel in launcherPanels"
          :key="`${panel.id}:${shellContributionRegistry.revision.value}`"
          :loader="panel.component"
          :label="panel.labelKey ? locale.t(panel.labelKey) : panel.label"
          :component-props="{ ...panel.componentProps, rootPath: projectPath }"
          :compact="true"
        />
      </div>
    </section>

    <RecentProjectsDialog
      v-if="recentProjectsDialogOpen"
      :projects="recentProjects.projects"
      :copied-project-path="copiedProjectPath"
      :open-disabled="recentProjectOpenDisabled"
      :tools-disabled="!canInteractWithProjects"
      @close="closeRecentProjectsDialog"
      @open="openProjectFromHistoryDialog"
      @copy="copyProjectPath"
      @remove="recentProjects.removeProject"
    />
  </main>
</template>
