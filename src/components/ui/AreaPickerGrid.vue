<script setup lang="ts">
import { Check, CircleAlert, Focus, Layers3, MapPinned, Minus, Plus, X } from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { countryDisplayName } from "../../features/countries/model";
import type { ViewportGameScene } from "../../rendering/game-scene-render-plan";
import { resourceBuildingLayoutIds } from "../../features/gameplay/scenario-buildings";
import type { ViewportOverlayLayer } from "../../rendering/viewport-overlays";
import {
  SCENARIO_CLOSED_AREA_RGBA,
  SCENARIO_NEUTRAL_AREA_RGBA,
  SCENARIO_TRANSPARENT_AREA_RGBA,
  scenarioCountryHex,
  scenarioCountryRgba
} from "../../rendering/scenario-visuals";
import type { ViewportArea } from "../../services/viewport-patch";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalScenarioArea,
  CanonicalScenarioCountry,
  CanonicalScenario,
  ScenarioAreaEnableState,
  ViewportLayer
} from "../../types/contracts";
import MapCanvas from "../map/MapCanvas.vue";
import IconButton from "./IconButton.vue";
import ScenarioArmyModelPreview from '../scenario/ScenarioArmyModelPreview.vue';
import { useArmyDisplayNames } from '../../composables/use-army-display-names';

interface MapCanvasControls {
  fitToView(): void;
  focusCanvas(): void;
  zoomIn(): void;
  zoomOut(): void;
}

const props = withDefaults(defineProps<{
  modelValue: string;
  areas: readonly CanonicalScenarioArea[];
  countries?: readonly CanonicalScenarioCountry[];
  mapId?: number;
  disabled?: boolean;
  multiple?: boolean;
  allowAllAreas?: boolean;
  scenario?: CanonicalScenario | null;
  areaEnableState?: ScenarioAreaEnableState | null;
  contextLabel?: string;
  selectableAreaIds?: readonly number[];
  selectableTerrain?: 'land' | 'sea' | 'any';
  pickArmies?: boolean;
  selectedArmyIds?: readonly string[];
}>(), {
  countries: () => [],
  mapId: undefined,
  disabled: false,
  multiple: true,
  allowAllAreas: false,
  scenario: null,
  areaEnableState: null,
  contextLabel: '事件地块',
  selectableTerrain: 'any',
  pickArmies: false,
  selectedArmyIds: () => []
});

const emit = defineEmits<{ close: []; confirm: [value: string]; confirmArmies: [ids: string[]] }>();
const workspace = useWorkspaceStore();
const { displayArmyInstanceName } = useArmyDisplayNames();
const modal = ref<HTMLDialogElement | null>(null);
const panel = ref<HTMLElement | null>(null);
const mapCanvas = ref<MapCanvasControls | null>(null);
const activeAreaId = ref<number | null>(null);
let previousFocus: HTMLElement | null = null;
let additiveSelectionRequested = false;
const selectionMode = ref<'single' | 'multiple'>('single');
const mapLoading = ref(false), mapReady = ref(false), mapError = ref(''), mapChanged = ref(false), mapAttempt = ref(0);
let readyGeometry: number | null = null;
const session = workspace.projectSessionGeneration;
const allowedIds = computed(() => props.selectableAreaIds ? new Set(props.selectableAreaIds) : null);

const mapSource = computed(() => {
  if (!Number.isInteger(props.mapId)) return null;
  const artifacts = [
    workspace.importedArtifact,
    ...Object.values(workspace.projectArtifactsById)
  ];
  const visited = new Set<string>();
  for (const artifact of artifacts) {
    if (!artifact || visited.has(artifact.importId)) continue;
    visited.add(artifact.importId);
    const map = artifact.maps.find((candidate) => candidate.mapId === props.mapId);
    if (map) return { importId: artifact.importId, map };
  }
  return null;
});
const rawInitialIds = parseAreas(props.modelValue);
const supportsAllAreas = !props.pickArmies && props.multiple && props.allowAllAreas;
const selected = ref(new Set(normalizeInitialSelection(rawInitialIds)));
const selectedArmies = ref(new Set(props.selectedArmyIds));
if (selected.value.size > 1 || selectedArmies.value.size > 1) selectionMode.value = 'multiple';
activeAreaId.value = [...selected.value].find((areaId) => areaId >= 0) ?? null;

