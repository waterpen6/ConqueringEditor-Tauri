<script setup lang="ts">
import { ImageOff, LoaderCircle, TriangleAlert } from "@lucide/vue";
import { computed, ref } from "vue";
import { useManagedImagePreview } from "../../composables/use-managed-image-preview";
import type {
  BattlePanelImagePreviewPayload,
  CanonicalBattlePresentation,
  CanonicalBattlePresentationMarker
} from "../../types/contracts";
import BattlePanelMarkerSprite from "./BattlePanelMarkerSprite.vue";

const PANEL_WIDTH = 992;
const PANEL_HEIGHT = 640;
const GAME_VIEWPORT_WIDTH = 1_136;
const GAME_VIEWPORT_HEIGHT = 640;
const BATTLE_COORDINATE_SCALE = 2;
const WORLD_WIDTH = 4_000;
const WORLD_HEIGHT = 2_000;
const MIN_RANGE_WIDTH = 120;
const MIN_RANGE_HEIGHT = 90;

type MarkerKind = "flag" | "arrow";
type MarkerListKey = "flags" | "arrows";

interface LayoutSnapshot {
  readonly viewX: number;
  readonly viewY: number;
  readonly scaleX: number;
  readonly scaleY: number;
}

type DragState =
  | {
      readonly kind: "marker";
      readonly markerKind: MarkerKind;
      readonly markerIndex: number;
      readonly offsetX: number;
      readonly offsetY: number;
      readonly layout: LayoutSnapshot;
    }
  | {
      readonly kind: "age";
      readonly offsetX: number;
      readonly offsetY: number;
      readonly layout: LayoutSnapshot;
    }
  | {
      readonly kind: "center" | "range-move";
      readonly startWorldX: number;
      readonly startWorldY: number;
      readonly centerX: number;
      readonly centerY: number;
      readonly layout: LayoutSnapshot;
    }
  | {
      readonly kind: "range-resize";
      readonly edgeX: number;
      readonly edgeY: number;
      readonly startWorldX: number;
      readonly startWorldY: number;
      readonly rangeWidth: number;
      readonly rangeHeight: number;
      readonly layout: LayoutSnapshot;
    };

interface StageMarker {
  readonly kind: MarkerKind;
  readonly listKey: MarkerListKey;
  readonly index: number;
  readonly name: string;
  readonly x: number;
  readonly y: number;
  readonly rotation: number;
  readonly scale: number;
}

const props = withDefaults(defineProps<{
  battle: CanonicalBattlePresentation;
  revision?: number;
  editable?: boolean;
  showRange?: boolean;
  zoom?: number;
  rangeWidth?: number;
  rangeHeight?: number;
}>(), {
  revision: undefined,
  editable: false,
  showRange: false,
  zoom: 1,
  rangeWidth: GAME_VIEWPORT_WIDTH / BATTLE_COORDINATE_SCALE,
  rangeHeight: GAME_VIEWPORT_HEIGHT / BATTLE_COORDINATE_SCALE
});
const emit = defineEmits<{
  "update:battle": [battle: CanonicalBattlePresentation];
  "update:rangeWidth": [value: number];
  "update:rangeHeight": [value: number];
  selectMarker: [kind: MarkerKind, index: number];
}>();

const stage = ref<SVGSVGElement | null>(null);
const drag = ref<DragState | null>(null);
const hoveredMarkerKey = ref("");

