<script setup lang="ts">
import { Flag, ImagePlus, Images, LayoutPanelTop, Map } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { countrySelectOptions } from "../../features/main-hud/country-select";
import { useCountrySelectSourceContent } from "../../composables/use-country-select-source-content";
import {
  MAIN_HUD_IMPORT_ID,
  validateMainHudLayoutDraft
} from "../../features/main-hud/model";
import { selectAssetSource } from "../../services/asset-source-picker";
import { useLocaleStore } from "../../stores/locale";
import { useMainHudStore } from "../../stores/main-hud";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalCountryVisualSprite,
  CountryVisualImagePreviewPayload,
  InterfaceScreenElementId,
  MainHudImagePreviewPayload
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import CountrySelectNewFlagsDialog from "./CountrySelectNewFlagsDialog.vue";

const props = withDefaults(defineProps<{
  showNewPageSettings?: boolean;
  scenarioImportId?: string;
  conquestIndex?: number;
}>(), {
  showNewPageSettings: false
});

interface CountrySelectVisualOption {
  id: string;
  label: string;
  flag: CanonicalCountryVisualSprite;
  newFlag: CanonicalCountryVisualSprite | null;
  button: CanonicalCountryVisualSprite | null;
}

const emit = defineEmits<{ "select-country": [id: string] }>();

const workspace = useWorkspaceStore();
const source = useCountrySelectSourceContent(() => props.conquestIndex, () => workspace.summary?.revision);
const mainHud = useMainHudStore();
const locale = useLocaleStore();
const selectedCountryId = ref("");
const newFlagsDialogOpen = ref(false);
const localError = ref("");
const anyBusy = computed(() => Boolean(workspace.busyAction));
const atlas = computed(() => workspace.countryVisuals?.atlases.find(
  (candidate) => candidate.descriptorFile === "selcountry_hd.xml"
) ?? null);
const countries = computed<CountrySelectVisualOption[]>(() => {
  if (props.scenarioImportId !== undefined) {
    const scenario = workspace.importedScenarioArtifacts.find((entry) => entry.importId === props.scenarioImportId)?.scenario;
    return countrySelectOptions(workspace.countryVisuals, workspace.countryProfiles, scenario?.countries ?? [], source.contents.value)
      .flatMap((entry) => entry.flag ? [{ id: entry.id, label: entry.name, flag: entry.flag, newFlag: entry.newFlag, button: entry.button }] : []);
  }
  const sprites = atlas.value?.sprites ?? [];
  const profiles = workspace.countryProfiles?.profiles ?? [];
  return sprites
    .flatMap((flag) => {
      const match = /^sflag_(.+)\.png$/iu.exec(flag.name);
      if (!match?.[1] || /^(shadow|test)$/iu.test(match[1])) return [];
      const id = match[1];
      const baseId = id.replace(/\d+$/u, "");
      const profile = profiles.find((candidate) => {
        const profileId = candidate.country.id.toLocaleLowerCase();
        return profileId === id.toLocaleLowerCase() || profileId === baseId.toLocaleLowerCase();
      });
      return [{
        id,
        label: profile?.displayName || profile?.country.label || profile?.country.name || id.toLocaleUpperCase(),
        flag,
        newFlag: sprites.find((candidate) => candidate.name === `newflag_${id}.png`) ?? null,
        button: sprites.find((candidate) => candidate.name === `button_${id}.png`) ?? null
      }];
    })
    .sort((left, right) => left.label.localeCompare(right.label, locale.locale));
});
const selectedCountry = computed(() => countries.value.find(
  (country) => country.id === selectedCountryId.value
) ?? countries.value[0] ?? null);
watch(() => selectedCountry.value?.id, (id) => emit("select-country", id ?? ""), { immediate: true });
const newFlagComparisons = computed(() => countries.value.map((country) => ({
  id: country.id,
  label: country.label,
  originalSpriteName: country.flag.name,
  newSpriteName: country.newFlag?.name ?? null
})));
const errorMessage = computed(() => localError.value
  || (workspace.mainHudEditMessage
    ? locale.localizeMessage(workspace.mainHudEditMessage)
    : workspace.countryVisualEditMessage
      ? locale.localizeMessage(workspace.countryVisualEditMessage)
      : ""));

watch(countries, (options) => {
  if (!options.some((country) => country.id === selectedCountryId.value)) {
    selectedCountryId.value = options[0]?.id ?? "";
  }
}, { immediate: true });

