<script setup lang="ts">
import { ArrowLeft, Check, Flag, ImagePlus, LoaderCircle, Plus, Search, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { countryDisplayName, nextCustomCountryId } from "../../features/countries/model";
import { selectAssetSource } from "../../services/asset-source-picker";
import type {
  CanonicalCountryProfile,
  CanonicalScenario,
  CanonicalScenarioCountry
} from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";

interface CustomCountryRequest {
  id: string;
  displayName: string;
  flagPath: string;
  copyFrom?: string;
}

const props = defineProps<{
  scenario: CanonicalScenario;
  profiles: readonly CanonicalCountryProfile[];
  disabled: boolean;
  errorMessage?: string;
}>();
const emit = defineEmits<{
  close: [];
  apply: [countries: readonly CanonicalScenarioCountry[], removedIds: readonly string[]];
  create: [request: CustomCountryRequest];
}>();

const dialog = ref<HTMLElement | null>(null);
const searchInput = ref<HTMLInputElement | null>(null);
const search = ref("");
const selectedIds = ref<ReadonlySet<string>>(new Set(props.scenario.countries.map(country => country.id)));
const touchedIds = new Set<string>();
const customMode = ref(false);
const customName = ref("新国家");
const customId = ref("");
const flagPath = ref("");
const copyFrom = ref("");
const pickingFlag = ref(false);
const pickerError = ref("");
const existingIds = computed(() => new Set(props.scenario.countries.map((country) => country.id)));
const usedIds = computed(() => new Set([
  ...props.profiles.map((profile) => profile.country.id.toLocaleLowerCase("en-US")),
  ...props.scenario.countries.map((country) => country.id.toLocaleLowerCase("en-US"))
]));
const availableProfiles = computed(() => {
  const merged = new Map(props.profiles.map(profile => [profile.country.id, profile]));
  for (const country of props.scenario.countries) {
    if (!merged.has(country.id)) merged.set(country.id, { country, displayName: country.id });
  }
  return [...merged.values()];
});
const profiles = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return availableProfiles.value.filter((profile) => {
    const name = countryDisplayName(
      profile.country,
      profile.country.id,
      profile.displayName
    );
    return !query || `${name} ${profile.country.id}`.toLocaleLowerCase().includes(query);
  });
});
const selectedProfiles = computed(() => availableProfiles.value.filter(
  (profile) => selectedIds.value.has(profile.country.id) && !existingIds.value.has(profile.country.id)
));
const removedIds = computed(() => props.scenario.countries.filter(country => !selectedIds.value.has(country.id)).map(country => country.id));
const changeCount = computed(() => selectedProfiles.value.length + removedIds.value.length);
const selectableProfiles = profiles;
const allVisibleSelected = computed(() => (
  selectableProfiles.value.length > 0
  && selectableProfiles.value.every((profile) => selectedIds.value.has(profile.country.id))
));
const idError = computed(() => {
  const value = customId.value.trim();
  if (!value) return "请输入资源代号。";
  if (!/^[A-Za-z0-9]+$/u.test(value)) return "资源代号只能包含英文字母和数字。";
  if (value.length > 7) return "资源代号不能超过 7 个字符。";
  if (usedIds.value.has(value.toLocaleLowerCase("en-US"))) return "资源代号已存在，请更换。";
  return "";
});
const { trapFocus } = useDialogFocus(dialog, () => searchInput.value);

watch(() => props.scenario.countries, countries => {
  const selected = new Set(countries.filter(country => !touchedIds.has(country.id)).map(country => country.id));
  for (const id of selectedIds.value) if (touchedIds.has(id)) selected.add(id);
  selectedIds.value = selected;
});

function enterCustomMode(): void {
  customMode.value = true;
  customName.value = "新国家";
  customId.value = nextCustomCountryId(usedIds.value);
  flagPath.value = "";
  copyFrom.value = "";
  pickerError.value = "";
}

