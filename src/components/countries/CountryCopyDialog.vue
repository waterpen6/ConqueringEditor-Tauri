<script setup lang="ts">
import { Copy, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  countryDisplayName,
  countryRuntimeResourceKey,
  type CountryCopySource
} from "../../features/countries/model";
import { useLocaleStore } from "../../stores/locale";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

const props = defineProps<{
  sources: readonly CountryCopySource[];
  targetId: string;
}>();
const emit = defineEmits<{
  apply: [source: CountryCopySource];
  close: [];
}>();

const locale = useLocaleStore();
const dialogRef = ref<HTMLElement | null>(null);
const sourceSelectRef = ref<InstanceType<typeof VisualResourceSelect> | null>(null);
const selectedKey = ref(props.sources[0]?.key ?? "");
const { trapFocus } = useDialogFocus(dialogRef, () => sourceSelectRef.value?.element() ?? null);
const sourceOptions = computed(() => props.sources.map((source) => ({
  value: source.key,
  label: countryDisplayName(source.country, "未命名国家"),
  description: `${source.scenarioFileName} · ${source.country.id}`
})));
const initialSelectedKey = selectedKey.value;
const dirty = computed(() => selectedKey.value !== initialSelectedKey);
useWorkspaceLeaveGuard({
  id: "countries.all.copy-dialog-draft",
  moduleId: "countries",
  label: "Country copy dialog draft",
  labelKey: "workspace-leave.dialog-draft.title",
  description: "The selected country source has not been copied.",
  descriptionKey: "workspace-leave.dialog-draft.description",
  isBlocking: () => dirty.value,
  discard: () => emit("close")
});

watch(
  () => props.sources,
  (sources) => {
    if (!sources.some((source) => source.key === selectedKey.value)) {
      selectedKey.value = sources[0]?.key ?? "";
    }
  }
);

function apply(): void {
  const source = props.sources.find((candidate) => candidate.key === selectedKey.value);
  if (source) emit("apply", source);
}

function sourceFor(key: string): CountryCopySource | null {
  return props.sources.find((source) => source.key === key) ?? null;
}
</script>

<template>
  <Teleport to="body">
    <div class="all-country-dialog-backdrop" @click.self="emit('close')">
      <section
        ref="dialogRef"
        class="all-country-copy-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="all-country-copy-title"
        aria-describedby="all-country-copy-target"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc="emit('close')"
      >
        <header>
          <div>
            <p class="eyebrow">{{ locale.t("countries.all.workspace.eyebrow") }}</p>
            <h2 id="all-country-copy-title">{{ locale.t("countries.all.copy.title") }}</h2>
          </div>
          <button
            class="icon-button"
            type="button"
            :aria-label="locale.t('countries.all.copy.cancel')"
            :title="locale.t('countries.all.copy.cancel')"
            @click="emit('close')"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <div v-if="sources.length" class="all-country-copy-field">
          <span>{{ locale.t("countries.all.copy.source") }}</span>
          <VisualResourceSelect
            ref="sourceSelectRef"
            v-model="selectedKey"
            :options="sourceOptions"
            :ariaLabel="locale.t('countries.all.copy.source')"
          >
            <template #visual="{ option, selected }">
              <CountryFlagThumbnail
                v-if="option && sourceFor(option.value)"
                :country-id="countryRuntimeResourceKey(sourceFor(option.value)!.country)"
                :alt="`${option.label} 旗帜`"
                :eager="selected"
              />
            </template>
          </VisualResourceSelect>
        </div>
        <p v-else class="all-country-copy-empty">{{ locale.t("countries.all.copy.empty") }}</p>

        <p id="all-country-copy-target" class="all-country-copy-target">
          {{ locale.t("countries.all.copy.target", { id: targetId }) }}
        </p>

        <footer>
          <button class="button button--quiet" type="button" @click="emit('close')">
            {{ locale.t("countries.all.copy.cancel") }}
          </button>
          <button class="button button--primary" type="button" :disabled="!selectedKey" @click="apply">
            <Copy :size="17" aria-hidden="true" />{{ locale.t("countries.all.copy.apply") }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