watch(() => props.showNewPageSettings, (visible) => {
  if (!visible) newFlagsDialogOpen.value = false;
});

function mainHudRequest(element: InterfaceScreenElementId): MainHudImagePreviewPayload | null {
  return workspace.mainHud
    ? {
        resourceId: MAIN_HUD_IMPORT_ID,
        selector: { element, variant: "normal" }
      }
    : null;
}

function countryVisualRequest(
  sprite: CanonicalCountryVisualSprite | null | undefined
): CountryVisualImagePreviewPayload | null {
  return sprite && workspace.summary
    ? {
        resourceId: "project-country-visuals",
        selector: {
          descriptorFile: "selcountry_hd.xml",
          spriteName: sprite.name
        }
      }
    : null;
}

async function chooseImage(title: string): Promise<string | null> {
  return selectAssetSource({
    title,
    filterName: "PNG、JPEG 或 WebP 图片",
    extensions: ["png", "jpg", "jpeg", "webp"],
    libraryKinds: ["image"],
    importKind: "image"
  });
}

async function persistPendingLayout(): Promise<boolean> {
  const draft = mainHud.draft;
  if (!draft) return false;
  const issues = validateMainHudLayoutDraft(draft);
  if (issues.length) {
    localError.value = locale.t("main-hud.workspace.error.invalid-layout", {
      count: issues.length,
      field: issues[0]?.field ?? "layout"
    });
    return false;
  }
  if (!mainHud.dirty) return true;
  if (!await mainHud.saveDraft(workspace.replaceMainHudLayout)) return false;
  mainHud.markSaved();
  return true;
}

async function replaceMainHudAsset(
  element: InterfaceScreenElementId,
  title: string
): Promise<void> {
  if (anyBusy.value || !workspace.mainHudEditSupported) return;
  localError.value = "";
  const sourcePath = await chooseImage(title);
  if (!sourcePath || !await persistPendingLayout()) return;
  if (!await workspace.putMainHudAsset(element, sourcePath)) {
    localError.value = workspace.mainHudEditMessage
      ? locale.localizeMessage(workspace.mainHudEditMessage)
      : locale.t("main-hud.interface-screen.replace-failed");
  }
}

async function replaceCountrySprite(
  sprite: CanonicalCountryVisualSprite | null,
  title: string
): Promise<void> {
  if (anyBusy.value || !workspace.countryVisualEditSupported || !sprite) return;
  localError.value = "";
  const sourcePath = await chooseImage(title);
  if (!sourcePath) return;
  if (!await workspace.putCountryVisualSprite({
    descriptorFile: "selcountry_hd.xml",
    spriteName: sprite.name,
    sourcePath,
    width: sprite.width,
    height: sprite.height,
    referenceX: sprite.referenceX,
    referenceY: sprite.referenceY
  })) {
    localError.value = workspace.countryVisualEditMessage
      ? locale.localizeMessage(workspace.countryVisualEditMessage)
      : locale.t("main-hud.country-select.assets.replace-failed");
  }
}

async function replaceNewCountryFlag(countryId: string): Promise<void> {
  if (anyBusy.value || !workspace.countryVisualEditSupported) return;
  const country = countries.value.find((candidate) => candidate.id === countryId);
  if (!country) return;
  localError.value = "";
  const sourcePath = await chooseImage(`配置${country.label}的欧三页面国旗`);
  if (!sourcePath) return;
  if (!await workspace.putCountryVisualSprite({
    descriptorFile: "selcountry_hd.xml",
    spriteName: `newflag_${country.id}.png`,
    ...(country.newFlag ? {} : { templateSpriteName: country.flag.name }),
    sourcePath,
    width: country.flag.width,
    height: country.flag.height,
    referenceX: country.flag.referenceX,
    referenceY: country.flag.referenceY
  })) {
    localError.value = workspace.countryVisualEditMessage
      ? locale.localizeMessage(workspace.countryVisualEditMessage)
      : locale.t("main-hud.country-select.assets.replace-failed");
  }
}

async function removeNewCountryFlag(countryId: string): Promise<void> {
  if (anyBusy.value || !workspace.countryVisualEditSupported) return;
  const country = countries.value.find((candidate) => candidate.id === countryId);
  if (!country?.newFlag) return;
  localError.value = "";
  if (!await workspace.removeCountryVisualSprite({
    descriptorFile: "selcountry_hd.xml",
    spriteName: country.newFlag.name
  })) {
    localError.value = workspace.countryVisualEditMessage
      ? locale.localizeMessage(workspace.countryVisualEditMessage)
      : "删除新国旗失败。";
  }
}
</script>