const areaById = computed(() => new Map(props.areas.map((area) => [area.id, area])));
const countryById = computed(() => new Map(props.countries.map((country) => [country.id, country])));
const armyRows = computed(() => props.areas.flatMap(area => area.armies.map((army, index) => ({
  id: army.instanceId, army, index, areaId: area.id, countryId: area.countryId,
  country: countryById.value.get(area.countryId),
  name: displayArmyInstanceName(army.unitType, army.displayName, area.countryId)
}))));
const armyById = computed(() => new Map(armyRows.value.map(row => [row.id, row])));
if (props.pickArmies) activeAreaId.value = props.selectedArmyIds.map(id => armyById.value.get(id)?.areaId).find(id => id !== undefined) ?? null;
const activeArmies = computed(() => armyRows.value.filter(row => row.areaId === activeAreaId.value));
const selectedArmyRows = computed(() => [...selectedArmies.value].map(id => ({ id, row: armyById.value.get(id) })));
const armySelectionChanged = ref(false);
const legacyArmySnapshot = computed(() => props.pickArmies && !props.scenario?.stableArmyIds
  ? JSON.stringify(props.areas.map(area => [area.id, area.armies])) : '');
watch(legacyArmySnapshot, () => { armySelectionChanged.value = true; });
const selectedAreaIds = computed(() => [...(props.pickArmies
  ? new Set(selectedArmyRows.value.flatMap(({row}) => row ? [row.areaId] : [])) : selected.value)]
  .filter((areaId) => areaId >= 0)
  .sort((left, right) => left - right));
const mapProperties = computed(() => mapSource.value
  ? workspace.mapAreaDisplayProperties(mapSource.value.importId, mapSource.value.map.mapId) : {});
function selectable(id: number, terrain = mapProperties.value[id]?.terrain): boolean {
  return id >= 0 && id < (mapSource.value?.map.areaCount ?? Number.MAX_SAFE_INTEGER)
    && (!allowedIds.value || allowedIds.value.has(id))
    && (props.selectableTerrain === 'any' || !terrain || props.selectableTerrain === terrain);
}
const invalidIds = computed(() => selectedAreaIds.value.filter(id => !selectable(id)));
const invalidArmyIds = computed(() => [...selectedArmies.value].filter(id => {
  const row = armyById.value.get(id);
  return !row || !selectable(row.areaId) || props.areaEnableState?.enabledAreas[row.areaId] === false;
}));
const selectionIssue = computed(() => mapChanged.value ? '地图几何已改变，请关闭后重新打开选区，避免使用旧地块编号。'
  : armySelectionChanged.value ? '旧剧本的部队列表已改变，请关闭后重新打开选择器，避免选中编号变化后的其它部队。'
  : props.pickArmies && invalidArmyIds.value.length ? `有 ${invalidArmyIds.value.length} 支已选部队已移除或地块不可用，请重新选择或移除失效目标。`
  : invalidIds.value.length ? `已选地块中有 ${invalidIds.value.length} 个不符合当前范围：${invalidIds.value.slice(0,12).join('、')}。请移除或重新选择。` : '');
const allAreasSelected = computed(() => selected.value.has(-1));
const highlightedAreaIds = computed(() => selectedAreaIds.value.filter(
  (areaId) => areaId !== activeAreaId.value
));
const activeScenarioArea = computed(() => activeAreaId.value === null
  ? null
  : areaById.value.get(activeAreaId.value) ?? null);
const activeCountry = computed(() => {
  const countryId = activeScenarioArea.value?.countryId;
  return countryId ? countryById.value.get(countryId) ?? null : null;
});
const activeCountryLabel = computed(() => activeCountry.value
  ? countryDisplayName(activeCountry.value, "未命名国家")
  : "未配置归属");
const activeCountryColor = computed(() => activeCountry.value
  ? `#${scenarioCountryHex(activeCountry.value).toString(16).padStart(6, "0")}`
  : "var(--text-muted)");
