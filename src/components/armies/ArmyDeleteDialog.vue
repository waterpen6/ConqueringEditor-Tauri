<script setup lang="ts">
import { AlertTriangle, Trash2 } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useLocaleStore } from "../../stores/locale";
import type { ArmyDefinitionIdentity } from "../../types/contracts";

defineProps<{ identity: ArmyDefinitionIdentity; busy: boolean }>();
const emit = defineEmits<{ close: []; confirm: [] }>();
const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const cancelRef = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => cancelRef.value);
</script>

<template>
  <Teleport to="body">
    <div class="army-dialog-backdrop" @click.self="emit('close')">
      <section
        ref="dialogRef"
        class="army-delete-dialog glass-modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="army-delete-title"
        aria-describedby="army-delete-description"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="emit('close')"
      >
        <AlertTriangle :size="23" aria-hidden="true" />
        <div>
          <h2 id="army-delete-title">{{ locale.t("armies.delete.title") }}</h2>
          <p id="army-delete-description">
            {{ locale.t("armies.delete.description", { country: identity.countryId, type: identity.armyType }) }}
          </p>
        </div>
        <div class="army-delete-actions">
          <button ref="cancelRef" class="button button--quiet" type="button" :disabled="busy" @click="emit('close')">
            {{ locale.t("armies.dialog.cancel") }}
          </button>
          <button class="button button--danger" type="button" :disabled="busy" :aria-busy="busy" @click="emit('confirm')">
            <Trash2 :size="17" aria-hidden="true" />{{ busy ? locale.t("armies.delete.deleting") : locale.t("armies.delete.confirm") }}
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>
