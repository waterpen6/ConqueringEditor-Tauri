<script setup lang="ts">
import { CircleDollarSign, Factory, Move, X } from "@lucide/vue";
import { computed, onMounted } from "vue";
import {
  useDraggableResizablePanel,
  type FloatingPanelResizeHandle
} from "../../composables/use-draggable-resizable-panel";
import { useInputBindingLabel } from "../../composables/use-input-binding-label";
import { useKeybindingStore } from "../../stores/keybindings";
import { useShellStore } from "../../stores/shell";
import type { MapToolTranslate } from "../contracts";
import type {
  ScenarioIncomeBrushScope,
  ScenarioIncomeBrushToolController,
  ScenarioIncomeBrushValueKind
} from "../controllers/scenario-income-brush";
import { scenarioIncomeBrushModeCommandId } from "../scenario-income-brush-command";

const props = defineProps<{
  controller: ScenarioIncomeBrushToolController;
  translate: MapToolTranslate;
}>();

defineEmits<{ close: [] }>();

const keybindings = useKeybindingStore();
const shell = useShellStore();
const bindingLabel = useInputBindingLabel();
const RESIZE_HANDLES: readonly FloatingPanelResizeHandle[] = [
  "n", "ne", "e", "se", "s", "sw", "w", "nw"
];
const {
  beginDrag,
  beginResize,
  ensureVisible,
  isInteracting,
  panelStyle
} = useDraggableResizablePanel({
  initialWidth: 430,
  initialHeight: 340,
  minWidth: 280,
  minHeight: 270,
  viewportMargin: 12
});
const moneyShortcut = computed(() => shortcutLabel("tax"));
const industryShortcut = computed(() => shortcutLabel("industry"));

onMounted(ensureVisible);

function setScope(scope: ScenarioIncomeBrushScope): void {
  props.controller.setScope(scope);
}

function setMode(kind: ScenarioIncomeBrushValueKind): void {
  props.controller.beginValueEntry(kind);
}

function onIncomeInput(kind: ScenarioIncomeBrushValueKind, event: Event): void {
  const value = Number((event.currentTarget as HTMLInputElement).value);
  if (kind === "tax") props.controller.setTaxValue(value);
  else props.controller.setIndustryValue(value);
}

function shortcutLabel(kind: ScenarioIncomeBrushValueKind): string {
  const commandId = scenarioIncomeBrushModeCommandId(shell.activeModuleId, kind);
  const binding = keybindings.bindings.find(
    (candidate) => candidate.commandId === commandId
  )?.effectiveBindings[0];
  return binding ? bindingLabel(binding) : kind === "tax" ? "M" : "F";
}
</script>