const selectionStatus = computed(() => {
  if (props.pickArmies) return selectedArmies.value.size ? `已选择 ${selectedArmies.value.size} 支部队，需全部击败` : '先点击地图地块，再选择右侧的具体部队';
  if (allAreasSelected.value) return "全部可用地块 (-1)";
  const ids = selectedAreaIds.value;
  if (!ids.length) return "尚未选择地块";
  const detail = ids.slice(0, 12).join(", ");
  const suffix = ids.length > 12 ? " ..." : "";
  return props.multiple
    ? `已选择 ${ids.length} 个地块：${detail}${suffix}`
    : `当前地块：${detail}`;
});
const canConfirm = computed(() => Boolean(
  mapSource.value
  && mapReady.value && !mapChanged.value && !invalidIds.value.length
  && !armySelectionChanged.value
  && !props.disabled
  && (props.pickArmies ? selectedArmies.value.size > 0 && !invalidArmyIds.value.length : allAreasSelected.value || selectedAreaIds.value.length)
));
const mapLayers: ViewportLayer[] = ["areas", "labels"];
const objectAtlas = computed(() => workspace.countryVisuals?.atlases.find(
  (atlas) => atlas.descriptorFile === "army_hd.xml"
) ?? null);
const scenarioDisplayScale = computed(() => {
  const display = workspace.mapDisplay;
  const scenario = props.scenario;
  if (!display || !scenario) return 1;
  const override = display.scenarioOverrides.find(
    (entry) => entry.scenarioId === scenario.fileName
  );
  return (override?.scalePercent ?? display.globalScalePercent) / 100;
});
const gameScene = computed<ViewportGameScene | null>(() => props.scenario
  ? {
      objectAtlas: objectAtlas.value,
      mapObjectScale: workspace.mapObjectScale,
      scenario: props.scenario,
      areaEnableState: props.areaEnableState,
      armyDefinitions: workspace.armyDefinitions,
      resourceBuildingIds: resourceBuildingLayoutIds(workspace.gameplayRules, props.scenario.fileName)
    }
  : null);
const ownershipOverlays = computed<readonly ViewportOverlayLayer[]>(() => [{
  id: "event-area-picker-country-ownership",
  order: -1_000,
  markers: [],
  areaFills: props.areas.map((area) => {
    const country = countryById.value.get(area.countryId);
    return {
      areaId: area.id,
      rgba: props.areaEnableState?.enabledAreas[area.id] === false
        ? SCENARIO_CLOSED_AREA_RGBA
        : !area.countryId
          ? SCENARIO_NEUTRAL_AREA_RGBA
          : country
            ? scenarioCountryRgba(country)
            : SCENARIO_TRANSPARENT_AREA_RGBA
    };
  })
}, {
  id: "event-area-picker-selection-markers",
  order: 1_000,
  markers: selectedAreaIds.value.map((areaId) => ({
    id: `event-area-picker-selection-${areaId}`,
    areaId,
    anchor: "army",
    shape: "ring",
    tone: areaId === activeAreaId.value ? "brass" : "steel",
    label: props.pickArmies ? `地块 ${areaId} 有已选部队` : `已选择地块 ${areaId}`,
    text: props.pickArmies ? String(selectedArmyRows.value.filter(({row}) => row?.areaId === areaId).length) : String(areaId)
  }))
}]);

function parseAreas(value: string): number[] {
  return value
    .split(/[\s,;，；]+/u)
    .filter(Boolean)
    .map(Number)
    .filter(Number.isInteger);
}

function normalizeInitialSelection(areaIds: readonly number[]): number[] {
  if (supportsAllAreas && areaIds.includes(-1)) return [-1];
  const areaCount = mapSource.value?.map.areaCount;
  const valid = areaIds.filter((areaId) =>
    areaId >= 0 && (props.selectableAreaIds !== undefined || areaCount === undefined || areaId < areaCount)
  );
  return props.multiple ? [...new Set(valid)] : valid.slice(0, 1);
}

function captureSelectionModifier(event: PointerEvent): void {
  additiveSelectionRequested = event.ctrlKey || event.metaKey;
}

function toggleArea(area: ViewportArea | null): void {
  const additive = props.multiple && (selectionMode.value === 'multiple' || additiveSelectionRequested);
  additiveSelectionRequested = false;
  if (!area || props.disabled || !mapReady.value || mapChanged.value || armySelectionChanged.value) return;
  const areaCount = mapSource.value?.map.areaCount;
  if (area.id < 0 || (areaCount !== undefined && area.id >= areaCount)) return;
  if (!selectable(area.id, mapProperties.value[area.id]?.terrain ?? area.terrain)) {
    mapError.value = '该地块不符合当前目标范围，请选择已开放且符合地形要求的地块。';
    return;
  }
  mapError.value = '';
  if (props.pickArmies) { activeAreaId.value = area.id; return; }
  if (!props.multiple) {
    selected.value = new Set([area.id]);
    activeAreaId.value = area.id;
    return;
  }
  if (!additive) {
    selected.value = new Set([area.id]);
    activeAreaId.value = area.id;
    return;
  }
  const next = new Set(selected.value);
  next.delete(-1);
  if (next.has(area.id)) {
    next.delete(area.id);
    const remaining = [...next].filter((candidate) => candidate >= 0);
    activeAreaId.value = remaining[remaining.length - 1] ?? null;
  } else {
    next.add(area.id);
    activeAreaId.value = area.id;
  }
  selected.value = next;
}

