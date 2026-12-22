<script setup lang="ts">
import { Download, Eye, EyeOff, ImagePlus, RotateCcw, Trash2 } from "@lucide/vue";
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";

const props = withDefaults(defineProps<{
  x: number;
  y: number;
  title: string;
  replaceLabel: string;
  saveAsLabel?: string;
  removeLabel?: string;
  resetLabel?: string;
  visibilityLabel?: string;
  visibleState?: boolean;
  busy?: boolean;
  saveAsDisabled?: boolean;
  removeDisabled?: boolean;
  resetDisabled?: boolean;
  zIndex?: number;
  teleportTo?: string | HTMLElement;
}>(), {
  saveAsLabel: "",
  removeLabel: "",
  resetLabel: "",
  visibilityLabel: "",
  visibleState: true,
  busy: false,
  saveAsDisabled: false,
  removeDisabled: false,
  resetDisabled: false,
  zIndex: 420
});

const emit = defineEmits<{
  replace: [];
  saveAs: [];
  remove: [];
  reset: [];
  visibility: [];
  close: [];
}>();

const menu = ref<HTMLElement | null>(null);
const position = ref({ left: props.x, top: props.y });

onMounted(() => {
  document.addEventListener("pointerdown", closeFromDocument, true);
  document.addEventListener("contextmenu", closeFromDocument, true);
  window.addEventListener("blur", close);
  window.addEventListener("resize", close);
  void nextTick(() => {
    clampToViewport();
    menu.value?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  });
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", closeFromDocument, true);
  document.removeEventListener("contextmenu", closeFromDocument, true);
  window.removeEventListener("blur", close);
  window.removeEventListener("resize", close);
});

function clampToViewport(): void {
  const element = menu.value;
  if (!element) return;
  const margin = 8;
  const rect = element.getBoundingClientRect();
  position.value = {
    left: Math.max(margin, Math.min(props.x, window.innerWidth - rect.width - margin)),
    top: Math.max(margin, Math.min(props.y, window.innerHeight - rect.height - margin))
  };
}

function closeFromDocument(event: Event): void {
  if (menu.value?.contains(event.target as Node)) return;
  close();
}

function close(): void {
  emit("close");
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    close();
    return;
  }
  if (!new Set(["ArrowDown", "ArrowUp", "Home", "End"]).has(event.key)) {
    return;
  }
  const buttons = Array.from(
    menu.value?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? []
  );
  if (!buttons.length) return;
  const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
  const next = event.key === "Home"
    ? 0
    : event.key === "End"
      ? buttons.length - 1
      : event.key === "ArrowDown"
        ? (current + 1 + buttons.length) % buttons.length
        : (current - 1 + buttons.length) % buttons.length;
  buttons[next]?.focus();
  event.preventDefault();
}
</script>

<template>
  <Teleport :to="teleportTo ?? 'body'">
    <div
      ref="menu"
      class="canvas-asset-context-menu"
      :style="{ left: `${position.left}px`, top: `${position.top}px`, zIndex: props.zIndex }"
      role="menu"
      :aria-label="title"
      @pointerdown.stop
      @contextmenu.prevent.stop
      @keydown="onKeydown"
    >
      <div class="canvas-asset-context-menu__title">{{ title }}</div>
      <button
        v-if="visibilityLabel"
        type="button"
        role="menuitem"
        :disabled="busy"
        @click="emit('visibility')"
      >
        <EyeOff v-if="visibleState" :size="16" aria-hidden="true" />
        <Eye v-else :size="16" aria-hidden="true" />
        <span>{{ visibilityLabel }}</span>
      </button>
      <button type="button" role="menuitem" :disabled="busy" @click="emit('replace')">
        <ImagePlus :size="16" aria-hidden="true" />
        <span>{{ replaceLabel }}</span>
      </button>
      <button
        v-if="saveAsLabel"
        type="button"
        role="menuitem"
        :disabled="busy || saveAsDisabled"
        @click="emit('saveAs')"
      >
        <Download :size="16" aria-hidden="true" />
        <span>{{ saveAsLabel }}</span>
      </button>
      <button
        v-if="removeLabel"
        class="is-danger"
        type="button"
        role="menuitem"
        :disabled="busy || removeDisabled"
        @click="emit('remove')"
      >
        <Trash2 :size="16" aria-hidden="true" />
        <span>{{ removeLabel }}</span>
      </button>
      <button
        v-if="resetLabel"
        type="button"
        role="menuitem"
        :disabled="busy || resetDisabled"
        @click="emit('reset')"
      >
        <RotateCcw :size="16" aria-hidden="true" />
        <span>{{ resetLabel }}</span>
      </button>
    </div>
  </Teleport>
</template>

<style scoped>
.canvas-asset-context-menu {
  position: fixed;
  z-index: 420;
  width: min(296px, calc(100vw - 16px));
  padding: 5px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-raised);
  box-shadow: var(--shadow-floating);
}

.canvas-asset-context-menu__title {
  min-width: 0;
  overflow: hidden;
  padding: 7px 9px 6px;
  border-bottom: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.6875rem;
  font-weight: 750;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.canvas-asset-context-menu button {
  width: 100%;
  min-height: 40px;
  display: grid;
  grid-template-columns: 20px minmax(0, 1fr);
  align-items: center;
  gap: 8px;
  padding: 7px 9px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--text-primary);
  text-align: left;
}

.canvas-asset-context-menu button:hover:not(:disabled),
.canvas-asset-context-menu button:focus-visible {
  background: var(--surface-hover);
}

.canvas-asset-context-menu button.is-danger {
  color: var(--danger);
}

.canvas-asset-context-menu button > span {
  min-width: 0;
  line-height: 1.45;
  white-space: normal;
}
</style>
