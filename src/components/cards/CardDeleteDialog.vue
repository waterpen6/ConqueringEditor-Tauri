<script setup lang="ts">
import { AlertTriangle, Trash2 } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useLocaleStore } from "../../stores/locale";
import type { CardDefinitionIdentity } from "../../types/contracts";
defineProps<{ identity: CardDefinitionIdentity; busy: boolean }>();
const emit = defineEmits<{ close: []; confirm: [] }>();
const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const cancelRef = ref<HTMLButtonElement | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => cancelRef.value);
</script>

<template><Teleport to="body"><div class="card-dialog-backdrop" @click.self="emit('close')">
  <section ref="dialogRef" class="card-delete-dialog glass-modal" role="alertdialog" aria-modal="true"
    aria-labelledby="card-delete-title" tabindex="-1" @keydown="trapFocus" @keydown.esc="emit('close')">
    <AlertTriangle :size="23" aria-hidden="true" /><div><h2 id="card-delete-title">{{ locale.t('cards.delete.title') }}</h2><p>{{ locale.t('cards.delete.description', { country: identity.countryId, name: identity.name }) }}</p></div>
    <div class="card-delete-actions"><button ref="cancelRef" class="button button--quiet" type="button" :disabled="busy" @click="emit('close')">{{ locale.t('cards.dialog.cancel') }}</button>
      <button class="button button--danger" type="button" :disabled="busy" :aria-busy="busy" @click="emit('confirm')"><Trash2 :size="17" aria-hidden="true" />{{ busy ? locale.t('cards.delete.deleting') : locale.t('cards.delete.confirm') }}</button></div>
  </section>
</div></Teleport></template>