function selectAllAreas(): void {
  if (!supportsAllAreas || props.disabled) return;
  selected.value = new Set([-1]);
  activeAreaId.value = null;
}

function removeInvalidAreas(): void {
  selected.value = new Set(selectedAreaIds.value.filter(id => selectable(id)));
  activeAreaId.value = [...selected.value].at(-1) ?? null;
}
function clearSelection(): void { selected.value = new Set(); selectedArmies.value = new Set(); if (!props.pickArmies) activeAreaId.value = null; }
function toggleArmy(id: string, event: MouseEvent): void {
  const row = armyById.value.get(id);
  if (!row || props.disabled || !mapReady.value || mapChanged.value || armySelectionChanged.value || !selectable(row.areaId)) return;
  const additive = props.multiple && (selectionMode.value === 'multiple' || event.ctrlKey || event.metaKey);
  const next = additive ? new Set(selectedArmies.value) : new Set<string>();
  if (additive && selectedArmies.value.has(id)) next.delete(id); else next.add(id);
  selectedArmies.value = next;
}
function removeArmy(id: string): void { const next = new Set(selectedArmies.value); next.delete(id); selectedArmies.value = next; }
function removeInvalidArmies(): void { selectedArmies.value = new Set([...selectedArmies.value].filter(id => !invalidArmyIds.value.includes(id))); }
async function loadMap(): Promise<void> {
  mapError.value = ''; mapAttempt.value++; mapReady.value = false;
  if (mapSource.value || mapLoading.value) return;
  mapLoading.value = true;
  try {
    const ok = await workspace.ensureModuleResources('map', true);
    if (session === workspace.projectSessionGeneration && !ok && !mapSource.value) mapError.value = '地图尚未载入，请等待当前操作完成后重试。';
  } catch (cause) { if (session === workspace.projectSessionGeneration) mapError.value = cause instanceof Error ? cause.message : String(cause); }
  finally { mapLoading.value = false; }
}
function onMapReady(): void {
  mapReady.value = true; mapError.value = '';
  if (readyGeometry === null && mapSource.value) readyGeometry = workspace.mapGeometryRevision(mapSource.value.map.mapId);
  focusMap();
}
watch(() => mapSource.value ? workspace.mapGeometryRevision(mapSource.value.map.mapId) : null, revision => {
  if (readyGeometry !== null && revision !== readyGeometry) mapChanged.value = true;
});
watch(() => [workspace.projectSessionGeneration, props.scenario?.fileName, props.mapId], () => emit('close'));

function confirm(): void {
  if (!canConfirm.value) return;
  if (props.pickArmies) { emit('confirmArmies', [...selectedArmies.value]); return; }
  emit("confirm", allAreasSelected.value ? "-1" : selectedAreaIds.value.join(","));
}

function focusMap(): void {
  mapCanvas.value?.focusCanvas();
}

function fitMap(): void {
  mapCanvas.value?.fitToView();
}

function zoomIn(): void {
  mapCanvas.value?.zoomIn();
}

function zoomOut(): void {
  mapCanvas.value?.zoomOut();
}

function onDialogKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    emit("close");
    event.preventDefault();
    event.stopPropagation();
    return;
  }
  if (event.key !== "Tab") return;
  const controls = [...(panel.value?.querySelectorAll<HTMLElement>(
    'button:not([disabled]), [tabindex="0"]'
  ) ?? [])].filter((control) => control.offsetParent !== null);
  if (!controls.length) {
    event.preventDefault();
    return;
  }
  const first = controls[0]!;
  const last = controls[controls.length - 1]!;
  if (event.shiftKey && document.activeElement === first) {
    last.focus();
    event.preventDefault();
  } else if (!event.shiftKey && document.activeElement === last) {
    first.focus();
    event.preventDefault();
  }
}

