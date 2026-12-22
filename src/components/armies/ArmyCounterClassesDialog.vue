<script setup lang="ts">
import { Check, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import {
  CORE_ARMY_COUNTER_CLASSES,
  armyCounterClassPresentation,
  armyCounterSelectionPresentation
} from "../../features/armies/counter-classes";

const props = defineProps<{
  modelValue: string;
  defaultClasses?: string;
  availableClasses: readonly string[];
  disabled: boolean;
}>();
const emit = defineEmits<{ close: []; confirm: [value: string] }>();
const dialogRef = ref<HTMLElement | null>(null);
const selected = ref(new Set<string>());
const noCounter = ref(false);
const { trapFocus } = useDialogFocus(dialogRef);

watch(() => props.modelValue, (value) => {
  const values = value.split(",").map((entry) => entry.trim()).filter(Boolean);
  noCounter.value = values.includes("none");
  selected.value = new Set(values.filter((entry) => entry !== "none"));
}, { immediate: true });

const options = computed(() => [...CORE_ARMY_COUNTER_CLASSES, ...props.availableClasses
  .map((value) => value.trim())
  .filter((value) => value && !CORE_ARMY_COUNTER_CLASSES.includes(
    value as (typeof CORE_ARMY_COUNTER_CLASSES)[number]
  ))]);
const currentPresentation = computed(() => armyCounterSelectionPresentation(
  noCounter.value ? "none" : [...selected.value].join(","), props.defaultClasses
));

function toggle(value: string): void {
  if (props.disabled) return;
  const next = new Set(selected.value);
  next.has(value) ? next.delete(value) : next.add(value);
  selected.value = next;
  noCounter.value = false;
  confirm();
}

function selectNone(): void {
  if (props.disabled) return;
  noCounter.value = true;
  selected.value = new Set();
  confirm();
}

function selectDefault(): void {
  if (props.disabled) return;
  noCounter.value = false;
  selected.value = new Set();
  confirm();
}

function optionPresentation(value: string) { return armyCounterClassPresentation(value); }

function confirm(): void {
  emit("confirm", noCounter.value ? "none" : [...selected.value].sort().join(","));
}
</script>

<template>
  <Teleport to="body">
    <div class="army-dialog-backdrop" @click.self="emit('close')">
      <section ref="dialogRef" class="army-dialog army-counter-dialog glass-modal" role="dialog" aria-modal="true" aria-labelledby="army-counter-title" aria-describedby="army-counter-description" tabindex="-1" @keydown="trapFocus" @keydown.esc="emit('close')">
        <header class="army-dialog-header">
          <div><p class="eyebrow">作战行为</p><h2 id="army-counter-title">设置可反击的攻击类别</h2></div>
          <button class="icon-button" type="button" aria-label="关闭" @click="emit('close')"><X :size="19" /></button>
        </header>
        <p id="army-counter-description" class="army-counter-dialog-description">勾选后，当前兵种受到对应类别的攻击时会自动还击。这里设置的是“来袭攻击类别”，不是具体敌方兵种。</p>
        <div class="army-counter-current" role="status">
          <strong>{{ currentPresentation.title }}</strong>
          <span>{{ currentPresentation.description }}</span>
        </div>
        <div class="army-counter-options" role="group" aria-label="可反击目标类别">
          <label class="army-counter-option" :class="{ 'is-selected': !noCounter && selected.size === 0 }"><input type="radio" name="counter-mode" :checked="!noCounter && selected.size === 0" :disabled="disabled" @change="selectDefault" /><span><strong>使用游戏默认规则</strong><small>不单独限制类别，由游戏决定当前兵种能反击哪些攻击。</small></span></label>
          <label class="army-counter-option" :class="{ 'is-selected': noCounter }"><input type="radio" name="counter-mode" :checked="noCounter" :disabled="disabled" @change="selectNone" /><span><strong>完全不能反击</strong><small>受到任何类别的攻击后都不会自动还击。</small></span></label>
          <div class="army-counter-option-heading"><strong>指定可反击类别</strong><small>可以多选</small></div>
          <label v-for="value in options" :key="value" class="army-counter-option" :class="{ 'is-selected': selected.has(value) }"><input type="checkbox" :checked="selected.has(value)" :disabled="disabled" @change="toggle(value)" /><span><strong>{{ optionPresentation(value).label }}</strong><small>{{ optionPresentation(value).description }}</small></span></label>
        </div>
      </section>
    </div>
  </Teleport>
</template>
