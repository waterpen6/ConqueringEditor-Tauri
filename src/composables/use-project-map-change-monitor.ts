import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { commandErrorText } from "../i18n/command-error";
import { inspectProjectMapResources, isTauriRuntime } from "../services/tauri-client";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";
import type { ProjectMapResourceState } from "../types/contracts";
import { workspaceLeaveGuardRegistry } from "../workspace-leave-guards";

const POLL_INTERVAL_MS = 1_000;
const rootKey = (value: string): string => {
  const path = value.replace(/\\/g, "/").replace(/^\/\/\?\/UNC\//i, "//").replace(/^\/\/\?\//, "").replace(/\/+$/, "");
  return /^[a-z]:\//i.test(path) || path.startsWith("//") ? path.toLowerCase() : path;
};

export function useProjectMapChangeMonitor() {
  const workspace = useWorkspaceStore();
  const locale = useLocaleStore();
  const pendingState = shallowRef<ProjectMapResourceState | null>(null);
  const conflictBusy = ref(false);
  const reloadActive = ref(false);
  const reviewRequested = ref(false);
  const conflictReason = ref("");
  const conflictOpen = computed(() => reviewRequested.value && pendingState.value !== null);
  const hasPendingChange = computed(() => pendingState.value !== null);
  const attentionMessage = computed(() => {
    if (!pendingState.value || reloadActive.value || workspace.writeInProgress) return "";
    const reason = pendingState.value.issue || (
      protectedImports().length === 0 && !workspace.summary?.pendingDeploymentImportIds?.length
        ? conflictReason.value : ""
    );
    return reason ? locale.t("project.map-watch.reload-rejected", { reason }) : "";
  });
  const conflictDescription = computed(() => pendingState.value
    ? `${locale.t("project.map-watch.conflict-description", { path: pendingState.value.rootPath, count: pendingState.value.fileCount })} ${conflictReason.value}` : "");
  let baseline = "";
  let candidate = "";
  let candidateCount = 0;
  let generation = 0;
  let inFlight = false;
  let lastAttempt = "";
  let pollTimer: ReturnType<typeof setInterval> | undefined;
  let settleTimer: ReturnType<typeof setTimeout> | undefined;
  let failureCount = 0;

  function protectedImports(): string[] {
    const modules = new Set<string>(workspaceLeaveGuardRegistry.listAllBlocking().map(entry => entry.contribution.moduleId));
    const ids = new Set<string>();
    if (["map", "map-visuals"].some(id => modules.has(id))) {
      for (const artifact of workspace.importedProjectArtifacts) ids.add(artifact.importId);
    }
    if (["map", "scenario", "conquest", "campaign", "countries"].some(id => modules.has(id))) {
      for (const artifact of workspace.importedScenarioArtifacts) ids.add(artifact.importId);
    }
    if (modules.has("events")) for (const artifact of workspace.importedEventArtifacts) ids.add(artifact.importId);
    if (["gameplay", "resources", "buildings"].some(id => modules.has(id))) ids.add("project-gameplay-rules");
    return [...ids].sort();
  }

  function clearPending(): void {
    pendingState.value = null;
    reviewRequested.value = false;
    conflictReason.value = "";
    lastAttempt = "";
  }

  function adopt(state: ProjectMapResourceState): void {
    baseline = state.fingerprint;
    candidate = "";
    candidateCount = 0;
    clearPending();
  }

  function current(root: string, session: number): boolean {
    return generation === session && workspace.summary?.rootPath === root;
  }

  async function reload(state: ProjectMapResourceState, explicit = false): Promise<void> {
    const root = workspace.summary?.rootPath;
    if (!root || rootKey(state.rootPath) !== rootKey(root) || reloadActive.value || workspace.stagedWriteCount) return;
    const protectedIds = protectedImports();
    const attempt = JSON.stringify([state.fingerprint, workspace.summary?.pendingDeploymentImportIds, protectedIds]);
    if (!explicit && lastAttempt === attempt) return;
    lastAttempt = attempt;
    pendingState.value = state;
    const session = generation;
    reloadActive.value = true;
    try {
      
      
      if (!await workspace.refreshProjectMaps(root, state.fingerprint, protectedIds)) { lastAttempt = ""; return; }
      if (!current(root, session)) return;
      adopt(state);
    } catch (error) {
      if (!current(root, session)) return;
      const code = error && typeof error === "object" && "code" in error ? error.code : "";
      if (code === "MAP_RESOURCES_CHANGED" || code === "REVISION_CONFLICT") {
        candidate = "";
        candidateCount = 0;
        lastAttempt = "";
        return;
      }
      conflictReason.value = commandErrorText(error);
      if (code !== "MAP_REFRESH_CONFLICT") {
        workspace.errorMessage = locale.t("project.map-watch.reload-rejected", { reason: conflictReason.value });
      }
    } finally {
      reloadActive.value = false;
    }
  }

  async function poll(): Promise<void> {
    if (inFlight || reloadActive.value || conflictOpen.value || !workspace.ready
      || workspace.writeInProgress || workspace.stagedWriteCount || workspace.busyAction
      || workspace.backgroundOperationActive || workspace.buildPreparationActive) return;
    const root = workspace.summary?.rootPath;
    if (!root || !isTauriRuntime()) return;
    const session = generation;
    inFlight = true;
    const requestedBaseline = baseline;
    const acknowledgedAtRequest = workspace.acknowledgedProjectMapState;
    try {
      const state = await inspectProjectMapResources(root);
      if (!current(root, session)) return;
      
      if (workspace.writeInProgress || workspace.stagedWriteCount || baseline !== requestedBaseline
        || workspace.acknowledgedProjectMapState !== acknowledgedAtRequest) return;
      failureCount = 0;
      
      
      if (!baseline && !workspace.currentProjectMapArtifact) { adopt(state); return; }
      if (state.fingerprint === baseline) { clearPending(); candidate = ""; return; }
      if (candidate !== state.fingerprint) {
        candidate = state.fingerprint; candidateCount = 1;
        if (settleTimer) clearTimeout(settleTimer);
        settleTimer = setTimeout(() => { settleTimer = undefined; void poll(); }, 150);
        return;
      }
      if (++candidateCount < 2) return;
      if (state.issue) {
        pendingState.value = state;
        conflictReason.value = state.issue;
        return;
      }
      await reload(state);
    } catch (error) {
      if (!current(root, session)) return;
      if (error && typeof error === "object" && "code" in error && error.code === "MAP_RESOURCES_CHANGED") {
        failureCount = 0;
        candidate = ""; candidateCount = 0; return;
      }
      if (++failureCount >= 2) workspace.errorMessage = locale.t("project.map-watch.inspect-failed", { reason: commandErrorText(error) });
    } finally { inFlight = false; }
  }

  async function confirmConflictReload(): Promise<void> {
    if (!pendingState.value || conflictBusy.value) return;
    conflictBusy.value = true;
    try {
      const latest = await inspectProjectMapResources(pendingState.value.rootPath);
      await reload(latest, true);
    } catch (error) {
      conflictReason.value = commandErrorText(error);
    } finally { conflictBusy.value = false; }
  }

  watch([() => workspace.summary?.rootPath, () => workspace.projectSessionGeneration,
    () => workspace.currentProjectMapArtifact?.importId], () => {
    generation += 1;
    const acknowledged = workspace.acknowledgedProjectMapState;
    baseline = acknowledged && workspace.summary && rootKey(acknowledged.rootPath) === rootKey(workspace.summary.rootPath)
      && !acknowledged.issue ? acknowledged.fingerprint : "";
    candidate = "";
    candidateCount = 0;
    clearPending();
    void poll();
  }, { immediate: true });
  watch(() => workspace.acknowledgedProjectMapState, state => {
    if (state && workspace.summary && rootKey(state.rootPath) === rootKey(workspace.summary.rootPath) && !state.issue) adopt(state);
  }, { flush: "sync", immediate: true });
  const wake = (): void => { void poll(); };
  watch([() => workspace.writeInProgress, () => workspace.stagedWriteCount, () => workspace.busyAction,
    () => workspace.backgroundOperationActive, () => workspace.buildPreparationActive], wake);
  onMounted(() => {
    if (!isTauriRuntime()) return;
    pollTimer = setInterval(wake, POLL_INTERVAL_MS);
    window.addEventListener("focus", wake);
    document.addEventListener("visibilitychange", wake);
    wake();
  });
  onBeforeUnmount(() => {
    generation += 1;
    if (pollTimer) clearInterval(pollTimer);
    if (settleTimer) clearTimeout(settleTimer);
    window.removeEventListener("focus", wake);
    document.removeEventListener("visibilitychange", wake);
  });
  return { conflictOpen, hasPendingChange, attentionMessage, conflictBusy, reloadActive, conflictDescription,
    requestConflictReview: () => { if (pendingState.value) reviewRequested.value = true; },
    dismissConflict: () => { if (!conflictBusy.value) reviewRequested.value = false; },
    confirmConflictReload };
}
