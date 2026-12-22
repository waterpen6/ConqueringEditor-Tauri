<script setup lang="ts">
import {
  Building2,
  ChevronDown,
  Factory,
  Flag,
  RotateCcw,
  Shield
} from "@lucide/vue";
import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import type { CanonicalMapObjectScaleProject } from "../../types/contracts";

type ScaleKey = "army" | "building" | "construction" | "flag";

const props = withDefaults(defineProps<{ embedded?: boolean }>(), {
  embedded: false
});
const emit = defineEmits<{
  preview: [configuration: CanonicalMapObjectScaleProject];
}>();
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const expanded = ref(props.embedded);
const saved = ref(false);
const flagsOnlyWithArmies = ref(false);
const saving = ref(false);
const sourceRootPath = workspace.summary?.rootPath;
let changeGeneration = 0;
let submittedGeneration = -1;
let pendingSaves = 0;
let saveTimer: ReturnType<typeof setTimeout> | null = null;
let previewFrame: number | null = null;
let interacting = false;
let disposed = false;
const draft = reactive<Record<ScaleKey, number>>({
  army: 100,
  building: 100,
  construction: 100,
  flag: 100
});

const controls = computed(() => [
  {
    key: "army" as const,
    label: locale.t("map.object-scale.army"),
    icon: Shield
  },
  {
    key: "flag" as const,
    label: locale.t("map.object-scale.flag"),
    icon: Flag
  },
  {
    key: "building" as const,
    label: locale.t("map.object-scale.building"),
    icon: Building2
  },
  {
    key: "construction" as const,
    label: locale.t("map.object-scale.construction"),
    icon: Factory
  }
]);
const configuration = computed(() => workspace.mapObjectScale);
const busy = computed(() => Boolean(workspace.busyAction));
const editable = computed(() => workspace.mapObjectScaleEditSupported);
const changed = computed(() => {
  const current = configuration.value;
  if (!current) return false;
  return draft.army !== current.armyScalePercent
    || draft.building !== current.buildingScalePercent
    || draft.construction !== (
      current.constructionScalePercent ?? current.buildingScalePercent
    )
    || draft.flag !== current.flagScalePercent
    || flagsOnlyWithArmies.value !== Boolean(current.flagsOnlyWithArmies);
});
const localizedError = computed(() =>
  workspace.interfaceEditMessage
    ? locale.localizeMessage(workspace.interfaceEditMessage)
    : ""
);

watch(configuration, () => {
  
  if (!saving.value && !interacting && !saveTimer) resetDraft();
}, { immediate: true });

watch(() => workspace.displayHistoryEpoch, () => {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
  changeGeneration += 1;
  submittedGeneration = changeGeneration;
  resetDraft();
});

function resetDraft(): void {
  draft.army = configuration.value?.armyScalePercent ?? 100;
  draft.building = configuration.value?.buildingScalePercent ?? 100;
  draft.construction = configuration.value?.constructionScalePercent
    ?? configuration.value?.buildingScalePercent
    ?? 100;
  draft.flag = configuration.value?.flagScalePercent ?? 100;
  flagsOnlyWithArmies.value = configuration.value?.flagsOnlyWithArmies ?? false;
  saved.value = false;
  emitPreview();
}

function resetToDefaults(): void {
  draft.army = 100;
  draft.building = 100;
  draft.construction = 100;
  draft.flag = 100;
  saved.value = false;
  changeGeneration += 1;
  emitPreview();
  scheduleSave();
}

function updateScale(key: ScaleKey, value: string): void {
  draft[key] = Math.min(200, Math.max(25, Number(value)));
  saved.value = false;
  changeGeneration += 1;
  emitPreview();
  scheduleSave();
}

function updateFlagVisibility(event: Event): void {
  flagsOnlyWithArmies.value = (event.target as HTMLInputElement).checked;
  saved.value = false;
  changeGeneration += 1;
  emitPreview();
  scheduleSave();
}

function emitPreview(): void {
  if (previewFrame !== null || disposed) return;
  previewFrame = requestAnimationFrame(() => {
    previewFrame = null;
    publishPreview();
  });
}

function publishPreview(): void {
  emit("preview", {
    initialized: configuration.value?.initialized ?? false,
    file: configuration.value?.file,
    armyScalePercent: draft.army,
    buildingScalePercent: draft.building,
    constructionScalePercent: draft.construction,
    flagScalePercent: draft.flag,
    flagsOnlyWithArmies: flagsOnlyWithArmies.value
  });
}