async function pickFlag(): Promise<void> {
  if (props.disabled || pickingFlag.value) return;
  pickingFlag.value = true;
  pickerError.value = "";
  try {
    const sourcePath = await selectAssetSource({
      title: "选择自定义国家国旗",
      filterName: "PNG、JPEG 或 WebP 图片",
      extensions: ["png", "jpg", "jpeg", "webp"],
      libraryKinds: ["image"],
      importKind: "image"
    });
    if (sourcePath) flagPath.value = sourcePath;
  } catch (error) {
    pickerError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pickingFlag.value = false;
  }
}

function sourceFileName(value: string): string {
  return value.replace(/\\/gu, "/").split("/").pop() || value;
}

function toggleCountry(id: string): void {
  if (props.disabled) return;
  touchedIds.add(id);
  const next = new Set(selectedIds.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedIds.value = next;
}

function toggleVisibleSelection(): void {
  if (props.disabled || !selectableProfiles.value.length) return;
  selectableProfiles.value.forEach(profile => touchedIds.add(profile.country.id));
  const next = new Set(selectedIds.value);
  if (allVisibleSelected.value) {
    selectableProfiles.value.forEach((profile) => next.delete(profile.country.id));
  } else {
    selectableProfiles.value.forEach((profile) => next.add(profile.country.id));
  }
  selectedIds.value = next;
}

function confirmAdd(): void {
  if (!changeCount.value || props.disabled) return;
  emit("apply", selectedProfiles.value.map((profile) => ({ ...profile.country })), [...removedIds.value]);
}

function confirmCreate(): void {
  const displayName = customName.value.trim();
  if (props.disabled || pickingFlag.value || idError.value || !displayName || !flagPath.value) return;
  emit("create", {
    id: customId.value.trim(),
    displayName,
    flagPath: flagPath.value,
    copyFrom: copyFrom.value || undefined
  });
}
</script>

<template>
  <Teleport to="body">
    <div class="scenario-country-add-backdrop" @click.self="!disabled && emit('close')">
      <section
        ref="dialog"
        class="scenario-country-add-dialog solid-surface"
        role="dialog"
        aria-modal="true"
        aria-labelledby="scenario-country-add-title"
        :aria-busy="disabled"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="!disabled && emit('close')"
      >
        <header>
          <div>
            <p class="eyebrow">地图剧本国家</p>
            <h2 id="scenario-country-add-title">{{ customMode ? '新增自定义国家' : '增减国家' }}</h2>
          </div>
          <button class="icon-button" type="button" aria-label="关闭" :disabled="disabled" @click="emit('close')">
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <template v-if="!customMode">
          <label class="scenario-country-add-search">
            <Search :size="17" aria-hidden="true" />
            <span class="visually-hidden">搜索国家</span>
            <input ref="searchInput" v-model="search" type="search" placeholder="搜索国家名或资源代号" />
          </label>
          <div class="scenario-country-add-list" role="group" aria-label="工程国家多选列表">
            <div class="scenario-country-add-list-toolbar">
              <span>待加入 {{ selectedProfiles.length }} 个 · 待移除 {{ removedIds.length }} 个</span>
              <button
                type="button"
                :disabled="disabled || !selectableProfiles.length"
                @click="toggleVisibleSelection"
              >
                {{ allVisibleSelected ? '取消选择当前结果' : '选择当前结果' }}
              </button>
            </div>
            <label
              v-for="profile in profiles"
              :key="profile.country.id"
              :class="{
                'is-selected': selectedIds.has(profile.country.id),
                'is-existing': existingIds.has(profile.country.id)
              }"
            >
              <input
                type="checkbox"
                :checked="selectedIds.has(profile.country.id)"
                :disabled="disabled"
                :aria-label="`选择国家 ${countryDisplayName(profile.country, profile.country.id, profile.displayName)}`"
                @change="toggleCountry(profile.country.id)"
              />
              <CountryFlagThumbnail :country-id="profile.country.id" />
              <span>
                <strong>{{ countryDisplayName(profile.country, profile.country.id, profile.displayName) }}</strong>
                <small>{{ profile.country.id }}</small>
              </span>
              <span v-if="existingIds.has(profile.country.id) && !selectedIds.has(profile.country.id)" class="scenario-country-add-status is-removing">待移除</span>
              <span v-else-if="existingIds.has(profile.country.id)" class="scenario-country-add-status">
                <Check :size="16" aria-hidden="true" />已在剧本
              </span>
              <span v-else-if="selectedIds.has(profile.country.id)" class="scenario-country-add-status">
                <Check :size="16" aria-hidden="true" />待加入
              </span>
            </label>
            <p v-if="!profiles.length">没有匹配的工程国家。</p>
            <p v-if="removedIds.length">应用后将清空待移除国家在本剧本的占领、驻军、建筑及关联配置和事件，可通过撤销恢复。全局国家素材与其他剧本保留。</p>
          </div>
          <p v-if="errorMessage" class="scenario-country-add-error" role="alert">{{ errorMessage }}</p>
          <footer>
            <button class="button button--quiet" type="button" :disabled="disabled" @click="emit('close')">取消</button>
            <button class="button button--quiet" type="button" :disabled="disabled" @click="enterCustomMode">
              <Plus :size="17" aria-hidden="true" />新增自定义国家
            </button>
            <button class="button button--primary" type="button" :disabled="disabled || !changeCount" @click="confirmAdd">
              <Flag :size="17" aria-hidden="true" />应用更改（{{ changeCount }}）
            </button>
          </footer>
        </template>

        <form v-else class="scenario-country-custom-form" @submit.prevent="confirmCreate">
          <button class="scenario-country-custom-back" type="button" :disabled="disabled" @click="customMode = false">
            <ArrowLeft :size="16" aria-hidden="true" />返回工程国家
          </button>
          <label>
            <span>复制国家（兵种、兵模和招募卡牌）</span>
            <select v-model="copyFrom" :disabled="disabled">
              <option value="">不复制，使用默认配置</option>
              <option v-for="profile in props.profiles" :key="profile.country.id" :value="profile.country.id">
                {{ profile.displayName }}（{{ profile.country.id }}）
              </option>
            </select>
          </label>
          <label>
            <span>国家名</span>
            <input v-model="customName" type="text" maxlength="80" autocomplete="off" />
          </label>
          <label>
            <span>资源代号</span>
            <input v-model="customId" type="text" maxlength="32" autocomplete="off" spellcheck="false" />
            <small>只能使用英文字母和数字；编辑器已生成未占用的默认值。</small>
          </label>
          <div class="scenario-country-custom-flag">
            <span>国家缩略图 / 国旗</span>
            <button type="button" :disabled="disabled || pickingFlag" @click="pickFlag">
              <LoaderCircle v-if="pickingFlag" class="operation-spinner" :size="20" aria-hidden="true" />
              <ImagePlus v-else :size="20" aria-hidden="true" />
              <span>
                <strong>{{ flagPath ? sourceFileName(flagPath) : '选择国旗图片' }}</strong>
                <small>{{ flagPath ? '点击可重新选择' : '支持 PNG、JPEG、WebP' }}</small>
              </span>
            </button>
          </div>
          <p v-if="idError || pickerError || errorMessage" class="scenario-country-add-error" role="alert">
            {{ errorMessage || pickerError || idError }}
          </p>
          <footer>
            <button class="button button--quiet" type="button" :disabled="disabled" @click="emit('close')">取消</button>
            <button class="button button--primary" type="submit" :disabled="disabled || pickingFlag || Boolean(idError) || !customName.trim() || !flagPath">
              <Plus :size="17" aria-hidden="true" />{{ copyFrom ? '复制并加入剧本' : '创建并加入剧本' }}
            </button>
          </footer>
        </form>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.scenario-country-add-backdrop {
  position: fixed;
  z-index: 275;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 20px;
  background: var(--overlay-backdrop);
}

