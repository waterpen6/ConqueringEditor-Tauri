<script setup lang="ts">
import { Maximize2, X } from "@lucide/vue";
import type { EChartsOption } from "echarts";
import { computed, nextTick, ref } from "vue";
import MapCanvas from "../components/map/MapCanvas.vue";
import type { LocalizableMessage, TranslationParams } from "../i18n/contracts";
import type { ViewportGameScene } from "../rendering/game-scene-render-plan";
import type { ViewportOverlayLayer } from "../rendering/viewport-overlays";
import type { ViewportArea, ViewportPoint } from "../services/viewport-patch";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";
import type {
  CanonicalScenario,
  ImportedMapSummary,
  ScenarioAreaEnableState,
  ViewportLayer
} from "../types/contracts";
import type { HeatAreaDatum, SimulationAnalysisSnapshot } from "./analytics";
import EChartPanel from "./EChartPanel.vue";

const props = defineProps<{
  analysis: SimulationAnalysisSnapshot;
  fallbackOption: EChartsOption;
  scenario: CanonicalScenario | null;
  areaEnableState: ScenarioAreaEnableState | null;
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const hoveredArea = ref<HeatAreaDatum | null>(null);
const expanded = ref(false);
const dialog = ref<HTMLElement | null>(null);
const expandButton = ref<HTMLButtonElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const layers: ViewportLayer[] = ["areas"];

const effectiveMapId = computed(() => props.analysis.mapId ?? props.scenario?.mapId);

const mapSource = computed<{ importId: string; map: ImportedMapSummary } | null>(() => {
  const mapId = effectiveMapId.value;
  if (mapId === undefined) return null;
  const artifacts = [
    ...(workspace.importedArtifact ? [workspace.importedArtifact] : []),
    ...workspace.importedProjectArtifacts.filter(
      (artifact) => artifact.importId !== workspace.importedArtifact?.importId
    )
  ];
  for (const artifact of artifacts) {
    const map = artifact.maps.find((candidate) => candidate.mapId === mapId);
    if (map) return { importId: artifact.importId, map };
  }
  return null;
});

const heatByArea = computed(() => new Map(
  props.analysis.heatAreas.map((area) => [area.areaId, area] as const)
));
const heatSpatialIndex = computed(() => {
  const source = mapSource.value;
  const cellSize = source
    ? Math.max(source.map.gridSize * 6, Math.min(source.map.width, source.map.height) * 0.035)
    : 1;
  const cells = new Map<string, HeatAreaDatum[]>();
  for (const area of props.analysis.heatAreas) {
    const key = heatCellKey(area.x, area.y, cellSize);
    const bucket = cells.get(key);
    if (bucket) bucket.push(area);
    else cells.set(key, [area]);
  }
  return { cellSize, cells };
});

const heatOverlay = computed<readonly ViewportOverlayLayer[]>(() => {
  const rows = props.analysis.heatAreas;
  let maximum = 1;
  for (const row of rows) maximum = Math.max(maximum, heatWeight(row));
  return [{
    id: "simulation-heat",
    order: 90,
    markers: [],
    areaFills: rows
      .filter((area) => heatWeight(area) > 0)
      .map((area) => ({ areaId: area.areaId, rgba: heatColor(heatWeight(area) / maximum) }))
  }];
});

const selectedAreaId = computed(() => hoveredArea.value?.areaId ?? null);
const mapDisplayScale = computed(() => (workspace.mapDisplay?.globalScalePercent ?? 100) / 100);
const gameScene = computed<ViewportGameScene | null>(() => {
  const scenario = props.scenario;
  const source = mapSource.value;
  if (!scenario || !source || scenario.mapId !== source.map.mapId) return null;
  return {
    objectAtlas: null,
    mapObjectScale: null,
    scenario,
    areaEnableState: props.areaEnableState,
    adjacency: null,
    armyDefinitions: workspace.armyDefinitions,
    fogOfWar: null,
    viewerCountryId: null
  };
});
const translate = (key: string, params: TranslationParams = {}, fallback?: string) =>
  locale.t(key, params, fallback);
const localizeMessage = (message: LocalizableMessage) => locale.localizeMessage(message);

function openExpandedPreview(): void {
  expanded.value = true;
  void nextTick(() => closeButton.value?.focus());
}

function closeExpandedPreview(): void {
  if (!expanded.value) return;
  expanded.value = false;
  void nextTick(() => expandButton.value?.focus());
}

function onDialogKeydown(event: KeyboardEvent): void {
  if (!expanded.value) return;
  if (event.key === "Escape") {
    event.preventDefault();
    closeExpandedPreview();
    return;
  }
  if (event.key !== "Tab") return;
  const focusable = dialog.value
    ? [...dialog.value.querySelectorAll<HTMLElement>(
        "button:not([disabled]), [href], [tabindex]:not([tabindex='-1'])"
      )].filter((element) => !element.hasAttribute("aria-hidden"))
    : [];
  const first = focusable[0];
  const last = focusable.at(-1);
  if (!first || !last) return;
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

function onPointerCoordinate(point: ViewportPoint | null): void {
  const source = mapSource.value;
  if (!point || !source) {
    hoveredArea.value = null;
    return;
  }
  const threshold = Math.max(source.map.gridSize * 6, Math.min(source.map.width, source.map.height) * 0.035);
  const index = heatSpatialIndex.value;
  const cellX = Math.floor(point.x / index.cellSize);
  const cellY = Math.floor(point.y / index.cellSize);
  let nearest: HeatAreaDatum | null = null;
  let distance = threshold * threshold;
  for (let offsetY = -1; offsetY <= 1; offsetY += 1) {
    for (let offsetX = -1; offsetX <= 1; offsetX += 1) {
      const bucket = index.cells.get(`${cellX + offsetX}:${cellY + offsetY}`) ?? [];
      for (const area of bucket) {
        const candidate = (area.x - point.x) ** 2 + (area.y - point.y) ** 2;
        if (candidate <= distance) {
          nearest = area;
          distance = candidate;
        }
      }
    }
  }
  hoveredArea.value = nearest;
}

function heatCellKey(x: number, y: number, cellSize: number): string {
  return `${Math.floor(x / cellSize)}:${Math.floor(y / cellSize)}`;
}

function onSelectionChange(area: ViewportArea | null): void {
  hoveredArea.value = area ? heatByArea.value.get(area.id) ?? null : null;
}

function heatWeight(area: HeatAreaDatum): number {
  return area.casualtyValue + area.combatCount * 10 + area.territoryChanges * 20;
}

function heatColor(value: number): number {
  const normalized = Math.max(0, Math.min(1, Math.sqrt(value)));
  const red = Math.round(243 + (124 - 243) * normalized);
  const green = Math.round(211 + (31 - 211) * normalized);
  const blue = Math.round(106 + (40 - 106) * normalized);
  const alpha = Math.round(118 + 92 * normalized);
  return (((red << 24) | (green << 16) | (blue << 8) | alpha) >>> 0);
}
</script>

<template>
  <div v-if="expanded" class="simulation-heat-map-placeholder" aria-hidden="true" />
  <Teleport to="body" :disabled="!expanded">
    <section
      ref="dialog"
      class="simulation-heat-map-surface"
      :class="{ 'simulation-heat-map-surface--expanded': expanded }"
      :role="expanded ? 'dialog' : undefined"
      :aria-modal="expanded ? 'true' : undefined"
      :aria-labelledby="expanded ? 'simulation-heat-map-dialog-title' : undefined"
      @keydown="onDialogKeydown"
    >
      <div v-if="expanded" class="simulation-heat-map-backdrop" aria-hidden="true" @click="closeExpandedPreview" />
      <div class="simulation-heat-map-window">
        <header v-if="expanded" class="simulation-heat-map-dialog-header">
          <h2 id="simulation-heat-map-dialog-title">{{ locale.t("simulation.analysis.heat") }}</h2>
          <button
            ref="closeButton"
            class="icon-button"
            type="button"
            :aria-label="locale.t('simulation.analysis.heat-close')"
            :title="locale.t('simulation.analysis.heat-close')"
            @click="closeExpandedPreview"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <div class="simulation-real-map">
          <MapCanvas
            v-if="mapSource && workspace.summary && gameScene"
            :import-id="mapSource.importId"
            :map="mapSource.map"
            :revision="workspace.summary.revision"
            :map-data-revision="workspace.mapDataRevision(mapSource.map.mapId)"
            :map-visual-revision="workspace.mapVisualRevision(mapSource.map.mapId)"
            :layers="layers"
            :overlays="heatOverlay"
            :selected-area-id="selectedAreaId"
            :display-scale="mapDisplayScale"
            :game-scene="gameScene"
            interaction-mode="navigate"
            interaction-disabled
            continuous-coverage
            :translate="translate"
            :localize-message="localizeMessage"
            @pointer-coordinate="onPointerCoordinate"
            @selection-change="onSelectionChange"
          />
          <EChartPanel
            v-else
            :option="fallbackOption"
            :features="['scatter']"
            :accessible-label="locale.t('simulation.analysis.heat')"
            :height="expanded ? 680 : 360"
          />

          <div v-if="hoveredArea && mapSource" class="simulation-map-tooltip" role="status">
            <strong>{{ locale.t("simulation.analysis.area") }} {{ hoveredArea.areaId }}</strong>
            <span>{{ locale.t("simulation.analysis.combats") }} <b>{{ hoveredArea.combatCount }}</b></span>
            <span>{{ locale.t("simulation.analysis.casualty-value") }} <b>{{ hoveredArea.casualtyValue.toFixed(2) }}</b></span>
            <span>{{ locale.t("simulation.analysis.territory-changes") }} <b>{{ hoveredArea.territoryChanges }}</b></span>
          </div>

          <button
            v-if="!expanded"
            ref="expandButton"
            class="icon-button simulation-heat-map-expand"
            type="button"
            :aria-label="locale.t('simulation.analysis.heat-expand')"
            :title="locale.t('simulation.analysis.heat-expand')"
            @click.stop="openExpandedPreview"
          >
            <Maximize2 :size="18" aria-hidden="true" />
          </button>
        </div>
      </div>
    </section>
  </Teleport>
</template>
