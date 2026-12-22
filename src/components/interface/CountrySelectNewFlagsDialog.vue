<script setup lang="ts">
import { ImagePlus, Search, Trash2, X } from "@lucide/vue";
import { computed, onMounted, ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import type { CountryVisualImagePreviewPayload } from "../../types/contracts";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";

interface CountryFlagComparison {
  id: string;
  label: string;
  originalSpriteName: string;
  newSpriteName: string | null;
}

const props = defineProps<{
  countries: readonly CountryFlagComparison[];
  revision?: number;
  busy: boolean;
  editable: boolean;
  error?: string;
}>();

const emit = defineEmits<{
  close: [];
  replace: [countryId: string];
  remove: [countryId: string];
}>();

const dialogRef = ref<HTMLElement | null>(null);
const modalRef = ref<HTMLDialogElement | null>(null);
onMounted(() => modalRef.value?.showModal());
const searchRef = ref<HTMLInputElement | null>(null);
const query = ref("");
const contextMenu = ref<{
  country: CountryFlagComparison;
  x: number;
  y: number;
} | null>(null);
const removeCandidate = ref<CountryFlagComparison | null>(null);
const { trapFocus } = useDialogFocus(dialogRef, () => searchRef.value);

const visibleCountries = computed(() => {
  const normalized = query.value.trim().toLocaleLowerCase();
  const filtered = normalized
    ? props.countries.filter((country) =>
        `${country.label}\n${country.id}`.toLocaleLowerCase().includes(normalized)
      )
    : props.countries;
  return [...filtered].sort((left, right) =>
    Number(Boolean(right.newSpriteName)) - Number(Boolean(left.newSpriteName))
  );
});
const configuredCount = computed(() => props.countries.filter(
  (country) => Boolean(country.newSpriteName)
).length);

function previewRequest(spriteName: string | null): CountryVisualImagePreviewPayload | null {
  return spriteName
    ? {
        resourceId: "project-country-visuals",
        selector: {
          descriptorFile: "selcountry_hd.xml",
          spriteName
        }
      }
    : null;
}

function replaceCountryFlag(countryId: string): void {
  contextMenu.value = null;
  emit("replace", countryId);
}

function openNewFlagMenu(event: MouseEvent, country: CountryFlagComparison): void {
  if (!country.newSpriteName || props.busy || !props.editable) return;
  event.preventDefault();
  event.stopPropagation();
  contextMenu.value = { country, x: event.clientX, y: event.clientY };
}

function requestRemoval(country: CountryFlagComparison): void {
  contextMenu.value = null;
  if (!country.newSpriteName || props.busy || !props.editable) return;
  removeCandidate.value = country;
}

function confirmRemoval(): void {
  const country = removeCandidate.value;
  removeCandidate.value = null;
  if (country) emit("remove", country.id);
}
</script>

<template>
  <Teleport to="body">
    <dialog ref="modalRef" class="country-new-flags-backdrop" aria-labelledby="country-new-flags-title" @cancel.prevent="!busy && emit('close')" @click.self="!busy && emit('close')">
      <section
        ref="dialogRef"
        class="country-new-flags-dialog glass-modal"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.stop.prevent="!busy && emit('close')"
      >
        <header class="country-new-flags-header">
          <div>
            <span class="eyebrow">欧三页面</span>
            <h2 id="country-new-flags-title">国家国旗对比</h2>
          </div>
          <button
            class="icon-button"
            type="button"
            aria-label="关闭国旗对比"
            title="关闭"
            :disabled="busy"
            @click="emit('close')"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <div class="country-new-flags-toolbar">
          <label class="country-new-flags-search">
            <Search :size="17" aria-hidden="true" />
            <span class="visually-hidden">搜索国家</span>
            <input
              ref="searchRef"
              v-model="query"
              type="search"
              placeholder="搜索国家名称或 ID"
            />
          </label>
          <span class="country-new-flags-count">
            已配置 {{ configuredCount }} / {{ countries.length }}
          </span>
        </div>

        <div class="country-new-flags-table-wrap">
          <table class="country-new-flags-table">
            <thead>
              <tr>
                <th scope="col">国家</th>
                <th scope="col">原国旗</th>
                <th scope="col">新国旗</th>
                <th scope="col"><span class="visually-hidden">操作</span></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="country in visibleCountries" :key="country.id">
                <th scope="row">
                  <strong>{{ country.label }}</strong>
                  <code>{{ country.id.toLocaleUpperCase() }}</code>
                </th>
                <td>
                  <ManagedImagePreviewSource
                    class="country-new-flags-preview"
                    :request="previewRequest(country.originalSpriteName)"
                    :revision="props.revision"
                    :alt="`${country.label}原国旗`"
                    loading-label="正在读取原国旗"
                    unavailable-label="原国旗不可用"
                    error-label="原国旗读取失败"
                    compact
                  />
                </td>
                <td @contextmenu="openNewFlagMenu($event, country)">
                  <ManagedImagePreviewSource
                    v-if="country.newSpriteName"
                    class="country-new-flags-preview"
                    :request="previewRequest(country.newSpriteName)"
                    :revision="props.revision"
                    :alt="`${country.label}新国旗`"
                    loading-label="正在读取新国旗"
                    unavailable-label="新国旗不可用"
                    error-label="新国旗读取失败"
                    compact
                  />
                  <span v-else class="country-new-flags-none">无</span>
                </td>
                <td>
                  <div class="country-new-flags-actions">
                    <button
                      class="button button--quiet country-new-flags-replace"
                      type="button"
                      :disabled="busy || !editable"
                      :aria-label="`${country.newSpriteName ? '替换' : '配置'}${country.label}的新国旗`"
                      @click="replaceCountryFlag(country.id)"
                    >
                      <ImagePlus :size="16" aria-hidden="true" />
                      {{ country.newSpriteName ? "替换" : "配置" }}
                    </button>
                    <button
                      v-if="country.newSpriteName"
                      class="icon-button country-new-flags-remove"
                      type="button"
                      :disabled="busy || !editable"
                      :aria-label="`删除${country.label}的新国旗`"
                      title="删除新国旗"
                      @click="requestRemoval(country)"
                    >
                      <Trash2 :size="16" aria-hidden="true" />
                    </button>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
          <p v-if="!visibleCountries.length" class="country-new-flags-empty">
            没有匹配的国家
          </p>
        </div>

        <footer class="country-new-flags-footer">
          <p v-if="props.error" role="alert">{{ props.error }}</p>
          <button class="button button--primary" type="button" :disabled="busy" @click="emit('close')">
            完成
          </button>
        </footer>
      </section>
      <CanvasAssetContextMenu
        v-if="contextMenu"
        :x="contextMenu.x"
        :y="contextMenu.y"
        :title="`${contextMenu.country.label} · ${contextMenu.country.newSpriteName}`"
        replace-label="替换新国旗"
        remove-label="删除新国旗"
        :busy="busy"
        :z-index="4400"
        :teleport-to="modalRef ?? undefined"
        @replace="replaceCountryFlag(contextMenu.country.id)"
        @remove="requestRemoval(contextMenu.country)"
        @close="contextMenu = null"
      />
      <ConfirmDialog
        v-if="removeCandidate"
        title="删除新国旗"
        :description="`将删除${removeCandidate.label}的新国旗并恢复显示原国旗。此操作可通过历史记录撤销。`"
        confirm-label="删除"
        :busy="busy"
        :z-index="4420"
        :teleport-to="modalRef ?? undefined"
        danger
        @confirm="confirmRemoval"
        @close="removeCandidate = null"
      />
    </dialog>
  </Teleport>
</template>

<style scoped>
.country-new-flags-backdrop {
  position: fixed;
  inset: 0;
  z-index: 4300;
  width: 100vw;
  height: 100dvh;
  max-width: none;
  max-height: none;
  margin: 0;
  border: 0;
  box-sizing: border-box;
  color: var(--text-primary);
  display: grid;
  padding: 24px;
  place-items: center;
  background: rgba(13, 22, 25, 0.52);
  backdrop-filter: blur(7px);
}

.country-new-flags-backdrop:not([open]) { display: none; }
.country-new-flags-backdrop::backdrop { background: transparent; }

.country-new-flags-dialog {
  width: min(900px, calc(100vw - 48px));
  max-height: min(760px, calc(100vh - 48px));
  display: grid;
  grid-template-rows: auto auto minmax(0, 1fr) auto;
  overflow: hidden;
  border-radius: 8px;
}

.country-new-flags-header,
.country-new-flags-toolbar,
.country-new-flags-footer {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 16px;
}

.country-new-flags-header {
  justify-content: space-between;
  border-bottom: 1px solid var(--border-subtle);
}

.country-new-flags-header > div {
  min-width: 0;
  display: grid;
  gap: 3px;
}

.country-new-flags-header h2 {
  margin: 0;
  font-size: 1rem;
  letter-spacing: 0;
}

.country-new-flags-toolbar {
  justify-content: space-between;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--surface-raised);
}

