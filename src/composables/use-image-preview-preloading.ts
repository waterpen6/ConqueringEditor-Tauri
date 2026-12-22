import { computed, watch } from "vue";
import { resolveCardVisualPreview } from "../features/cards/visual-preview";
import { resolveArmyVisualTarget } from "../features/country-visuals/model";
import { resourcePreviewVersion, stablePreviewJson } from "../services/preview-revisions";
import { isTauriRuntime } from "../services/tauri-client";
import { useWorkspaceStore } from "../stores/workspace";
import { useResourcePolicyStore } from "../stores/resource-policy";
import type { ManagedImagePreviewPayload } from "../types/contracts";
import { prefetchManagedImagePreviews } from "./use-managed-image-preview";

 
export function useImagePreviewPreloading(): void {
  const workspace = useWorkspaceStore();
  const resourcePolicy = useResourcePolicyStore();
  const requests = computed(() => {
    const buckets: Map<string, ManagedImagePreviewPayload<object>>[] = [];
    let result = new Map<string, ManagedImagePreviewPayload<object>>();
    const nextBucket = (): void => { buckets.push(result); result = new Map(); };
    const add = (request: ManagedImagePreviewPayload<object> | null): void => {
      if (request) result.set(stablePreviewJson(request), request);
    };
    const atlases = workspace.countryVisuals?.atlases ?? [];
    const cardAtlas = atlases.find((atlas) => atlas.descriptorFile === "cardtex_hd.xml") ?? null;
    for (const group of workspace.cardDefinitions?.groups ?? []) {
      for (const definition of group.definitions) {
        if (result.size >= 96) break;
        const visual = resolveCardVisualPreview(definition, cardAtlas);
        add(visual.request);
      }
    }
    nextBucket();
    const armyAtlas = atlases.find((atlas) => atlas.descriptorFile === "army_hd.xml") ?? null;
    for (const group of workspace.armyDefinitions?.groups ?? []) {
      for (const definition of group.definitions) {
        if (result.size >= 128) break;
        const target = resolveArmyVisualTarget(armyAtlas, definition.armyType, group.countryId, definition.attributes.sprite);
        if (target) add({ resourceId: "project-country-visuals", selector: {
          descriptorFile: "army_hd.xml", spriteName: target.templateSpriteName ?? target.spriteName
        } });
      }
    }
    nextBucket();
    const flagAtlas = atlases.find((atlas) => atlas.descriptorFile === "flag_hd.xml");
    for (const sprite of flagAtlas?.sprites.slice(0, 64) ?? []) {
      add({ resourceId: "project-country-visuals", selector: { descriptorFile: flagAtlas!.descriptorFile, spriteName: sprite.name } });
    }
    nextBucket();
    for (const portrait of workspace.generalPortraits?.portraits.slice(0, 16) ?? []) {
      if (portrait.resolvedFileName) add({ resourceId: "project-general-portraits", selector: { name: portrait.name } });
    }
    nextBucket();
    for (const item of workspace.assetLibrary?.items.filter((item) => item.kind === "image").slice(0, 16) ?? []) {
      add({ resourceId: "project-asset-library", selector: { assetId: item.id } });
    }
    nextBucket();
    const queues = buckets.map(bucket => [...bucket.values()]);
    const interleaved: ManagedImagePreviewPayload<object>[] = [];
    for (let index = 0; index < Math.max(0, ...queues.map(queue => queue.length)); index++) {
      for (const queue of queues) if (queue[index]) interleaved.push(queue[index]!);
    }
    return interleaved;
  });
  watch(() => {
    const revision = workspace.summary?.revision;
    if (revision === undefined || !isTauriRuntime() || resourcePolicy.memoryPressureActive || resourcePolicy.mode === "economy") return "";
    return requests.value.map((request) => `${resourcePreviewVersion(request.resourceId, revision)}:${stablePreviewJson(request)}`).join("|");
  }, (key, _, onCleanup) => {
    if (!key) return;
    const controller = new AbortController();
    const revision = workspace.summary!.revision;
    const current = requests.value;
    const timer = window.setTimeout(() => {
      void prefetchManagedImagePreviews(revision, current, controller.signal);
    }, 100);
    onCleanup(() => {
      window.clearTimeout(timer);
      controller.abort();
    });
  }, { immediate: true, flush: "post" });
}
