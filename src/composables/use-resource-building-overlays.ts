import { computed, onScopeDispose, ref, shallowRef, watch, type Ref } from 'vue';
import { useWorkspaceStore } from '../stores/workspace';
import type { CanonicalScenario, CanonicalMapObjectScaleProject } from '../types/contracts';
import type { ViewportOverlayLayer, ViewportOverlayMarker } from '../rendering/viewport-overlays';
import { loadCachedImagePreview, loadManagedImagePreview } from './use-managed-image-preview';
import type { PreviewImageLease } from '../services/decoded-preview-image';
import defaultIcon from '../assets/resource-building-default.png';
import { activeResourceBuildings, resourceBuildingLayoutIds } from '../features/gameplay/scenario-buildings';
import { resourceBuildingIcon } from '../features/gameplay/building-level';

export function useResourceBuildingOverlays(scenario: Ref<CanonicalScenario | null>, enabledAreas: () => readonly boolean[] | undefined, objectScale?: () => CanonicalMapObjectScaleProject | null | undefined) {
  const workspace = useWorkspaceStore();
  const images = shallowRef(new Map<string, { image: HTMLImageElement; lease: PreviewImageLease }>());
  const errors = shallowRef<string[]>([]);
  const retryRevision = ref(0);
  function retry() { retryRevision.value++; }
  const rules = computed(() => workspace.gameplayRules?.scenarios?.find(s => s.file === scenario.value?.fileName));
  const buildings = computed(() => (workspace.gameplayRules?.buildings ?? []).filter(b => rules.value?.enabledResources?.includes(b.resource)));
  const definitions = computed(() => new Map(buildings.value.map(b => [b.id, b])));
  const layoutIds = computed(() => resourceBuildingLayoutIds(workspace.gameplayRules, scenario.value?.fileName));
  const states = computed(() => [...activeResourceBuildings(workspace.gameplayRules, rules.value).values()]
    .map(value => value.state).filter(state => enabledAreas()?.[state.areaId] !== false));
  const areaIds = computed(() => new Set(states.value.map(state => state.areaId)));
  const iconName = (id: string, level: number) => {
    const building = definitions.value.get(id);
    return building ? resourceBuildingIcon(building, workspace.gameplayRules?.resources, level) : '';
  };
  const names = computed(() => [...new Set(states.value.map(b => iconName(b.building, b.level)))].sort());
  const pending = computed(() => names.value.some(name => !images.value.has(name)));
  let controller: AbortController | null = null;
  let imageSession = -1;
  function clear() { for (const value of images.value.values()) value.lease.release(); images.value = new Map(); }
  watch(() => JSON.stringify([workspace.projectSessionGeneration, names.value, retryRevision.value]), async () => {
    controller?.abort(); const request = new AbortController(); controller = request;
    if (imageSession !== workspace.projectSessionGeneration) { clear(); imageSession = workspace.projectSessionGeneration; }
    const kept = new Map(images.value);
    for (const [name, value] of kept) if (!names.value.includes(name)) { value.lease.release(); kept.delete(name); }
    images.value = kept; errors.value = [];
    const revision = workspace.summary?.revision;
    if (revision === undefined) return;
    for (const name of names.value) {
      if (request.signal.aborted) return;
      if (images.value.has(name)) continue;
      let lease: PreviewImageLease | undefined;
      try {
        const content = await (name ? loadManagedImagePreview(revision, { resourceId: 'project-gameplay-rules', selector: { icon: name } }, request.signal)
          : loadCachedImagePreview('builtin-resource-building', async () => {
            const response = await fetch(defaultIcon, { signal: request.signal });
            if (!response.ok) throw new Error('默认建筑图标读取失败');
            return { buffer: await response.arrayBuffer(), mimeType: 'image/png' };
          }, request.signal, () => !request.signal.aborted));
        if (request.signal.aborted) return;
        lease = content.image!.acquire(); if (lease.ready) await lease.ready;
        const image = new Image(); image.src = lease.url; await image.decode();
        if (request.signal.aborted) { lease.release(); return; }
        images.value = new Map(images.value).set(name, { image, lease });
      } catch (cause) {
        lease?.release(); if (request.signal.aborted) return;
        errors.value = [...errors.value, `建筑图标加载失败：${cause instanceof Error ? cause.message : String(cause)}`];
      }
    }
  }, { immediate: true });
  onScopeDispose(() => { controller?.abort(); clear(); });
  const layoutMarkers = computed<ViewportOverlayMarker[]>(() => {
    const atlas = workspace.countryVisuals?.atlases.find(a => a.descriptorFile === 'army_hd.xml');
    const settings = objectScale?.() ?? workspace.mapObjectScale;
    const scale = (settings?.constructionScalePercent ?? settings?.buildingScalePercent ?? 100) / 100 * 0.5;
    const markers: ViewportOverlayMarker[] = states.value.flatMap(state => {
      const building = definitions.value.get(state.building)!;
      const reference = atlas?.sprites.find(s => s.name === `buildmark_city_${Math.min(4, state.level)}.png`);
      return [{ id: `resource-${state.areaId}-${building.id}`, areaId: state.areaId, anchor: 'construction',
        shape: 'square', tone: 'brass', label: building.name, buildingLevel: state.level,
        offsetX: ((reference?.width ?? 81) / 2 - (reference?.referenceX ?? 40.5)) * scale,
        offsetY: ((reference?.height ?? 91) / 2 - (reference?.referenceY ?? 45.5)) * scale,
        interiorGrid: { index: 0, count: 1 },
        width: (reference?.width ?? 81) * scale, height: (reference?.height ?? 91) * scale, rotation: 0, opacity: 1, scaleWithWorld: true }];
    });
    return markers;
  });
  const layer = computed<ViewportOverlayLayer>(() => {
    const markers = layoutMarkers.value.flatMap((marker, index) => {
      const state = states.value[index]!;
      const loaded = images.value.get(iconName(state.building, state.level));
      return loaded ? [{ ...marker, imageUrl: loaded.lease.url, imageSource: loaded.image }] : [];
    });
    return { id: 'scenario-resource-buildings', order: 200, markers };
  });
  return { layer, layoutMarkers, layoutIds, errors, areaIds, pending, retry };
}
