<script setup lang="ts">
import { CircleHelp } from "@lucide/vue";
import { nextTick, onBeforeUnmount, ref, useId } from "vue";

const props = withDefaults(defineProps<{
  text: string;
  label?: string;
  floating?: boolean;
}>(), {
  label: "",
  floating: false
});

const tooltipId = useId();
const triggerRef = ref<HTMLButtonElement | null>(null);
const floatingTooltipRef = ref<HTMLElement | null>(null);
const floatingOpen = ref(false);
const floatingStyle = ref<Record<string, string>>({});
let hovered = false;
let focused = false;

onBeforeUnmount(closeFloating);

function setHovered(value: boolean): void {
  hovered = value;
  syncFloatingVisibility();
}

function setFocused(value: boolean): void {
  focused = value;
  syncFloatingVisibility();
}

function syncFloatingVisibility(): void {
  if (!props.floating) return;
  if (!hovered && !focused) {
    closeFloating();
    return;
  }
  if (!floatingOpen.value) {
    floatingOpen.value = true;
    window.addEventListener("resize", updateFloatingPosition);
    window.addEventListener("scroll", updateFloatingPosition, true);
  }
  void nextTick(updateFloatingPosition);
}

function updateFloatingPosition(): void {
  const trigger = triggerRef.value;
  const tooltip = floatingTooltipRef.value;
  if (!trigger || !tooltip || !floatingOpen.value) return;
  const triggerRect = trigger.getBoundingClientRect();
  const viewportPadding = 8;
  const width = tooltip.offsetWidth;
  const height = tooltip.offsetHeight;
  const centeredLeft = triggerRect.left + triggerRect.width / 2 - width / 2;
  const left = Math.min(
    Math.max(viewportPadding, centeredLeft),
    window.innerWidth - width - viewportPadding
  );
  const above = triggerRect.top - height - 8;
  const preferredTop = above >= viewportPadding ? above : triggerRect.bottom + 8;
  const maximumTop = Math.max(viewportPadding, window.innerHeight - height - viewportPadding);
  const top = Math.min(
    Math.max(viewportPadding, preferredTop),
    maximumTop
  );
  floatingStyle.value = {
    left: `${Math.round(left)}px`,
    top: `${Math.round(top)}px`
  };
}

function closeFloating(): void {
  floatingOpen.value = false;
  window.removeEventListener("resize", updateFloatingPosition);
  window.removeEventListener("scroll", updateFloatingPosition, true);
}
</script>

<template>
  <span
    v-if="text"
    class="help-tip"
    @pointerenter="setHovered(true)"
    @pointerleave="setHovered(false)"
  >
    <button
      ref="triggerRef"
      class="help-tip-trigger"
      type="button"
      :aria-label="label || '查看说明'"
      :aria-describedby="!floating || floatingOpen ? tooltipId : undefined"
      data-tooltip-disabled="true"
      @focus="setFocused(true)"
      @blur="setFocused(false)"
    >
      <CircleHelp :size="15" aria-hidden="true" />
    </button>
    <span v-if="!floating" :id="tooltipId" class="help-tip-content" role="tooltip">{{ text }}</span>
    <Teleport v-else to="body">
      <span
        v-if="floatingOpen"
        :id="tooltipId"
        ref="floatingTooltipRef"
        class="help-tip-content help-tip-content--floating"
        :style="floatingStyle"
        role="tooltip"
      >{{ text }}</span>
    </Teleport>
  </span>
</template>

<style scoped>
.help-tip {
  position: relative;
  display: inline-flex;
  flex: 0 0 auto;
}

.help-tip-trigger {
  width: 24px;
  height: 24px;
  display: inline-grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  color: var(--text-muted);
  background: transparent;
  cursor: help;
}

.help-tip-trigger:hover,
.help-tip-trigger:focus-visible {
  color: var(--text-primary);
  background: color-mix(in srgb, var(--surface-raised) 82%, transparent);
  outline: none;
}

.help-tip-trigger:focus-visible {
  box-shadow: 0 0 0 2px var(--focus-ring, var(--accent));
}

.help-tip-content {
  position: absolute;
  z-index: 50;
  right: 0;
  bottom: calc(100% + 8px);
  width: max-content;
  max-width: min(280px, 70vw);
  padding: 9px 11px;
  border: 1px solid color-mix(in srgb, var(--border-subtle) 86%, transparent);
  border-radius: 7px;
  color: var(--text-primary);
  background: color-mix(in srgb, var(--surface-raised) 88%, transparent);
  box-shadow: var(--shadow-floating);
  backdrop-filter: blur(16px) saturate(130%);
  font-size: 0.72rem;
  line-height: 1.5;
  opacity: 0;
  visibility: hidden;
  pointer-events: none;
  transform: translateY(4px);
  transition: opacity 120ms ease, transform 120ms ease;
}

.help-tip:hover .help-tip-content {
  opacity: 1;
  visibility: visible;
  transform: translateY(0);
}

.help-tip-content--floating {
  position: fixed;
  z-index: 320;
  right: auto;
  bottom: auto;
  opacity: 1;
  visibility: visible;
  transform: none;
}

@media (prefers-reduced-motion: reduce) {
  .help-tip-content { transition: none; }
}
</style>
