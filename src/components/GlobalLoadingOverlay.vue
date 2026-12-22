<script setup lang="ts">
import { CircleStop } from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import appLogoUrl from "../assets/conquering-editor-logo.png";
import { useLoadingOverlayStore } from "../stores/loading-overlay";
import { useBuildEnvironmentStore } from "../stores/build-environment";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";
import { shouldBlockWorkspaceInteraction } from "../services/loading-policy";
import BuildProgressPanel from "./BuildProgressPanel.vue";
import ProjectExportProgressPanel from "./ProjectExportProgressPanel.vue";
import { useExclusiveBodyDialog } from "../composables/use-exclusive-body-dialog";

const props = defineProps<{ booting: boolean }>();

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const loadingOverlay = useLoadingOverlayStore();
const buildEnvironment = useBuildEnvironmentStore();
const dialog = ref<HTMLElement | null>(null);
const backdrop = ref<HTMLElement | null>(null);
const cancelButton = ref<HTMLButtonElement | null>(null);
const cancelSlotVisible = ref(false);
let previouslyFocused: HTMLElement | null = null;
let showTimer: number | null = null;
let hideTimer: number | null = null;
let visibleSince = 0;

const SHORT_TASK_SHOW_DELAY_MS = 160;
const MINIMUM_VISIBLE_MS = 560;
const TASK_HANDOFF_GRACE_MS = 180;

interface LoadingPresentationState {
  readonly visible: boolean;
  readonly key: string;
  readonly title: string;
  readonly description: string;
  readonly progress: number | null;
  readonly showDelayMs: number;
}

const canCancelBackgroundOperation = computed(() =>
  !props.booting
  && isBlockingBackgroundOperation.value
  && !workspace.buildOperation
  && Boolean(workspace.backgroundOperation?.cancelable)
);

const isBlockingBusyAction = computed(() =>
  shouldBlockWorkspaceInteraction(workspace.busyAction)
);

const isCheckingEnvironment = computed(() =>
  buildEnvironment.status === "checking" && !buildEnvironment.restoring && !workspace.buildPreparationActive
    && !workspace.buildDialogOpen && !workspace.projectExportDialogOpen
);

const isBlockingBackgroundOperation = computed(() =>
  workspace.backgroundOperationActive
  && !workspace.buildOperation
  && shouldBlockWorkspaceInteraction(
    workspace.busyAction,
    workspace.backgroundOperation?.operationId
  )
);

const operationProgress = computed(() => {
  const operation = workspace.buildOperation ?? (
    workspace.backgroundOperationActive ? workspace.backgroundOperation : null
  );
  if (!operation) return null;
  const { completed, total } = operation;
  if (!Number.isFinite(completed) || !Number.isFinite(total) || total <= 0) return null;
  return Math.min(1, Math.max(0, completed / total));
});