onMounted(() => {
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  document.body.classList.add("is-event-area-picker-open");
  void nextTick(() => {
    if (modal.value && !modal.value.open) modal.value.showModal();
    if (!mapSource.value) void loadMap();
    focusMap();
  });
});

onBeforeUnmount(() => {
  if (modal.value?.open) modal.value.close();
  document.body.classList.remove("is-event-area-picker-open");
  if (previousFocus?.isConnected) previousFocus.focus({ preventScroll: true });
});
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="modal"
      class="event-area-picker-backdrop"
      aria-labelledby="event-area-picker-title"
      aria-describedby="event-area-picker-status"
      @cancel.prevent="emit('close')"
      @pointerdown.self="emit('close')"
      @keydown="onDialogKeydown"
    >
      <section
        ref="panel"
        class="event-area-picker-panel solid-surface"
      >
        <header class="event-area-picker-header">
          <div class="event-area-picker-heading">
            <span class="event-area-picker-heading__icon" aria-hidden="true"><MapPinned :size="20" /></span>
            <div>
              <p class="eyebrow">{{contextLabel}}</p>
              <h2 id="event-area-picker-title">{{pickArmies ? '在地图上选择部队' : '地图拾取'}}</h2>
            </div>
          </div>
          <div class="event-area-picker-header__meta">
            <span>{{ mapSource?.map.name || `地图 ${mapId ?? "-"}` }}</span>
            <span v-if="selectableTerrain!=='any'">{{selectableTerrain==='land'?'仅陆地可选':'仅海洋可选'}}</span>
            <span v-if="multiple" class="event-area-picker-shortcut">{{pickArmies ? '点地块查看叠兵，逐支选择' : selectionMode === 'multiple' ? '点击添加或取消地块' : '单击替换；Ctrl / ⌘ 单击追加'}}</span>
            <span v-else>单选</span>
          </div>
          <IconButton label="关闭地图拾取" @click="emit('close')">
            <X :size="18" aria-hidden="true" />
          </IconButton>
        </header>

        <div class="event-area-picker-body" :class="{'has-armies': pickArmies}">
        <div class="event-area-picker-stage" @pointerdown.capture="captureSelectionModifier">
          <MapCanvas
            v-if="mapSource"
            :key="mapAttempt"
            ref="mapCanvas"
            class="event-area-picker-map"
            :import-id="mapSource.importId"
            :map="mapSource.map"
            :revision="workspace.summary?.revision ?? 0"
            :map-data-revision="workspace.mapDataRevision(mapSource.map.mapId)"
            :map-geometry-revision="workspace.mapGeometryRevision(mapSource.map.mapId)"
            :map-visual-revision="workspace.mapVisualRevision(mapSource.map.mapId)"
            :layers="mapLayers"
            :overlays="ownershipOverlays"
            :game-scene="gameScene"
            :display-scale="scenarioDisplayScale"
            :selected-area-id="activeAreaId"
            :highlighted-area-ids="highlightedAreaIds"
            :interaction-disabled="disabled || mapChanged || armySelectionChanged"
            continuous-coverage
            @area-activate="toggleArea"
            @ready="onMapReady"
            @load-error="mapError=$event;mapReady=false"
          />
          <div v-else class="event-area-picker-unavailable" role="alert">
            <CircleAlert :size="28" aria-hidden="true" />
            <strong>{{mapLoading ? '正在载入剧本地图' : '当前剧本地图尚不可用'}}</strong>
            <span>请确认当前剧本已绑定对应地图。</span>
            <button class="button button--quiet" type="button" :disabled="mapLoading" @click="loadMap">重新载入地图</button>
          </div>

          <div v-if="mapSource && activeAreaId !== null" class="event-area-picker-active" aria-live="polite">
            <span class="event-area-picker-active__swatch" :style="{ backgroundColor: activeCountryColor }" aria-hidden="true" />
            <div>
              <strong>地块 {{ activeAreaId }}</strong>
              <span>{{ activeCountryLabel }} · {{ activeScenarioArea?.armies.length ?? 0 }} 支部队</span>
            </div>
          </div>

          <button
            v-if="mapSource && supportsAllAreas"
            class="event-area-picker-all"
            :class="{ 'is-selected': allAreasSelected }"
            type="button"
            :aria-pressed="allAreasSelected"
            :disabled="disabled"
            @click="selectAllAreas"
          >
            <Layers3 :size="17" aria-hidden="true" />
            <span><strong>全部可用地块</strong><small>-1</small></span>
            <Check v-if="allAreasSelected" :size="17" aria-hidden="true" />
          </button>

          <div v-if="mapSource" class="event-area-picker-controls" aria-label="地图视图控制">
            <IconButton label="缩小地图" @click="zoomOut">
              <Minus :size="17" aria-hidden="true" />
            </IconButton>
            <IconButton label="适应地图" @click="fitMap">
              <Focus :size="17" aria-hidden="true" />
            </IconButton>
            <IconButton label="放大地图" @click="zoomIn">
              <Plus :size="17" aria-hidden="true" />
            </IconButton>
          </div>
        </div>

        <aside v-if="pickArmies" class="event-army-picker-list" aria-label="地块驻军和已选目标">
          <h3>{{activeAreaId === null ? '地块驻军' : `地块 ${activeAreaId} · ${activeArmies.length} 支驻军`}}</h3>
          <p>单选替换当前目标，多选可跨地块追加；同类叠兵按位置逐支区分。</p>
          <p v-if="!activeArmies.length">{{activeAreaId === null ? '点击地图上有部队的地块。' : '这个地块没有驻军。'}}</p>
          <button v-for="row in activeArmies" :key="row.id" class="event-army-picker-unit" type="button" :aria-pressed="selectedArmies.has(row.id)" :disabled="disabled || !mapReady || mapChanged || armySelectionChanged" @click="toggleArmy(row.id,$event)">
            <ScenarioArmyModelPreview :army="row.army" :country-id="row.countryId" :alliance="row.country?.alliance ?? ''" health-display="number"/>
            <span><strong>{{row.name}}</strong><small>{{row.country ? countryDisplayName(row.country,'未命名国家') : '未配置归属'}}</small><small>叠兵第 {{row.index+1}} 支 · 等级 {{row.army.level}}</small></span>
            <Check v-if="selectedArmies.has(row.id)" :size="16" aria-hidden="true"/>
          </button>
          <h3>已选目标（{{selectedArmies.size}}）</h3>
          <div v-for="item in selectedArmyRows" :key="item.id" class="event-army-picker-selected">
            <button type="button" :disabled="!item.row" @click="activeAreaId=item.row?.areaId ?? null">{{item.row ? `${item.row.name} · 地块 ${item.row.areaId} / 第 ${item.row.index+1} 支` : `失效目标 ${item.id}`}}</button>
            <IconButton :label="`移除${item.row?.name ?? '失效目标'}`" @click="removeArmy(item.id)"><X :size="15"/></IconButton>
          </div>
        </aside>
        </div>

        <footer class="event-area-picker-footer">
          <div class="event-area-picker-selection">
            <p id="event-area-picker-status" aria-live="polite">{{ selectionStatus }}</p>
            <p v-if="selectionIssue || mapError" class="event-area-picker-error" role="alert">{{selectionIssue || mapError}}</p>
            <div class="event-area-picker-selection-tools">
              <div v-if="multiple" class="event-area-picker-mode" role="group" aria-label="选区方式">
                <button class="button button--quiet" type="button" :aria-pressed="selectionMode==='single'" @click="selectionMode='single'">单选</button>
                <button class="button button--quiet" type="button" :aria-pressed="selectionMode==='multiple'" @click="selectionMode='multiple'">多选</button>
              </div>
              <button class="button button--quiet" type="button" :disabled="!(pickArmies ? selectedArmies.size : selected.size) || disabled" @click="clearSelection">清空选择</button>
              <button v-if="pickArmies && invalidArmyIds.length" class="button button--quiet" type="button" :disabled="disabled" @click="removeInvalidArmies">移除失效目标</button>
              <button v-else-if="invalidIds.length" class="button button--quiet" type="button" :disabled="disabled" @click="removeInvalidAreas">移除不适用地块</button>
              <button v-if="mapSource && mapError && !mapReady" class="button button--quiet" type="button" @click="loadMap">重试载入</button>
            </div>
          </div>
          <div>
            <button class="button button--quiet" type="button" @click="emit('close')">取消</button>
            <button class="button button--primary" type="button" :disabled="!canConfirm" @click="confirm">
              <Check :size="17" aria-hidden="true" />确定
            </button>
          </div>
        </footer>
      </section>
    </dialog>
  </Teleport>
