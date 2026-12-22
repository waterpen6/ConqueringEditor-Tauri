<script setup lang="ts">
import { Minus, Plus, X } from "@lucide/vue";
import { computed, nextTick, ref, watch } from "vue";

const props = withDefaults(defineProps<{
  modelValue: string | number;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  emptyValue?: string;
  defaultValue?: number;
  emptyLabel?: string;
  valueSuffix?: string;
  optional?: boolean;
  optionalAction?: "reset" | "increment";
  live?: boolean;
  ariaLabel?: string;
  inputId?: string;
  variant?: "input" | "range";
}>(), {
  step: 1,
  disabled: false,
  emptyValue: "",
  emptyLabel: "未设置",
  valueSuffix: "",
  optional: false,
  optionalAction: "reset",
  live: true,
  ariaLabel: "",
  inputId: "",
  variant: "input"
});

const emit = defineEmits<{
  update: [value: string];
  "interaction-start": [];
  "interaction-end": [];
}>();
const directInput = ref<HTMLInputElement | null>(null);
const directDraft = ref<string | number>("");
const editing = ref(false);
const inputDraft = ref<string | number>("");
const inputFocused = ref(false);
const dragBounds = ref<{ min: number; max: number } | null>(null);
let pendingLiveValue: number | null = null;
let pendingNumberCommit = false;
let pendingDirectCommit = false;

const lowerBound = computed(() => Number.isFinite(props.min) ? props.min! : Number.MIN_SAFE_INTEGER);
const upperBound = computed(() => Number.isFinite(props.max) ? props.max! : Number.MAX_SAFE_INTEGER);
const effectiveStep = computed(() => Number.isFinite(props.step) && props.step > 0 ? props.step : 1);
const value = computed(() => {
  if (props.optional && String(props.modelValue).trim() === '' && Number.isFinite(props.defaultValue)) return props.defaultValue!;
  const parsed = Number(props.modelValue);
  return Number.isFinite(parsed) ? parsed : (Number.isFinite(props.min) ? props.min! : 0);
});
const isEmpty = computed(() => props.optional && String(props.modelValue).trim() === "");
const sliderMagnitude = computed(() => Math.max(100, Math.abs(value.value) * 2, effectiveStep.value * 20));
const sliderMinimum = computed(() => {
  if (Number.isFinite(props.min) && props.min! >= -10_000) return props.min!;
  return Math.max(
    lowerBound.value,
    Math.floor((value.value - sliderMagnitude.value) / effectiveStep.value) * effectiveStep.value
  );
});
const sliderMaximum = computed(() => {
  if (Number.isFinite(props.max) && props.max! <= 10_000) return props.max!;
  return Math.min(
    upperBound.value,
    Math.ceil((value.value + sliderMagnitude.value) / effectiveStep.value) * effectiveStep.value
  );
});
const displayValue = computed(() => `${format(value.value)}${props.valueSuffix}`);

watch(
  () => [props.modelValue, props.step, props.optional, props.defaultValue] as const,
  () => {
    if (!inputFocused.value && !pendingNumberCommit && pendingLiveValue === null) syncInputDraft();
  },
  { immediate: true }
);

watch(() => props.disabled, (disabled) => {
  if (disabled) { endRange(); return; }
  
  
  if (pendingNumberCommit) {
    pendingLiveValue = null;
    commitNumberEdit();
    return;
  }
  if (pendingDirectCommit) {
    pendingLiveValue = null;
    commitDirectEdit();
    return;
  }
  if (pendingLiveValue !== null) {
    const latest = pendingLiveValue;
    pendingLiveValue = null;
    setValue(latest);
  }
});

function format(current: number): string {
  return Number.isInteger(props.step) ? String(Math.round(current)) : String(Number(current.toFixed(4)));
}

function clamp(current: number): number {
  return Math.min(upperBound.value, Math.max(lowerBound.value, current));
}

function setValue(current: number): string {
  const next = format(clamp(snapToStep(current)));
  if (String(props.modelValue) !== next) emit("update", next);
  return next;
}

function adjust(direction: -1 | 1): void {
  if (isEmpty.value) {
    inputDraft.value = setValue(Number.isFinite(props.defaultValue) ? props.defaultValue! + effectiveStep.value * direction : Number.isFinite(props.min) ? props.min! : 0);
    return;
  }
  const draftValue = Number(inputDraft.value);
  const base = props.variant === "input" && inputFocused.value && Number.isFinite(draftValue)
    ? draftValue
    : value.value;
  inputDraft.value = setValue(base + effectiveStep.value * direction);
}

function updateRange(event: Event): void {
  setValue(Number((event.target as HTMLInputElement).value));
}

function beginRange(event: PointerEvent): void {
  if (props.disabled) return;
  dragBounds.value = { min: sliderMinimum.value, max: sliderMaximum.value };
  (event.currentTarget as HTMLInputElement).setPointerCapture(event.pointerId);
  emit("interaction-start");
}