<template>
  <aside class="country-select-assets-panel" :aria-busy="anyBusy">
    <header class="country-select-assets-header">
      <strong>{{ locale.t("main-hud.country-select.assets.title") }}</strong>
      <div class="country-select-assets-header-actions">
        <button
          v-if="props.showNewPageSettings"
          class="button button--quiet country-select-all-flags-button"
          type="button"
          :disabled="!countries.length"
          @click="newFlagsDialogOpen = true"
        >
          <Images :size="16" aria-hidden="true" />
          全部新国旗
        </button>
        <label v-if="!props.showNewPageSettings">
          <span class="visually-hidden">{{ locale.t("main-hud.country-select.assets.country") }}</span>
          <select v-model="selectedCountryId" :disabled="anyBusy || !countries.length">
            <option v-for="country in countries" :key="country.id" :value="country.id">
              {{ country.label }} · {{ country.id.toLocaleUpperCase() }}
            </option>
          </select>
        </label>
      </div>
    </header>

    <div class="country-select-assets-grid">
      <template v-if="props.showNewPageSettings">
        <article class="country-select-asset-item is-wide">
          <header>
            <span><Map :size="16" aria-hidden="true" /><strong>欧三页面背景</strong></span>
            <button
              class="icon-button"
              type="button"
              :disabled="anyBusy || !workspace.mainHudEditSupported"
              aria-label="替换欧三页面背景"
              title="替换欧三页面背景"
              @click="replaceMainHudAsset('countrySelectNewBackground', '替换欧三页面背景')"
            ><ImagePlus :size="16" aria-hidden="true" /></button>
          </header>
          <ManagedImagePreviewSource
            :request="mainHudRequest('countrySelectNewBackground')"
            :revision="workspace.summary?.revision"
            alt="欧三页面背景"
            loading-label="正在读取欧三页面背景"
            unavailable-label="使用运行时地图背景"
            error-label="欧三页面背景读取失败"
            compact
          />
        </article>
        <article class="country-select-asset-item">
          <header>
            <span><Flag :size="16" aria-hidden="true" /><strong>人物图</strong></span>
            <button
              class="icon-button"
              type="button"
              :disabled="anyBusy || !workspace.mainHudEditSupported"
              aria-label="替换欧三页面人物图"
              title="替换欧三页面人物图"
              @click="replaceMainHudAsset('countrySelectNewPortrait', '替换欧三页面人物图')"
            ><ImagePlus :size="16" aria-hidden="true" /></button>
          </header>
          <ManagedImagePreviewSource
            :request="mainHudRequest('countrySelectNewPortrait')"
            :revision="workspace.summary?.revision"
            alt="欧三页面人物图"
            loading-label="正在读取人物图"
            unavailable-label="使用默认人物图"
            error-label="人物图读取失败"
            compact
          />
        </article>
        <article class="country-select-asset-item">
          <header>
            <span><LayoutPanelTop :size="16" aria-hidden="true" /><strong>描述底板</strong></span>
            <button
              class="icon-button"
              type="button"
              :disabled="anyBusy || !workspace.mainHudEditSupported"
              aria-label="替换描述底板"
              title="替换描述底板"
              @click="replaceMainHudAsset('countrySelectNewDescriptionBoard', '替换描述底板')"
            ><ImagePlus :size="16" aria-hidden="true" /></button>
          </header>
          <ManagedImagePreviewSource
            :request="mainHudRequest('countrySelectNewDescriptionBoard')"
            :revision="workspace.summary?.revision"
            alt="描述底板"
            loading-label="正在读取描述底板"
            unavailable-label="使用默认纸张底板"
            error-label="描述底板读取失败"
            compact
          />
        </article>
      </template>
      <template v-if="!props.showNewPageSettings">
        <article class="country-select-asset-item is-wide">
        <header>
          <span><Map :size="16" aria-hidden="true" /><strong>{{ locale.t("main-hud.element.country-select-map") }}</strong></span>
          <button
            class="icon-button"
            type="button"
            :disabled="anyBusy || !workspace.mainHudEditSupported"
            :aria-label="locale.t('main-hud.country-select.assets.replace-map')"
            :title="locale.t('main-hud.country-select.assets.replace-map')"
            @click="replaceMainHudAsset('countrySelectMap', locale.t('main-hud.country-select.assets.replace-map'))"
          >
            <ImagePlus :size="16" aria-hidden="true" />
          </button>
        </header>
        <ManagedImagePreviewSource
          :request="mainHudRequest('countrySelectMap')"
          :revision="workspace.summary?.revision"
          :alt="locale.t('main-hud.element.country-select-map')"
          loading-label="正在读取选国地图"
          unavailable-label="选国地图不可用"
          error-label="选国地图读取失败"
          :replaceable="workspace.mainHudEditSupported"
          :replace-busy="anyBusy"
          :replace-label="locale.t('main-hud.country-select.assets.replace-map')"
          compact
          @replace="replaceMainHudAsset('countrySelectMap', locale.t('main-hud.country-select.assets.replace-map'))"
        />
        </article>

        <article class="country-select-asset-item">
        <header>
          <span><LayoutPanelTop :size="16" aria-hidden="true" /><strong>{{ locale.t("main-hud.element.country-select-intro-board") }}</strong></span>
          <button
            class="icon-button"
            type="button"
            :disabled="anyBusy || !workspace.mainHudEditSupported"
            :aria-label="locale.t('main-hud.country-select.assets.replace-board')"
            :title="locale.t('main-hud.country-select.assets.replace-board')"
            @click="replaceMainHudAsset('countrySelectIntroBoard', locale.t('main-hud.country-select.assets.replace-board'))"
          >
            <ImagePlus :size="16" aria-hidden="true" />
          </button>
        </header>
        <ManagedImagePreviewSource
          :request="mainHudRequest('countrySelectIntroBoard')"
          :revision="workspace.summary?.revision"
          :alt="locale.t('main-hud.element.country-select-intro-board')"
          loading-label="正在读取右侧国家栏背景条"
          unavailable-label="右侧国家栏背景条不可用"
          error-label="右侧国家栏背景条读取失败"
          :replaceable="workspace.mainHudEditSupported"
          :replace-busy="anyBusy"
          :replace-label="locale.t('main-hud.country-select.assets.replace-board')"
          compact
          @replace="replaceMainHudAsset('countrySelectIntroBoard', locale.t('main-hud.country-select.assets.replace-board'))"
        />
        </article>

        <article class="country-select-asset-item">
        <header>
          <span><Flag :size="16" aria-hidden="true" /><strong>{{ locale.t("main-hud.element.country-select-flags") }}</strong></span>
          <button
            class="icon-button"
            type="button"
            :disabled="anyBusy || !workspace.countryVisualEditSupported || !selectedCountry"
            :aria-label="locale.t('main-hud.country-select.assets.replace-flag')"
            :title="locale.t('main-hud.country-select.assets.replace-flag')"
            @click="replaceCountrySprite(selectedCountry?.flag ?? null, locale.t('main-hud.country-select.assets.replace-flag'))"
          >
            <ImagePlus :size="16" aria-hidden="true" />
          </button>
        </header>
        <ManagedImagePreviewSource
          :request="countryVisualRequest(selectedCountry?.flag)"
          :revision="workspace.summary?.revision"
          :alt="`${selectedCountry?.label ?? ''} ${locale.t('main-hud.element.country-select-flags')}`"
          loading-label="正在读取地图国家旗帜"
          unavailable-label="地图国家旗帜不可用"
          error-label="地图国家旗帜读取失败"
          :replaceable="workspace.countryVisualEditSupported && Boolean(selectedCountry)"
          :replace-busy="anyBusy"
          :replace-label="locale.t('main-hud.country-select.assets.replace-flag')"
          compact
          @replace="replaceCountrySprite(selectedCountry?.flag ?? null, locale.t('main-hud.country-select.assets.replace-flag'))"
        />
        <code v-if="selectedCountry">{{ selectedCountry.flag.name }}</code>
        </article>

        <article class="country-select-asset-item">
        <header>
          <span><LayoutPanelTop :size="16" aria-hidden="true" /><strong>{{ locale.t("main-hud.country-select.assets.entry") }}</strong></span>
          <button
            class="icon-button"
            type="button"
            :disabled="anyBusy || !workspace.countryVisualEditSupported || !selectedCountry?.button"
            :aria-label="locale.t('main-hud.country-select.assets.replace-entry')"
            :title="locale.t('main-hud.country-select.assets.replace-entry')"
            @click="replaceCountrySprite(selectedCountry?.button ?? null, locale.t('main-hud.country-select.assets.replace-entry'))"
          >
            <ImagePlus :size="16" aria-hidden="true" />
          </button>
        </header>
        <ManagedImagePreviewSource
          :request="countryVisualRequest(selectedCountry?.button)"
          :revision="workspace.summary?.revision"
          :alt="`${selectedCountry?.label ?? ''} ${locale.t('main-hud.country-select.assets.entry')}`"
          loading-label="正在读取国家入口背景"
          unavailable-label="国家入口背景不可用"
          error-label="国家入口背景读取失败"
          :replaceable="workspace.countryVisualEditSupported && Boolean(selectedCountry?.button)"
          :replace-busy="anyBusy"
          :replace-label="locale.t('main-hud.country-select.assets.replace-entry')"
          compact
          @replace="replaceCountrySprite(selectedCountry?.button ?? null, locale.t('main-hud.country-select.assets.replace-entry'))"
        />
        <code v-if="selectedCountry?.button">{{ selectedCountry.button.name }}</code>
        </article>
      </template>
    </div>


    <p v-if="errorMessage" class="country-select-assets-error" role="alert">{{ errorMessage }}</p>

    <CountrySelectNewFlagsDialog
      v-if="newFlagsDialogOpen"
      :countries="newFlagComparisons"
      :revision="workspace.summary?.revision"
      :busy="anyBusy"
      :editable="workspace.countryVisualEditSupported"
      :error="errorMessage"
      @close="newFlagsDialogOpen = false"
      @replace="replaceNewCountryFlag"
      @remove="removeNewCountryFlag"
    />
  </aside>
