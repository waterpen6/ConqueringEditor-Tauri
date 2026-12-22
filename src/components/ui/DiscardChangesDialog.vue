<script setup lang="ts">
import { AlertTriangle } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";

defineProps<{
  title: string;
  description: string;
  keepLabel: string;
  discardLabel: string;
}>();
const emit = defineEmits<{
  keep: [];
  discard: [];
}>();

const dialogRef = ref<HTMLElement | null>(null);
const keepButtonRef = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => keepButtonRef.value);
</script>

<template>
  <Teleport to="body">
    <div class="country-confirm-backdrop" @click.self="emit('keep')">
      <section
        ref="dialogRef"
        class="country-confirm glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="discard-changes-dialog-title"
        aria-describedby="discard-changes-dialog-description"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="emit('keep')"
      >
        <AlertTriangle :size="22" aria-hidden="true" />
        <div>
          <h2 id="discard-changes-dialog-title">{{ title }}</h2>
          <p id="discard-changes-dialog-description">{{ description }}</p>
        </div>
        <div class="country-confirm-actions">
          <button ref="keepButtonRef" class="button button--quiet" type="button" @click="emit('keep')">
            {{ keepLabel }}
          </button>
          <button class="button button--danger" type="button" @click="emit('discard')">
            {{ discardLabel }}
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>