.country-new-flags-search {
  min-width: 220px;
  width: min(380px, 70%);
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  background: var(--surface-solid);
  color: var(--text-muted);
}

.country-new-flags-search input {
  min-width: 0;
  min-height: 36px;
  padding: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-primary);
  font: inherit;
}

.country-new-flags-count {
  color: var(--text-secondary);
  font-size: 0.75rem;
  white-space: nowrap;
}

.country-new-flags-table-wrap {
  min-height: 0;
  overflow: auto;
}

.country-new-flags-table {
  width: 100%;
  min-width: 620px;
  border-collapse: collapse;
  table-layout: fixed;
}

.country-new-flags-table th,
.country-new-flags-table td {
  padding: 10px 14px;
  border-bottom: 1px solid var(--border-subtle);
  text-align: left;
  vertical-align: middle;
}

.country-new-flags-table thead th {
  position: sticky;
  top: 0;
  z-index: 1;
  color: var(--text-secondary);
  background: var(--surface-solid);
  font-size: 0.6875rem;
  font-weight: 700;
}

.country-new-flags-table th:first-child {
  width: 30%;
}

.country-new-flags-table th:nth-child(2),
.country-new-flags-table th:nth-child(3) {
  width: 25%;
}

.country-new-flags-table th:last-child {
  width: 20%;
}

