<script setup lang="ts">
import {
  AlertTriangle,
  Dices,
  Plus,
  Trash2,
  Monitor,
  RotateCcw,
  Save,
  Tablet
} from "@lucide/vue";
import { computed, shallowRef, ref, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  LOADING_SCREEN_TIP_KEYS,
  LOADING_SCREEN_TIP_COUNT_KEY,
  MAX_LOADING_SCREEN_TIPS,
  encodeLoadingScreenText,
  loadingScreenTipValue,
  type LoadingScreenTipKey
} from "../../features/loading-screen/model";
import {
  STRING_TABLE_LOCALES,
  STRING_TABLE_PATCH_LIMIT,
  documentFor,
  draftCoordinate,
  entryValue,
  patchFromCoordinate
} from "../../features/string-tables/model";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalStringTableProject,
  StringTableDevice,
  StringTableLocale,
  StringTableValuePatch
} from "../../types/contracts";
import InterfaceScreenDesigner from "../main-hud/InterfaceScreenDesigner.vue";

const SHARED_TIP_SOURCE_LOCALE: StringTableLocale = "cn";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const activeDevice = ref<StringTableDevice>("desktop");
const activeTip = ref<LoadingScreenTipKey>("tip 1");
const drafts = shallowRef<Record<string, string>>({});
const localStatus = ref("");
const localError = ref("");
const saving = ref(false);

const project = computed(() => workspace.stringTables);
const currentDocument = computed(() =>
  hasCompleteLocaleSet(project.value, activeDevice.value)
    ? documentFor(project.value, SHARED_TIP_SOURCE_LOCALE, activeDevice.value)
    : undefined
);
const anyBusy = computed(() => Boolean(workspace.busyAction));
const fieldsDisabled = computed(() => anyBusy.value && !saving.value);
const patchBusy = computed(() => workspace.busyAction === "patch-string-tables");
const editSupported = computed(() => workspace.stringTablesEditSupported);
const pendingTipPatchSets = computed(() =>
  Object.entries(drafts.value)
    .map(([coordinate, value]) => sharedTipPatches(project.value, coordinate, value))
    .filter((patches) => patches.length > 0)
);
const dirtyPatches = computed<StringTableValuePatch[]>(() =>
  pendingTipPatchSets.value
    .flat()
    .sort((left, right) =>
      left.locale.localeCompare(right.locale)
      || left.device.localeCompare(right.device)
      || left.key.localeCompare(right.key, "en")
    )
);
const dirtyTipCount = computed(() => pendingTipPatchSets.value.length);
const allDraftTargetsAvailable = computed(() =>
  Object.keys(drafts.value).every((coordinate) => {
    const patch = patchFromCoordinate(coordinate, "");
    return Boolean(
      patch
      && patch.locale === SHARED_TIP_SOURCE_LOCALE
      && hasCompleteLocaleSet(project.value, patch.device)
    );
  })
);
const tipCountSource = computed(() => {
  const saved = entryValue(project.value, SHARED_TIP_SOURCE_LOCALE, activeDevice.value, LOADING_SCREEN_TIP_COUNT_KEY);
  return drafts.value[coordinate(LOADING_SCREEN_TIP_COUNT_KEY)] ?? saved;
});
const invalidTipCount = computed(() => tipCountSource.value !== undefined
  && (!/^(0|[1-9]\d*)$/u.test(tipCountSource.value) || Number(tipCountSource.value) > MAX_LOADING_SCREEN_TIPS));
const tipCount = computed(() => invalidTipCount.value ? 0
  : tipCountSource.value === undefined ? LOADING_SCREEN_TIP_KEYS.length : Number(tipCountSource.value));
const tipKeys = computed<LoadingScreenTipKey[]>(() =>
  Array.from({ length: tipCount.value }, (_, index) => `tip ${index + 1}` as const)
);
const previewText = computed(() => tipCount.value > 0 ? valueFor(activeTip.value) : "");
const errorMessage = computed(() => invalidTipCount.value
  ? `加载提示数量配置无效，应为 0 到 ${MAX_LOADING_SCREEN_TIPS} 的整数。`
  : localError.value || (workspace.stringTablesEditMessage
    ? locale.localizeMessage(workspace.stringTablesEditMessage) : ""));

useWorkspaceLeaveGuard({
  id: "loading-screen.tip-drafts",
  moduleId: "interface",
  label: "Loading screen random tip drafts",
  labelKey: "main-hud.loading-screen.unsaved.title",
  description: "Loading screen random tips have not been applied.",
  descriptionKey: "main-hud.loading-screen.unsaved.description",
  isBlocking: () => dirtyTipCount.value > 0,
  save: applyDrafts,
  saveWhileEditing: true,
  isSaving: () => saving.value,
  canSave: () => !saving.value && !anyBusy.value && editSupported.value
    && !invalidTipCount.value && allDraftTargetsAvailable.value && dirtyPatches.value.length <= STRING_TABLE_PATCH_LIMIT,
  discard: resetDrafts
});