.scenario-country-add-dialog {
  width: min(720px, 100%);
  max-height: min(760px, calc(100dvh - 40px));
  display: grid;
  grid-template-rows: auto auto minmax(0, 1fr) auto;
  overflow: hidden;
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  box-shadow: var(--shadow-modal);
}

.scenario-country-add-dialog > header,
.scenario-country-add-dialog > footer,
.scenario-country-custom-form > footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 12px 16px;
}

.scenario-country-add-dialog > header {
  border-bottom: 1px solid var(--border-subtle);
}

.scenario-country-add-dialog h2 {
  margin: 2px 0 0;
  font-size: 1rem;
}

.scenario-country-add-search {
  min-height: 44px;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  gap: 8px;
  margin: 10px 16px 6px;
  padding: 0 10px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  background: var(--surface-raised);
}

.scenario-country-add-search input {
  min-width: 0;
  height: 40px;
  border: 0;
  outline: 0;
  color: var(--text-primary);
  background: transparent;
}

.scenario-country-add-list {
  min-height: 0;
  display: grid;
  align-content: start;
  gap: 4px;
  overflow-y: auto;
  padding: 6px 16px 12px;
  scrollbar-gutter: stable;
}

.scenario-country-add-list > label {
  min-width: 0;
  min-height: 58px;
  display: grid;
  grid-template-columns: 20px 64px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  padding: 6px 9px;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
  color: var(--text-primary);
  background: var(--surface-raised);
  text-align: left;
  cursor: pointer;
}

