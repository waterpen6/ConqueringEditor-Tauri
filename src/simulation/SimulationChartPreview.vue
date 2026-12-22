<script setup lang="ts">
import { Maximize2, X } from "@lucide/vue";
import { nextTick, onDeactivated, ref, useId } from "vue";

const props = defineProps<{
  title: string;
  expandLabel: string;
  closeLabel: string;
  height: number;
}>();
const emit = defineEmits<{ expanded: [value: boolean] }>();
const expanded = ref(false);
const dialog = ref<HTMLElement | null>(null);
const expandButton = ref<HTMLButtonElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const titleId = useId();

function open(): void {
  expanded.value = true;
  emit("expanded", true);
  void nextTick(() => closeButton.value?.focus());
}

function close(): void {
  expanded.value = false;
  emit("expanded", false);
  void nextTick(() => expandButton.value?.focus());
}

onDeactivated(() => {
  expanded.value = false;
  emit("expanded", false);
});

function onKeydown(event: KeyboardEvent): void {
  if (!expanded.value) return;
  if (event.key === "Escape") {
    event.preventDefault();
    close();
    return;
  }
  if (event.key !== "Tab") return;
  const controls = dialog.value
    ? [...dialog.value.querySelectorAll<HTMLElement>(
        "button:not([disabled]), [href], [tabindex]:not([tabindex='-1'])"
      )].filter((element) => !element.hasAttribute("aria-hidden"))
    : [];
  const first = controls[0];
  const last = controls.at(-1);
  if (!first || !last) return;
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}
</script>

<template>
  <div v-if="expanded" class="simulation-chart-preview-placeholder"
    :style="{ height: `${props.height}px` }" aria-hidden="true" />
  <Teleport to="body" :disabled="!expanded">
    <section ref="dialog" class="simulation-chart-preview-surface"
      :class="{ 'simulation-chart-preview-surface--expanded': expanded }"
      :role="expanded ? 'dialog' : undefined"
      :aria-modal="expanded ? 'true' : undefined"
      :aria-labelledby="expanded ? titleId : undefined" @keydown="onKeydown">
      <div v-if="expanded" class="simulation-chart-preview-backdrop" aria-hidden="true" @click="close" />
      <div class="simulation-chart-preview-window">
        <header v-if="expanded" class="simulation-chart-preview-header">
          <h2 :id="titleId">{{ props.title }}</h2>
          <button ref="closeButton" class="icon-button" type="button"
            :aria-label="props.closeLabel" :title="props.closeLabel" @click="close">
            <X :size="19" aria-hidden="true" />
          </button>
        </header>
        <slot :expanded="expanded" />
        <button v-if="!expanded" ref="expandButton" class="icon-button simulation-chart-expand" type="button"
          :aria-label="props.expandLabel" :title="props.expandLabel" @click.stop="open">
          <Maximize2 :size="18" aria-hidden="true" />
        </button>
      </div>
    </section>
  </Teleport>
</template>