const requestedState = computed<LoadingPresentationState>(() => {
  if (props.booting) {
    return {
      visible: true,
      key: "boot",
      title: locale.t("loading.boot.title"),
      description: locale.t("loading.boot.description"),
      progress: null,
      showDelayMs: 0
    };
  }
  if (isCheckingEnvironment.value) {
    return {
      visible: true,
      key: "environment",
      title: locale.t("loading.environment.title"),
      description: locale.t("loading.environment.description"),
      progress: null,
      showDelayMs: SHORT_TASK_SHOW_DELAY_MS
    };
  }
  if (workspace.projectExportDialogOpen && workspace.projectExportOperation) {
    const operation = workspace.projectExportOperation;
    return {
      visible: true,
      key: `project-export:${operation.operationId}`,
      title: locale.locale.startsWith('en') ? "Export project" : "导出工程",
      description: locale.localizeMessage(operation),
      progress: operation.total > 0 ? operation.completed / operation.total : null,
      showDelayMs: 0
    };
  }
  if (workspace.buildDialogOpen) {
    const operation = workspace.buildOperation;
    return {
      visible: true,
      key: `build:${operation?.operationId ?? "preparing"}`,
      title: locale.t("build-dialog.title"),
      description: operation
        ? locale.localizeMessage(operation)
        : locale.t("build-dialog.description.queued"),
      progress: operationProgress.value,
      showDelayMs: 0
    };
  }
  if (isBlockingBusyAction.value) {
    const action = workspace.busyAction;
    if (!action) return hiddenState();
    const operation = workspace.backgroundOperationActive ? workspace.backgroundOperation : null;
    return {
      visible: true,
      key: `busy:${action}:${operation?.operationId ?? 'preparing'}`,
      ...busyActionCopy(action),
      ...(operation ? {
        description: locale.localizeMessage(operation)
      } : {}),
      progress: operationProgress.value,
      showDelayMs: action === "autoload-module-events" || action === "apply-map-replacement"
        ? 0 : SHORT_TASK_SHOW_DELAY_MS
    };
  }
  if (isBlockingBackgroundOperation.value && workspace.backgroundOperation) {
    const operation = workspace.backgroundOperation;
    return {
      visible: true,
      key: `background:${operation.operationId}`,
      title: backgroundOperationTitle(operation.operationId, operation.phase),
      description: locale.localizeMessage(operation),
      progress: operationProgress.value,
      showDelayMs: SHORT_TASK_SHOW_DELAY_MS
    };
  }
  const task = loadingOverlay.activeTask;
  if (task) {
    return {
      visible: true,
      key: `task:${task.titleKey}:${task.descriptionKey}`,
      title: locale.t(task.titleKey, {}, task.titleFallback),
      description: locale.t(task.descriptionKey, {}, task.descriptionFallback),
      progress: null,
      showDelayMs: SHORT_TASK_SHOW_DELAY_MS
    };
  }
  return hiddenState();
});

const state = ref<LoadingPresentationState>(hiddenState());
useExclusiveBodyDialog(backdrop, computed(() => state.value.visible));
const isBuildPresentation = computed(() => state.value.key.startsWith("build:"));
const isProjectExportPresentation = computed(() => state.value.key.startsWith("project-export:"));
const isTaskPresentation = computed(() => state.value.key.startsWith("task:"));
const canCancelLoadingTask = computed(() =>
  isTaskPresentation.value && Boolean(loadingOverlay.activeTask?.onCancel)
);
const canCancelActivePresentation = computed(() =>
  canCancelLoadingTask.value
  || (!isTaskPresentation.value && canCancelBackgroundOperation.value)
);
const activeCancelPending = computed(() => isTaskPresentation.value
  ? loadingOverlay.cancelPending
  : workspace.backgroundCancelPending
);
const cancelLabel = computed(() => {
  if (activeCancelPending.value) {
    return locale.t(isTaskPresentation.value
      ? "loading.cancelling-return"
      : "status.cancelling-operation");
  }
  if (canCancelLoadingTask.value) return locale.t("loading.cancel-return");
  if (canCancelBackgroundOperation.value) return locale.t("status.cancel-operation");
  return locale.t("loading.operation.finishing");
});

const progressBarStyle = computed(() => {
  const progress = state.value.progress;
  return progress === null
    ? undefined
    : { transform: `scaleX(${progress})` };
});

const progressValueNow = computed(() => state.value.progress === null
  ? undefined
  : Math.round(state.value.progress * 100)
);

const progressLabel = computed(() => {
  if (state.value.progress === null) return locale.t("loading.progress.indeterminate");
  return locale.t("loading.progress.determinate", {
    percent: Math.round(state.value.progress * 100)
  });
});

watch(
  requestedState,
  (requested) => {
    if (!requested.visible) {
      scheduleHide();
      return;
    }
    cancelHide();
    if (state.value.visible) {
      state.value = mergeVisibleState(state.value, requested);
      return;
    }
    if (showTimer !== null) return;
    if (requested.showDelayMs <= 0) {
      showRequestedState();
      return;
    }
    showTimer = window.setTimeout(showRequestedState, requested.showDelayMs);
  },
  { immediate: true, flush: "sync" }
);

watch(
  () => state.value.visible,
  async (visible) => {
    if (!visible) {
      await nextTick();
      restoreFocus();
      return;
    }
    previouslyFocused = document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;
    if (canCancelActivePresentation.value) cancelSlotVisible.value = true;
    await nextTick();
    dialog.value?.focus();
  },
  { immediate: true }
);

