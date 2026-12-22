<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Expand, LoaderCircle } from "@lucide/vue";
import { useWorkspaceStore } from "../../stores/workspace";
import { resolveMapCapability } from "../../stores/workspace/shared";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import type { ImportedMapSummary } from "../../types/contracts";

const props = defineProps<{ importId: string; map: ImportedMapSummary }>();
const workspace = useWorkspaceStore();
const multiplier = ref(1);
const customWidth = ref<number | null>(null);
const customHeight = ref<number | null>(null);
const keepRatio = ref(true);
const confirming = ref(false);
const error = ref("");
const saved = ref(false);
const busy = computed(() => Boolean(workspace.busyAction) || workspace.backgroundOperationActive);
const artifact = computed(() => workspace.importedProjectArtifacts.find((item) => item.importId === props.importId));
const capability = computed(() => resolveMapCapability(artifact.value, props.map, "map-resize-edit"));
const alignToGrid = (value: number) => Math.max(props.map.gridSize, Math.round(value / props.map.gridSize) * props.map.gridSize);
const width = computed(() => customWidth.value !== null ? Number(customWidth.value) : alignToGrid(props.map.width * Number(multiplier.value)));
const height = computed(() => customHeight.value !== null ? Number(customHeight.value) : alignToGrid(props.map.height * Number(multiplier.value)));
const valid = computed(() => Number.isFinite(Number(multiplier.value)) && Number(multiplier.value) > 0
  && Number.isSafeInteger(width.value) && Number.isSafeInteger(height.value)
  && width.value >= props.map.gridSize && height.value >= props.map.gridSize
  && width.value <= 0x7fffffff && height.value <= 0x7fffffff
  && width.value % props.map.gridSize === 0 && height.value % props.map.gridSize === 0
  && BigInt(width.value / props.map.gridSize) * BigInt(height.value / props.map.gridSize) * 2n + 8n <= 0x7fffffffn);
const changed = computed(() => width.value !== props.map.width || height.value !== props.map.height);
const tileCount = computed(() => Math.ceil(width.value / 500) * Math.ceil(height.value / 500));

function updateDimension(axis: "width" | "height"): void {
  if (!keepRatio.value) return;
  if (axis === "width" && width.value > 0 && Number.isFinite(width.value)) {
    customHeight.value = alignToGrid(width.value * props.map.height / props.map.width);
  } else if (axis === "height" && height.value > 0 && Number.isFinite(height.value)) {
    customWidth.value = alignToGrid(height.value * props.map.width / props.map.height);
  }
}

watch(() => [props.importId, props.map.mapId, props.map.width, props.map.height], () => {
  multiplier.value = 1;
  customWidth.value = null;
  customHeight.value = null;
  confirming.value = false;
  error.value = "";
  saved.value = false;
});
watch([multiplier, customWidth, customHeight], () => { confirming.value = false; saved.value = false; error.value = ""; });

async function apply(): Promise<void> {
  if (busy.value || !valid.value || !changed.value || capability.value?.status !== "supported") return;
  if (!confirming.value) { confirming.value = true; return; }
  const target = { importId: props.importId, mapId: props.map.mapId, width: width.value, height: height.value,
    sourceWidth: props.map.width, sourceHeight: props.map.height };
  if (workspaceLeaveGuardRegistry.listAllBlocking().length && !await workspace.saveCheckpoint()) return;
  if (target.importId !== props.importId || target.mapId !== props.map.mapId
    || target.sourceWidth !== props.map.width || target.sourceHeight !== props.map.height) return;
  saved.value = await workspace.resizeMap(target.importId, target.mapId, target.width, target.height);
  if (!saved.value) error.value = workspace.errorMessage || "地图尺寸未修改。";
  confirming.value = false;
}
</script>