const mapRequest = computed<BattlePanelImagePreviewPayload>(() => ({
  resourceId: "project-battle-presentation",
  selector: { kind: "map" }
}));
const { url: mapUrl, status: mapStatus } = useManagedImagePreview(
  mapRequest,
  () => props.revision
);
const layout = computed(() => {
  const zoom = clamp(props.zoom, 0.55, 2);
  const sourceWidth = Math.min(WORLD_WIDTH, GAME_VIEWPORT_WIDTH / zoom);
  const sourceHeight = Math.min(WORLD_HEIGHT, GAME_VIEWPORT_HEIGHT / zoom);
  const centerX = battleToWorld(numberValue(props.battle.centerX, 0));
  const centerY = battleToWorld(numberValue(props.battle.centerY, 0));
  return {
    viewX: clamp(centerX - sourceWidth / 2, 0, WORLD_WIDTH - sourceWidth),
    viewY: clamp(centerY - sourceHeight / 2, 0, WORLD_HEIGHT - sourceHeight),
    scaleX: GAME_VIEWPORT_WIDTH / sourceWidth,
    scaleY: GAME_VIEWPORT_HEIGHT / sourceHeight
  };
});
const mapRect = computed(() => ({
  x: -layout.value.viewX * layout.value.scaleX,
  y: -layout.value.viewY * layout.value.scaleY,
  width: WORLD_WIDTH * layout.value.scaleX,
  height: WORLD_HEIGHT * layout.value.scaleY
}));
const gameRange = computed(() => {
  const width = clamp(
    Math.round(props.rangeWidth),
    MIN_RANGE_WIDTH,
    WORLD_WIDTH / BATTLE_COORDINATE_SCALE
  );
  const height = clamp(
    Math.round(props.rangeHeight),
    MIN_RANGE_HEIGHT,
    WORLD_HEIGHT / BATTLE_COORDINATE_SCALE
  );
  const centerX = numberValue(props.battle.centerX, 0);
  const centerY = numberValue(props.battle.centerY, 0);
  const worldX = clamp(
    Math.round(centerX - width / 2),
    0,
    WORLD_WIDTH / BATTLE_COORDINATE_SCALE - width
  );
  const worldY = clamp(
    Math.round(centerY - height / 2),
    0,
    WORLD_HEIGHT / BATTLE_COORDINATE_SCALE - height
  );
  const point = worldToStage(worldX, worldY);
  return {
    x: point.x,
    y: point.y,
    width: battleToWorld(width) * layout.value.scaleX,
    height: battleToWorld(height) * layout.value.scaleY,
    worldWidth: width,
    worldHeight: height
  };
});
const rangeHandles = computed(() => {
  const range = gameRange.value;
  return [
    { edgeX: -1, edgeY: -1, x: range.x, y: range.y },
    { edgeX: 0, edgeY: -1, x: range.x + range.width / 2, y: range.y },
    { edgeX: 1, edgeY: -1, x: range.x + range.width, y: range.y },
    { edgeX: -1, edgeY: 0, x: range.x, y: range.y + range.height / 2 },
    { edgeX: 1, edgeY: 0, x: range.x + range.width, y: range.y + range.height / 2 },
    { edgeX: -1, edgeY: 1, x: range.x, y: range.y + range.height },
    { edgeX: 0, edgeY: 1, x: range.x + range.width / 2, y: range.y + range.height },
    { edgeX: 1, edgeY: 1, x: range.x + range.width, y: range.y + range.height }
  ];
});
const centerPoint = computed(() => worldToStage(
  numberValue(props.battle.centerX, 0),
  numberValue(props.battle.centerY, 0)
));
const agePoint = computed(() => worldToStage(
  numberValue(props.battle.ageX, 0),
  numberValue(props.battle.ageY, 0)
));
const stageMarkers = computed<StageMarker[]>(() => [
  ...markerList("arrow", "arrows", props.battle.arrows.markers),
  ...markerList("flag", "flags", props.battle.flags.markers)
]);

function markerList(
  kind: MarkerKind,
  listKey: MarkerListKey,
  markers: readonly CanonicalBattlePresentationMarker[]
): StageMarker[] {
  return markers.flatMap((marker, index) => {
    const x = numberValue(marker.x, Number.NaN);
    const y = numberValue(marker.y, Number.NaN);
    if (!Number.isFinite(x) || !Number.isFinite(y)) return [];
    const point = worldToStage(x, y);
    return [{
      kind,
      listKey,
      index,
      name: marker.name?.trim() || (kind === "flag" ? "de" : "red_01"),
      x: point.x,
      y: point.y,
      rotation: numberValue(marker.rotation, 0),
      scale: clamp(numberValue(marker.scale, 1), 0.35, 3)
    }];
  });
}

function worldToStage(x: number, y: number): { x: number; y: number } {
  return {
    x: (battleToWorld(x) - layout.value.viewX) * layout.value.scaleX,
    y: (battleToWorld(y) - layout.value.viewY) * layout.value.scaleY
  };
}

function stageToWorld(
  point: { x: number; y: number },
  snapshot: LayoutSnapshot = layout.value
): { x: number; y: number } {
  return {
    x: worldToBattle(point.x / snapshot.scaleX + snapshot.viewX),
    y: worldToBattle(point.y / snapshot.scaleY + snapshot.viewY)
  };
}