function scheduleSave(delay = 0): void {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
  if (interacting || disposed) return;
  saveTimer = setTimeout(() => {
    saveTimer = null;
    void persist();
  }, delay);
}

function beginInteraction(): void {
  interacting = true;
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
}

function endInteraction(): void {
  if (!interacting) return;
  interacting = false;
  scheduleSave(0);
}

async function persist(): Promise<void> {
  if (!editable.value || !changed.value || interacting
    || (saving.value && submittedGeneration === changeGeneration)) return;
  if (workspace.summary?.rootPath !== sourceRootPath) return;
  const generation = changeGeneration;
  const epoch = workspace.displayHistoryEpoch;
  submittedGeneration = generation;
  pendingSaves += 1;
  saving.value = true;
  try {
    const success = await workspace.replaceMapObjectScale(
      draft.army,
      draft.building,
      draft.construction,
      draft.flag,
      flagsOnlyWithArmies.value
    );
    if (epoch === workspace.displayHistoryEpoch) saved.value = success && generation === changeGeneration;
  } finally {
    pendingSaves -= 1;
    saving.value = pendingSaves > 0;
  }
}

onBeforeUnmount(() => {
  disposed = true;
  interacting = false;
  if (previewFrame !== null) cancelAnimationFrame(previewFrame);
  previewFrame = null;
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
  void persist();
});
</script>

<template>
  <section
    class="map-object-scale-control"
    :class="{
      'is-expanded': expanded,
      'glass-map-tool': !props.embedded,
      'is-embedded': props.embedded
    }"
    :aria-label="locale.t('map.object-scale.title')"
    :aria-busy="busy"
  >
    <div class="map-object-scale-toolbar">
      <button
        class="map-object-scale-toggle"
        type="button"
        :aria-expanded="expanded"
        :aria-controls="expanded ? 'map-object-scale-panel' : undefined"
        @click="expanded = !expanded"
      >
        <Shield :size="17" aria-hidden="true" />
        <strong>{{ locale.t("map.object-scale.title") }}</strong>
        <span class="map-object-scale-summary">
          {{ draft.army }} / {{ draft.flag }} / {{ draft.building }} / {{ draft.construction }}%
        </span>
        <ChevronDown :size="16" aria-hidden="true" />
      </button>
      <button
        class="icon-button"
        type="button"
        :disabled="!editable || busy"
        :aria-label="locale.t('map.object-scale.reset')"
        :title="locale.t('map.object-scale.reset')"
        @click="resetToDefaults"
      >
        <RotateCcw :size="16" aria-hidden="true" />
      </button>
    </div>

    <div v-if="expanded" id="map-object-scale-panel" class="map-object-scale-panel">
      <div v-for="control in controls" :key="control.key" class="map-object-scale-row">
        <span class="map-object-scale-label">
          <component :is="control.icon" :size="16" aria-hidden="true" />
          {{ control.label }}
        </span>
        <SmartNumberControl
          :model-value="draft[control.key]"
          :min="25"
          :max="200"
          :step="5"
          value-suffix="%"
          variant="range"
          :disabled="!editable"
          :aria-label="control.label"
          @interaction-start="beginInteraction"
          @interaction-end="endInteraction"
          @update="updateScale(control.key, $event)"
        />
      </div>

        <label class="map-object-scale-visibility">
          <input type="checkbox" :checked="flagsOnlyWithArmies" :disabled="!editable" @change="updateFlagVisibility" />
          <span>隐藏无驻军旗帜<small>迷雾中仅显示可观测到的驻军旗帜</small></span>
        </label>
      <div class="map-object-scale-actions">
        <span v-if="!editable" class="map-object-scale-status">
          {{ locale.t("map.object-scale.unavailable") }}
        </span>
        <span v-else-if="localizedError" class="map-object-scale-status is-error" role="alert">
          {{ localizedError }}
          <button type="button" class="button button--quiet" :disabled="!editable || saving" @click="persist">重试保存</button>
        </span>
        <span v-else class="map-object-scale-status">
          {{ locale.t(configuration?.initialized ? "map.object-scale.configured" : "map.object-scale.default") }}
        </span>
      </div>
    </div>
  </section>
</template>
