<script setup lang="ts">
import { ImagePlus, Save, Trash2 } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useCountrySelectSourceContent } from "../../composables/use-country-select-source-content";
import { countrySelectOptions } from "../../features/main-hud/country-select";
import { cloneMainHudProject } from "../../features/main-hud/model";
import { selectAssetSource } from "../../services/asset-source-picker";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalCountrySelectContent, MainHudImagePreviewPayload } from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

const props = defineProps<{ scenarioImportId: string; conquestIndex: number }>();
const workspace = useWorkspaceStore();
const source = useCountrySelectSourceContent(() => props.conquestIndex, () => workspace.summary?.revision);
const selectedId = ref("");
const edits = ref<Record<string, { title: string; description: string }>>({});
const localError = ref("");
const saving = ref(false);
const busy = computed(() => Boolean(workspace.busyAction) || source.loading.value);
const fieldsDisabled = computed(() => source.loading.value || (Boolean(workspace.busyAction) && !saving.value));
const countries = computed(() => countrySelectOptions(workspace.countryVisuals, workspace.countryProfiles,
  workspace.importedScenarioArtifacts.find((entry) => entry.importId === props.scenarioImportId)?.scenario?.countries ?? [], source.contents.value));
const selected = computed(() => countries.value.find((country) => country.id === selectedId.value) ?? null);
const content = computed(() => savedContent(selectedId.value));
const dirty = computed(() => Object.entries(edits.value).some(([id, value]) => {
  const saved = savedContent(id);
  const country = countries.value.find((entry) => entry.id === id);
  return value.title !== (saved?.title || country?.name || "")
    || value.description !== (saved?.description || workspace.mainHud?.layout.countrySelectNewPage.descriptionText || country?.description || "");
}));
const error = computed(() => localError.value || workspace.mainHudEditError || source.error.value);
const slots = [
  { element: "countrySelectNewPortrait", field: "portrait", label: "人物图" }
] as const;

watch(countries, (value) => {
  if (!value.some((entry) => entry.id === selectedId.value)) selectedId.value = value[0]?.id ?? "";
}, { immediate: true });

function savedContent(id: string): CanonicalCountrySelectContent | undefined {
  return workspace.mainHud?.layout.countrySelectNewPage.countries?.find((entry) =>
    entry.conquestIndex === props.conquestIndex && entry.countryId === id);
}

function text(field: "title" | "description"): string {
  return edits.value[selectedId.value]?.[field] ?? (content.value?.[field]
    || (field === "title" ? selected.value?.name : workspace.mainHud?.layout.countrySelectNewPage.descriptionText || selected.value?.description) || "");
}

function updateText(field: "title" | "description", event: Event): void {
  if (!selected.value) return;
  edits.value[selectedId.value] = {
    title: text("title"), description: text("description"),
    [field]: (event.target as HTMLInputElement | HTMLTextAreaElement).value
  };
}

function request(element: typeof slots[number]["element"]): MainHudImagePreviewPayload | null {
  return selected.value ? {
    resourceId: "project-main-hud",
    selector: { element, variant: "normal", countryTarget: { conquestIndex: props.conquestIndex, countryId: selectedId.value } }
  } : null;
}

async function replaceImage(element: typeof slots[number]["element"]): Promise<void> {
  if (!selected.value || busy.value) return;
  const countryId = selectedId.value;
  localError.value = "";
  try {
    const source = await selectAssetSource({ title: `替换${selected.value.name}的图片`, filterName: "图片",
      extensions: ["png", "jpg", "jpeg", "webp"], libraryKinds: ["image"], importKind: "image" });
    if (source) await workspace.putMainHudAsset(element, source, { conquestIndex: props.conquestIndex, countryId });
  } catch (cause) {
    localError.value = cause instanceof Error ? cause.message : "图片选择失败。";
  }
}

async function removeImage(element: typeof slots[number]["element"]): Promise<void> {
  if (!selected.value || busy.value) return;
  await workspace.removeMainHudAsset(element, { conquestIndex: props.conquestIndex, countryId: selectedId.value });
}