function eventPoint(event: PointerEvent): { x: number; y: number } | null {
  const rect = stage.value?.getBoundingClientRect();
  if (!rect?.width || !rect.height) return null;
  return {
    x: (event.clientX - rect.left) * PANEL_WIDTH / rect.width,
    y: (event.clientY - rect.top) * PANEL_HEIGHT / rect.height
  };
}

function capturePointer(event: PointerEvent): void {
  stage.value?.setPointerCapture?.(event.pointerId);
  event.preventDefault();
}

function startMarkerDrag(event: PointerEvent, marker: StageMarker): void {
  if (!props.editable || event.button !== 0) return;
  const point = eventPoint(event);
  if (!point) return;
  drag.value = {
    kind: "marker",
    markerKind: marker.kind,
    markerIndex: marker.index,
    offsetX: point.x - marker.x,
    offsetY: point.y - marker.y,
    layout: { ...layout.value }
  };
  emit("selectMarker", marker.kind, marker.index);
  capturePointer(event);
}

function startAgeDrag(event: PointerEvent): void {
  if (!props.editable || event.button !== 0) return;
  const point = eventPoint(event);
  if (!point) return;
  drag.value = {
    kind: "age",
    offsetX: point.x - agePoint.value.x,
    offsetY: point.y - agePoint.value.y,
    layout: { ...layout.value }
  };
  capturePointer(event);
}

function startCenterDrag(event: PointerEvent): void {
  if (!props.editable || event.button !== 0) return;
  const point = eventPoint(event);
  if (!point) return;
  const snapshot = { ...layout.value };
  const world = stageToWorld(point, snapshot);
  drag.value = {
    kind: "center",
    startWorldX: world.x,
    startWorldY: world.y,
    centerX: numberValue(props.battle.centerX, 0),
    centerY: numberValue(props.battle.centerY, 0),
    layout: snapshot
  };
  capturePointer(event);
}

function startRangeMove(event: PointerEvent): void {
  if (!props.editable || event.button !== 0) return;
  const point = eventPoint(event);
  if (!point) return;
  const snapshot = { ...layout.value };
  const world = stageToWorld(point, snapshot);
  drag.value = {
    kind: "range-move",
    startWorldX: world.x,
    startWorldY: world.y,
    centerX: numberValue(props.battle.centerX, 0),
    centerY: numberValue(props.battle.centerY, 0),
    layout: snapshot
  };
  capturePointer(event);
}

function startRangeResize(event: PointerEvent, edgeX: number, edgeY: number): void {
  if (!props.editable || event.button !== 0) return;
  const point = eventPoint(event);
  if (!point) return;
  const snapshot = { ...layout.value };
  const world = stageToWorld(point, snapshot);
  drag.value = {
    kind: "range-resize",
    edgeX,
    edgeY,
    startWorldX: world.x,
    startWorldY: world.y,
    rangeWidth: gameRange.value.worldWidth,
    rangeHeight: gameRange.value.worldHeight,
    layout: snapshot
  };
  capturePointer(event);
}

