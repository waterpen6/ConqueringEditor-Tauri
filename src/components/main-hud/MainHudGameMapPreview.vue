<script setup lang="ts">
import { computed } from "vue";
import { resourceBuildingLayoutIds } from "../../features/gameplay/scenario-buildings";
import type { ViewportGameScene } from "../../rendering/game-scene-render-plan";
import type { ViewportOverlayLayer } from "../../rendering/viewport-overlays";
import {
  SCENARIO_CLOSED_AREA_RGBA,
  SCENARIO_NEUTRAL_AREA_RGBA,
  SCENARIO_TRANSPARENT_AREA_RGBA,
  scenarioCountryRgba
} from "../../rendering/scenario-visuals";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalScenario, ViewportLayer } from "../../types/contracts";
import MapBackgroundThumbnail from "../map/MapBackgroundThumbnail.vue";
import MapCanvas from "../map/MapCanvas.vue";

const props = defineProps<{
  importId: string;
  mapId: number;
  revision?: number;
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const layers: ViewportLayer[] = ["areas", "labels"];

const scenarioArtifact = computed(() => {
  const activeName = workspace.summary?.activeScenario;
  return workspace.importedScenarioArtifacts.find((artifact) =>
    artifact.scenario?.fileName === activeName
  ) ?? workspace.importedScenarioArtifact ?? workspace.importedScenarioArtifacts[0] ?? null;
});
const scenario = computed<CanonicalScenario | null>(() => scenarioArtifact.value?.scenario ?? null);
const mapArtifact = computed(() => {
  const scenarioMapId = scenario.value?.mapId ?? props.mapId;
  const resolved = scenarioArtifact.value
    ? workspace.projectArtifactForScenario(scenarioArtifact.value)
    : null;
  if (resolved) return resolved;
  const active = workspace.importedArtifact;
  if (active?.maps.some((map) => map.mapId === scenarioMapId)) return active;
  return workspace.importedProjectArtifacts.find((artifact) =>
    artifact.maps.some((map) => map.mapId === scenarioMapId)
  ) ?? null;
});
const map = computed(() => {
  const scenarioMapId = scenario.value?.mapId ?? props.mapId;
  return mapArtifact.value?.maps.find((candidate) => candidate.mapId === scenarioMapId) ?? null;
});
const objectAtlas = computed(() => workspace.countryVisuals?.atlases.find(
  (atlas) => atlas.descriptorFile === "army_hd.xml"
) ?? null);
const displayScale = computed(() => {
  const current = scenario.value;
  const display = workspace.mapDisplay;
  if (!current || !display) return 1;
  const override = display.scenarioOverrides.find((entry) => entry.scenarioId === current.fileName);
  return (override?.scalePercent ?? display.globalScalePercent) / 100;
});
const overlays = computed<ViewportOverlayLayer[]>(() => {
  const current = scenario.value;
  if (!current) return [];
  const countries = new Map(current.countries.map((country) => [country.id, country] as const));
  const enabledAreas = scenarioArtifact.value?.scenarioAreaEnableState?.enabledAreas;
  return [{
    id: "main-hud-game-preview-country-ownership",
    order: -1_000,
    markers: [],
    areaFills: Object.values(current.areas).map((area) => {
      const country = countries.get(area.countryId);
      return {
        areaId: area.id,
        rgba: enabledAreas?.[area.id] === false
          ? SCENARIO_CLOSED_AREA_RGBA
          : !area.countryId
            ? SCENARIO_NEUTRAL_AREA_RGBA
            : country
              ? scenarioCountryRgba(country)
              : SCENARIO_TRANSPARENT_AREA_RGBA
      };
    })
  }];
});
const gameScene = computed<ViewportGameScene | null>(() => {
  const current = scenario.value;
  if (!current) return null;
  return {
    objectAtlas: objectAtlas.value,
    mapObjectScale: workspace.mapObjectScale,
    scenario: current,
    areaEnableState: scenarioArtifact.value?.scenarioAreaEnableState ?? null,
    armyDefinitions: workspace.armyDefinitions,
    resourceBuildingIds: resourceBuildingLayoutIds(workspace.gameplayRules, current.fileName)
  };
});
const initialFocusAreaIds = computed(() => {
  const current = scenario.value;
  if (!current) return [];
  const countryIds = new Set(current.countries.map((country) => country.id));
  return Object.values(current.areas)
    .filter((area) => countryIds.has(area.countryId))
    .map((area) => area.id);
});
</script>

<template>
  <div class="main-hud-game-map-preview" inert>
    <MapCanvas
      retain-on-deactivate
      v-if="map && mapArtifact && scenario"
      class="main-hud-game-map__canvas"
      :import-id="mapArtifact.importId"
      :map="map"
      :revision="revision ?? 0"
      :map-data-revision="workspace.mapDataRevision(map.mapId)"
      :map-geometry-revision="workspace.mapGeometryRevision(map.mapId)"
      :map-visual-revision="workspace.mapVisualRevision(map.mapId)"
      :layers="layers"
      :overlays="overlays"
      :display-scale="displayScale"
      :game-scene="gameScene"
      :initial-focus-area-ids="initialFocusAreaIds"
      :initial-focus-zoom-multiplier="4"
      :translate="locale.t"
      :localize-message="locale.localizeMessage"
      interaction-disabled
      continuous-coverage
    />
    <MapBackgroundThumbnail
      v-else
      class="main-hud-game-map__fallback"
      :import-id="importId"
      :map-id="mapId"
      :revision="revision"
      alt=""
    />
  </div>
</template>

<style scoped>
.main-hud-game-map-preview,
.main-hud-game-map__canvas,
.main-hud-game-map__fallback {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: hidden;
  pointer-events: none;
}

.main-hud-game-map__fallback :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-height: 0;
  border: 0;
  border-radius: 0;
}

.main-hud-game-map__fallback :deep(img) {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
</style>
