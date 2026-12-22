<script setup lang="ts">
import { Check, Search, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useLocaleStore } from "../../stores/locale";

const props = defineProps<{ countryIds: readonly string[]; countryLabels: Readonly<Record<string, string>>; selectedCountryIds: readonly string[]; busy: boolean; persist: (ids: string[]) => Promise<void> }>();
const emit = defineEmits<{ close: []; confirm: [countryIds: string[]] }>();
const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const searchRef = ref<HTMLInputElement | null>(null);
const query = ref("");
const selected = ref(new Set<string>());
const { trapFocus } = useDialogFocus(dialogRef, () => searchRef.value);
watch(() => props.selectedCountryIds, (values) => { selected.value = new Set(values); }, { immediate: true });
const visible = computed(() => {
  const queryValue = query.value.trim().toLocaleLowerCase(locale.locale);
  return queryValue ? props.countryIds.filter((id) => `${props.countryLabels[id] ?? ""} ${id}`.toLocaleLowerCase(locale.locale).includes(queryValue)) : props.countryIds;
});
const dirty = computed(() => [...selected.value].sort().join("\0") !== [...props.selectedCountryIds].sort().join("\0"));
useWorkspaceLeaveGuard({
  id: "cards.countries-dialog-draft",
  moduleId: "cards",
  label: "Card country assignment dialog draft",
  labelKey: "workspace-leave.dialog-draft.title",
  description: "Country assignment changes in the dialog have not been applied.",
  descriptionKey: "workspace-leave.dialog-draft.description",
  isBlocking: () => dirty.value,
  save: confirm,
  discard: () => {
    selected.value = new Set(props.selectedCountryIds);
    emit("close");
  }
});
function toggle(id: string): void {
  const next = new Set(selected.value);
  next.has(id) ? next.delete(id) : next.add(id);
  selected.value = next;
}
async function confirm(): Promise<void> {
  if (!dirty.value || selected.value.size === 0 || props.busy) return;
  await props.persist([...selected.value].sort((a, b) => a.localeCompare(b, "en-US")));
}
async function close(): Promise<void> {
  if (dirty.value) await confirm();
  if (!dirty.value) emit("close");
}
</script>

<template>
  <Teleport to="body"><div class="card-dialog-backdrop" @click.self="close">
    <section ref="dialogRef" class="card-dialog card-countries-dialog glass-modal" role="dialog" aria-modal="true"
      aria-labelledby="card-countries-title" tabindex="-1" @keydown="trapFocus" @keydown.esc="close">
      <header class="card-dialog-header"><div><h2 id="card-countries-title">{{ locale.t('cards.countries.title') }}</h2><p>{{ locale.t('cards.countries.description') }}</p></div>
        <button class="icon-button" type="button" :aria-label="locale.t('cards.dialog.close')" @click="close"><X :size="19" aria-hidden="true" /></button></header>
      <label class="card-country-search"><Search :size="17" aria-hidden="true" /><span class="visually-hidden">{{ locale.t('cards.workspace.search') }}</span><input ref="searchRef" v-model="query" type="search" /></label>
      <div class="card-country-options" role="group" :aria-label="locale.t('cards.workspace.countries')">
        <label v-for="id in visible" :key="id" class="card-country-option"><input type="checkbox" :checked="selected.has(id)" :disabled="busy" @change="toggle(id)" /><span><strong>{{ countryLabels[id] || id }}</strong><small>{{ id }}</small></span><Check v-if="selected.has(id)" :size="16" aria-hidden="true" /></label>
      </div>
      <p v-if="selected.size === 0" class="card-dialog-error" role="alert">{{ locale.t('cards.countries.empty') }}</p>
    </section>
  </div></Teleport>
</template>