</template>

<style scoped>
.event-area-picker-body{display:grid;grid-template-columns:minmax(0,1fr);min-width:0;min-height:0;overflow:hidden;}
.event-area-picker-body.has-armies{grid-template-columns:minmax(0,1fr) minmax(250px,310px);}
.event-army-picker-list{min-width:0;min-height:0;overflow:auto;padding:12px;border-left:1px solid var(--border-subtle);background:var(--surface-solid);}
.event-army-picker-list h3{margin:8px 0;font-size:13px;}.event-army-picker-list p{font-size:11px;color:var(--text-muted);line-height:1.5;}
.event-army-picker-unit{display:grid;grid-template-columns:96px minmax(0,1fr) 16px;align-items:center;gap:6px;width:100%;padding:5px;margin:5px 0;border:1px solid var(--border-subtle);border-radius:5px;background:var(--surface-raised);color:var(--text-primary);text-align:left;cursor:pointer;}
.event-army-picker-unit[aria-pressed=true]{border-color:var(--accent);background:var(--accent-soft);}.event-army-picker-unit>span{min-width:0;}.event-army-picker-unit strong,.event-army-picker-unit small{display:block;overflow-wrap:anywhere;}.event-army-picker-unit strong{font-size:12px;}.event-army-picker-unit small{font-size:11px;color:var(--text-muted);line-height:1.5;}
.event-army-picker-selected{display:flex;align-items:center;gap:4px;border-bottom:1px solid var(--border-subtle);}.event-army-picker-selected>button:first-child{flex:1;min-width:0;padding:8px 0;border:0;background:transparent;color:var(--text-primary);text-align:left;font:inherit;font-size:11px;overflow-wrap:anywhere;cursor:pointer;}
@media(max-width:720px){.event-area-picker-body.has-armies{grid-template-columns:minmax(0,1fr);grid-template-rows:minmax(0,1fr) minmax(0,35%);}.event-army-picker-list{border-left:0;border-top:1px solid var(--border-subtle);}}
:global(body.is-event-area-picker-open) {
  overflow: hidden;
}

