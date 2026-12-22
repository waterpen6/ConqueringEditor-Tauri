<script setup lang="ts">
import { ChevronDown, Image as ImageIcon } from "@lucide/vue";
import {
  computed,
  nextTick,
  onBeforeUnmount,
  ref,
  useId,
  watch
} from "vue";

interface VisualResourceOption {
  readonly value: string;
  readonly label: string;
  readonly description?: string;
  readonly disabled?: boolean;
}

type VisualResourceSelectionTone = "accent" | "neutral";

const props = withDefaults(defineProps<{
  modelValue: string;
  options: readonly VisualResourceOption[];
  ariaLabel: string;
  placeholder?: string;
  disabled?: boolean;
  compact?: boolean;
  invalid?: boolean;
  describedBy?: string;
  selectionTone?: VisualResourceSelectionTone;
}>(), {
  placeholder: "请选择",
  disabled: false,
  compact: false,
  invalid: false,
  describedBy: "",
  selectionTone: "accent"
});

const emit = defineEmits<{
  "update:modelValue": [value: string];
}>();

const rootRef = ref<HTMLElement | null>(null);
const triggerRef = ref<HTMLButtonElement | null>(null);
const menuRef = ref<HTMLElement | null>(null);
const open = ref(false);
const activeIndex = ref(-1);
const menuStyle = ref<Record<string, string>>({});
const menuHost = ref<HTMLElement | string>("body");
const controlId = `visual-resource-${useId().replace(/[^a-zA-Z0-9_-]/gu, "")}`;
const listboxId = `${controlId}-listbox`;
const selectedOption = computed(() =>
  props.options.find((option) => option.value === props.modelValue) ?? null
);

watch(
  () => props.options,
  (options) => {
    if (!open.value) return;
    if (options.length === 0) {
      closeMenu();
      return;
    }
    activeIndex.value = initialActiveIndex();
    void nextTick(scrollActiveOptionIntoView);
  }
);

watch(() => props.disabled, (disabled) => {
  if (disabled && open.value) closeMenu();
});

watch(open, (value) => {
  if (value) {
    window.addEventListener("pointerdown", onWindowPointerDown, true);
    window.addEventListener("resize", updateMenuPosition);
    window.addEventListener("scroll", updateMenuPosition, true);
    return;
  }
  removeWindowListeners();
});

onBeforeUnmount(removeWindowListeners);

function focus(): void {
  triggerRef.value?.focus();
}

function element(): HTMLButtonElement | null {
  return triggerRef.value;
}

function toggle(): void {
  if (props.disabled) return;
  if (open.value) {
    closeMenu();
    return;
  }
  openMenu();
}

function openMenu(preferredIndex = initialActiveIndex()): void {
  if (props.disabled || props.options.length === 0) return;
  menuHost.value = rootRef.value?.closest("dialog") ?? "body";
  activeIndex.value = preferredIndex;
  open.value = true;
  void nextTick(() => {
    updateMenuPosition();
    scrollActiveOptionIntoView();
  });
}

function closeMenu(restoreFocus = false): void {
  open.value = false;
  activeIndex.value = -1;
  if (restoreFocus) void nextTick(focus);
}

function select(option: VisualResourceOption): void {
  if (props.disabled || option.disabled) return;
  emit("update:modelValue", option.value);
  closeMenu(true);
}

function onTriggerKeydown(event: KeyboardEvent): void {
  if (props.disabled) return;
  if (event.key === "Escape" && open.value) {
    event.preventDefault();
    closeMenu(true);
    return;
  }
  if (event.key === "Tab") {
    closeMenu();
    return;
  }
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    if (!open.value) {
      openMenu(event.key === "ArrowDown" ? firstEnabledIndex() : lastEnabledIndex());
      return;
    }
    moveActive(event.key === "ArrowDown" ? 1 : -1);
    return;
  }
  if (event.key === "Home" || event.key === "End") {
    event.preventDefault();
    if (!open.value) openMenu();
    activeIndex.value = event.key === "Home" ? firstEnabledIndex() : lastEnabledIndex();
    void nextTick(scrollActiveOptionIntoView);
    return;
  }
  if (event.key !== "Enter" && event.key !== " ") return;
  event.preventDefault();
  if (!open.value) {
    openMenu();
    return;
  }
  const option = props.options[activeIndex.value];
  if (option) select(option);
}

function moveActive(direction: -1 | 1): void {
  if (props.options.length === 0) return;
  let index = activeIndex.value;
  for (let attempts = 0; attempts < props.options.length; attempts += 1) {
    index = (index + direction + props.options.length) % props.options.length;
    if (!props.options[index]?.disabled) {
      activeIndex.value = index;
      void nextTick(scrollActiveOptionIntoView);
      return;
    }
  }
}

