<script setup lang="ts">
import { RotateCcw, TriangleAlert } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../../composables/use-exclusive-body-dialog";
import { useLocaleStore } from "../../stores/locale";

defineProps<{
  busy: boolean;
  error: string;
  open: boolean;
}>();

const emit = defineEmits<{
  cancel: [];
  confirm: [];
}>();

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const backdropRef = ref<HTMLElement | null>(null);
const cancelButtonRef = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => cancelButtonRef.value);

useExclusiveBodyDialog(backdropRef);
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      ref="backdropRef"
      class="module-leave-backdrop settings-reset-backdrop"
      @click.self="!busy && emit('cancel')"
    >
      <section
        ref="dialogRef"
        class="module-leave-dialog settings-reset-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="settings-reset-dialog-title"
        aria-describedby="settings-reset-dialog-description"
        :aria-busy="busy"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="!busy && emit('cancel')"
      >
        <TriangleAlert :size="23" aria-hidden="true" />
        <div class="module-leave-copy">
          <h2 id="settings-reset-dialog-title">{{ locale.t("settings.reset.dialog-title") }}</h2>
          <p id="settings-reset-dialog-description">
            {{ locale.t("settings.reset.dialog-description") }}
          </p>
        </div>
        <ul class="settings-reset-scope">
          <li>{{ locale.t("settings.reset.scope-preferences") }}</li>
          <li>{{ locale.t("settings.reset.scope-preserved") }}</li>
          <li>{{ locale.t("settings.reset.scope-reload") }}</li>
        </ul>
        <p v-if="error" class="module-leave-error" role="alert">{{ error }}</p>
        <div class="module-leave-actions">
          <button
            ref="cancelButtonRef"
            class="button button--quiet"
            type="button"
            :disabled="busy"
            @click="emit('cancel')"
          >
            {{ locale.t("settings.reset.cancel") }}
          </button>
          <button
            class="button button--danger"
            type="button"
            :disabled="busy"
            @click="emit('confirm')"
          >
            <RotateCcw :size="17" aria-hidden="true" />
            <span>{{ locale.t(busy ? "settings.reset.applying" : "settings.reset.confirm") }}</span>
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>