.event-area-picker-backdrop {
  position: fixed;
  z-index: 300;
  inset: 0;
  width: 100vw;
  max-width: none;
  height: 100dvh;
  max-height: none;
  display: grid;
  place-items: center;
  margin: 0;
  padding: 18px;
  border: 0;
  color: var(--text-primary);
  background: var(--overlay-backdrop);
}

.event-area-picker-backdrop::backdrop {
  background: transparent;
}

.event-area-picker-panel {
  width: min(1180px, calc(100vw - 36px));
  height: min(820px, calc(100dvh - 36px));
  min-width: 0;
  min-height: 480px;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  overflow: hidden;
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  background: var(--surface-solid);
  box-shadow: var(--shadow-modal);
}

.event-area-picker-header,
.event-area-picker-footer,
.event-area-picker-heading,
.event-area-picker-header__meta,
.event-area-picker-footer > div {
  display: flex;
  align-items: center;
}

.event-area-picker-header,
.event-area-picker-footer {
  min-width: 0;
  justify-content: space-between;
  gap: 14px;
  padding: 12px 14px;
}

.event-area-picker-header {
  border-bottom: 1px solid var(--border-subtle);
}

.event-area-picker-heading {
  min-width: 0;
  gap: 10px;
}

.event-area-picker-heading__icon {
  width: 36px;
  height: 36px;
  flex: 0 0 auto;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  background: var(--surface-inset);
  color: var(--accent-strong);
}

