import { nextTick, onBeforeUnmount, watch } from "vue";
import { isTauriRuntime } from "../services/tauri-client";
import { useWorkspaceStore } from "../stores/workspace";
import { useAutoSaveStore } from "../stores/autosave";
import { useGlobalAssetLibraryStore } from "../stores/global-asset-library";
import { workspaceLeaveGuardRegistry } from "../workspace-leave-guards";
import { applicationCloseController } from "../application-lifecycle";
import { appLogger } from "../services/app-logger";

export function useWorkspaceAutosave(): void {
  const workspace = useWorkspaceStore();
  const status = useAutoSaveStore();
  const globalLibrary = useGlobalAssetLibraryStore();
  status.initialize();
  let timer: ReturnType<typeof setTimeout> | null = null;
  let stopped = false;
  let saving = false;
  let savingDrafts = false;
  let composing = false;
  let editGeneration = 0;
  let failureCount = 0;
  let lastFailure = "";
  let failedState = "";
  let modeSwitchSavePending = false;
  const stateKey = () => JSON.stringify([workspace.projectSessionGeneration, workspace.summary?.revision,
    workspace.stagedEditRevision, workspaceLeaveGuardRegistry.revision.value]);
  let focusIntentGeneration = 0;
  let lastInteractionAt = 0;
  const activePointers = new Set<number>();
  const schedule = (delay = status.delaySeconds * 1_000) => {
    if (timer) clearTimeout(timer);
    timer = null;
    if (!stopped && status.enabled) timer = setTimeout(() => void save(), delay);
  };
  async function save() {
    timer = null;
    if (stopped || !status.enabled || composing || activePointers.size || applicationCloseController.saving.value
      || applicationCloseController.discarding.value || applicationCloseController.closing.value
      || !isTauriRuntime() || !workspace.ready || !workspace.summary) return;
    if (failedState !== stateKey()) { failureCount = 0; failedState = ""; }
    if (failureCount >= 3) return;
    const remainingIdleTime = status.delaySeconds * 1_000 - (Date.now() - lastInteractionAt);
    if (!modeSwitchSavePending && remainingIdleTime > 0) { schedule(remainingIdleTime); return; }
    const blockers = workspaceLeaveGuardRegistry.listAllBlocking();
    if (!workspace.summary.dirty && !blockers.length && !workspace.summary.pendingDeploymentImportIds.length && !globalLibrary.stagedWriteCount) {
      modeSwitchSavePending = false;
      return;
    }
    if (workspace.busyAction || (workspace.backgroundOperationActive && !workspace.buildOperationActive)
      || workspace.buildPreparationActive) { schedule(500); return; }
    const focused = document.activeElement;
    const editing = Boolean(focused instanceof Element && focused.closest(
      "input, textarea, select, [contenteditable='true'], [role='spinbutton'], [role='slider']"
    ));
    
    const eligible = blockers.some(item => item.contribution.save && !item.evaluationError
      && item.contribution.canSave?.() !== false && (!editing || item.contribution.saveWhileEditing));
    if (workspace.buildOperationActive && !workspace.summary.dirty && !eligible) return;
    if (saving || workspace.writeInProgress) {
      
      
      const sourceRoot = workspace.summary.rootPath;
      const sourceSession = workspace.projectSessionGeneration;
      const isCurrent = () => !applicationCloseController.discarding.value && !applicationCloseController.closing.value
        && workspace.summary?.rootPath === sourceRoot && workspace.projectSessionGeneration === sourceSession;
      if (eligible && !savingDrafts) {
        savingDrafts = true;
        void workspaceLeaveGuardRegistry.saveBlocking({ background: true, editing, isCurrent })
        .catch(error => {
          if (!isCurrent()) return;
          const message = error instanceof Error ? error.message : String(error);
          if (lastFailure !== message) appLogger.error("workspace.autosave", "后台草稿保存等待下次重试", error);
          lastFailure = message;
          failedState = stateKey();
          failureCount += 1;
          if (failureCount >= 3) status.markError(message, null);
        }).finally(() => { savingDrafts = false; });
      }
      schedule(500);
      return;
    }
    if (!workspace.summary.dirty && !eligible && !globalLibrary.stagedWriteCount && (editing || !workspace.summary.pendingDeploymentImportIds.length)) {
      modeSwitchSavePending = false;
      return;
    }
    saving = true;
    const generation = editGeneration;
    const root = workspace.summary.rootPath;
    const session = workspace.projectSessionGeneration;
    const isCurrent = () => !stopped && workspace.summary?.rootPath === root && workspace.projectSessionGeneration === session;
    const focusGeneration = focusIntentGeneration;
    const textInput = focused instanceof HTMLInputElement || focused instanceof HTMLTextAreaElement
      ? focused : null;
    const selection = textInput ? [textInput.selectionStart, textInput.selectionEnd] as const : null;
    const previousReceipt = workspace.lastCheckpointReceipt;
    try {
      if (globalLibrary.stagedWriteCount && !await globalLibrary.flush()) {
        status.markError(globalLibrary.writeError?.message || "素材库未能保存，修改已保留。", null);
        return;
      }
      if (applicationCloseController.discarding.value || applicationCloseController.closing.value) return;
      const saved = await workspace.saveCheckpoint({ includeDrafts: eligible, background: true, editing, allowIncompleteHistory: true });
      if (!isCurrent() || !status.enabled) return;
      if (saved) {
        modeSwitchSavePending = false;
        failureCount = 0;
        lastFailure = "";
        failedState = "";
        const receipt = workspace.lastCheckpointReceipt;
        const hasDrafts = workspaceLeaveGuardRegistry.listAllBlocking().length > 0;
        if (hasDrafts || workspace.summary?.dirty || workspace.stagedWriteCount || globalLibrary.stagedWriteCount) status.markIdle();
        else if (receipt && receipt !== previousReceipt) status.markSaved(receipt.savedAtUnixMs);
        else if (status.status === "saving") status.markIdle();
        const active = document.activeElement;
        const stillEditing = active instanceof Element && Boolean(active.closest(
          "input, textarea, select, [contenteditable='true'], [role='spinbutton'], [role='slider']"
        ));
        if (!applicationCloseController.discarding.value && !applicationCloseController.closing.value
          && !workspace.buildOperationActive && !stillEditing && !activePointers.size && !composing
          && !hasDrafts && !workspace.stagedWriteCount && !workspace.summary?.dirty) {
          if (!await workspace.syncPendingResources() && isCurrent() && !workspace.resourceSyncError) schedule(1_500);
        }
      }
      else if (workspace.checkpointError) {
        if (workspace.stagedValidationBlocked && workspace.checkpointError === workspace.stagedWriteError
          && generation === editGeneration) {
          failedState = stateKey();
          failureCount = 3;
          status.markError(workspace.checkpointError, null);
          return;
        }
        failureCount += 1;
        failedState = stateKey();
        if (lastFailure !== workspace.checkpointError) appLogger.warn("workspace.autosave", "后台检查点保留草稿并等待重试", { reason: workspace.checkpointError });
        lastFailure = workspace.checkpointError;
        const delay = Math.min(30_000, 1_500 * 2 ** Math.min(failureCount - 1, 5));
        if (failureCount < 3) {
          status.markWaiting(Date.now() + delay);
          schedule(delay);
        } else status.markError(workspace.checkpointError, null);
      } else {
        schedule();
      }
    } finally {
      saving = false;
      await nextTick();
      if (!stopped && textInput?.isConnected && !textInput.disabled
        && focusGeneration === focusIntentGeneration
        && isCurrent()
        && document.activeElement === document.body) {
        textInput.focus({ preventScroll: true });
        if (selection?.[0] !== null && selection?.[0] !== undefined && selection[1] !== null) {
          textInput.setSelectionRange(selection[0], selection[1]);
        }
      }
      if (isCurrent() && generation !== editGeneration && failureCount < 3) schedule();
    }
  }
  const stop = watch(() => [status.enabled, status.delaySeconds, workspace.stagedEditRevision, globalLibrary.stagedWriteCount,
    workspace.summary?.rootPath, workspace.summary?.revision, workspace.summary?.dirty,
    applicationCloseController.saving.value,
    applicationCloseController.discarding.value,
    workspace.buildOperationActive,
    workspace.summary?.pendingDeploymentImportIds.join(","),
    workspaceLeaveGuardRegistry.revision.value,
    ...workspaceLeaveGuardRegistry.blockingDrafts.value.map((item) => item.contribution.id)],
    (next, previous) => {
      editGeneration += 1;
      if (!status.enabled) { modeSwitchSavePending = false; status.markDisabled(); }
      else if (previous?.[0] === false && next[0] === true) {
        modeSwitchSavePending = true;
        failureCount = 0;
        failedState = "";
      }
      schedule(modeSwitchSavePending ? 0 : undefined);
    }, { immediate: true });
  const edited = (event?: Event) => {
    if (!event || event.type !== 'focusout') { failedState = ""; failureCount = 0; }
    editGeneration += 1; lastInteractionAt = Date.now(); schedule(modeSwitchSavePending ? 0 : undefined);
  };
  const compositionStart = () => { composing = true; if (timer) clearTimeout(timer); };
  const compositionEnd = () => { composing = false; edited(); };
  const focusIntentChanged = () => { focusIntentGeneration += 1; };
  const pointerDown = (event: PointerEvent) => {
    focusIntentChanged();
    lastInteractionAt = Date.now();
    activePointers.add(event.pointerId);
    if (timer) clearTimeout(timer);
  };
  const pointerUp = (event: PointerEvent) => {
    if (activePointers.delete(event.pointerId) && !activePointers.size) {
      schedule(modeSwitchSavePending ? 0 : Math.max(0, status.delaySeconds * 1_000 - (Date.now() - lastInteractionAt)));
    }
  };
  const windowBlur = () => { activePointers.clear(); schedule(); };
  const focusKeydown = (event: KeyboardEvent) => {
    if (event.key === "Tab" || event.key === "Escape") focusIntentChanged();
  };
  const events = ["input", "change", "focusout"] as const;
  for (const event of events) document.addEventListener(event, edited, true);
  document.addEventListener("compositionstart", compositionStart, true);
  document.addEventListener("compositionend", compositionEnd, true);
  document.addEventListener("pointerdown", pointerDown, true);
  document.addEventListener("pointerup", pointerUp, true);
  document.addEventListener("pointercancel", pointerUp, true);
  window.addEventListener("blur", windowBlur);
  document.addEventListener("focusin", focusIntentChanged, true);
  document.addEventListener("keydown", focusKeydown, true);
  onBeforeUnmount(() => {
    stopped = true;
    stop();
    if (timer) clearTimeout(timer);
    for (const event of events) document.removeEventListener(event, edited, true);
    document.removeEventListener("compositionstart", compositionStart, true);
    document.removeEventListener("compositionend", compositionEnd, true);
    document.removeEventListener("pointerdown", pointerDown, true);
    document.removeEventListener("pointerup", pointerUp, true);
    document.removeEventListener("pointercancel", pointerUp, true);
    window.removeEventListener("blur", windowBlur);
    document.removeEventListener("focusin", focusIntentChanged, true);
    document.removeEventListener("keydown", focusKeydown, true);
  });
}
