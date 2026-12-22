<script setup lang="ts">
import { Check, Pencil, Plus, Save, X } from "@lucide/vue";
import { computed, nextTick, ref, shallowRef, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useEventLocalization } from "../../composables/use-event-localization";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  cloneEventPopupLayout,
  cloneEventPopupStyle,
  createDefaultEventPopupLayout,
  EVENT_POPUP_SYSTEM_STYLE_ID
} from "../../event-popup";
import type {
  CanonicalEventDefinition,
  CanonicalEventPopupLayout,
  EventAssetSummary,
  EventPopupStyle
} from "../../types/contracts";
import ConfirmDialog from "../ui/ConfirmDialog.vue";
import EventPopupLayoutDialog from "./EventPopupLayoutDialog.vue";
import EventPopupStyleThumbnail from "./EventPopupStyleThumbnail.vue";

const props = defineProps<{
  open: boolean;
  layout?: CanonicalEventPopupLayout | null;
  previewEvent?: CanonicalEventDefinition | null;
  assets: readonly EventAssetSummary[];
  busy: boolean;
  disabled: boolean;
  importId?: string;
  revision?: number;
  error?: string;
  importAsset?: () => Promise<string | null>;
  persist: (layout: CanonicalEventPopupLayout) => Promise<boolean>;
}>();
const emit = defineEmits<{
  close: [];
  save: [layout: CanonicalEventPopupLayout];
}>();

const { t } = useEventLocalization();
const catalog = shallowRef<CanonicalEventPopupLayout | null>(null);
const catalogDialog = ref<HTMLElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const baseline = ref("");
const editingStyleId = ref<string | null>(null);
const renamingStyleId = ref<string | null>(null);
const renameDraft = ref("");
const discardPending = ref(false);
const { trapFocus } = useDialogFocus(catalogDialog, () => closeButton.value);

const styles = computed<readonly EventPopupStyle[]>(() => {
  const value = catalog.value;
  if (!value) return [];
  return [rootStyle(value), ...value.styles.map(cloneEventPopupStyle)];
});
const dirty = computed(() => catalog.value !== null && JSON.stringify(catalog.value) !== baseline.value);
const editorLayout = computed<CanonicalEventPopupLayout | null>(() => {
  const style = styles.value.find((candidate) => candidate.id === editingStyleId.value);
  if (!style) return null;
  return {
    ...cloneEventPopupStyle(style),
    version: 3,
    migratedFrom: null,
    width: 960,
    height: 640,
    styles: []
  };
});

watch(
  [() => props.open, () => props.layout],
  ([open], previous) => {
    if (!open) {
      catalog.value = null;
      baseline.value = "";
      editingStyleId.value = null;
      renamingStyleId.value = null;
      discardPending.value = false;
      return;
    }
    const opening = !previous || previous[0] !== true;
    if (!opening && editingStyleId.value) return;
    loadCatalog();
    if (opening) void nextTick(() => closeButton.value?.focus());
  },
  { immediate: true }
);

useWorkspaceLeaveGuard({
  id: "events.popup-style-catalog-draft",
  moduleId: "events",
  label: "Event popup style catalog draft",
  labelKey: "events.unsaved.popup.title",
  description: "Popup styles have not been written to the event working copy.",
  descriptionKey: "events.unsaved.popup.description",
  isBlocking: () => props.open && dirty.value,
  savePriority: -10,
  save: saveCatalog,
  discard: discardCatalog
});

function loadCatalog(): void {
  const value = props.layout
    ? cloneEventPopupLayout(props.layout)
    : createDefaultEventPopupLayout();
  catalog.value = value;
  baseline.value = JSON.stringify(value);
  renamingStyleId.value = null;
}

function rootStyle(value: CanonicalEventPopupLayout): EventPopupStyle {
  return {
    id: value.id,
    name: value.name,
    background: value.background,
    elementAssets: { ...value.elementAssets },
    layouts: {
      withImage: { ...value.layouts.withImage },
      withoutImage: { ...value.layouts.withoutImage }
    },
    choiceStyle: { ...value.choiceStyle },
    confirmStyle: { ...value.confirmStyle }
  };
}

async function requestClose(): Promise<void> {
  if (props.busy) return;
  if (dirty.value) {
    await saveCatalog();
    if (dirty.value) return;
  }
  emit("close");
}

function discardCatalog(): void {
  catalog.value = null;
  baseline.value = "";
  editingStyleId.value = null;
  renamingStyleId.value = null;
  discardPending.value = false;
  emit("close");
}

function addStyle(): void {
  const value = catalog.value;
  if (!value || props.busy || props.disabled || value.styles.length >= 128) return;
  const existing = new Set(styles.value.map((style) => style.id));
  let suffix = 1;
  while (existing.has(`popup-style-${suffix}`)) suffix += 1;
  const system = rootStyle(value);
  value.styles = [
    ...value.styles,
    {
      ...cloneEventPopupStyle(system),
      id: `popup-style-${suffix}`,
      name: t("popup.catalog.new-name", { index: suffix }, `弹窗样式 ${suffix}`)
    }
  ];
  value.migratedFrom = null;
  catalog.value = { ...value };
}

function startRename(style: EventPopupStyle): void {
  if (props.busy || props.disabled) return;
  renamingStyleId.value = style.id;
  renameDraft.value = style.name;
  void nextTick(() => catalogDialog.value
    ?.querySelector<HTMLInputElement>(".event-popup-style-rename input")
    ?.select());
}

function onCatalogKeydown(event: KeyboardEvent): void {
  trapFocus(event);
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    requestClose();
  }
}

