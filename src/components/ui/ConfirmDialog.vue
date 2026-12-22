<script setup lang="ts">
import { AlertTriangle, Check, X } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";

const props = withDefaults(defineProps<{
  title: string;
  description: string;
  confirmLabel?: string;
  cancelLabel?: string;
  busy?: boolean;
  confirmDisabled?: boolean;
  danger?: boolean;
  zIndex?: number;
  teleportTo?: string | HTMLElement;
}>(), {
  confirmLabel: "确定",
  cancelLabel: "取消",
  busy: false,
  confirmDisabled: false,
  danger: true,
  zIndex: 260
});

const emit = defineEmits<{
  close: [];
  confirm: [];
}>();

const dialogRef = ref<HTMLElement | null>(null);
const cancelButtonRef = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => cancelButtonRef.value);
</script>

<template>
  <Teleport :to="teleportTo ?? 'body'">
    <div
      class="confirm-dialog-backdrop"
      :style="{ zIndex: props.zIndex }"
      @click.self="!props.busy && emit('close')"
    >
      <section
        ref="dialogRef"
        class="confirm-dialog glass-modal"
        :class="{ 'confirm-dialog--danger': danger }"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-dialog-title"
        aria-describedby="confirm-dialog-description"
        tabindex="-1"
        :aria-busy="busy"
        @keydown="trapFocus"
        @keydown.esc.stop.prevent="!props.busy && emit('close')"
      >
        <header class="confirm-dialog-header">
          <span class="confirm-dialog-icon" aria-hidden="true"><AlertTriangle :size="21" /></span>
          <div>
            <h2 id="confirm-dialog-title">{{ title }}</h2>
            <p id="confirm-dialog-description">{{ description }}</p>
          </div>
          <button class="icon-button" type="button" :disabled="busy" aria-label="关闭" title="关闭" @click="emit('close')"><X :size="18" aria-hidden="true" /></button>
        </header>
        <slot />
        <footer class="confirm-dialog-actions">
          <button ref="cancelButtonRef" class="button button--quiet" type="button" :disabled="busy" @click="emit('close')">{{ cancelLabel }}</button>
          <button :class="['button', danger ? 'button--danger' : 'button--primary']" type="button" :disabled="busy || confirmDisabled" @click="emit('confirm')">
            <span v-if="busy" class="confirm-dialog-spinner" aria-hidden="true" />
            <Check v-else :size="16" aria-hidden="true" />
            {{ busy ? "处理中" : confirmLabel }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style>
.confirm-dialog-backdrop {
  position: fixed;
  z-index: 260;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 20px;
  background: var(--overlay-backdrop);
  backdrop-filter: blur(5px);
}

.confirm-dialog {
  width: min(460px, 100%);
  min-width: 0;
  display: grid;
  gap: 22px;
  padding: 22px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-modal);
  box-shadow: var(--shadow-modal);
}

.confirm-dialog-header {
  min-width: 0;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: start;
  gap: 12px;
}

.confirm-dialog-header h2 {
  margin: 0;
  font-size: 1rem;
  line-height: 1.35;
}

.confirm-dialog-header p {
  margin: 6px 0 0;
  color: var(--text-secondary);
  font-size: 0.78rem;
  line-height: 1.55;
  overflow-wrap: anywhere;
}

.confirm-dialog-icon {
  display: grid;
  width: 38px;
  height: 38px;
  place-items: center;
  border-radius: 10px;
  color: var(--accent-metal);
  background: var(--accent-soft);
}

.confirm-dialog--danger .confirm-dialog-icon {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.confirm-dialog-actions {
  display: flex;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: 8px;
}

.confirm-dialog-spinner {
  width: 15px;
  height: 15px;
  border: 2px solid currentColor;
  border-right-color: transparent;
  border-radius: 50%;
  animation: confirm-dialog-spin 0.75s linear infinite;
}

@keyframes confirm-dialog-spin {
  to { transform: rotate(360deg); }
}

@media (max-width: 520px) {
  .confirm-dialog-backdrop { padding: 10px; }
  .confirm-dialog { padding: 18px; }
  .confirm-dialog-actions { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .confirm-dialog-actions .button { min-width: 0; }
}
</style>