function onPointerMove(event: PointerEvent): void {
  const active = drag.value;
  if (!active) return;
  const point = eventPoint(event);
  if (!point) return;
  if (active.kind === "marker" || active.kind === "age") {
    const world = stageToWorld({
      x: point.x - active.offsetX,
      y: point.y - active.offsetY
    }, active.layout);
    const x = clamp(
      Math.round(world.x),
      0,
      WORLD_WIDTH / BATTLE_COORDINATE_SCALE
    );
    const y = clamp(
      Math.round(world.y),
      0,
      WORLD_HEIGHT / BATTLE_COORDINATE_SCALE
    );
    if (active.kind === "age") updateBattlePoints("ageX", "ageY", x, y);
    else updateMarkerPosition(active.markerKind, active.markerIndex, x, y);
    return;
  }
  const world = stageToWorld(point, active.layout);
  if (active.kind === "range-resize") {
    const deltaX = world.x - active.startWorldX;
    const deltaY = world.y - active.startWorldY;
    const width = active.edgeX
      ? active.rangeWidth + deltaX * 2 * active.edgeX
      : active.rangeWidth;
    const height = active.edgeY
      ? active.rangeHeight + deltaY * 2 * active.edgeY
      : active.rangeHeight;
    emit("update:rangeWidth", clamp(
      Math.round(width),
      MIN_RANGE_WIDTH,
      WORLD_WIDTH / BATTLE_COORDINATE_SCALE
    ));
    emit("update:rangeHeight", clamp(
      Math.round(height),
      MIN_RANGE_HEIGHT,
      WORLD_HEIGHT / BATTLE_COORDINATE_SCALE
    ));
    return;
  }
  const range = gameRange.value;
  const centerX = active.centerX + world.x - active.startWorldX;
  const centerY = active.centerY + world.y - active.startWorldY;
  const minX = active.kind === "range-move" ? range.worldWidth / 2 : 0;
  const battleWorldWidth = WORLD_WIDTH / BATTLE_COORDINATE_SCALE;
  const battleWorldHeight = WORLD_HEIGHT / BATTLE_COORDINATE_SCALE;
  const maxX = active.kind === "range-move"
    ? battleWorldWidth - range.worldWidth / 2
    : battleWorldWidth;
  const minY = active.kind === "range-move" ? range.worldHeight / 2 : 0;
  const maxY = active.kind === "range-move"
    ? battleWorldHeight - range.worldHeight / 2
    : battleWorldHeight;
  updateBattlePoints(
    "centerX",
    "centerY",
    clamp(Math.round(centerX), minX, maxX),
    clamp(Math.round(centerY), minY, maxY)
  );
}

function finishPointer(event: PointerEvent): void {
  if (!drag.value) return;
  onPointerMove(event);
  drag.value = null;
  stage.value?.releasePointerCapture?.(event.pointerId);
}

function updateBattlePoints(
  xField: "centerX" | "ageX",
  yField: "centerY" | "ageY",
  x: number,
  y: number
): void {
  emit("update:battle", { ...props.battle, [xField]: String(x), [yField]: String(y) });
}

function updateMarkerPosition(kind: MarkerKind, index: number, x: number, y: number): void {
  const listKey: MarkerListKey = kind === "flag" ? "flags" : "arrows";
  const list = props.battle[listKey];
  const marker = list.markers[index];
  if (!marker) return;
  const markers = list.markers.slice();
  markers[index] = { ...marker, x: String(x), y: String(y) };
  emit("update:battle", { ...props.battle, [listKey]: { ...list, markers } });
}

function nudgeMarker(event: KeyboardEvent, marker: StageMarker): void {
  if (!props.editable || !event.key.startsWith("Arrow")) return;
  const amount = event.shiftKey ? 10 : 1;
  const current = props.battle[marker.listKey].markers[marker.index];
  if (!current) return;
  const x = numberValue(current.x, 0)
    + (event.key === "ArrowLeft" ? -amount : event.key === "ArrowRight" ? amount : 0);
  const y = numberValue(current.y, 0)
    + (event.key === "ArrowUp" ? -amount : event.key === "ArrowDown" ? amount : 0);
  updateMarkerPosition(
    marker.kind,
    marker.index,
    clamp(x, 0, WORLD_WIDTH / BATTLE_COORDINATE_SCALE),
    clamp(y, 0, WORLD_HEIGHT / BATTLE_COORDINATE_SCALE)
  );
  event.preventDefault();
}

function markerKey(marker: StageMarker): string {
  return `${marker.kind}:${marker.index}`;
}

function markerLabel(marker: StageMarker): string {
  return `${marker.kind === "flag" ? "入口旗帜" : "入口箭头"} ${marker.index + 1}`;
}

function numberValue(value: string | undefined, fallback: number): number {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
}

function battleToWorld(value: number): number {
  return value * BATTLE_COORDINATE_SCALE;
}

function worldToBattle(value: number): number {
  return value / BATTLE_COORDINATE_SCALE;
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.max(minimum, Math.min(maximum, value));
}
</script>