watch(project, (nextProject) => {
  const nextDrafts: Record<string, string> = {};
  for (const [coordinate, value] of Object.entries(drafts.value)) {
    if (sharedTipPatches(nextProject, coordinate, value).length > 0) {
      nextDrafts[coordinate] = value;
    }
  }
  drafts.value = nextDrafts;
});
watch(tipKeys, keys => {
  if (!keys.includes(activeTip.value)) activeTip.value = keys[0] ?? "tip 1";
});

function coordinate(key: string): string {
  return draftCoordinate(SHARED_TIP_SOURCE_LOCALE, activeDevice.value, key);
}

function valueFor(key: LoadingScreenTipKey): string {
  const keyCoordinate = coordinate(key);
  return Object.hasOwn(drafts.value, keyCoordinate)
    ? drafts.value[keyCoordinate] ?? ""
    : loadingScreenTipValue(
        project.value,
        SHARED_TIP_SOURCE_LOCALE,
        activeDevice.value,
        key
      );
}

function setTipValue(key: LoadingScreenTipKey, event: Event): void {
  if (!currentDocument.value || fieldsDisabled.value || !editSupported.value) return;
  const target = event.currentTarget;
  if (!(target instanceof HTMLTextAreaElement)) return;
  activeTip.value = key;
  setDraftValue(key, target.value);
}

function setDraftValue(key: string, value: string): void {
  const next = { ...drafts.value };
  const keyCoordinate = coordinate(key);
  if (sharedTipPatches(project.value, keyCoordinate, value).length === 0) {
    delete next[keyCoordinate];
  } else {
    next[keyCoordinate] = value;
  }
  drafts.value = next;
  localStatus.value = "";
  localError.value = "";
}

function addTip(): void {
  if (!currentDocument.value || invalidTipCount.value || anyBusy.value || !editSupported.value || tipCount.value >= MAX_LOADING_SCREEN_TIPS) return;
  const count = tipCount.value + 1;
  const key: LoadingScreenTipKey = `tip ${count}`;
  setDraftValue(key, "");
  setDraftValue(LOADING_SCREEN_TIP_COUNT_KEY, String(count));
  activeTip.value = key;
}

function removeTip(index: number): void {
  if (anyBusy.value || !editSupported.value) return;
  const values = tipKeys.value.map(valueFor);
  values.splice(index, 1);
  for (let position = index; position <= values.length; position += 1) {
    setDraftValue(`tip ${position + 1}`, values[position] ?? "");
  }
  setDraftValue(LOADING_SCREEN_TIP_COUNT_KEY, String(values.length));
  activeTip.value = `tip ${Math.max(1, Math.min(index + 1, values.length))}`;
}

function resetDrafts(): void {
  drafts.value = {};
  localStatus.value = "";
  localError.value = "";
}

async function applyDrafts(): Promise<boolean> {
  if (dirtyPatches.value.length > STRING_TABLE_PATCH_LIMIT) {
    localError.value = `单次最多同步 ${STRING_TABLE_PATCH_LIMIT} 个语言条目，请减少本次修改数量。`;
    return false;
  }
  if (
    !dirtyPatches.value.length
    || invalidTipCount.value
    || !allDraftTargetsAvailable.value
    || anyBusy.value
    || !editSupported.value
    || saving.value
  ) return !dirtyPatches.value.length;
  const snapshot = { ...drafts.value };
  saving.value = true;
  try {
    if (!await workspace.patchStringTableValues(dirtyPatches.value)) return false;
    const remaining = { ...drafts.value };
    for (const [key, value] of Object.entries(snapshot)) {
      if (remaining[key] === value) delete remaining[key];
    }
    drafts.value = remaining;
    return true;
  } finally { saving.value = false; }
}

function hasCompleteLocaleSet(
  currentProject: CanonicalStringTableProject | null | undefined,
  device: StringTableDevice
): boolean {
  return STRING_TABLE_LOCALES.every((targetLocale) =>
    Boolean(documentFor(currentProject, targetLocale, device))
  );
}

function sharedTipPatches(
  currentProject: CanonicalStringTableProject | null | undefined,
  coordinateValue: string,
  value: string
): StringTableValuePatch[] {
  const sourcePatch = patchFromCoordinate(
    coordinateValue,
    encodeLoadingScreenText(value)
  );
  if (
    !sourcePatch
    || sourcePatch.locale !== SHARED_TIP_SOURCE_LOCALE
    || (sourcePatch.key !== LOADING_SCREEN_TIP_COUNT_KEY && !/^tip [1-9]\d*$/u.test(sourcePatch.key))
  ) return [];
  return STRING_TABLE_LOCALES.flatMap((targetLocale) =>
    entryValue(
      currentProject,
      targetLocale,
      sourcePatch.device,
      sourcePatch.key
    ) === sourcePatch.value
      ? []
      : [{ ...sourcePatch, locale: targetLocale }]
  );
}
</script>

