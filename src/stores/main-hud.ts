import { computed, ref, shallowRef, watch } from "vue";
import { defineStore } from "pinia";
import {
  MAIN_HUD_ELEMENT_IDS,
  MAIN_HUD_MAX_ZOOM,
  MAIN_HUD_MIN_ZOOM,
  MAIN_HUD_ZOOM_STEP,
  cloneMainHudProject,
  mainHudLayoutFingerprint,
  mainHudElement,
  migrateLegacyFloatingOverlayLayout,
  moveMainHudElement,
  resizeMainHudElement
} from "../features/main-hud/model";
import { validateMainHudLayoutDraft } from "../features/main-hud/model";
import { useWorkspaceStore } from "./workspace";
import { WORKSPACE_LEAVE_GUARD_API_VERSION, workspaceLeaveGuardRegistry } from "../workspace-leave-guards";
import type {
  CanonicalFloatingOverlaySettings,
  CanonicalMainHudLayout,
  CanonicalMainHudProject,
  CanonicalMainHudRect,
  MainHudElementId,
  MainHudVariantId
} from "../types/contracts";

export const useMainHudStore = defineStore("main-hud", () => {
  const workspace = useWorkspaceStore();
  const project = shallowRef<CanonicalMainHudProject | null>(null);
  const draft = shallowRef<CanonicalMainHudLayout | null>(null);
  const selectedElement = ref<MainHudElementId>("round");
  const selectedVariant = ref<MainHudVariantId>("normal");
  const baselineFingerprint = ref("");
  const publishedFingerprint = ref("");
  const zoom = ref(1);
  const saveSucceeded = ref(false);
  const saving = ref(false);
  let hostCount = 0;
  let pendingFingerprint: string | null = null;
  let saveInFlight: Promise<boolean> | null = null;
  const pendingLayouts = new Map<string, number>();
  let historyEpoch = 0;

  const dirty = computed(
    () => Boolean(draft.value) && mainHudLayoutFingerprint(draft.value!) !== baselineFingerprint.value
  );
  const selected = computed(() => draft.value
    ? mainHudElement(draft.value, selectedElement.value)
    : null);
  const selectedRect = computed(
    () => selected.value?.layouts[selectedVariant.value] ?? null
  );

  function attachHost(): () => void {
    hostCount += 1;
    let attached = true;
    return () => {
      if (!attached) return;
      attached = false;
      hostCount = Math.max(0, hostCount - 1);
      if (hostCount === 0 && !dirty.value && !saving.value) resetEphemeral();
    };
  }

  function synchronize(next: CanonicalMainHudProject | null, epoch = historyEpoch): void {
    const historyChanged = epoch !== historyEpoch;
    historyEpoch = epoch;
    if (historyChanged) { pendingFingerprint = null; saveInFlight = null; }
    if (!next) {
      project.value = null;
      draft.value = null;
      baselineFingerprint.value = "";
      publishedFingerprint.value = "";
      saveSucceeded.value = false;
      return;
    }
    const cloned = cloneMainHudProject(next);
    cloned.layout = migrateLegacyFloatingOverlayLayout(cloned.layout);
    const fingerprint = mainHudLayoutFingerprint(cloned.layout);
    const publishedChanged = Boolean(publishedFingerprint.value)
      && publishedFingerprint.value !== fingerprint;
    project.value = cloned;
    if (historyChanged && publishedChanged) {
      draft.value = cloneMainHudProject(cloned).layout;
      baselineFingerprint.value = fingerprint;
    } else if (pendingLayouts.has(fingerprint)) {
      baselineFingerprint.value = fingerprint;
    } else if (saving.value && draft.value) {
      baselineFingerprint.value = fingerprint;
    } else if (!draft.value || !dirty.value || publishedChanged) {
      if (!draft.value || mainHudLayoutFingerprint(draft.value) !== fingerprint) {
        draft.value = cloneMainHudProject(cloned).layout;
      }
      baselineFingerprint.value = fingerprint;
    }
    publishedFingerprint.value = fingerprint;
    if (!MAIN_HUD_ELEMENT_IDS.some((id) => id === selectedElement.value)) selectedElement.value = "round";
  }

  function replaceDraft(next: CanonicalMainHudLayout): void {
    draft.value = next;
    saveSucceeded.value = false;
  }

  function patchSelectedRect(patch: Partial<CanonicalMainHudRect>): void {
    const layout = cloneDraft();
    if (!layout) return;
    Object.assign(
      mainHudElement(layout, selectedElement.value).layouts[selectedVariant.value],
      patch
    );
    replaceDraft(layout);
  }

  function setVisible(visible: boolean): void {
    const layout = cloneDraft();
    if (!layout) return;
    mainHudElement(layout, selectedElement.value).visible = visible;
    replaceDraft(layout);
  }

  function setFloatingOverlayOption(
    option: keyof CanonicalFloatingOverlaySettings,
    enabled: boolean
  ): void {
    const layout = cloneDraft();
    if (!layout) return;
    layout.floatingOverlay[option] = enabled;
    replaceDraft(layout);
  }

  function setAllFloatingOverlayOptions(enabled: boolean): void {
    const layout = cloneDraft();
    if (!layout) return;
    layout.floatingOverlay = {
      autoPlay: enabled,
      diplomacy: enabled,
      warEvent: enabled,
      situation: enabled,
      llmJournal: enabled
    };
    replaceDraft(layout);
  }

  function moveSelected(deltaX: number, deltaY: number): void {
    if (!draft.value) return;
    replaceDraft(moveMainHudElement(
      draft.value,
      selectedElement.value,
      selectedVariant.value,
      deltaX,
      deltaY
    ));
  }

  function resizeSelected(width: number, height: number): void {
    if (!draft.value) return;
    replaceDraft(resizeMainHudElement(
      draft.value,
      selectedElement.value,
      selectedVariant.value,
      width,
      height
    ));
  }

  function resetDraft(): void {
    if (!project.value) return;
    draft.value = cloneMainHudProject(project.value).layout;
    baselineFingerprint.value = mainHudLayoutFingerprint(project.value.layout);
    saveSucceeded.value = false;
  }

  function markSaved(): void {
    if (!project.value) return;
    baselineFingerprint.value = mainHudLayoutFingerprint(project.value.layout);
    publishedFingerprint.value = baselineFingerprint.value;
    saveSucceeded.value = !dirty.value;
  }

  function saveDraft(persist: (layout: CanonicalMainHudLayout) => Promise<boolean>): Promise<boolean> {
    const snapshot = cloneDraft();
    if (!snapshot || !dirty.value) return Promise.resolve(Boolean(snapshot));
    const fingerprint = mainHudLayoutFingerprint(snapshot);
    if (saveInFlight && pendingFingerprint === fingerprint) return saveInFlight;
    pendingFingerprint = fingerprint;
    pendingLayouts.set(fingerprint, (pendingLayouts.get(fingerprint) ?? 0) + 1);
    saving.value = true;
    const epoch = historyEpoch;
    const session = workspace.projectSessionGeneration;
    const write = persist(snapshot).then((saved) => {
      if (saved && epoch === historyEpoch && session === workspace.projectSessionGeneration) markSaved();
      return saved;
    }).finally(() => {
      if (session !== workspace.projectSessionGeneration) return;
      const count = (pendingLayouts.get(fingerprint) ?? 1) - 1;
      if (count) pendingLayouts.set(fingerprint, count); else pendingLayouts.delete(fingerprint);
      if (saveInFlight === write) { pendingFingerprint = null; saveInFlight = null; }
      saving.value = pendingLayouts.size > 0;
    });
    saveInFlight = write;
    return write;
  }

  function setZoom(value: number): void {
    const stepped = Math.round(value / MAIN_HUD_ZOOM_STEP) * MAIN_HUD_ZOOM_STEP;
    zoom.value = Math.min(
      MAIN_HUD_MAX_ZOOM,
      Math.max(MAIN_HUD_MIN_ZOOM, Number(stepped.toFixed(2)))
    );
  }

  function cloneDraft(): CanonicalMainHudLayout | null {
    if (!draft.value) return null;
    return cloneMainHudProject({ initialized: true, layout: draft.value, assets: [] }).layout;
  }

  function resetEphemeral(): void {
    project.value = null;
    draft.value = null;
    selectedElement.value = "round";
    selectedVariant.value = "normal";
    baselineFingerprint.value = "";
    publishedFingerprint.value = "";
    zoom.value = 1;
    saveSucceeded.value = false;
  }

  watch(() => workspace.projectSessionGeneration, () => {
    pendingLayouts.clear(); pendingFingerprint = null; saveInFlight = null; saving.value = false;
    resetEphemeral();
  }, { flush: 'sync' });
  watch([() => workspace.mainHud, () => workspace.displayHistoryEpoch], ([value]) => {
    if (hostCount || dirty.value || saving.value) synchronize(value, workspace.displayHistoryEpoch);
  }, { flush: 'sync' });
  workspaceLeaveGuardRegistry.replace({ apiVersion: WORKSPACE_LEAVE_GUARD_API_VERSION,
    id: 'main-hud.retained-layout', moduleId: 'interface', label: '界面布局',
    description: '界面布局尚未保存，草稿已保留。', isBlocking: () => dirty.value,
    canSave: () => Boolean(draft.value) && !validateMainHudLayoutDraft(draft.value!).length,
    saveWhileEditing: true, save: () => saveDraft(workspace.replaceMainHudLayout), discard: resetDraft
  }, 'store:main-hud');

  return {
    attachHost,
    dirty,
    draft,
    markSaved,
    moveSelected,
    patchSelectedRect,
    project,
    replaceDraft,
    resetDraft,
    saveDraft,
    saving,
    resizeSelected,
    saveSucceeded,
    selected,
    selectedElement,
    selectedRect,
    selectedVariant,
    setAllFloatingOverlayOptions,
    setFloatingOverlayOption,
    setVisible,
    setZoom,
    synchronize,
    zoom
  };
});