function initialActiveIndex(): number {
  const selected = props.options.findIndex((option) =>
    option.value === props.modelValue && !option.disabled
  );
  return selected >= 0 ? selected : firstEnabledIndex();
}

function firstEnabledIndex(): number {
  return props.options.findIndex((option) => !option.disabled);
}

function lastEnabledIndex(): number {
  for (let index = props.options.length - 1; index >= 0; index -= 1) {
    if (!props.options[index]?.disabled) return index;
  }
  return -1;
}

function updateMenuPosition(): void {
  const trigger = triggerRef.value;
  if (!trigger || !open.value) return;
  const rect = trigger.getBoundingClientRect();
  const viewportPadding = 8;
  const menuWidth = Math.min(
    Math.max(rect.width, props.compact ? 240 : 280),
    window.innerWidth - viewportPadding * 2
  );
  const left = Math.min(
    Math.max(viewportPadding, rect.left),
    window.innerWidth - menuWidth - viewportPadding
  );
  const spaceBelow = window.innerHeight - rect.bottom - viewportPadding;
  const spaceAbove = rect.top - viewportPadding;
  const placeAbove = spaceBelow < 220 && spaceAbove > spaceBelow;
  const maxHeight = Math.max(120, Math.min(360, placeAbove ? spaceAbove - 6 : spaceBelow - 6));
  menuStyle.value = {
    left: `${Math.round(left)}px`,
    top: placeAbove ? "auto" : `${Math.round(rect.bottom + 6)}px`,
    bottom: placeAbove ? `${Math.round(window.innerHeight - rect.top + 6)}px` : "auto",
    width: `${Math.round(menuWidth)}px`,
    maxHeight: `${Math.round(maxHeight)}px`
  };
}

function scrollActiveOptionIntoView(): void {
  if (activeIndex.value < 0) return;
  menuRef.value
    ?.querySelector<HTMLElement>(`[data-option-index="${activeIndex.value}"]`)
    ?.scrollIntoView({ block: "nearest" });
}

function optionId(index: number): string {
  return `${controlId}-option-${index}`;
}

function onWindowPointerDown(event: PointerEvent): void {
  const target = event.target;
  if (!(target instanceof Node)) return;
  if (target instanceof Element && target.closest(".image-preview-backdrop")) return;
  if (rootRef.value?.contains(target) || menuRef.value?.contains(target)) return;
  closeMenu();
}

function removeWindowListeners(): void {
  window.removeEventListener("pointerdown", onWindowPointerDown, true);
  window.removeEventListener("resize", updateMenuPosition);
  window.removeEventListener("scroll", updateMenuPosition, true);
}

defineExpose({ element, focus });
</script>

<template>
  <div
    ref="rootRef"
    class="visual-resource-select"
    :class="{
      'visual-resource-select--compact': compact,
      'visual-resource-select--neutral': selectionTone === 'neutral',
      'is-open': open
    }"
  >
    <button
      :id="controlId"
      ref="triggerRef"
      class="visual-resource-select__trigger"
      type="button"
      role="combobox"
      aria-haspopup="listbox"
      :aria-label="ariaLabel"
      :aria-controls="listboxId"
      :aria-expanded="open"
      :aria-activedescendant="open && activeIndex >= 0 ? optionId(activeIndex) : undefined"
      :aria-invalid="invalid ? 'true' : undefined"
      :aria-describedby="describedBy || undefined"
      :disabled="disabled"
      @click="toggle"
      @keydown="onTriggerKeydown"
    >
      <span class="visual-resource-select__visual" aria-hidden="true">
        <slot name="visual" :option="selectedOption" :selected="true">
          <ImageIcon :size="compact ? 16 : 18" />
        </slot>
      </span>
      <span class="visual-resource-select__copy">
        <strong>{{ selectedOption?.label || placeholder }}</strong>
        <small v-if="selectedOption?.description">{{ selectedOption.description }}</small>
      </span>
      <ChevronDown class="visual-resource-select__chevron" :size="17" aria-hidden="true" />
    </button>

    <Teleport :to="menuHost">
      <div
        v-if="open"
        :id="listboxId"
        ref="menuRef"
        class="visual-resource-select__menu"
        :class="{
          'visual-resource-select__menu--compact': compact,
          'visual-resource-select__menu--neutral': selectionTone === 'neutral'
        }"
        :style="menuStyle"
        role="listbox"
        :aria-label="ariaLabel"
      >
        <button
          v-for="(option, index) in options"
          :id="optionId(index)"
          :key="option.value"
          class="visual-resource-select__option"
          :class="{
            'is-active': index === activeIndex,
            'is-selected': option.value === modelValue
          }"
          type="button"
          role="option"
          :data-option-index="index"
          :aria-selected="option.value === modelValue"
          :disabled="option.disabled"
          @pointermove="activeIndex = index"
          @click="select(option)"
        >
          <span class="visual-resource-select__visual" aria-hidden="true">
            <slot name="visual" :option="option" :selected="false">
              <ImageIcon :size="compact ? 16 : 18" />
            </slot>
          </span>
          <span class="visual-resource-select__copy">
            <strong>{{ option.label }}</strong>
            <small v-if="option.description">{{ option.description }}</small>
          </span>
          <span v-if="option.value === modelValue" class="visual-resource-select__selected" aria-hidden="true" />
        </button>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.visual-resource-select { min-width: 0; width: 100%; }