<template>
  <section class="map-resize-control" aria-label="实际地图尺寸">
    <header><strong>实际地图尺寸</strong><span>{{ map.width }} × {{ map.height }}</span></header>
    <fieldset :disabled="busy || capability?.status !== 'supported'">
      <label>自定义宽度
        <input v-model.number="customWidth" type="number" :min="map.gridSize" max="2147483647" :step="map.gridSize" aria-label="自定义地图宽度" @input="updateDimension('width')" />
      </label>
      <label>自定义高度
        <input v-model.number="customHeight" type="number" :min="map.gridSize" max="2147483647" :step="map.gridSize" aria-label="自定义地图高度" @input="updateDimension('height')" />
      </label>
      <label>宽高倍率
        <input v-model.number="multiplier" type="number" min="0.001" step="any" aria-label="实际地图宽高倍率" @input="customWidth = null; customHeight = null" />
      </label>
      <label>常用倍率
        <select v-model.number="multiplier" aria-label="选择地图倍率" @change="customWidth = null; customHeight = null">
          <option :value="0.5">0.5 倍</option><option :value="0.75">0.75 倍</option>
          <option :value="1">1 倍</option><option :value="1.25">1.25 倍</option>
          <option :value="1.5">1.5 倍</option><option :value="2">2 倍</option>
        </select>
      </label>
      <label class="ratio-option"><input v-model="keepRatio" type="checkbox" @change="updateDimension('width')" />保持宽高比例</label>
    </fieldset>
    <p>关闭保持比例后可独立设置宽高，地图内容按两个方向拉伸；尺寸需对齐 {{ map.gridSize }} 像素网格。</p>
    <dl v-if="valid">
      <div><dt>目标尺寸</dt><dd>{{ width }} × {{ height }}</dd></div>
      <div><dt>面积倍率</dt><dd>{{ ((width * height) / (map.width * map.height)).toFixed(2) }} 倍</dd></div>
      <div><dt>背景瓦片</dt><dd>{{ tileCount }}</dd></div>
    </dl>
    <p v-if="capability?.status !== 'supported'" class="form-error">{{ capability?.message || '当前地图不支持实际尺寸修改。' }}</p>
    <p v-else-if="!valid" class="form-error">请输入对齐 {{ map.gridSize }} 像素网格的正整数宽高；单边及网格文件均不能超过运行端整数范围。</p>
    <p v-if="confirming" role="status">将修改这张地图及所有引用它的剧本。地块 ID 和驻军不变；缩小可能损失细小地块，放大会增加资源量。旧游戏存档不应继续使用。</p>
    <p v-if="error" class="form-error" role="alert">{{ error }}</p>
    <p v-if="saved" role="status">实际尺寸已写入编辑副本，待保存部署。</p>
    <button class="button button--quiet" type="button"
      :disabled="busy || !valid || !changed || capability?.status !== 'supported'" @click="apply">
      <LoaderCircle v-if="workspace.busyAction === 'resize-map'" class="operation-spinner" :size="16" aria-hidden="true" />
      <Expand v-else :size="16" aria-hidden="true" />
      {{ workspace.busyAction === 'resize-map' ? '正在重生成…' : confirming ? '确认修改实际尺寸' : '应用实际尺寸' }}
    </button>
  </section>
</template>

<style scoped>
.map-resize-control { display: grid; gap: 10px; padding: 12px; border-bottom: 1px solid var(--border-subtle); font-size: 0.8125rem; }
header { display: flex; flex-wrap: wrap; gap: 8px; justify-content: space-between; }
fieldset { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; min-width: 0; padding: 0; border: 0; margin: 0; }
label { display: grid; gap: 5px; min-width: 0; }
.ratio-option { grid-column: 1 / -1; display: flex; align-items: center; gap: 8px; }
.ratio-option input { width: auto; min-height: auto; }
input, select { box-sizing: border-box; width: 100%; min-width: 0; min-height: 34px; padding: 4px 8px; color: var(--text-primary); background: var(--surface-inset); border: 1px solid var(--border-subtle); border-radius: 4px; }
dl { display: flex; flex-wrap: wrap; gap: 8px 20px; margin: 0; }
dl div { display: grid; gap: 3px; }
dt { color: var(--text-secondary); } dd { margin: 0; font-variant-numeric: tabular-nums; }
p { margin: 0; line-height: 1.6; overflow-wrap: anywhere; }
button { white-space: normal; }
</style>