<template>
  <div class="loading-screen-interface-panel">
    <InterfaceScreenDesigner
      screen-id="loading"
      :loading-preview-text="previewText"
    />

    <aside class="loading-screen-tip-editor" :aria-busy="anyBusy">
      <header>
        <span class="loading-screen-tip-editor__icon" aria-hidden="true">
          <Dices :size="18" />
        </span>
        <div>
          <strong>{{ locale.t("main-hud.loading-screen.tips.title") }}</strong>
          <small>{{ locale.t("main-hud.loading-screen.tips.description") }}</small>
        </div>
        <span class="loading-screen-tip-editor__count">{{ tipCount }}</span>
      </header>

      <div class="loading-screen-tip-editor__filters">
        <div>
          <span>{{ locale.t("main-hud.loading-screen.tips.device") }}</span>
          <div class="loading-screen-tip-editor__segments" role="group" :aria-label="locale.t('main-hud.loading-screen.tips.device')">
            <button
              type="button"
              :aria-pressed="activeDevice === 'desktop'"
              :class="{ 'is-active': activeDevice === 'desktop' }"
              @click="activeDevice = 'desktop'"
            ><Monitor :size="14" aria-hidden="true" />{{ locale.t("main-hud.loading-screen.device.desktop") }}</button>
            <button
              type="button"
              :aria-pressed="activeDevice === 'ipad'"
              :class="{ 'is-active': activeDevice === 'ipad' }"
              @click="activeDevice = 'ipad'"
            ><Tablet :size="14" aria-hidden="true" />iPad</button>
          </div>
        </div>
      </div>

      <div v-if="currentDocument" class="loading-screen-tip-editor__list">
        <article
          v-for="(key, index) in tipKeys"
          :key="key"
          :class="{ 'is-previewed': activeTip === key }"
        >
          <button
            type="button"
            :aria-label="locale.t('main-hud.loading-screen.tips.preview', { index: index + 1 })"
            :aria-pressed="activeTip === key"
            @click="activeTip = key"
          >{{ index + 1 }}</button>
          <label>
            <span>{{ key }}</span>
            <textarea
              :value="valueFor(key)"
              rows="3"
              maxlength="2048"
              :disabled="fieldsDisabled || !editSupported"
              @focus="activeTip = key"
              @input="setTipValue(key, $event)"
            />
          </label>
          <button type="button" :aria-label="`删除第 ${index + 1} 条提示`" title="删除提示" :disabled="anyBusy || !editSupported" @click="removeTip(index)"><Trash2 :size="15" /></button>
        </article>
        <p v-if="!tipKeys.length" class="loading-screen-tip-editor__empty">不显示随机加载提示</p>
      </div>

      <div v-else class="loading-screen-tip-editor__empty">
        <AlertTriangle :size="24" aria-hidden="true" />
        <strong>{{ locale.t("main-hud.loading-screen.tips.missing") }}</strong>
        <span>{{ activeDevice }}</span>
      </div>

      <footer>
        <p :class="{ 'is-error': Boolean(errorMessage) }" aria-live="polite">
          {{ errorMessage || localStatus || (dirtyTipCount
            ? locale.t("main-hud.loading-screen.tips.dirty", { count: dirtyTipCount })
            : locale.t("main-hud.loading-screen.tips.clean")) }}
        </p>
        <div>
          <button class="button button--quiet" type="button" :disabled="anyBusy || !editSupported || !currentDocument || invalidTipCount || tipCount >= MAX_LOADING_SCREEN_TIPS" @click="addTip"><Plus :size="15" />新增提示</button>
          <button
            class="button button--quiet"
            type="button"
            :disabled="anyBusy || !dirtyPatches.length"
            @click="resetDrafts"
          ><RotateCcw :size="15" aria-hidden="true" />{{ locale.t("main-hud.loading-screen.tips.reset") }}</button>
        </div>
      </footer>
    </aside>
  </div>
</template>

<style scoped>
.loading-screen-interface-panel {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(330px, 372px);
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-solid);
}

.loading-screen-tip-editor {
  min-width: 0;
  min-height: 0;
  display: grid;
  grid-template-rows: auto auto minmax(0, 1fr) auto;
  overflow: hidden;
  border-left: 1px solid var(--border-subtle);
  background: var(--surface-solid);
}

.loading-screen-tip-editor > header {
  min-width: 0;
  min-height: 50px;
  display: grid;
  grid-template-columns: 32px minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border-subtle);
}