watch(canCancelActivePresentation, (available) => {
  if (available && state.value.visible) cancelSlotVisible.value = true;
});

onBeforeUnmount(() => {
  cancelShow();
  cancelHide();
  loadingOverlay.setPresentationActive(false);
  restoreFocus();
});

function hiddenState(): LoadingPresentationState {
  return {
    visible: false,
    key: "",
    title: "",
    description: "",
    progress: null,
    showDelayMs: 0
  };
}

function showRequestedState(): void {
  showTimer = null;
  const requested = requestedState.value;
  if (!requested.visible) return;
  state.value = requested;
  if (canCancelActivePresentation.value) cancelSlotVisible.value = true;
  visibleSince = Date.now();
  loadingOverlay.setPresentationActive(true);
}

function scheduleHide(): void {
  cancelShow();
  if (!state.value.visible || hideTimer !== null) return;
  const remainingMinimum = Math.max(0, MINIMUM_VISIBLE_MS - (Date.now() - visibleSince));
  hideTimer = window.setTimeout(() => {
    hideTimer = null;
    if (requestedState.value.visible) {
      state.value = mergeVisibleState(state.value, requestedState.value);
      return;
    }
    state.value = hiddenState();
  }, Math.max(TASK_HANDOFF_GRACE_MS, remainingMinimum));
}

function mergeVisibleState(
  current: LoadingPresentationState,
  requested: LoadingPresentationState
): LoadingPresentationState {
  if (current.key !== requested.key) return requested;
  const progress = requested.progress === null
    ? current.progress
    : current.progress === null
      ? requested.progress
      : Math.max(current.progress, requested.progress);
  return { ...requested, progress };
}

function cancelShow(): void {
  if (showTimer === null) return;
  window.clearTimeout(showTimer);
  showTimer = null;
}

function cancelHide(): void {
  if (hideTimer === null) return;
  window.clearTimeout(hideTimer);
  hideTimer = null;
}

function finishPresentation(): void {
  if (state.value.visible) return;
  cancelSlotVisible.value = false;
  loadingOverlay.setPresentationActive(false);
}

async function cancelActivePresentation(): Promise<void> {
  if (!canCancelActivePresentation.value || activeCancelPending.value) return;
  try {
    if (canCancelLoadingTask.value) {
      await loadingOverlay.cancelActive();
      return;
    }
    await workspace.cancelBackgroundOperation();
  } catch (cause) {
    workspace.errorMessage = cause instanceof Error ? cause.message : String(cause);
  }
}

function backgroundOperationTitle(operationId: string, phase: string): string {
  if (operationId.startsWith("open-") || phase.includes("open")) return locale.t("loading.open.title");
  if (operationId.startsWith("build-") || phase.includes("build")) return locale.t("loading.build.title");
  if (operationId.includes("deploy") || phase.includes("deploy")) return locale.t("loading.deploy.title");
  if (operationId.startsWith("import-") || phase.includes("import")) return locale.t("loading.resources.title");
  return locale.t("loading.operation.title");
}

function busyActionCopy(action: string): { title: string; description: string } {
  if (action === "open") {
    return {
      title: locale.t("loading.open.title"),
      description: locale.t("loading.open.description")
    };
  }
  if (action.includes("build")) {
    return {
      title: locale.t("loading.build.title"),
      description: locale.t("loading.build.description")
    };
  }
  if (action.includes("deploy") || action === "apply-map-replacement") {
    return {
      title: locale.t("loading.deploy.title"),
      description: locale.t("loading.deploy.description")
    };
  }
  if (action.startsWith("autoload-module-") || action.includes("import")) {
    return {
      title: locale.t("loading.resources.title"),
      description: locale.t("loading.resources.description")
    };
  }
  if (action.includes("save") || action.includes("replace") || action.includes("put") || action.includes("set-")) {
    return {
      title: locale.t("loading.save.title"),
      description: locale.t("loading.save.description")
    };
  }
  if (action.includes("scan") || action.includes("validate") || action.includes("query")) {
    return {
      title: locale.t("loading.inspect.title"),
      description: locale.t("loading.inspect.description")
    };
  }
  return {
    title: locale.t("loading.operation.title"),
    description: locale.t("loading.operation.description")
  };
}