function commitRename(): void {
  const value = catalog.value;
  const id = renamingStyleId.value;
  const name = renameDraft.value.trim();
  if (!value || !id || !name) return;
  if (id === EVENT_POPUP_SYSTEM_STYLE_ID) {
    catalog.value = { ...value, name, migratedFrom: null };
  } else {
    catalog.value = {
      ...value,
      migratedFrom: null,
      styles: value.styles.map((style) => style.id === id ? { ...style, name } : style)
    };
  }
  renamingStyleId.value = null;
}

function openStyle(style: EventPopupStyle): void {
  if (renamingStyleId.value) return;
  editingStyleId.value = style.id;
}

async function saveStyleDocument(document: CanonicalEventPopupLayout): Promise<boolean> {
  const value = catalog.value;
  const id = editingStyleId.value;
  if (!value || !id) return false;
  const style = rootStyle(document);
  if (id === EVENT_POPUP_SYSTEM_STYLE_ID) {
    catalog.value = {
      ...value,
      ...style,
      version: 3,
      migratedFrom: null,
      width: 960,
      height: 640,
      styles: value.styles
    };
  } else {
    catalog.value = {
      ...value,
      migratedFrom: null,
      styles: value.styles.map((candidate) => candidate.id === id ? style : candidate)
    };
  }
  return saveCatalog();
}

async function saveCatalog(): Promise<boolean> {
  if (!catalog.value || props.busy || props.disabled) return false;
  if (!dirty.value) return true;
  const snapshot = cloneEventPopupLayout(catalog.value);
  if (!await props.persist(snapshot)) return false;
  baseline.value = JSON.stringify(snapshot);
  return true;
}
</script>

<template>
  <Teleport to="body">
    <div v-if="open && !editingStyleId" class="event-popup-backdrop" @mousedown.self="requestClose">
      <section ref="catalogDialog" class="event-popup-catalog-dialog glass-modal" role="dialog" aria-modal="true" aria-labelledby="event-popup-catalog-title" :aria-busy="busy" @keydown="onCatalogKeydown">
        <header class="event-popup-catalog-header">
          <div>
            <p class="eyebrow">WC2 · Popup styles</p>
            <h2 id="event-popup-catalog-title">{{ t("popup.catalog.title", {}, "弹窗样式") }}</h2>
            <p>{{ t("popup.catalog.summary", { count: styles.length }, `${styles.length} 个可用样式`) }}</p>
          </div>
          <div class="event-popup-catalog-actions">
            <button class="button button--quiet" type="button" :disabled="busy || disabled || styles.length >= 129" @click="addStyle"><Plus :size="17" aria-hidden="true" />{{ t("popup.catalog.add", {}, "新增弹窗") }}</button>
            <button ref="closeButton" class="icon-button" type="button" :aria-label="t('popup.close', {}, '关闭弹窗设计器')" :title="t('common.close', {}, '关闭')" :disabled="busy" @click="requestClose"><X :size="19" aria-hidden="true" /></button>
          </div>
        </header>

        <div v-if="catalog" class="event-popup-catalog-grid">
          <article v-for="style in styles" :key="style.id" class="event-popup-style-card" :class="{ 'is-system': style.id === EVENT_POPUP_SYSTEM_STYLE_ID }">
            <button class="event-popup-style-open" type="button" :disabled="busy" @click="openStyle(style)">
              <EventPopupStyleThumbnail :style="style" :assets="assets" :import-id="importId" :revision="revision" />
              <span class="event-popup-style-card__meta">
                <strong>{{ style.name }}</strong>
                <small>{{ style.id === EVENT_POPUP_SYSTEM_STYLE_ID ? t("popup.catalog.system", {}, "系统默认") : style.id }}</small>
              </span>
            </button>
            <div v-if="renamingStyleId === style.id" class="event-popup-style-rename">
              <input v-model="renameDraft" maxlength="80" :aria-label="t('popup.catalog.rename-field', {}, '样式名称')" @keydown.enter.prevent="commitRename" @keydown.esc.stop.prevent="renamingStyleId = null" />
              <button class="icon-button" type="button" :disabled="!renameDraft.trim()" :aria-label="t('popup.catalog.rename-save', {}, '保存名称')" @click="commitRename"><Check :size="16" aria-hidden="true" /></button>
              <button class="icon-button" type="button" :aria-label="t('common.cancel', {}, '取消')" @click="renamingStyleId = null"><X :size="16" aria-hidden="true" /></button>
            </div>
            <button v-else class="icon-button event-popup-style-rename-button" type="button" :disabled="busy || disabled" :aria-label="t('popup.catalog.rename', { name: style.name }, `重命名 ${style.name}`)" :title="t('popup.catalog.rename-action', {}, '重命名')" @click="startRename(style)"><Pencil :size="16" aria-hidden="true" /></button>
          </article>
        </div>

        <footer v-if="error" class="event-popup-catalog-footer">
          <span v-if="error" class="event-popup-error" role="alert">{{ error }}</span>
        </footer>
      </section>
    </div>
  </Teleport>

  <EventPopupLayoutDialog
    :open="open && Boolean(editingStyleId)"
    :layout="editorLayout"
    :preview-event="previewEvent"
    :assets="assets"
    :busy="busy"
    :disabled="disabled"
    :import-id="importId"
    :revision="revision"
    :error="error"
    :import-asset="importAsset"
    @close="editingStyleId = null"
    @save="saveStyleDocument"
    :persist="saveStyleDocument"
  />

  <ConfirmDialog
    v-if="discardPending"
    :title="t('popup.discard-title', {}, '放弃样式修改')"
    :description="t('popup.catalog.discard-question', {}, '放弃未保存的弹窗样式目录修改？')"
    :confirm-label="t('popup.discard', {}, '放弃修改')"
    :cancel-label="t('popup.continue-editing', {}, '继续编辑')"
    @close="discardPending = false"
    @confirm="discardCatalog"
  />
</template>
