<script setup lang="ts">
import { BoxSelect, Eye, MousePointer2 } from "@lucide/vue";
import { computed, onScopeDispose, watch } from "vue";
import { mainHudElementCanvasSize, mainHudElementLabelKey } from "../../features/main-hud/model";
import { useLocaleStore } from "../../stores/locale";
import { useMainHudStore } from "../../stores/main-hud";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalMainHudRect } from "../../types/contracts";

const props = withDefaults(defineProps<{ roundPopup?: boolean }>(), {
  roundPopup: false
});

const workspace = useWorkspaceStore();
const mainHud = useMainHudStore();
const locale = useLocaleStore();
const detachHost = mainHud.attachHost();

const project = computed(() => workspace.mainHud);
const layout = computed(() => mainHud.draft);
const controlsDisabled = computed(() => Boolean(workspace.busyAction)
  && !(mainHud.saving && workspace.busyAction === "replace-main-hud-layout"));
const selectedLabel = computed(() => locale.t(mainHudElementLabelKey(mainHud.selectedElement)));

watch([project, () => workspace.displayHistoryEpoch], ([value]) => mainHud.synchronize(value, workspace.displayHistoryEpoch), { immediate: true });
onScopeDispose(detachHost);

function patchNumber(field: keyof CanonicalMainHudRect, event: Event): void {
  const input = event.currentTarget as HTMLInputElement;
  if (input.value === "" || !input.validity.valid) return;
  const value = input.valueAsNumber;
  const current = mainHud.selectedRect;
  if (!current) return;
  if (field === "width") mainHud.resizeSelected(value, current.height);
  else if (field === "height") mainHud.resizeSelected(current.width, value);
  else mainHud.patchSelectedRect({ [field]: value });
}

function maximum(field: keyof CanonicalMainHudRect): number {
  const board = mainHudElementCanvasSize(mainHud.selectedElement, mainHud.selectedVariant);
  const rect = mainHud.selectedRect;
  if (!rect) return field === "x" || field === "width" ? board.width : board.height;
  if (field === "x") return board.width - rect.width;
  if (field === "y") return board.height - rect.height;
  if (field === "width") return board.width - rect.x;
  return board.height - rect.y;
}
</script>

<template>
  <aside class="inspector-dock glass-panel main-hud-inspector" aria-labelledby="main-hud-inspector-title">
    <header class="inspector-heading">
      <div>
        <p class="eyebrow">{{ locale.t("main-hud.inspector.eyebrow") }}</p>
        <h2 id="main-hud-inspector-title">{{ locale.t("main-hud.inspector.title") }}</h2>
        <span v-if="layout">
          {{ selectedLabel }} · {{ locale.t(props.roundPopup ? "main-hud.round-popup.canvas-size" : `main-hud.variant.${mainHud.selectedVariant}`) }}
        </span>
      </div>
    </header>

    <div v-if="!project || !layout || !mainHud.selectedRect" class="inspector-empty">
      <MousePointer2 :size="22" aria-hidden="true" />
      <span>{{ locale.t("main-hud.inspector.empty") }}</span>
    </div>

    <template v-else>
      <fieldset class="inspector-fieldset" :disabled="controlsDisabled">
        <legend class="visually-hidden">{{ locale.t("main-hud.inspector.title") }}</legend>
        <section class="inspector-section">
          <h3><BoxSelect :size="17" aria-hidden="true" />{{ locale.t("main-hud.inspector.geometry") }}</h3>
          <div class="field-grid">
            <label v-for="field in ['x', 'y', 'width', 'height'] as const" :key="field" class="field field--flush" :for="`main-hud-${field}`">
              <span>{{ locale.t(`main-hud.inspector.${field}`) }}</span>
              <input
                :id="`main-hud-${field}`"
                :value="mainHud.selectedRect[field]"
                type="number"
                :min="field === 'width' || field === 'height' ? 16 : 0"
                :max="maximum(field)"
                step="1"
                inputmode="numeric"
                @input="patchNumber(field, $event)"
              />
            </label>
          </div>
        </section>

        <section class="inspector-section">
          <h3><Eye :size="17" aria-hidden="true" />{{ locale.t("main-hud.inspector.visibility") }}</h3>
          <label class="inspector-toggle">
            <input :checked="mainHud.selected?.visible" type="checkbox" @change="mainHud.setVisible(($event.currentTarget as HTMLInputElement).checked)" />
            <span class="toggle-track" aria-hidden="true"><span /></span>
            <span>{{ locale.t(mainHud.selected?.visible ? "main-hud.element.visible" : "main-hud.element.hidden") }}</span>
          </label>
        </section>
      </fieldset>
    </template>
  </aside>
</template>