.visual-resource-select__trigger,
.visual-resource-select__option {
  min-width: 0;
  display: grid;
  grid-template-columns: 52px minmax(0, 1fr) auto;
  align-items: center;
  gap: 9px;
  color: var(--text-primary);
  text-align: left;
}
.visual-resource-select__trigger {
  width: 100%;
  min-height: 48px;
  padding: 6px 10px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--surface-raised);
}
.visual-resource-select__trigger:hover:not(:disabled),
.visual-resource-select.is-open .visual-resource-select__trigger {
  border-color: color-mix(in srgb, var(--accent) 48%, var(--border-subtle));
  background: var(--surface-hover);
}
.visual-resource-select__trigger:disabled { cursor: not-allowed; opacity: 0.48; }
.visual-resource-select__visual {
  width: 52px;
  height: 34px;
  min-width: 0;
  display: grid;
  place-items: center;
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
  background: var(--surface-inset);
  color: var(--text-muted);
}
.visual-resource-select__visual :deep(.managed-image-thumbnail) {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  border: 0;
  border-radius: 0;
}
.visual-resource-select__visual :deep(.managed-image-preview) {
  border: 0;
}
.visual-resource-select__copy { min-width: 0; display: grid; gap: 2px; }
.visual-resource-select__copy strong,
.visual-resource-select__copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.visual-resource-select__copy strong { font-size: 0.82rem; font-weight: 650; }
.visual-resource-select__copy small { color: var(--text-muted); font-size: 0.68rem; }
.visual-resource-select__chevron { color: var(--text-muted); transition: transform 120ms ease; }
.visual-resource-select.is-open .visual-resource-select__chevron { transform: rotate(180deg); }
.visual-resource-select__menu {
  position: fixed;
  z-index: 300;
  min-height: 56px;
  overflow: auto;
  padding: 5px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-raised);
  box-shadow: var(--shadow-floating);
}
.visual-resource-select__option {
  width: 100%;
  min-height: 54px;
  padding: 6px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
}
.visual-resource-select__option:hover:not(:disabled),
.visual-resource-select__option.is-active:not(:disabled) {
  border-color: var(--border-subtle);
  background: var(--surface-hover);
}
.visual-resource-select__option.is-selected {
  border-color: color-mix(in srgb, var(--accent) 44%, var(--border-subtle));
  background: var(--accent-soft);
}
.visual-resource-select--neutral .visual-resource-select__trigger:hover:not(:disabled),
.visual-resource-select--neutral.is-open .visual-resource-select__trigger {
  border-color: var(--border-strong);
  background: var(--surface-hover);
}
.visual-resource-select--neutral .visual-resource-select__trigger:focus-visible {
  outline-color: color-mix(in srgb, var(--text-primary) 34%, transparent);
}
.visual-resource-select__menu--neutral .visual-resource-select__option.is-selected {
  border-color: var(--border-subtle);
  background: var(--surface-hover);
}
.visual-resource-select__menu--neutral .visual-resource-select__selected {
  background: var(--text-secondary);
}
.visual-resource-select__option:disabled { cursor: not-allowed; opacity: 0.45; }
.visual-resource-select__selected {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--accent);
}
.visual-resource-select--compact .visual-resource-select__trigger,
.visual-resource-select__menu--compact .visual-resource-select__option {
  grid-template-columns: 36px minmax(0, 1fr) auto;
}
.visual-resource-select--compact .visual-resource-select__trigger {
  min-height: 38px;
  padding: 4px 7px;
}
.visual-resource-select--compact .visual-resource-select__visual,
.visual-resource-select__menu--compact .visual-resource-select__visual {
  width: 36px;
  height: 26px;
}
.visual-resource-select__menu--compact .visual-resource-select__option {
  min-height: 42px;
  padding: 4px 6px;
}
@media (prefers-reduced-motion: reduce) {
  .visual-resource-select__chevron { transition: none; }
}
</style>