function endRange(): void {
  if (!dragBounds.value) return;
  dragBounds.value = null;
  emit("interaction-end");
}

function enableValue(): void {
  inputDraft.value = setValue(value.value);
}

function syncInputDraft(): void {
  inputDraft.value = isEmpty.value ? "" : format(value.value);
}

function beginNumberEdit(): void {
  inputFocused.value = true;
  syncInputDraft();
}

function commitNumberEdit(): void {
  if (props.disabled) { pendingNumberCommit = true; return; }
  pendingNumberCommit = false;
  const next = String(inputDraft.value).trim();
  if (!next) {
    if (props.optional) {
      if (!isEmpty.value) emit("update", props.emptyValue);
      inputDraft.value = "";
    } else {
      syncInputDraft();
    }
    return;
  }
  const parsed = Number(next);
  if (!Number.isFinite(parsed)) {
    syncInputDraft();
    return;
  }
  inputDraft.value = setValue(parsed);
}

function updateNumberInput(event: Event): void {
  if (!props.live) return;
  const source = (event.currentTarget as HTMLInputElement).value.trim();
  if (!source) return;
  const parsed = Number(source);
  if (!Number.isFinite(parsed)) return;
  if (props.disabled) { pendingLiveValue = parsed; return; }
  setValue(parsed);
}

function finishNumberEdit(): void {
  commitNumberEdit();
  inputFocused.value = false;
}

function cancelNumberEdit(event: KeyboardEvent): void {
  pendingLiveValue = null;
  pendingNumberCommit = false;
  inputFocused.value = false;
  syncInputDraft();
  (event.currentTarget as HTMLInputElement).blur();
}

function beginDirectEdit(): void {
  if (props.disabled || editing.value) return;
  directDraft.value = format(value.value);
  editing.value = true;
  void nextTick(() => {
    directInput.value?.focus();
    directInput.value?.select();
  });
}

function commitDirectEdit(): void {
  if (!editing.value) return;
  if (props.disabled) { pendingDirectCommit = true; return; }
  pendingDirectCommit = false;
  const next = String(directDraft.value).trim();
  editing.value = false;
  if (!next) {
    if (props.optional) emit("update", props.emptyValue);
    return;
  }
  const parsed = Number(next);
  if (!Number.isFinite(parsed)) return;
  setValue(snapToStep(parsed));
}

function cancelDirectEdit(): void {
  pendingLiveValue = null;
  pendingDirectCommit = false;
  editing.value = false;
  directDraft.value = "";
}

function snapToStep(current: number): number {
  const origin = Number.isFinite(props.min) ? props.min! : 0;
  const snapped = origin + Math.round((current - origin) / effectiveStep.value) * effectiveStep.value;
  return Number(snapped.toFixed(4));
}
</script>

<template>
  <div
    class="smart-number"
    :class="[`is-${variant}`, { 'is-disabled': disabled, 'is-empty': isEmpty, 'is-editing': editing }]"
  >
    <button type="button" data-tooltip-disabled="true" :disabled="disabled || (!isEmpty && value <= lowerBound)" aria-label="减少" @click="adjust(-1)">
      <Minus :size="15" aria-hidden="true" />
    </button>
    <div v-if="variant === 'input'" class="smart-number-input-shell">
      <input
        v-model="inputDraft"
        class="smart-number-input"
        :id="inputId || undefined"
        type="number"
        inputmode="decimal"
        :min="min"
        :max="max"
        :step="effectiveStep"
        :disabled="disabled && !inputFocused"
        :placeholder="optional ? (defaultValue === undefined ? emptyLabel : format(defaultValue)) : undefined"
        :title="isEmpty && defaultValue !== undefined ? `继承值：${format(defaultValue)}${valueSuffix}` : undefined"
        :aria-label="ariaLabel || undefined"
        @focus="beginNumberEdit"
        @input="updateNumberInput"
        @change="commitNumberEdit"
        @blur="finishNumberEdit"
        @keydown.enter.stop.prevent="commitNumberEdit"
        @keydown.esc.stop.prevent="cancelNumberEdit"
      />
      <span v-if="valueSuffix" class="smart-number-suffix" aria-hidden="true">{{ valueSuffix }}</span>
    </div>
    <div v-else class="smart-number-track">
      <input
        v-if="editing"
        ref="directInput"
        v-model="directDraft"
        class="smart-number-direct-input"
        :id="inputId || undefined"
        type="number"
        inputmode="decimal"
        :min="min"
        :max="max"
        :step="effectiveStep"
        :aria-label="ariaLabel || undefined"
        @blur="commitDirectEdit"
        @input="updateNumberInput"
        @keydown.enter.stop.prevent="commitDirectEdit"
        @keydown.esc.stop.prevent="cancelDirectEdit"
      />
      <button v-else-if="isEmpty" class="smart-number-enable" type="button" :disabled="disabled" @click="enableValue">设置</button>
      <input
        v-else
        class="smart-number-range"
        :id="inputId || undefined"
        type="range"
        :value="value"
        :min="dragBounds?.min ?? sliderMinimum"
        :max="dragBounds?.max ?? sliderMaximum"
        :step="effectiveStep"
        :disabled="disabled"
        :aria-label="ariaLabel || undefined"
        :aria-valuetext="displayValue"
        @pointerdown="beginRange"
        @pointerup="endRange"
        @pointercancel="endRange"
        @lostpointercapture="endRange"
        @blur="endRange"
        @input="updateRange"
      />
      <output
        v-if="!editing"
        role="button"
        :tabindex="disabled ? -1 : 0"
        :aria-label="ariaLabel ? `${ariaLabel}：${isEmpty && defaultValue === undefined ? emptyLabel : displayValue}` : undefined"
        @click.stop.prevent
        @dblclick.stop.prevent="beginDirectEdit"
        @keydown.enter.stop.prevent="beginDirectEdit"
        @keydown.f2.stop.prevent="beginDirectEdit"
        @keydown.space.stop.prevent="beginDirectEdit"
      >{{ isEmpty && defaultValue === undefined ? emptyLabel : displayValue }}</output>
    </div>
    <button v-if="optional && !isEmpty && optionalAction === 'reset'" type="button" data-tooltip-disabled="true" :disabled="disabled" aria-label="恢复默认" @click="emit('update', emptyValue)">
      <X :size="15" aria-hidden="true" />
    </button>
    <button v-else type="button" data-tooltip-disabled="true" :disabled="disabled || (!isEmpty && value >= upperBound)" aria-label="增加" @click="adjust(1)">
      <Plus :size="15" aria-hidden="true" />
    </button>
  </div>