<template>
  <Teleport to="body">
    <aside
      class="scenario-income-panel"
      :class="{ 'is-interacting': isInteracting, 'is-error': controller.error.value }"
      :style="panelStyle"
      role="dialog"
      aria-modal="false"
      aria-labelledby="scenario-income-title"
      @pointerdown.stop
      @contextmenu.prevent.stop
    >
      <header class="scenario-income-header" @pointerdown="beginDrag">
        <span class="scenario-income-heading-icon" aria-hidden="true">
          <CircleDollarSign :size="19" />
        </span>
        <div>
          <strong id="scenario-income-title">税收设置</strong>
          <span>M / F 选择资源，输入数值后点击地块</span>
        </div>
        <Move :size="15" aria-hidden="true" />
        <button
          class="icon-button"
          type="button"
          :disabled="controller.busy.value"
          aria-label="退出税收设置"
          title="退出税收设置"
          @pointerdown.stop
          @click="$emit('close')"
        >
          <X :size="17" aria-hidden="true" />
        </button>
      </header>

      <div class="scenario-income-body">
        <section class="scenario-income-section">
          <span class="scenario-income-label">生效范围</span>
          <div class="scenario-income-scope" role="group" aria-label="收入生效范围">
            <button
              type="button"
              :class="{ 'is-active': controller.scope.value === 'scenario' }"
              :aria-pressed="controller.scope.value === 'scenario'"
              :disabled="!controller.scenarioScopeSupported.value || controller.busy.value"
              @click="setScope('scenario')"
            >当前剧本</button>
            <button
              type="button"
              :class="{ 'is-active': controller.scope.value === 'global' }"
              :aria-pressed="controller.scope.value === 'global'"
              :disabled="!controller.globalScopeSupported.value || controller.busy.value"
              @click="setScope('global')"
            >全局地图</button>
          </div>
        </section>

        <section class="scenario-income-section scenario-income-modes">
          <button
            type="button"
            :class="{ 'is-active': controller.activeKind.value === 'tax' }"
            :aria-pressed="controller.activeKind.value === 'tax'"
            :disabled="controller.busy.value"
            @click="setMode('tax')"
          >
            <CircleDollarSign :size="17" aria-hidden="true" />
            <span><strong>金钱</strong><small>默认 {{ controller.taxValue.value }}</small></span>
            <kbd>{{ moneyShortcut }}</kbd>
          </button>
          <button
            type="button"
            :class="{ 'is-active': controller.activeKind.value === 'industry' }"
            :aria-pressed="controller.activeKind.value === 'industry'"
            :disabled="controller.busy.value"
            @click="setMode('industry')"
          >
            <Factory :size="17" aria-hidden="true" />
            <span><strong>工业</strong><small>默认 {{ controller.industryValue.value }}</small></span>
            <kbd>{{ industryShortcut }}</kbd>
          </button>
        </section>

        <section class="scenario-income-section scenario-income-values">
          <label>
            <span>金钱默认值</span>
            <input
              type="number"
              min="0"
              max="9999"
              step="1"
              :value="controller.taxValue.value"
              :disabled="controller.busy.value"
              @input="onIncomeInput('tax', $event)"
            />
          </label>
          <label>
            <span>工业默认值</span>
            <input
              type="number"
              min="0"
              max="9999"
              step="1"
              :value="controller.industryValue.value"
              :disabled="controller.busy.value"
              @input="onIncomeInput('industry', $event)"
            />
          </label>
        </section>

        <p
          class="scenario-income-feedback"
          :class="{ 'is-error': controller.error.value }"
          :role="controller.error.value ? 'alert' : 'status'"
          aria-live="polite"
        >{{ controller.feedback.value }}</p>
      </div>

      <button
        v-for="handle in RESIZE_HANDLES"
        :key="handle"
        class="scenario-income-resize-handle"
        :class="`scenario-income-resize-handle--${handle}`"
        type="button"
        tabindex="-1"
        aria-hidden="true"
        @pointerdown.stop="beginResize($event, handle)"
      />
    </aside>
  </Teleport>
</template>

<style scoped>
.scenario-income-panel {
  container-type: inline-size;
  position: fixed;
  z-index: 135;
  min-width: min(280px, calc(100vw - 24px));
  min-height: min(270px, calc(100vh - 24px));
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: color-mix(in srgb, var(--surface-solid) 97%, transparent);
  box-shadow: var(--shadow-modal);
}

