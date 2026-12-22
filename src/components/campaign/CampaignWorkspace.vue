<script setup lang="ts">
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import {
  computed,
  markRaw,
  onBeforeUnmount,
  ref,
  shallowRef,
  watch,
  type Component
} from "vue";
import {
  campaignViewIdFromNavigationTarget,
  campaignWorkspaceViewRegistry,
  type CampaignWorkspaceViewContribution
} from "../../campaign-views";
import type { EditorModuleNavigationTarget } from "../../commands/contracts";
import { useBlockingLoadingOverlay } from "../../composables/use-blocking-loading-overlay";
import { useModuleNavigation } from "../../composables/use-module-navigation";
import { extensionRuntimeDiagnostics } from "../../extension-diagnostics";
import { useLocaleStore } from "../../stores/locale";
import { useCampaignEditorStore } from "../../stores/campaign-editor";
import { useWorkspaceStore } from "../../stores/workspace";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";

const STORAGE_KEY = "conquering-editor.campaign.active-view.v1";
const locale = useLocaleStore();
const campaignEditor = useCampaignEditorStore();
const workspace = useWorkspaceStore();
const activeViewId = ref(readInitialView());
const pendingViewId = ref<string | null>(null);
const loadedComponent = shallowRef<Component | null>(null);
const presentationNavigationTarget = shallowRef<EditorModuleNavigationTarget | null>(null);
const loadError = ref("");
const loading = ref(false);
const retryRevision = ref(0);
let requestRevision = 0;
useBlockingLoadingOverlay(loading);

const views = computed(() => {
  void campaignWorkspaceViewRegistry.revision.value;
  return campaignWorkspaceViewRegistry.list();
});
const activeView = computed(() =>
  views.value.find((view) => view.id === activeViewId.value) ?? views.value[0] ?? null
);
const activeViewGeneration = computed(() => {
  void campaignWorkspaceViewRegistry.revision.value;
  return activeView.value
    ? campaignWorkspaceViewRegistry.getGeneration(activeView.value.id)
    : undefined;
});
const activeComponentProps = computed(() => {
  const base = activeView.value?.componentProps ?? {};
  if (activeView.value?.id !== "interface" || !presentationNavigationTarget.value) {
    return base;
  }
  return {
    ...base,
    navigationTarget: presentationNavigationTarget.value
  };
});
const activeViewHasBlockingDraft = computed(() => {
  void workspaceLeaveGuardRegistry.revision.value;
  return workspaceLeaveGuardRegistry.listBlocking("campaign").length > 0;
});

watch(
  views,
  (available) => {
    if (!available.some((view) => view.id === "interface")) {
      presentationNavigationTarget.value = null;
    }
    if (available.some((view) => view.id === activeViewId.value)) return;
    activeViewId.value = preferredView(available)?.id ?? "";
  },
  { immediate: true }
);

watch(
  [activeView, activeViewGeneration, retryRevision],
  async ([view]) => {
    const requestId = ++requestRevision;
    loadedComponent.value = null;
    loadError.value = "";
    loading.value = Boolean(view);
    if (!view) return;
    const generation = campaignWorkspaceViewRegistry.getGeneration(view.id);
    try {
      const component = await view.component();
      if (!isCurrent(requestId, view.id, generation)) return;
      loadedComponent.value = markRaw(component);
    } catch (error) {
      if (!isCurrent(requestId, view.id, generation)) return;
      loadError.value = error instanceof Error ? error.message : String(error);
    } finally {
      if (isCurrent(requestId, view.id, generation)) loading.value = false;
    }
  },
  { immediate: true }
);

watch(activeViewId, (value) => {
  if (value) localStorage.setItem(STORAGE_KEY, value);
});

useModuleNavigation("campaign", (target, context) => {
  const viewId = campaignViewIdFromNavigationTarget(target);
  if (viewId) {
    if (context.isCurrent()) selectView(viewId);
    return;
  }
  if (target.kind !== "battle-presentation") return;
  const series = target.params.series;
  const level = target.params.level;
  if (
    typeof series !== "string"
    || typeof level !== "number"
    || !Number.isInteger(level)
    || !campaignWorkspaceViewRegistry.get("interface")
  ) return;
  presentationNavigationTarget.value = target;
  if (activeViewId.value === "interface") return;
  if (activeViewHasBlockingDraft.value || campaignEditor.isViewDraftDirty(activeViewId.value)) {
    void selectView("interface");
    return;
  }
  activeViewId.value = "interface";
});

onBeforeUnmount(() => {
  requestRevision += 1;
});

function readInitialView(): string {
  const stored = localStorage.getItem(STORAGE_KEY);
  if (stored === "presentation" || stored === "entry-atlases") return "interface";
  return stored === "formation" ? "scenarios" : stored ?? "scenarios";
}

