<script setup lang="ts">
import { Check, Search, Trash2, X } from "@lucide/vue";
import { computed, nextTick, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useLocaleStore } from "../../stores/locale";
import type { ArmyDefinitionIdentity, CanonicalArmyDefinitionGroup } from "../../types/contracts";

const props = defineProps<{
  source: ArmyDefinitionIdentity;
  countryIds: readonly string[];
  countryLabels: Readonly<Record<string, string>>;
  selectedCountryIds: readonly string[];
  groups: readonly CanonicalArmyDefinitionGroup[];
  removeCountry: (id: string) => Promise<boolean>;
  busy: boolean;
  persist: (countryIds: string[]) => Promise<void>;
}>();
const emit = defineEmits<{
  close: [];
  confirm: [countryIds: string[]];
}>();

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const searchRef = ref<HTMLInputElement | null>(null);
const query = ref("");
const selected = ref(new Set<string>());
const target = ref("");
const removing = ref(false);
const menu = ref<HTMLButtonElement | null>(null);
const confirmation = ref<HTMLDialogElement | null>(null);
const position = ref({ left: "", top: "" });
const count = computed(() => props.groups.find(group => group.countryId === target.value)?.definitions.length ?? 0);
async function openMenu(event: MouseEvent, id: string) {
  if (props.busy || removing.value || id === "others") return;
  target.value = id;
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
  await nextTick();
  const button = menu.value;
  if (!button) return;
  position.value = {
    left: Math.max(4, Math.min(event.clientX || box.left, window.innerWidth - button.offsetWidth - 4)) + "px",
    top: Math.max(4, Math.min(event.clientY || box.bottom, window.innerHeight - button.offsetHeight - 4)) + "px"
  };
  button.focus();
}
async function remove() {
  const id = target.value;
  if (!id || removing.value || props.busy || !props.countryIds.includes(id)) return;
  removing.value = true;
  try {
    if (await props.removeCountry(id)) selected.value.delete(id);
  } finally {
    removing.value = false;
    confirmation.value?.close();
    target.value = "";
  }
}
const { trapFocus } = useDialogFocus(dialogRef, () => searchRef.value);

watch(
  () => props.selectedCountryIds,
  (values, previous) => {
    const next = new Set(values);
    if (previous && removing.value) {
      for (const id of selected.value) if (!previous.includes(id) && id !== target.value) next.add(id);
      for (const id of previous) if (!selected.value.has(id)) next.delete(id);
    }
    selected.value = next;
  },
  { immediate: true }
);

const visibleCountries = computed(() => {
  const normalized = query.value.trim().toLocaleLowerCase(locale.locale);
  if (!normalized) return props.countryIds;
  return props.countryIds.filter((countryId) => [
    countryId,
    props.countryLabels[countryId] ?? ""
  ].some((value) => value.toLocaleLowerCase(locale.locale).includes(normalized)));
});
const dirty = computed(() => {
  const before = [...props.selectedCountryIds].sort().join("\u0000");
  const after = [...selected.value].sort().join("\u0000");
  return before !== after;
});
useWorkspaceLeaveGuard({
  id: "armies.countries-dialog-draft",
  moduleId: "armies",
  label: "Unit country assignment dialog draft",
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

function toggle(countryId: string): void {
  if (props.busy) return;
  const next = new Set(selected.value);
  if (next.has(countryId)) next.delete(countryId);
  else next.add(countryId);
  selected.value = next;
}

async function confirm(): Promise<void> {
  if (!dirty.value || selected.value.size === 0 || props.busy || removing.value || target.value) return;
  await props.persist([...selected.value].sort((left, right) => left.localeCompare(right, "en-US")));
}
async function close(): Promise<void> {
  if (target.value || removing.value) return;
  if (dirty.value) await confirm();
  if (!dirty.value) emit("close");
}
</script>

<template>
  <Teleport to="body">
    <div class="army-dialog-backdrop" @click.self="close">
      <section
        ref="dialogRef"
        class="army-dialog army-countries-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="army-countries-title"
        aria-describedby="army-countries-description"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="close"
      >
        <header class="army-dialog-header">
          <div>
            <p class="eyebrow">{{ locale.t("armies.countries.eyebrow") }}</p>
            <h2 id="army-countries-title">{{ locale.t("armies.countries.title", { type: source.armyType }) }}</h2>
            <p id="army-countries-description">{{ locale.t("armies.countries.description") }}</p>
          </div>
          <button class="icon-button" type="button" :aria-label="locale.t('armies.dialog.close')" @click="close">
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <label class="army-country-search">
          <Search :size="17" aria-hidden="true" />
          <span class="visually-hidden">{{ locale.t("armies.countries.search") }}</span>
          <input ref="searchRef" v-model="query" type="search" :placeholder="locale.t('armies.countries.search-placeholder')" />
        </label>

        <div class="army-country-options" role="group" :aria-label="locale.t('armies.countries.options')">
          <label v-for="countryId in visibleCountries" :key="countryId" class="army-country-option"
            @contextmenu.prevent="openMenu($event, countryId)">
            <input
              type="checkbox"
              :checked="selected.has(countryId)"
              :disabled="busy"
              @change="toggle(countryId)"
            />
            <span>{{ countryLabels[countryId] ?? countryId }}</span>
            <Check v-if="selected.has(countryId)" :size="16" aria-hidden="true" />
          </label>
          <p v-if="!visibleCountries.length" class="army-country-empty">
            {{ locale.t("armies.countries.no-match") }}
          </p>
        </div>

        <button v-if="target && !removing" ref="menu" type="button" class="button country-remove-menu" :style="position"
          @keydown.esc.stop="target = ''" @blur="!confirmation?.open && (target = '')"
          @click="confirmation?.showModal()"><Trash2 :size="15" />删除国家组</button>
        <dialog ref="confirmation" class="country-remove-confirm" aria-label="删除兵种国家组"
          @keydown.stop @cancel.prevent="!removing && confirmation?.close()" @close="target = ''">
          <strong>删除「{{ countryLabels[target] ?? target }}」？</strong>
          <p>将从本工程的兵种国家列表移除，并删除该国的 {{ count }} 个专属兵种定义。剧本、国旗和共享素材保留。</p>
          <footer class="army-dialog-footer">
            <button type="button" class="button button--quiet" autofocus :disabled="removing" @click="confirmation?.close()">取消</button>
            <button type="button" class="button country-remove-action" :disabled="removing || busy" @click="remove">
              <Trash2 :size="15" />{{ removing ? "删除中…" : "确认删除" }}
            </button>
          </footer>
        </dialog>
        <p v-if="selected.size === 0" class="army-dialog-error" role="alert">
          {{ locale.t("armies.countries.required") }}
        </p>

        <footer class="army-dialog-footer">
          <span>{{ locale.t("armies.countries.selected", { count: selected.size }) }}</span>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.country-remove-menu, .country-remove-action { color: #ffaaaa; background: #192e32; }
.country-remove-menu { position: fixed; z-index: 10; }
.country-remove-confirm { width: min(380px, 90vw); padding: 18px; color: inherit; background: #102328; border: 1px solid #36565b; border-radius: 8px; overflow-wrap: anywhere; }
.country-remove-confirm::backdrop { background: #0008; }
.country-remove-confirm p { line-height: 1.6; }
</style>
