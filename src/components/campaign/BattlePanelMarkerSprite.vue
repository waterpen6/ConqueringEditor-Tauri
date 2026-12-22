<script setup lang="ts">
import { computed } from "vue";
import { useManagedImagePreview } from "../../composables/use-managed-image-preview";
import type { BattlePanelImagePreviewPayload } from "../../types/contracts";

const props = defineProps<{
  kind: "flag" | "arrow";
  name: string;
  x: number;
  y: number;
  rotation: number;
  scale: number;
  revision?: number;
  active: boolean;
  editable: boolean;
  label: string;
}>();
const emit = defineEmits<{
  pointerdown: [event: PointerEvent];
  pointerenter: [];
  pointerleave: [];
  keydown: [event: KeyboardEvent];
}>();

const request = computed<BattlePanelImagePreviewPayload>(() => ({
  resourceId: "project-battle-presentation",
  selector: { kind: "marker", markerKind: props.kind, name: props.name }
}));
const { url, status } = useManagedImagePreview(request, () => props.revision);
const transform = computed(() =>
  `translate(${props.x} ${props.y}) rotate(${props.rotation}) scale(${props.scale})`
);
const visualBounds = computed(() => markerVisualBounds(props.kind, props.name));
const focusBounds = computed(() => ({
  x: visualBounds.value.x - 4,
  y: visualBounds.value.y - 4,
  width: visualBounds.value.width + 8,
  height: visualBounds.value.height + 8
}));

interface MarkerVisualBounds {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly anchorX: number;
  readonly anchorY: number;
}

const ARROW_BOUNDS: Readonly<Record<string, MarkerVisualBounds>> = Object.freeze({
  blue_01: { x: -15, y: -26, width: 123, height: 48, anchorX: 15, anchorY: 26 },
  blue_02: { x: -8, y: -23, width: 123, height: 45, anchorX: 8, anchorY: 23 },
  blue_03: { x: -7, y: -49, width: 124, height: 97, anchorX: 7, anchorY: 49 },
  blue_04: { x: -31, y: -8, width: 142, height: 49, anchorX: 31, anchorY: 8 },
  red_01: { x: -16, y: -22, width: 123, height: 48, anchorX: 16, anchorY: 22 },
  red_02: { x: -7, y: -22, width: 123, height: 45, anchorX: 7, anchorY: 22 },
  red_03: { x: -7, y: -48, width: 124, height: 97, anchorX: 7, anchorY: 48 },
  red_04: { x: -32, y: -8, width: 142, height: 49, anchorX: 32, anchorY: 8 }
});

function markerVisualBounds(kind: "flag" | "arrow", name: string): MarkerVisualBounds {
  if (kind === "flag") {
    return { x: -3, y: -3, width: 76, height: 53, anchorX: 3, anchorY: 3 };
  }
  return ARROW_BOUNDS[name] ?? ARROW_BOUNDS.red_01!;
}
</script>

<template>
  <g
    class="battle-panel-marker-sprite"
    :class="[`is-${kind}`, { 'is-active': active, 'is-editable': editable }]"
    :transform="transform"
    :role="editable ? 'button' : undefined"
    :tabindex="editable ? 0 : undefined"
    :aria-label="editable ? label : undefined"
    :data-marker-kind="kind"
    :data-marker-name="name"
    :data-native-width="visualBounds.width"
    :data-native-height="visualBounds.height"
    :data-anchor-x="visualBounds.anchorX"
    :data-anchor-y="visualBounds.anchorY"
    @pointerdown="emit('pointerdown', $event)"
    @pointerenter="emit('pointerenter')"
    @pointerleave="emit('pointerleave')"
    @keydown="emit('keydown', $event)"
  >
    <rect
      v-if="editable"
      class="battle-panel-marker-hit-target"
      :x="visualBounds.x"
      :y="visualBounds.y"
      :width="visualBounds.width"
      :height="visualBounds.height"
    />
    <image
      v-if="status === 'ready' && url"
      :href="url"
      x="-128"
      y="-128"
      width="256"
      height="256"
      preserveAspectRatio="xMidYMid meet"
    />
    <g v-else class="battle-panel-marker-fallback" aria-hidden="true">
      <template v-if="kind === 'flag'">
        <path d="M -3 -28 L -3 29" />
        <path d="M 0 -25 L 30 -16 L 0 -5 Z" />
        <ellipse cx="-3" cy="30" rx="10" ry="4" />
      </template>
      <template v-else>
        <path d="M -34 0 H 19" />
        <path d="M 12 -14 L 35 0 L 12 14 Z" />
      </template>
    </g>
    <rect
      v-if="active"
      class="battle-panel-marker-focus"
      :x="focusBounds.x"
      :y="focusBounds.y"
      :width="focusBounds.width"
      :height="focusBounds.height"
      rx="4"
      vector-effect="non-scaling-stroke"
    />
  </g>
</template>
