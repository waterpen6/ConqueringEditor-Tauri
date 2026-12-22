<script setup lang="ts">
import { ChevronDown, Copy, Plus, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  cardIdentityKey,
  validCardKey,
  validCardRuntimeId
} from "../../features/cards/model";
import { useLocaleStore } from "../../stores/locale";
import type { CardDefinitionIdentity } from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import CountryPickerGrid from "../ui/CountryPickerGrid.vue";

const props = defineProps<{
  mode: "create" | "clone";
  source?: CardDefinitionIdentity | null;
  countryIds: readonly string[];
  countryLabels: Readonly<Record<string, string>>;
  existingKeys: ReadonlySet<string>;
  busy: boolean;
}>();
const emit = defineEmits<{ close: []; confirm: [identity: CardDefinitionIdentity] }>();
const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const firstInput = ref<HTMLInputElement | null>(null);
const countryPickerOpen = ref(false);
const countryId = ref("others");
const id = ref("");
const name = ref("");
const relatedArmyId = ref("");
const baselineIdentity = ref("");
const { trapFocus } = useDialogFocus(dialogRef, () => firstInput.value);

const identity = computed<CardDefinitionIdentity>(() => ({
  countryId: countryId.value,
  id: id.value,
  name: name.value,
  relatedArmyId: relatedArmyId.value
}));
watch(() => [props.mode, props.source] as const, () => {
  countryId.value = props.source?.countryId ?? "others";
  id.value = props.source ? nextAvailableCardId(props.source) : nextAvailableCardId({ countryId: countryId.value, id: "-1", name: "", relatedArmyId: "" });
  name.value = props.source ? `${props.source.name} 副本` : "新卡片";
  relatedArmyId.value = props.source?.relatedArmyId ?? "";
  baselineIdentity.value = JSON.stringify(identity.value);
}, { immediate: true });
const dirty = computed(() => JSON.stringify(identity.value) !== baselineIdentity.value);
useWorkspaceLeaveGuard({
  id: "cards.identity-dialog-draft",
  moduleId: "cards",
  label: "Card identity dialog draft",
  labelKey: "workspace-leave.dialog-draft.title",
  description: "The card identity in the dialog has not been created or cloned.",
  descriptionKey: "workspace-leave.dialog-draft.description",
  isBlocking: () => dirty.value,
  discard: () => emit("close")
});
const duplicate = computed(() => props.existingKeys.has(cardIdentityKey(identity.value)));
const valid = computed(() =>
  validCardKey(countryId.value) && validCardRuntimeId(id.value) && validCardKey(name.value) && !duplicate.value
);

function nextAvailableCardId(source: CardDefinitionIdentity): string {
  const parsed = Number(source.id);
  const start = Number.isInteger(parsed) && parsed >= 0 && parsed <= 127 ? parsed + 1 : 0;
  for (let offset = 0; offset < 128; offset += 1) {
    const candidate = String((start + offset) % 128);
    if (!props.existingKeys.has(cardIdentityKey({ ...source, id: candidate }))) return candidate;
  }
  return "";
}
function confirm(): void {
  if (props.busy || !valid.value) return;
  emit("confirm", identity.value);
}
function chooseCountry(value: string): void {
  countryId.value = value;
  if (!props.source) id.value = nextAvailableCardId({ countryId: value, id: "-1", name: name.value, relatedArmyId: "" });
  countryPickerOpen.value = false;
}
</script>

<template>
  <Teleport to="body">
    <div class="card-dialog-backdrop" @click.self="emit('close')">
      <section ref="dialogRef" class="card-dialog glass-modal" role="dialog" aria-modal="true"
        aria-labelledby="card-identity-title" tabindex="-1" @keydown="trapFocus" @keydown.esc="emit('close')">
        <header class="card-dialog-header">
          <div><p class="eyebrow">{{ locale.t('cards.identity.eyebrow') }}</p>
            <h2 id="card-identity-title">{{ locale.t(mode === 'clone' ? 'cards.identity.clone-title' : 'cards.identity.create-title') }}</h2>
          </div>
          <button class="icon-button" type="button" :aria-label="locale.t('cards.dialog.close')" @click="emit('close')"><X :size="19" aria-hidden="true" /></button>
        </header>
        <form class="card-identity-form" @submit.prevent="confirm">
          <label><span>所属国家</span><button class="visual-select" type="button" :disabled="busy" @click="countryPickerOpen = true"><CountryFlagThumbnail :country-id="countryId" /><strong>{{ countryLabels[countryId] || '通用' }}</strong><ChevronDown :size="17" aria-hidden="true" /></button></label>
          <label><span>内部标识</span><input ref="firstInput" v-model="name" maxlength="128" autocomplete="off" :disabled="busy" /></label>
          <p v-if="duplicate" class="card-dialog-error" role="alert">{{ locale.t('cards.identity.duplicate') }}</p>
          <p v-else-if="!valid" class="card-dialog-error" role="alert">{{ locale.t('cards.identity.invalid') }}</p>
        </form>
        <footer class="card-dialog-footer">
          <button class="button button--quiet" type="button" :disabled="busy" @click="emit('close')">{{ locale.t('cards.dialog.cancel') }}</button>
          <button class="button button--primary" type="button" :disabled="!valid || busy" :aria-busy="busy" @click="confirm">
            <Copy v-if="mode === 'clone'" :size="17" aria-hidden="true" /><Plus v-else :size="17" aria-hidden="true" />
            {{ busy
              ? locale.t(mode === 'clone' ? 'cards.identity.cloning' : 'cards.identity.creating')
              : locale.t(mode === 'clone' ? 'cards.identity.clone' : 'cards.identity.create') }}
          </button>
        </footer>
      </section>
    </div>
    <CountryPickerGrid v-if="countryPickerOpen" :model-value="countryId" :options="countryIds.map(id => ({ id, label: countryLabels[id] || (id === 'others' ? '通用' : '国家') }))" title="选择卡片归属" :disabled="busy" @close="countryPickerOpen = false" @confirm="chooseCountry" />
  </Teleport>
</template>