async function save(): Promise<boolean> {
  if (!dirty.value) return true;
  if (!workspace.mainHud || busy.value || saving.value) return false;
  const snapshot = Object.fromEntries(Object.entries(edits.value).map(([id, edit]) => [id, { ...edit }]));
  const layout = cloneMainHudProject(workspace.mainHud).layout;
  const entries = layout.countrySelectNewPage.countries ?? [];
  for (const [id, edit] of Object.entries(snapshot)) {
    const existing = entries.find((entry) => entry.conquestIndex === props.conquestIndex && entry.countryId === id);
    if (existing) Object.assign(existing, edit);
    else entries.push({ conquestIndex: props.conquestIndex, countryId: id, ...edit, portrait: "", descriptionImage: "" });
  }
  layout.countrySelectNewPage.countries = entries;
  saving.value = true;
  try {
    if (!await workspace.replaceMainHudLayout(layout)) return false;
    for (const [id, edit] of Object.entries(snapshot)) {
      if (edits.value[id]?.title === edit.title && edits.value[id]?.description === edit.description) {
        delete edits.value[id];
      }
    }
    return true;
  } finally { saving.value = false; }
}

defineExpose({ dirty, save });
useWorkspaceLeaveGuard({
  id: "interface.country-select-content", moduleId: "interface", label: "国家选择内容",
  description: "国家选择内容尚未保存。", isBlocking: () => dirty.value,
  save, discard: () => { edits.value = {}; }, saveWhileEditing: true,
  isSaving: () => saving.value,
  savePriority: 10, canSave: () => !busy.value && !saving.value && Boolean(workspace.mainHud)
});
</script>

<template>
  <section class="country-content-editor">
    <div class="country-content-picker">
      <VisualResourceSelect v-model="selectedId" ariaLabel="国家" :disabled="busy || !countries.length"
        :options="countries.map(country => ({ value: country.id, label: country.name, description: country.id }))">
        <template #visual="{ option, selected: isSelected }">
          <CountryFlagThumbnail v-if="option" :country-id="option.value" :alt="`${option.label}国旗`" :eager="isSelected" :interactive="false" />
        </template>
      </VisualResourceSelect>
    </div>
    <template v-if="selected">
      <label>国家标题<input :value="text('title')" :placeholder="selected.name" maxlength="128" :disabled="fieldsDisabled" @input="updateText('title', $event)" /></label>
      <label>国家介绍<textarea :value="text('description')" :placeholder="selected.description" maxlength="4096" rows="6" :disabled="fieldsDisabled" @input="updateText('description', $event)" /></label>
      <div class="country-content-images">
        <section v-for="slot in slots" :key="slot.element">
          <header><strong>{{ slot.label }}</strong>
            <button class="icon-button" type="button" :title="`替换${slot.label}`" :aria-label="`替换${slot.label}`" :disabled="busy" @click="replaceImage(slot.element)"><ImagePlus :size="17" /></button>
            <button class="icon-button" type="button" :title="`恢复默认${slot.label}`" :aria-label="`恢复默认${slot.label}`" :disabled="busy || !content?.[slot.field]" @click="removeImage(slot.element)"><Trash2 :size="17" /></button>
          </header>
          <ManagedImagePreviewSource :request="request(slot.element)" :revision="workspace.summary?.revision" :alt="`${selected.name}${slot.label}`" loading-label="正在读取图片" unavailable-label="未配置图片" error-label="图片读取失败" />
        </section>
      </div>
      <footer><span v-if="error" role="alert">{{ error }}</span>
      </footer>
    </template>
    <p v-else>当前剧本没有国家。</p>
  </section>
</template>

<style scoped>
.country-content-editor { display: grid; gap: 14px; padding: 18px 20px; min-width: 0; }
.country-content-editor label { display: grid; gap: 6px; min-width: 0; color: var(--text-secondary); font-size: 0.8rem; }
.country-content-editor input, .country-content-editor textarea, .country-content-editor select { width: 100%; min-width: 0; box-sizing: border-box; }
.country-content-editor textarea { resize: vertical; }
.country-content-images { display: grid; grid-template-columns: minmax(0, 1fr); gap: 14px; }
.country-content-images section { min-width: 0; }
.country-content-images header { display: flex; align-items: center; gap: 6px; margin-bottom: 8px; }
.country-content-images header strong { flex: 1; font-size: 0.8rem; }
.country-content-images :deep(.managed-image-preview) { width: 100%; height: 180px; }
.country-content-editor footer { display: flex; justify-content: flex-end; align-items: center; gap: 12px; }
.country-content-editor footer span { color: var(--danger); overflow-wrap: anywhere; }
@media (max-width: 560px) { .country-content-images { grid-template-columns: minmax(0, 1fr); } }
</style>