</template>

<style scoped>
.country-select-assets-panel {
  container-type: inline-size;
  min-width: 0;
  min-height: 0;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  overflow: hidden;
  border-left: 1px solid var(--border-subtle);
  background: var(--surface-solid);
}

.country-select-assets-header {
  min-width: 0;
  min-height: 50px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border-subtle);
}

.country-select-assets-header > strong {
  font-size: 0.75rem;
  white-space: nowrap;
}

.country-select-assets-header-actions {
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 7px;
}

.country-select-assets-header-actions label {
  min-width: 0;
}

.country-select-assets-header select {
  width: min(172px, 100%);
  min-width: 0;
  min-height: 34px;
  padding: 0 30px 0 9px;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  background: var(--surface-raised);
  color: var(--text-primary);
  font: inherit;
  font-size: 0.6875rem;
}

.country-select-all-flags-button {
  min-width: 0;
  min-height: 34px;
  padding-inline: 10px;
  font-size: 0.6875rem;
  white-space: nowrap;
}

.country-select-assets-grid {
  min-height: 0;
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(168px, 1fr));
  align-content: start;
  gap: 8px;
  overflow: auto;
  padding: 8px;
}

.country-select-asset-item {
  min-width: 0;
  align-self: start;
  display: grid;
  grid-template-rows: auto 132px auto;
  gap: 7px;
  padding: 8px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  background: var(--surface-raised);
}