.scenario-income-panel.is-error { border-color: color-mix(in srgb, var(--danger) 48%, var(--border-subtle)); }
.scenario-income-header { min-width: 0; min-height: 58px; display: grid; grid-template-columns: 34px minmax(0, 1fr) 18px 36px; align-items: center; gap: 8px; padding: 7px 8px 7px 11px; border-bottom: 1px solid var(--border-subtle); cursor: grab; touch-action: none; user-select: none; }
.scenario-income-panel.is-interacting .scenario-income-header { cursor: grabbing; }
.scenario-income-header > div { min-width: 0; display: grid; gap: 2px; }
.scenario-income-header strong { font-size: 0.8125rem; }
.scenario-income-header span { color: var(--text-muted); font-size: 0.625rem; overflow-wrap: anywhere; }
.scenario-income-header > .icon-button { width: 36px; height: 36px; }
.scenario-income-heading-icon { width: 32px; height: 32px; display: grid; place-items: center; border-radius: 6px; background: var(--accent-soft); color: var(--accent-strong) !important; }
.scenario-income-body { min-width: 0; min-height: 0; display: grid; align-content: start; overflow: auto; }
.scenario-income-section { min-width: 0; display: grid; gap: 8px; padding: 11px 14px; border-bottom: 1px solid var(--border-subtle); }
.scenario-income-label { color: var(--text-secondary); font-size: 0.6875rem; font-weight: 720; }
.scenario-income-scope { min-width: 0; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 4px; padding: 3px; border: 1px solid var(--border-subtle); border-radius: 6px; background: var(--surface-inset); }
.scenario-income-scope button { min-width: 0; min-height: 34px; padding: 0 9px; border: 0; border-radius: 4px; background: transparent; color: var(--text-secondary); font-size: 0.6875rem; font-weight: 680; cursor: pointer; }
.scenario-income-scope button.is-active { background: var(--surface-solid); color: var(--accent-strong); box-shadow: var(--shadow-contact); }
.scenario-income-scope button:disabled { cursor: not-allowed; opacity: 0.42; }
.scenario-income-modes { grid-template-columns: repeat(2, minmax(0, 1fr)); }
.scenario-income-modes > button { min-width: 0; min-height: 52px; display: grid; grid-template-columns: 20px minmax(0, 1fr) auto; align-items: center; gap: 8px; padding: 7px 9px; border: 1px solid var(--border-subtle); border-radius: 6px; background: transparent; color: var(--text-secondary); text-align: left; cursor: pointer; }
.scenario-income-modes > button:hover:not(:disabled), .scenario-income-modes > button:focus-visible { border-color: var(--border-strong); background: var(--surface-hover); }
.scenario-income-modes > button.is-active { border-color: color-mix(in srgb, var(--accent) 56%, var(--border-subtle)); background: var(--accent-soft); color: var(--accent-strong); }
.scenario-income-modes > button span { min-width: 0; display: grid; gap: 1px; }
.scenario-income-modes strong { font-size: 0.6875rem; }
.scenario-income-modes small { color: var(--text-muted); font-size: 0.625rem; }
.scenario-income-modes kbd { min-width: 25px; padding: 3px 6px; border: 1px solid var(--border-subtle); border-bottom-color: var(--border-strong); border-radius: 4px; background: var(--surface-inset); color: var(--text-primary); font: inherit; font-size: 0.625rem; font-weight: 750; text-align: center; }
.scenario-income-values { grid-template-columns: repeat(2, minmax(0, 1fr)); }
.scenario-income-values label { min-width: 0; display: grid; gap: 6px; color: var(--text-secondary); font-size: 0.6875rem; font-weight: 650; }
.scenario-income-values input { width: 100%; min-width: 0; height: 36px; box-sizing: border-box; padding: 0 9px; border: 1px solid var(--border-subtle); border-radius: 5px; background: var(--surface-inset); color: var(--text-primary); font: inherit; font-variant-numeric: tabular-nums; }
.scenario-income-feedback { margin: 0; padding: 10px 14px 14px; color: var(--text-secondary); font-size: 0.6875rem; line-height: 1.45; overflow-wrap: anywhere; }
.scenario-income-feedback.is-error { color: var(--danger); }
.scenario-income-resize-handle { position: absolute; z-index: 4; display: block; padding: 0; border: 0; border-radius: 0; background: transparent; touch-action: none; }
.scenario-income-resize-handle--n, .scenario-income-resize-handle--s { right: 12px; left: 12px; height: 8px; cursor: ns-resize; }
.scenario-income-resize-handle--n { top: 0; } .scenario-income-resize-handle--s { bottom: 0; }
.scenario-income-resize-handle--e, .scenario-income-resize-handle--w { top: 12px; bottom: 12px; width: 8px; cursor: ew-resize; }
.scenario-income-resize-handle--e { right: 0; } .scenario-income-resize-handle--w { left: 0; }
.scenario-income-resize-handle--ne, .scenario-income-resize-handle--nw, .scenario-income-resize-handle--se, .scenario-income-resize-handle--sw { width: 14px; height: 14px; }
.scenario-income-resize-handle--ne { top: 0; right: 0; cursor: nesw-resize; } .scenario-income-resize-handle--nw { top: 0; left: 0; cursor: nwse-resize; }
.scenario-income-resize-handle--se { right: 0; bottom: 0; cursor: nwse-resize; } .scenario-income-resize-handle--sw { bottom: 0; left: 0; cursor: nesw-resize; }

@container (max-width: 350px) {
  .scenario-income-header { grid-template-columns: 30px minmax(0, 1fr) 34px; }
  .scenario-income-header > svg { display: none; }
  .scenario-income-modes, .scenario-income-values { grid-template-columns: minmax(0, 1fr); }
}
</style>
