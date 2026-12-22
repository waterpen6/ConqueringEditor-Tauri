<script setup lang="ts">
import { computed } from "vue";
import { useManagedImagePreview } from "../../composables/use-managed-image-preview";
import type { ManagedImagePreviewPayload } from "../../types/contracts";

interface GlyphMetric {
  solid?: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  offsetX: number;
  offsetY: number;
  advance: number;
}

interface BitmapFontDefinition {
  textureWidth: number;
  textureHeight: number;
  lineHeight: number;
  metrics: Readonly<Record<string, GlyphMetric>>;
}

const props = withDefaults(defineProps<{
  text: string;
  font: "num3" | "num4";
  fontSize: number;
  color: string;
  request: ManagedImagePreviewPayload<object> | null;
  revision?: number;
}>(), {
  revision: undefined
});

const num3Metrics: Readonly<Record<string, GlyphMetric>> = Object.freeze({
  "-": { x: 0, y: 0, width: 11, height: 4, offsetX: -1, offsetY: -13, advance: 11 },
  "0": { x: 11, y: 0, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 },
  "1": { x: 27, y: 0, width: 10, height: 22, offsetX: -4, offsetY: -1, advance: 17 },
  "2": { x: 37, y: 0, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 },
  "3": { x: 53, y: 0, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 },
  "4": { x: 69, y: 0, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 },
  "5": { x: 85, y: 0, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 },
  "6": { x: 101, y: 0, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 },
  "7": { x: 0, y: 22, width: 15, height: 22, offsetX: -2, offsetY: -1, advance: 17 },
  "8": { x: 15, y: 22, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 },
  "9": { x: 31, y: 22, width: 16, height: 22, offsetX: -1, offsetY: -1, advance: 17 }
});

const num4Metrics: Readonly<Record<string, GlyphMetric>> = Object.freeze({
  
  "-": { x: 0, y: 0, width: 11, height: 4, offsetX: 0, offsetY: -14, advance: 15, solid: true },
  " ": { x: 0, y: 0, width: 3, height: 3, offsetX: 0, offsetY: -26, advance: 18 },
  "$": { x: 3, y: 0, width: 18, height: 30, offsetX: -1, offsetY: -1, advance: 19 },
  "0": { x: 46, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "1": { x: 64, y: 0, width: 10, height: 25, offsetX: -5, offsetY: -3, advance: 19 },
  "2": { x: 74, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "3": { x: 92, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "4": { x: 110, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "5": { x: 128, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "6": { x: 146, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "7": { x: 164, y: 0, width: 17, height: 25, offsetX: -2, offsetY: -3, advance: 19 },
  "8": { x: 181, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "9": { x: 199, y: 0, width: 18, height: 25, offsetX: -1, offsetY: -3, advance: 19 },
  "D": { x: 44, y: 30, width: 24, height: 25, offsetX: -2, offsetY: -3, advance: 26 },
  "N": { x: 0, y: 62, width: 23, height: 25, offsetX: -2, offsetY: -3, advance: 25 },
  "O": { x: 23, y: 62, width: 26, height: 25, offsetX: -2, offsetY: -3, advance: 28 },
  "R": { x: 93, y: 62, width: 22, height: 25, offsetX: -2, offsetY: -3, advance: 22 },
  "U": { x: 156, y: 62, width: 22, height: 25, offsetX: -2, offsetY: -3, advance: 24 }
});

const fonts: Readonly<Record<"num3" | "num4", BitmapFontDefinition>> = Object.freeze({
  num3: { textureWidth: 128, textureHeight: 64, lineHeight: 24, metrics: num3Metrics },
  num4: { textureWidth: 256, textureHeight: 256, lineHeight: 38, metrics: num4Metrics }
});

const { url } = useManagedImagePreview(
  () => props.request,
  () => props.revision
);
const definition = computed(() => fonts[props.font]);
const scale = computed(() => Math.max(0.25, props.fontSize / definition.value.lineHeight));
const runs = computed(() => {
  let cursor = 0;
  return Array.from(props.text).flatMap((character, index) => {
    const metric = definition.value.metrics[character];
    if (!metric) return [];
    const run = { key: `${index}:${character}`, metric, cursor };
    cursor += metric.advance;
    return [run];
  });
});
const width = computed(() => runs.value.reduce(
  (result, run) => Math.max(result, run.cursor + run.metric.advance),
  0
) * scale.value);
const rootStyle = computed(() => ({
  width: `${width.value}px`,
  height: `${definition.value.lineHeight * scale.value}px`,
  color: props.color
}));

function glyphStyle(run: (typeof runs.value)[number]): Record<string, string> {
  const metric = run.metric;
  const font = definition.value;
  const imageUrl = !metric.solid && url.value ? `url(${JSON.stringify(url.value)})` : "none";
  return {
    left: `${(run.cursor + metric.offsetX) * scale.value}px`,
    top: `${-metric.offsetY * scale.value}px`,
    width: `${metric.width * scale.value}px`,
    height: `${metric.height * scale.value}px`,
    backgroundColor: "currentColor",
    WebkitMaskImage: imageUrl,
    maskImage: imageUrl,
    WebkitMaskSize: `${font.textureWidth * scale.value}px ${font.textureHeight * scale.value}px`,
    maskSize: `${font.textureWidth * scale.value}px ${font.textureHeight * scale.value}px`,
    WebkitMaskPosition: `${-metric.x * scale.value}px ${-metric.y * scale.value}px`,
    maskPosition: `${-metric.x * scale.value}px ${-metric.y * scale.value}px`
  };
}
</script>

<template>
  <span class="game-bitmap-text" :style="rootStyle" aria-hidden="true">
    <span
      v-for="run in runs"
      :key="run.key"
      class="game-bitmap-text__glyph"
      :style="glyphStyle(run)"
    />
  </span>
</template>

<style scoped>
.game-bitmap-text {
  position: relative;
  display: block;
  flex: 0 0 auto;
  pointer-events: none;
}

.game-bitmap-text__glyph {
  position: absolute;
  display: block;
  -webkit-mask-repeat: no-repeat;
  mask-repeat: no-repeat;
}
</style>
