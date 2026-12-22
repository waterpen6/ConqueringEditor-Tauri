import { shallowRef, watch } from 'vue';
import { queryMapObjectLayout } from '../services/tauri-client';
import { decodeViewportPatch, type ViewportPatch } from '../services/viewport-patch';
import { buildGameSceneRenderPlan, prepareGameSceneLayout, type ViewportGameScene } from '../rendering/game-scene-render-plan';
import { useMapObjectTuning } from './use-map-object-tuning';
import type { ImportedMapSummary } from '../types/contracts';

export function useMapTuningCatalog(input: {
  enabled: () => boolean; importId: () => string; map: () => ImportedMapSummary;
  revision: () => number; dataRevision: () => number; scene: () => ViewportGameScene | null | undefined;
}) {
  const session = useMapObjectTuning();
  if (!session) return;
  const metadata = shallowRef<ViewportPatch | null>(null);
  watch([input.enabled, input.importId, () => input.map().mapId, input.dataRevision, session.catalogRetry],
    async (_, __, onCleanup) => {
      let current = true;
      onCleanup(() => { current = false; });
      metadata.value = null; session.catalogTargets.value = []; session.catalogReady.value = false; session.catalogError.value = '';
      if (!input.enabled()) return;
      const map = input.map(), importId = input.importId();
      for (let attempt = 0; attempt < 2 && current; attempt++) {
        try {
          const revision = input.revision();
          const response = await queryMapObjectLayout({ importId, mapId: map.mapId, revision,
            left: 0, top: 0, right: map.width, bottom: map.height, zoom: 1, layers: ['anchors'] });
          if (!current) return;
          const patch = decodeViewportPatch(response.buffer, { operationId: response.operationId, revision, mapId: map.mapId, objectLayoutOnly: true });
          if (patch.mapWidth !== map.width || patch.mapHeight !== map.height || patch.gridSize !== map.gridSize) throw new Error('全图对象数据与当前地图尺寸不一致');
          metadata.value = patch;
          return;
        } catch (cause) {
          if (!current) return;
          if (attempt === 0 && typeof cause === 'object' && cause !== null && 'code' in cause && cause.code === 'REVISION_CONFLICT') {
            await new Promise<void>(resolve => setTimeout(resolve, 100));
            continue;
          }
          session.catalogError.value = cause instanceof Error ? cause.message : String((cause as { message?: unknown })?.message ?? cause);
          return;
        }
      }
    }, { immediate: true });
  watch([metadata, () => input.scene()?.scenario, () => input.scene()?.objectAtlas, () => input.scene()?.flagAtlas,
    () => input.scene()?.armyDefinitions, () => input.scene()?.areaEnableState, () => input.scene()?.areaProperties,
    () => input.scene()?.terrainOverrides, () => input.scene()?.resourceBuildingMarkers, () => input.scene()?.resourceBuildingIds,
    () => input.scene()?.objectLayoutRevision, () => input.scene()?.visualResourceError,
    () => input.scene()?.mapObjectScale?.armyScalePercent, () => input.scene()?.mapObjectScale?.buildingScalePercent,
    () => input.scene()?.mapObjectScale?.constructionScalePercent, () => input.scene()?.mapObjectScale?.flagScalePercent,
    () => input.scene()?.mapObjectScale?.flagsOnlyWithArmies], async (_, __, onCleanup) => {
    const patch = metadata.value, scene = input.scene();
    const controller = new AbortController();
    onCleanup(() => controller.abort());
    session.catalogReady.value = false;
    if (!patch || !scene || !input.enabled()) return;
    try {
      if (scene.visualResourceError) throw new Error(scene.visualResourceError);
      
      
      const baseline = { ...scene, hiddenObjectKinds: [], mapObjectScale: scene.mapObjectScale ? { ...scene.mapObjectScale, placements: {} } : scene.mapObjectScale };
      await prepareGameSceneLayout(patch, baseline, controller.signal);
      if (controller.signal.aborted) return;
      const targets = new Map((buildGameSceneRenderPlan(patch, baseline, null).tuningTargets ?? []).map(target => [target.key, target]));
      const areas = scene.scenario?.areas ?? {};
      const depth = Math.max(0, ...Object.values(areas).map(area => area.armies.length));
      for (let layer = 1; layer < depth; layer++) {
        const rest = Object.fromEntries(Object.entries(areas).filter(([, area]) => area.armies.length > layer)
          .map(([id, area]) => [id, { ...area, armies: [area.armies[layer]!, ...area.armies.filter((_, index) => index !== layer)] }]));
        const subset = { ...patch, areas: new Map([...patch.areas].filter(([id]) => rest[id])) };
        const plan = buildGameSceneRenderPlan(subset, { ...baseline, scenario: { ...scene.scenario!, areas: rest } }, null);
        for (const target of plan.tuningTargets ?? []) if (target.kind === 'model' || target.kind === 'health') targets.set(target.key, target);
        await new Promise<void>(resolve => setTimeout(resolve, 0));
        if (controller.signal.aborted) return;
      }
      session.catalogTargets.value = [...targets.values()]; session.catalogReady.value = true; session.catalogError.value = '';
    } catch (cause) {
      if (!controller.signal.aborted) session.catalogError.value = cause instanceof Error ? cause.message : String(cause);
    }
  }, { immediate: true });
}
