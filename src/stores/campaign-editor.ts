import { computed, shallowRef } from "vue";
import { defineStore } from "pinia";

export const useCampaignEditorStore = defineStore("campaign-editor", () => {
  const dirtyViewIds = shallowRef<ReadonlySet<string>>(new Set());
  const anyDraftDirty = computed(() => dirtyViewIds.value.size > 0);
  const presentationDraftDirty = computed(() => isViewDraftDirty("presentation"));

  function setViewDraftDirty(viewId: string, dirty: boolean): void {
    const next = new Set(dirtyViewIds.value);
    if (dirty) next.add(viewId);
    else next.delete(viewId);
    dirtyViewIds.value = next;
  }

  function isViewDraftDirty(viewId: string): boolean {
    return dirtyViewIds.value.has(viewId);
  }

  function setPresentationDraftDirty(value: boolean): void {
    setViewDraftDirty("presentation", value);
  }

  return {
    anyDraftDirty,
    dirtyViewIds,
    isViewDraftDirty,
    presentationDraftDirty,
    setPresentationDraftDirty,
    setViewDraftDirty
  };
});