function trapFocus(event: KeyboardEvent): void {
  const container = dialog.value;
  if (!container) return;
  const focusable = [...container.querySelectorAll<HTMLElement>(
    "button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex='-1'])"
  )].filter((element) => !element.hidden && element.getClientRects().length > 0);
  if (focusable.length === 0) {
    event.preventDefault();
    container.focus();
    return;
  }
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (!first || !last) return;
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

function restoreFocus(): void {
  const activeElement = document.activeElement;
  if (
    activeElement instanceof HTMLElement
    && activeElement !== document.body
    && !dialog.value?.contains(activeElement)
  ) {
    previouslyFocused = null;
    return;
  }
  if (previouslyFocused?.isConnected) previouslyFocused.focus();
  previouslyFocused = null;
}
</script>

<template>
  <Teleport to="body">
  <Transition name="loading-overlay-fade" @after-leave="finishPresentation">
    <div
      ref="backdrop"
      v-show="state.visible"
      class="global-loading-backdrop"
      :class="{ 'is-presentation-hidden': !state.visible }"
      :aria-hidden="state.visible ? undefined : 'true'"
      :inert="state.visible ? undefined : true"
      role="presentation"
    >
      <section
        ref="dialog"
        class="global-loading-dialog glass-modal"
        :class="{ 'global-loading-dialog--build': isBuildPresentation || isProjectExportPresentation }"
        role="dialog"
        aria-modal="true"
        :aria-busy="isProjectExportPresentation ? workspace.projectExportActive : isBuildPresentation
          ? workspace.buildOperationActive || !workspace.buildOperation
          : true"
        aria-labelledby="global-loading-title"
        aria-describedby="global-loading-description"
        tabindex="-1"
        @keydown.tab="trapFocus"
      >
        <BuildProgressPanel v-if="isBuildPresentation" />
        <ProjectExportProgressPanel v-else-if="isProjectExportPresentation" />
        <template v-else>
          <div class="global-loading-chart" aria-hidden="true">
            <span class="global-loading-orbit global-loading-orbit--outer" />
            <svg class="global-loading-progress" viewBox="0 0 96 96">
              <circle class="global-loading-progress__track" cx="48" cy="48" r="42" />
              <circle
                class="global-loading-progress__value is-indeterminate"
                cx="48"
                cy="48"
                r="42"
              />
            </svg>
            <span class="global-loading-core">
              <img :src="appLogoUrl" alt="" />
            </span>
          </div>

          <p class="eyebrow">{{ locale.t("loading.eyebrow") }}</p>
          <h2 id="global-loading-title">{{ state.title }}</h2>
          <p id="global-loading-description" class="global-loading-description">
            {{ state.description }}
          </p>
          <div
            class="global-loading-meter"
            :class="{ 'is-indeterminate': state.progress === null }"
            role="progressbar"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="progressValueNow"
            :aria-valuetext="progressLabel"
            :aria-label="locale.t('loading.progress.label')"
          >
            <span class="global-loading-meter__value" :style="progressBarStyle" />
          </div>
          <div class="global-loading-caption" aria-hidden="true">
            <span class="global-loading-pulse" />
            <span>{{ progressLabel }}</span>
          </div>
          <span class="visually-hidden" role="status" aria-live="polite" aria-atomic="true">
            {{ state.title }}。{{ state.description }}
          </span>
          <div class="global-loading-actions">
            <button
              v-show="cancelSlotVisible"
              ref="cancelButton"
              class="button button--quiet global-loading-cancel"
              type="button"
              :disabled="activeCancelPending || !canCancelActivePresentation"
              @click="cancelActivePresentation"
            >
              <CircleStop :size="17" aria-hidden="true" />
              {{ cancelLabel }}
            </button>
          </div>
        </template>
      </section>
    </div>
  </Transition>
  </Teleport>
</template>