.country-select-asset-item.is-wide {
  grid-column: 1 / -1;
  grid-template-rows: auto minmax(132px, auto);
}

.country-select-asset-item > header,
.country-select-asset-item > header > span {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
}

.country-select-asset-item > header {
  justify-content: space-between;
}

.country-select-asset-item > header strong {
  overflow: hidden;
  font-size: 0.6875rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.country-select-asset-item > header .icon-button {
  width: 30px;
  height: 30px;
  min-width: 30px;
}

.country-select-asset-item :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 4px;
  background: var(--surface-inset);
}

.country-select-asset-item :deep(img) {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.country-select-asset-item.is-wide :deep(.managed-image-preview) {
  aspect-ratio: 16 / 9;
  height: auto;
}

.country-select-asset-item code {
  min-width: 0;
  overflow: hidden;
  color: var(--text-muted);
  font-size: 0.5625rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.country-select-assets-error {
  margin: 0;
  padding: 8px 10px;
  border-top: 1px solid var(--border-subtle);
  color: var(--danger);
  font-size: 0.6875rem;
  overflow-wrap: anywhere;
}

@container (min-width: 560px) {
  .country-select-asset-item.is-wide {
    grid-column: auto;
  }
}

@container (max-width: 440px) {
  .country-select-assets-header {
    align-items: stretch;
    flex-direction: column;
  }

  .country-select-assets-header-actions {
    justify-content: stretch;
  }

  .country-select-assets-header-actions label,
  .country-select-assets-header select {
    width: 100%;
  }
}
</style>