</template>

<style scoped>
.smart-number {
  min-width: 0;
  display: grid;
  grid-template-columns: 34px minmax(0, 1fr) 34px;
  align-items: center;
  gap: 6px;
}

.smart-number > button {
  width: 34px;
  height: 34px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  color: var(--text-primary);
  background: var(--surface-raised);
  cursor: pointer;
}

.smart-number > button:hover:not(:disabled) {
  border-color: var(--border-strong);
  background: var(--surface-hover);
}

.smart-number > button:focus-visible,
.smart-number-range:focus-visible,
.smart-number-direct-input:focus-visible,
.smart-number output:focus-visible {
  outline: 2px solid var(--focus-ring, var(--accent));
  outline-offset: 2px;
}

.smart-number > button:disabled { opacity: 0.42; cursor: default; }

.smart-number-track {
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(48px, 1fr) minmax(46px, auto);
  align-items: center;
  gap: 6px;
}

.smart-number-input-shell {
  min-width: 0;
  min-height: 34px;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  box-sizing: border-box;
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  background: var(--surface-solid);
}

.smart-number-input-shell:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
}

.smart-number-input {
  width: 100%;
  min-width: 0;
  height: 32px;
  box-sizing: border-box;
  padding: 0 8px;
  border: 0;
  outline: 0;
  color: var(--text-primary);
  background: transparent;
  font: inherit;
  font-variant-numeric: tabular-nums;
  font-weight: 700;
  text-align: right;
}

.smart-number-input:disabled {
  color: var(--text-muted);
  cursor: not-allowed;
}

.smart-number-suffix {
  max-width: 72px;
  padding-right: 8px;
  overflow: hidden;
  color: var(--text-muted);
  font-size: 0.6875rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.smart-number-range {
  min-width: 0;
  width: 100%;
  accent-color: var(--accent);
  cursor: pointer;
}

.smart-number.is-editing .smart-number-track {
  grid-template-columns: minmax(0, 1fr);
}

.smart-number-direct-input {
  min-width: 0;
  width: 100%;
  min-height: 34px;
  box-sizing: border-box;
  padding: 0 8px;
  border: 1px solid var(--accent);
  border-radius: 5px;
  background: var(--surface-solid);
  color: var(--text-primary);
  font: inherit;
  font-variant-numeric: tabular-nums;
  font-weight: 700;
  text-align: right;
}

.smart-number-enable {
  min-height: 32px;
  border: 1px dashed var(--border-subtle);
  border-radius: 5px;
  color: var(--text-secondary);
  background: transparent;
  cursor: pointer;
}

.smart-number output {
  min-width: 46px;
  min-height: 30px;
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  box-sizing: border-box;
  padding: 0 5px;
  overflow: hidden;
  border: 1px solid transparent;
  border-radius: 5px;
  color: var(--text-primary);
  font-variant-numeric: tabular-nums;
  font-size: 0.78rem;
  font-weight: 700;
  text-align: right;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: text;
}

.smart-number output:hover {
  border-color: var(--border-subtle);
  background: var(--surface-hover);
}

.smart-number.is-disabled output {
  cursor: default;
}

.smart-number.is-disabled output:hover {
  border-color: transparent;
  background: transparent;
}
</style>