.event-area-picker-heading > div {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.event-area-picker-heading h2 {
  font-size: 1rem;
}

.event-area-picker-header__meta {
  min-width: 0;
  justify-content: flex-end;
  gap: 6px;
  margin-left: auto;
}

.event-area-picker-header__meta > span {
  min-width: 0;
  padding: 4px 7px;
  border: 1px solid var(--border-subtle);
  border-radius: 4px;
  overflow: hidden;
  color: var(--text-muted);
  background: var(--surface-inset);
  font-size: 0.6875rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.event-area-picker-header__meta > .event-area-picker-shortcut {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.event-area-picker-shortcut kbd {
  min-width: 30px;
  display: inline-grid;
  place-items: center;
  padding: 1px 5px;
  border: 1px solid var(--border-strong);
  border-radius: 3px;
  background: var(--surface-solid);
  color: var(--text-primary);
  font: inherit;
  font-weight: 700;
  text-align: center;
}

.event-area-picker-stage {
  position: relative;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  background: var(--canvas-surface);
}

.event-area-picker-map {
  width: 100%;
  height: 100%;
  min-height: 0;
}

.event-area-picker-unavailable {
  position: absolute;
  inset: 0;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 7px;
  padding: 24px;
  color: var(--text-muted);
  text-align: center;
}

.event-area-picker-unavailable strong {
  color: var(--text-primary);
  font-size: 0.875rem;
}

.event-area-picker-unavailable span {
  font-size: 0.75rem;
}

.event-area-picker-active,
.event-area-picker-all,
.event-area-picker-controls {
  position: absolute;
  z-index: 2;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  background: color-mix(in srgb, var(--surface-solid) 94%, transparent);
  box-shadow: var(--shadow-contact);
}

.event-area-picker-active {
  top: 12px;
  left: 12px;
  max-width: min(330px, calc(100% - 24px));
  display: grid;
  grid-template-columns: 12px minmax(0, 1fr);
  align-items: center;
  gap: 9px;
  padding: 8px 10px;
  pointer-events: none;
}

.event-area-picker-active__swatch {
  width: 12px;
  height: 28px;
  border-radius: 3px;
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 20%);
}

.event-area-picker-active > div {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.event-area-picker-active strong,
.event-area-picker-active span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.event-area-picker-active strong {
  color: var(--text-primary);
  font-size: 0.75rem;
}

.event-area-picker-active span {
  color: var(--text-muted);
  font-size: 0.625rem;
}

.event-area-picker-all {
  bottom: 12px;
  left: 12px;
  min-height: 42px;
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px;
  padding: 6px 9px;
  color: var(--text-secondary);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.event-area-picker-all > span {
  min-width: 0;
  display: grid;
  gap: 1px;
}

.event-area-picker-all strong,
.event-area-picker-all small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.event-area-picker-all strong {
  font-size: 0.6875rem;
}

.event-area-picker-all small {
  color: var(--text-muted);
  font-size: 0.625rem;
}

.event-area-picker-all:hover:not(:disabled),
.event-area-picker-all.is-selected {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent-strong);
}

.event-area-picker-all:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

.event-area-picker-controls {
  right: 12px;
  bottom: 12px;
  display: flex;
  gap: 3px;
  padding: 4px;
}
.event-area-picker-stage:has(.map-render-warning) :is(
  .event-area-picker-all,
  .event-area-picker-controls
) {
  bottom: 112px;
}

.event-area-picker-controls :deep(.icon-button) {
  width: 40px;
  height: 40px;
  background: transparent;
}

.event-area-picker-footer {
  border-top: 1px solid var(--border-subtle);
}

.event-area-picker-footer p {
  min-width: 0;
  margin: 0;
  overflow: hidden;
  color: var(--text-muted);
  font-size: 0.75rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.event-area-picker-footer > div {
  flex: 0 0 auto;
  gap: 7px;
}

.event-area-picker-footer > .event-area-picker-selection { flex: 1 1 auto; display: grid; min-width: 0; }
.event-area-picker-selection-tools,.event-area-picker-mode { display:flex;align-items:center;gap:7px;flex-wrap:wrap; }
.event-area-picker-mode [aria-pressed=true] { border-color:var(--accent);background:var(--accent-soft);color:var(--accent-strong); }
.event-area-picker-footer .event-area-picker-error { color:var(--danger);white-space:normal; }

@media (max-width: 720px) {
  .event-area-picker-backdrop {
    padding: 6px;
  }

  .event-area-picker-panel {
    width: calc(100vw - 12px);
    height: calc(100dvh - 12px);
    min-height: 0;
  }

  .event-area-picker-header,
  .event-area-picker-footer {
    padding: 9px;
  }

  .event-area-picker-header__meta > span:first-child {
    display: none;
  }

  .event-area-picker-active {
    top: 8px;
    left: 8px;
    max-width: calc(100% - 16px);
  }

  .event-area-picker-all {
    bottom: 8px;
    left: 8px;
  }

  .event-area-picker-controls {
    right: 8px;
    bottom: 8px;
  }

  .event-area-picker-controls :deep(.icon-button) {
    width: 44px;
    height: 44px;
  }

  .event-area-picker-footer {
    align-items: stretch;
    flex-direction: column;
  }

  .event-area-picker-footer p {
    white-space: normal;
  }

  .event-area-picker-footer > div {
    justify-content: flex-end;
  }
}
</style>
