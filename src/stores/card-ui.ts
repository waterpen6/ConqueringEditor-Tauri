import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import {
  CARD_UI_ELEMENT_IDS,
  CARD_UI_MAX_ZOOM,
  CARD_UI_MIN_ZOOM,
  CARD_UI_STAT_IDS,
  CARD_UI_ZOOM_STEP,
  cardUiLayoutFingerprint,
  cloneCardUiProject,
  moveCardUiSelection,
  resizeCardUiElement,
  type CardUiElementId,
  type CardUiSelection,
  type CardUiStatId
} from "../features/card-ui/model";
import type {
  CanonicalCardUiElement,
  CanonicalCardUiLayout,
  CanonicalCardUiProject,
  CanonicalCardUiStat,
  CanonicalCardUiTitle
} from "../types/contracts";

const DEFAULT_SELECTION: CardUiSelection = { kind: "element", id: "cardList" };

export const useCardUiStore = defineStore("card-ui", () => {
  const project = shallowRef<CanonicalCardUiProject | null>(null);
  const draft = shallowRef<CanonicalCardUiLayout | null>(null);
  const selection = shallowRef<CardUiSelection>({ ...DEFAULT_SELECTION });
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
    () => Boolean(draft.value) && cardUiLayoutFingerprint(draft.value!) !== baselineFingerprint.value
  );
  const selectedElement = computed(() =>
    draft.value && selection.value.kind === "element"
      ? draft.value.elements[selection.value.id]
      : null
  );
  const selectedTitle = computed(() =>
    draft.value && selection.value.kind === "title" ? draft.value.title : null
  );
  const selectedStat = computed(() =>
    draft.value && selection.value.kind === "stat"
      ? draft.value.stats[selection.value.id]
      : null
  );

  function attachHost(): () => void {
    hostCount += 1;
    let attached = true;
    return () => {
      if (!attached) return;
      attached = false;
      hostCount = Math.max(0, hostCount - 1);
      if (hostCount === 0) resetEphemeral();
    };
  }

  function synchronize(next: CanonicalCardUiProject | null, epoch = historyEpoch): void {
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
    const cloned = cloneCardUiProject(next);
    const nextFingerprint = cardUiLayoutFingerprint(cloned.layout);
    const publishedLayoutChanged =
      Boolean(publishedFingerprint.value) && publishedFingerprint.value !== nextFingerprint;
    project.value = cloned;
    if (historyChanged && publishedLayoutChanged) {
      draft.value = cloneCardUiProject(cloned).layout;
      baselineFingerprint.value = nextFingerprint;
    } else if (pendingLayouts.has(nextFingerprint)) {
      baselineFingerprint.value = nextFingerprint;
    } else if (!draft.value || !dirty.value || publishedLayoutChanged) {
      if (!draft.value || cardUiLayoutFingerprint(draft.value) !== nextFingerprint) {
        draft.value = cloneCardUiProject(cloned).layout;
      }
      baselineFingerprint.value = nextFingerprint;
    }
    publishedFingerprint.value = nextFingerprint;
    ensureSelectionExists();
  }

  function select(next: CardUiSelection): void {
    selection.value = { ...next } as CardUiSelection;
    saveSucceeded.value = false;
  }

  function replaceDraft(next: CanonicalCardUiLayout): void {
    draft.value = next;
    saveSucceeded.value = false;
  }

  function patchElement(
    id: CardUiElementId,
    patch: Partial<Omit<CanonicalCardUiElement, "asset">>
  ): void {
    const layout = cloneDraft();
    if (!layout) return;
    Object.assign(layout.elements[id], patch);
    replaceDraft(layout);
  }

  function patchTitle(patch: Partial<CanonicalCardUiTitle>): void {
    const layout = cloneDraft();
    if (!layout) return;
    Object.assign(layout.title, patch);
    replaceDraft(layout);
  }

  function patchStat(id: CardUiStatId, patch: Partial<CanonicalCardUiStat>): void {
    const layout = cloneDraft();
    if (!layout) return;
    Object.assign(layout.stats[id], patch);
    replaceDraft(layout);
  }

  function setMaterialMode(mode: CanonicalCardUiLayout["materialMode"]): void {
    const layout = cloneDraft();
    if (!layout) return;
    layout.materialMode = mode;
    replaceDraft(layout);
  }

  function moveSelection(deltaX: number, deltaY: number): void {
    if (!draft.value) return;
    replaceDraft(moveCardUiSelection(draft.value, selection.value, deltaX, deltaY));
  }

  function resizeElement(id: CardUiElementId, width: number, height: number): void {
    if (!draft.value) return;
    replaceDraft(resizeCardUiElement(draft.value, id, width, height));
  }

  function resetDraft(): void {
    if (!project.value) return;
    draft.value = cloneCardUiProject(project.value).layout;
    baselineFingerprint.value = cardUiLayoutFingerprint(project.value.layout);
    saveSucceeded.value = false;
  }

  function markSaved(): void {
    if (!project.value) return;
    baselineFingerprint.value = cardUiLayoutFingerprint(project.value.layout);
    publishedFingerprint.value = baselineFingerprint.value;
    saveSucceeded.value = !dirty.value;
  }

  function saveDraft(persist: (layout: CanonicalCardUiLayout) => Promise<boolean>): Promise<boolean> {
    const snapshot = cloneDraft();
    if (!snapshot || !dirty.value) return Promise.resolve(Boolean(snapshot));
    const fingerprint = cardUiLayoutFingerprint(snapshot);
    if (saveInFlight && pendingFingerprint === fingerprint) return saveInFlight;
    pendingFingerprint = fingerprint;
    pendingLayouts.set(fingerprint, (pendingLayouts.get(fingerprint) ?? 0) + 1);
    saving.value = true;
    const epoch = historyEpoch;
    const write = persist(snapshot).then((saved) => {
      if (saved && epoch === historyEpoch) markSaved();
      return saved;
    }).finally(() => {
      const count = (pendingLayouts.get(fingerprint) ?? 1) - 1;
      if (count) pendingLayouts.set(fingerprint, count); else pendingLayouts.delete(fingerprint);
      if (saveInFlight === write) { pendingFingerprint = null; saveInFlight = null; }
      saving.value = pendingLayouts.size > 0;
    });
    saveInFlight = write;
    return write;
  }

  function setZoom(value: number): void {
    const stepped = Math.round(value / CARD_UI_ZOOM_STEP) * CARD_UI_ZOOM_STEP;
    const normalized = Number(stepped.toFixed(2));
    zoom.value = Math.min(CARD_UI_MAX_ZOOM, Math.max(CARD_UI_MIN_ZOOM, normalized));
  }

  function cloneDraft(): CanonicalCardUiLayout | null {
    if (!draft.value) return null;
    return cloneCardUiProject({ initialized: true, layout: draft.value, assets: [] }).layout;
  }

  function ensureSelectionExists(): void {
    if (selection.value.kind === "element" && CARD_UI_ELEMENT_IDS.includes(selection.value.id)) return;
    if (selection.value.kind === "stat" && CARD_UI_STAT_IDS.includes(selection.value.id)) return;
    if (selection.value.kind === "title") return;
    selection.value = { ...DEFAULT_SELECTION };
  }

  function resetEphemeral(): void {
    project.value = null;
    draft.value = null;
    selection.value = { ...DEFAULT_SELECTION };
    baselineFingerprint.value = "";
    publishedFingerprint.value = "";
    zoom.value = 1;
    saveSucceeded.value = false;
  }

  return {
    attachHost,
    dirty,
    draft,
    markSaved,
    moveSelection,
    patchElement,
    patchStat,
    patchTitle,
    project,
    replaceDraft,
    resetDraft,
    saveDraft,
    saving,
    resizeElement,
    saveSucceeded,
    select,
    selectedElement,
    selectedStat,
    selectedTitle,
    selection,
    setMaterialMode,
    setZoom,
    synchronize,
    zoom
  };
});