function preferredView(
  available: readonly CampaignWorkspaceViewContribution[]
): CampaignWorkspaceViewContribution | undefined {
  const preferredId = "scenarios";
  return available.find((view) => view.id === preferredId) ?? available[0];
}

function viewLabel(view: CampaignWorkspaceViewContribution): string {
  return view.labelKey ? locale.t(view.labelKey, {}, view.label) : view.label;
}

async function selectView(id: string): Promise<void> {
  if (id === activeViewId.value || !campaignWorkspaceViewRegistry.get(id)) return;
  if (activeViewHasBlockingDraft.value || campaignEditor.isViewDraftDirty(activeViewId.value)) {
    if (!await workspace.captureDrafts()) return;
  }
  activeViewId.value = id;
}

function discardAndSwitch(): void {
  const target = pendingViewId.value;
  if (!target || !campaignWorkspaceViewRegistry.get(target)) {
    pendingViewId.value = null;
    return;
  }
  const issues = workspaceLeaveGuardRegistry.discardBlocking("campaign");
  issues.forEach((issue) => extensionRuntimeDiagnostics.report({
    ownerId: issue.ownerId,
    contributionId: issue.contributionId,
    phase: "workspace-leave",
    reason: "failure",
    message: issue.message
  }));
  if (issues.length || workspaceLeaveGuardRegistry.listBlocking("campaign").length) {
    workspace.errorMessage = issues[0]?.message
      ?? locale.t("campaign.workspace.unsaved.discard-failed");
    return;
  }
  pendingViewId.value = null;
  campaignEditor.setViewDraftDirty(activeViewId.value, false);
  activeViewId.value = target;
}

function keepCurrentView(): void {
  if (pendingViewId.value === "interface") {
    presentationNavigationTarget.value = null;
  }
  pendingViewId.value = null;
}

function consumePresentationNavigation(): void {
  presentationNavigationTarget.value = null;
}

function retry(): void {
  retryRevision.value += 1;
}

function isCurrent(requestId: number, id: string, generation: symbol | undefined): boolean {
  return requestRevision === requestId
    && activeViewId.value === id
    && campaignWorkspaceViewRegistry.getGeneration(id) === generation;
}
</script>

<template>
  <section class="campaign-workspace" :aria-label="locale.t('campaign.workspace.title')">
    <div v-if="views.length" class="campaign-view-tabs">
      <nav
        class="campaign-view-switcher"
        role="tablist"
        :aria-label="locale.t('campaign.workspace.views')"
      >
        <button
          v-for="view in views"
          :key="view.id"
          type="button"
          role="tab"
          :aria-selected="activeView?.id === view.id"
          :aria-controls="`campaign-view-${view.id}`"
          :class="{ 'is-active': activeView?.id === view.id }"
          :disabled="loading && activeView?.id !== view.id"
          @click="selectView(view.id)"
        >
          <component :is="view.icon" :size="17" aria-hidden="true" />
          <span>{{ viewLabel(view) }}</span>
        </button>
      </nav>
    </div>

    <main
      v-if="activeView"
      :id="`campaign-view-${activeView.id}`"
      class="campaign-view-host"
      role="tabpanel"
      :aria-busy="loading"
    >
      <component
        :is="loadedComponent"
        v-if="loadedComponent"
        :key="activeView.id"
        v-bind="activeComponentProps"
        @navigation-consumed="consumePresentationNavigation"
      />
      <div v-else-if="loadError" class="campaign-view-state solid-surface" role="alert">
        <AlertTriangle :size="24" aria-hidden="true" />
        <strong>{{ locale.t("campaign.workspace.load-failed", { view: viewLabel(activeView) }) }}</strong>
        <span>{{ loadError }}</span>
        <button class="button button--quiet" type="button" @click="retry">
          <RotateCcw :size="17" aria-hidden="true" />
          {{ locale.t("campaign.workspace.retry") }}
        </button>
      </div>
      <div v-else class="campaign-view-state solid-surface" role="status" aria-live="polite">
        <LoaderCircle class="operation-spinner" :size="24" aria-hidden="true" />
        <span>{{ locale.t("campaign.workspace.loading", { view: viewLabel(activeView) }) }}</span>
      </div>
    </main>

    <div v-else class="campaign-view-state solid-surface" role="status">
      {{ locale.t("campaign.workspace.empty") }}
    </div>

    <DiscardChangesDialog
      v-if="pendingViewId"
      :title="locale.t('campaign.workspace.unsaved.title')"
      :description="locale.t('campaign.workspace.unsaved.description')"
      :keep-label="locale.t('campaign.workspace.unsaved.keep')"
      :discard-label="locale.t('campaign.workspace.unsaved.discard')"
      @keep="keepCurrentView"
      @discard="discardAndSwitch"
    />
  </section>
</template>