.country-new-flags-table tbody th {
  min-width: 0;
}

.country-new-flags-table tbody th strong,
.country-new-flags-table tbody th code {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.country-new-flags-table tbody th strong {
  color: var(--text-primary);
  font-size: 0.78rem;
}

.country-new-flags-table tbody th code {
  margin-top: 3px;
  color: var(--text-muted);
  font-size: 0.625rem;
}

.country-new-flags-preview {
  width: 104px !important;
  height: 58px !important;
  min-height: 0 !important;
  aspect-ratio: auto !important;
  border: 0 !important;
  border-radius: 0 !important;
  background: transparent !important;
}

.country-new-flags-preview :deep(img) {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.country-new-flags-none {
  display: inline-grid;
  min-width: 104px;
  height: 58px;
  place-items: center;
  color: var(--text-muted);
  font-size: 0.75rem;
}

.country-new-flags-replace {
  min-width: 84px;
  justify-content: center;
  white-space: nowrap;
}

.country-new-flags-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.country-new-flags-remove {
  flex: 0 0 auto;
  color: var(--danger);
}

.country-new-flags-empty {
  margin: 0;
  padding: 40px 16px;
  color: var(--text-muted);
  text-align: center;
}

.country-new-flags-footer {
  justify-content: flex-end;
  border-top: 1px solid var(--border-subtle);
}

.country-new-flags-footer p {
  min-width: 0;
  margin: 0 auto 0 0;
  overflow-wrap: anywhere;
  color: var(--danger);
  font-size: 0.6875rem;
}

@media (max-width: 680px) {
  .country-new-flags-backdrop {
    padding: 12px;
  }

  .country-new-flags-dialog {
    width: calc(100vw - 24px);
    max-height: calc(100vh - 24px);
  }

  .country-new-flags-toolbar {
    align-items: stretch;
    flex-direction: column;
  }

  .country-new-flags-search {
    width: 100%;
    min-width: 0;
  }
}
</style>