<template>
  <div class="battle-panel-map-stage" :data-editable="editable">
    <svg
      ref="stage"
      viewBox="0 0 992 640"
      preserveAspectRatio="none"
      :aria-label="editable ? '原版战役面板可视化设计画布' : '原版战役面板预览'"
      @pointermove="onPointerMove"
      @pointerup="finishPointer"
      @pointercancel="finishPointer"
    >
      <defs>
        <pattern id="battle-panel-map-grid" width="32" height="32" patternUnits="userSpaceOnUse">
          <rect width="32" height="32" fill="#d6cfb9" />
          <path d="M 32 0 L 0 0 0 32" fill="none" stroke="#b8ae94" stroke-width="1" />
        </pattern>
        <clipPath id="battle-panel-map-clip">
          <rect width="992" height="640" />
        </clipPath>
      </defs>
      <g clip-path="url(#battle-panel-map-clip)">
        <rect width="992" height="640" fill="url(#battle-panel-map-grid)" />
        <image
          v-if="mapStatus === 'ready' && mapUrl"
          :href="mapUrl"
          :x="mapRect.x"
          :y="mapRect.y"
          :width="mapRect.width"
          :height="mapRect.height"
          preserveAspectRatio="none"
        />
        <rect
          class="battle-panel-map-hit-target"
          width="992"
          height="640"
          @pointerdown="startCenterDrag"
        />

        <g v-if="showRange" class="battle-panel-game-range">
          <rect
            :x="gameRange.x"
            :y="gameRange.y"
            :width="gameRange.width"
            :height="gameRange.height"
            @pointerdown.stop="startRangeMove"
          />
          <rect
            class="battle-panel-game-range__inner"
            :x="gameRange.x + 3"
            :y="gameRange.y + 3"
            :width="Math.max(0, gameRange.width - 6)"
            :height="Math.max(0, gameRange.height - 6)"
          />
          <g
            class="battle-panel-game-range__label"
            :transform="`translate(${Math.max(8, Math.min(724, gameRange.x + 8))} ${Math.max(8, gameRange.y + 8)})`"
          >
            <rect x="-5" y="-4" width="276" height="28" rx="3" />
            <text x="0" y="16">游戏实际显示范围，可拖动移动，拖边角调整大小</text>
          </g>
          <rect
            v-for="handle in rangeHandles"
            :key="`${handle.edgeX}:${handle.edgeY}`"
            class="battle-panel-range-handle"
            :x="handle.x - 5"
            :y="handle.y - 5"
            width="10"
            height="10"
            @pointerdown.stop="startRangeResize($event, handle.edgeX, handle.edgeY)"
          />
          <path
            class="battle-panel-center-cross"
            :d="`M ${centerPoint.x - 9} ${centerPoint.y} H ${centerPoint.x + 9} M ${centerPoint.x} ${centerPoint.y - 9} V ${centerPoint.y + 9}`"
          />
        </g>

        <g
          v-if="battle.age"
          class="battle-panel-age"
          :class="{ 'is-editable': editable, 'is-active': drag?.kind === 'age' }"
          :transform="`translate(${agePoint.x} ${agePoint.y})`"
          :role="editable ? 'button' : undefined"
          :tabindex="editable ? 0 : undefined"
          aria-label="年份显示位置"
          @pointerdown.stop="startAgeDrag"
        >
          <rect x="-86" y="-8" width="172" height="62" />
          <text x="0" y="42" text-anchor="middle">{{ battle.age }}</text>
        </g>

        <BattlePanelMarkerSprite
          v-for="marker in stageMarkers"
          :key="markerKey(marker)"
          :kind="marker.kind"
          :name="marker.name"
          :x="marker.x"
          :y="marker.y"
          :rotation="marker.rotation"
          :scale="marker.scale"
          :revision="revision"
          :active="drag?.kind === 'marker'
            && drag.markerKind === marker.kind
            && drag.markerIndex === marker.index
            || hoveredMarkerKey === markerKey(marker)"
          :editable="editable"
          :label="markerLabel(marker)"
          @pointerdown="startMarkerDrag($event, marker)"
          @pointerenter="hoveredMarkerKey = markerKey(marker)"
          @pointerleave="hoveredMarkerKey = ''"
          @keydown="nudgeMarker($event, marker)"
        />
      </g>
    </svg>

    <div v-if="mapStatus !== 'ready'" class="battle-panel-map-state" role="status">
      <LoaderCircle v-if="mapStatus === 'loading'" class="is-spinning" :size="20" aria-hidden="true" />
      <TriangleAlert v-else-if="mapStatus === 'error'" :size="20" aria-hidden="true" />
      <ImageOff v-else :size="20" aria-hidden="true" />
      <span>{{ mapStatus === "loading"
        ? "正在拼接原版小地图"
        : mapStatus === "error"
          ? "原版小地图读取失败"
          : "原版小地图不可用" }}</span>
    </div>
  </div>
</template>