.loading-screen-tip-editor__icon {
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-subtle);
  border-radius: 4px;
  color: var(--accent);
  background: var(--surface-raised);
}

.loading-screen-tip-editor > header > div {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.loading-screen-tip-editor > header strong,
.loading-screen-tip-editor > header small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.loading-screen-tip-editor > header strong { font-size: 0.75rem; }
.loading-screen-tip-editor > header small { color: var(--text-muted); font-size: 0.625rem; }
.loading-screen-tip-editor__count { color: var(--text-muted); font: 0.6875rem ui-monospace, Consolas, monospace; }

.loading-screen-tip-editor__filters {
  display: grid;
  gap: 8px;
  padding: 9px;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--surface-raised);
}

.loading-screen-tip-editor__filters > div { display: grid; gap: 5px; }
.loading-screen-tip-editor__filters > div > span { display: flex; align-items: center; gap: 4px; color: var(--text-muted); font-size: 0.625rem; font-weight: 700; }

.loading-screen-tip-editor__segments {
  min-width: 0;
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(0, 1fr);
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
  background: var(--surface-inset);
}

.loading-screen-tip-editor__segments button {
  min-width: 0;
  min-height: 29px;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 0 5px;
  overflow: hidden;
  border: 0;
  border-radius: 3px;
  color: var(--text-muted);
  background: transparent;
  font: inherit;
  font-size: 0.6rem;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}

.loading-screen-tip-editor__segments button:hover,
.loading-screen-tip-editor__segments button:focus-visible { color: var(--text-primary); background: var(--surface-hover); }
.loading-screen-tip-editor__segments button.is-active { color: var(--text-primary); background: var(--surface-solid); box-shadow: 0 0 0 1px var(--border-strong); }

.loading-screen-tip-editor__list {
  min-height: 0;
  display: grid;
  align-content: start;
  gap: 6px;
  overflow: auto;
  padding: 8px;
}

.loading-screen-tip-editor__list article {
  min-width: 0;
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr) 30px;
  align-items: start;
  gap: 7px;
  padding: 6px;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
  background: var(--surface-raised);
}

.loading-screen-tip-editor__list article.is-previewed { border-color: var(--accent); background: var(--accent-soft); }
.loading-screen-tip-editor__list article > button { width: 30px; height: 30px; border: 1px solid var(--border-strong); border-radius: 3px; color: var(--text-muted); background: var(--surface-solid); font: 700 0.65rem ui-monospace, Consolas, monospace; cursor: pointer; }
.loading-screen-tip-editor__list article.is-previewed > button { border-color: var(--accent); color: var(--accent); }
.loading-screen-tip-editor__list label { min-width: 0; display: grid; gap: 4px; }
.loading-screen-tip-editor__list label > span { color: var(--text-muted); font: 0.5625rem ui-monospace, Consolas, monospace; }
.loading-screen-tip-editor__list textarea { width: 100%; min-width: 0; min-height: 68px; resize: vertical; padding: 6px 7px; border: 1px solid var(--border-strong); border-radius: 3px; color: var(--text-primary); background: var(--surface-solid); font: inherit; font-size: 0.65rem; line-height: 1.45; letter-spacing: 0; }
.loading-screen-tip-editor__list textarea:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 1px; }

.loading-screen-tip-editor__empty { min-height: 0; display: grid; place-content: center; justify-items: center; gap: 5px; padding: 18px; color: var(--text-muted); text-align: center; }
.loading-screen-tip-editor__empty strong { color: var(--text-secondary); font-size: 0.75rem; }
.loading-screen-tip-editor__empty span { font: 0.625rem ui-monospace, Consolas, monospace; }

.loading-screen-tip-editor > footer { display: grid; gap: 7px; padding: 8px 10px; border-top: 1px solid var(--border-subtle); background: var(--surface-raised); }
.loading-screen-tip-editor > footer p { min-width: 0; margin: 0; color: var(--text-muted); font-size: 0.625rem; overflow-wrap: anywhere; }
.loading-screen-tip-editor > footer p.is-error { color: var(--danger); }
.loading-screen-tip-editor > footer > div { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; }
.loading-screen-tip-editor > footer .button { min-height: 32px; padding-inline: 9px; font-size: 0.625rem; }

@container interface-editor (max-width: 1100px) {
  .loading-screen-interface-panel {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(470px, 1fr) minmax(340px, 0.72fr);
    overflow: auto;
  }

  .loading-screen-tip-editor {
    border-top: 1px solid var(--border-subtle);
    border-left: 0;
  }
}

@container interface-editor (max-width: 620px) {
  .loading-screen-interface-panel {
    height: auto;
    min-height: 100%;
    grid-template-rows: minmax(650px, auto) minmax(420px, auto);
  }
}
</style>