.scenario-country-add-list > label:hover,
.scenario-country-add-list > label.is-selected {
  border-color: color-mix(in srgb, var(--accent) 52%, var(--border-subtle));
  background: var(--surface-hover);
}

.scenario-country-add-status.is-removing {
  color: var(--danger);
}

.scenario-country-add-list > label > input {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--accent-strong);
}

.scenario-country-add-list :deep(.managed-image-thumbnail--flag) {
  width: 64px;
  height: 38px;
}

.scenario-country-add-list > label > span:nth-child(3) {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.scenario-country-add-list :is(strong, small) {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.scenario-country-add-list small,
.scenario-country-add-list > p {
  color: var(--text-muted);
  font-size: 0.6875rem;
}

.scenario-country-add-status {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--accent-strong);
  font-size: 0.6875rem;
}

.scenario-country-add-list-toolbar {
  min-height: 32px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  color: var(--text-secondary);
  font-size: 0.6875rem;
}

.scenario-country-add-list-toolbar > button {
  padding: 4px 0;
  border: 0;
  color: var(--accent-strong);
  background: transparent;
  font: inherit;
}

.scenario-country-add-error {
  margin: 0 16px 8px;
  color: var(--danger);
  font-size: 0.75rem;
}

.scenario-country-add-dialog > footer,
.scenario-country-custom-form > footer {
  justify-content: flex-end;
  border-top: 1px solid var(--border-subtle);
}

.scenario-country-custom-form {
  min-height: 0;
  display: grid;
  align-content: start;
  gap: 12px;
  overflow-y: auto;
  padding-top: 12px;
}

.scenario-country-custom-back {
  justify-self: start;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin: 0 16px;
  padding: 0;
  border: 0;
  color: var(--text-secondary);
  background: transparent;
}

.scenario-country-custom-form > label,
.scenario-country-custom-flag {
  display: grid;
  gap: 6px;
  margin: 0 16px;
  color: var(--text-secondary);
  font-size: 0.75rem;
}

.scenario-country-custom-form > label :is(input, select) {
  width: 100%;
  min-width: 0;
  min-height: 42px;
  padding: 0 10px;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
  color: var(--text-primary);
  background: var(--surface-raised);
}

.scenario-country-custom-form > label small {
  color: var(--text-muted);
  font-size: 0.625rem;
}

.scenario-country-custom-flag > button {
  min-height: 58px;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  gap: 10px;
  padding: 8px 10px;
  border: 1px dashed var(--border-strong);
  border-radius: 6px;
  color: var(--text-primary);
  background: var(--surface-raised);
  text-align: left;
}

.scenario-country-custom-flag > button > span {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.scenario-country-custom-flag small {
  color: var(--text-muted);
  font-size: 0.625rem;
}

@media (max-width: 620px) {
  .scenario-country-add-backdrop {
    padding: 8px;
  }

  .scenario-country-add-dialog {
    max-height: calc(100dvh - 16px);
  }

  .scenario-country-add-dialog > footer {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
