<script setup lang="ts">
import { computed, ref } from "vue";
import { countrySelectOptions } from "../../features/main-hud/country-select";
import { useCountrySelectSourceContent } from "../../composables/use-country-select-source-content";
import { mainHudElement } from "../../features/main-hud/model";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalMainHudLayout,
  CountryVisualImagePreviewPayload,
  MainHudImagePreviewPayload
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";

const props = defineProps<{
  layout: CanonicalMainHudLayout;
  revision?: number;
  scenarioImportId?: string;
  conquestIndex?: number;
  selectedCountryId?: string;
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const source = useCountrySelectSourceContent(() => props.conquestIndex, () => props.revision);
const selectedCountryId = ref("");
const countryAtlas = computed(() => workspace.countryVisuals?.atlases.find(
  (atlas) => atlas.descriptorFile === "selcountry_hd.xml"
) ?? null);

function countrySpriteName(prefix: "sflag" | "newflag", id: string): string | undefined {
  const sprites = countryAtlas.value?.sprites ?? [];
  const candidates = [id, id.replace(/\d+$/u, "")];
  return candidates
    .map((candidate) => prefix + "_" + candidate + ".png")
    .find((name) => sprites.some((sprite) => sprite.name === name));
}

const countries = computed(() => {
  if (props.scenarioImportId !== undefined) {
    const scenario = workspace.importedScenarioArtifacts.find((entry) => entry.importId === props.scenarioImportId)?.scenario;
    return countrySelectOptions(workspace.countryVisuals, workspace.countryProfiles, scenario?.countries ?? [], source.contents.value)
      .map((entry) => ({ ...entry, flagSpriteName: entry.flag?.name, newFlagSpriteName: entry.newFlag?.name }));
  }
  const profiles = workspace.countryProfiles?.profiles ?? [];
  const flagSprites = (countryAtlas.value?.sprites ?? [])
    .filter((sprite) => /^sflag_(?!shadow|test).+\.png$/iu.test(sprite.name));
  if (flagSprites.length) {
    return flagSprites
      .map((sprite, index) => {
        const id = sprite.name.replace(/^sflag_(.+)\.png$/iu, "$1");
        const baseId = id.replace(/\d+$/u, "");
        const profile = profiles.find((candidate) => {
          const profileId = candidate.country.id.toLocaleLowerCase();
          return profileId === id.toLocaleLowerCase() || profileId === baseId.toLocaleLowerCase();
        });
        return {
          id,
          name: profile?.displayName || profile?.country.label || profile?.country.name || `国家 ${index + 1}`,
          flagSpriteName: sprite.name,
          newFlagSpriteName: countrySpriteName("newflag", id)
        };
      })
      .sort((left, right) =>
        Number(Boolean(right.newFlagSpriteName)) - Number(Boolean(left.newFlagSpriteName))
      )
      .slice(0, 8);
  }
  return profiles
    .map((profile, index) => {
      const id = profile.country.id || `country-${index + 1}`;
      return {
        id,
        name: profile.displayName || profile.country.label || profile.country.name || `国家 ${index + 1}`,
        flagSpriteName: countrySpriteName("sflag", id),
        newFlagSpriteName: countrySpriteName("newflag", id)
      };
    })
    .sort((left, right) =>
      Number(Boolean(right.newFlagSpriteName)) - Number(Boolean(left.newFlagSpriteName))
    )
    .slice(0, 8);
});
const previewCountry = computed(() =>
  countries.value.find((country) => country.id === (props.selectedCountryId || selectedCountryId.value))
  ?? (props.scenarioImportId !== undefined ? countries.value[0] : undefined)
  ?? countries.value.find((country) => Boolean(country.newFlagSpriteName))
  ?? countries.value.find((country) => country.id.replace(/\d+$/u, "").toLocaleLowerCase() === "de")
  ?? countries.value[1]
  ?? countries.value[0]
  ?? null
);
const content = computed(() => props.layout.countrySelectNewPage.countries?.find((entry) =>
  entry.conquestIndex === props.conquestIndex && entry.countryId === previewCountry.value?.id
));
const defaultDescription = computed(() => {
  const selected = countries.value.find((entry) => entry.id === previewCountry.value?.id);
  if (selected && "description" in selected) return selected.description;
  const country = workspace.importedScenarioArtifacts.find((entry) => entry.importId === props.scenarioImportId)
    ?.scenario?.countries.find((entry) => entry.id === previewCountry.value?.id);
  return country ? `初始资金：${country.money}\n工业：${country.industry}    科技等级：${country.techLevel}` : "";
});
const page = computed(() => props.layout.countrySelectNewPage ?? {
  starCount: 0,
  descriptionText: "",
  descriptionVisible: true
});
const previewControls = Object.freeze([
  { id: "countrySelectMedalCounter", label: "57" },
  { id: "countrySelectBack", label: "返回" },
  { id: "countrySelectConfirm", label: "确定" }
] as const);

function rect(id: Parameters<typeof mainHudElement>[1]): Record<string, string> {
  const value = mainHudElement(props.layout, id).layouts.normal;
  return {
    left: `${value.x}px`,
    top: `${value.y}px`,
    width: `${value.width}px`,
    height: `${value.height}px`
  };
}

function isVisible(id: Parameters<typeof mainHudElement>[1]): boolean {
  return mainHudElement(props.layout, id).visible;
}

function textRect(
  id: Parameters<typeof mainHudElement>[1],
  baseFontSize: number,
  baseWidth: number,
  baseHeight: number
): Record<string, string> {
  const value = mainHudElement(props.layout, id).layouts.normal;
  const scale = Math.max(0.6, Math.min(2.4, Math.min(
    value.width / baseWidth,
    value.height / baseHeight
  )));
  return {
    ...rect(id),
    fontSize: `${baseFontSize * scale}px`
  };
}

function mainHudRequest(
  element: Parameters<typeof mainHudElement>[1]
): MainHudImagePreviewPayload {
  return {
    resourceId: "project-main-hud",
    selector: { element, variant: "normal",
      ...((element === "countrySelectNewPortrait" || element === "countrySelectNewDescriptionImage")
        && props.conquestIndex && previewCountry.value
        ? { countryTarget: { conquestIndex: props.conquestIndex, countryId: previewCountry.value.id } } : {})
    }
  };
}

function hasCustomAsset(
  element: Parameters<typeof mainHudElement>[1]
): boolean {
  if (element === "countrySelectNewPortrait" && content.value?.portrait) return true;
  if (element === "countrySelectNewDescriptionImage" && content.value?.descriptionImage) return true;
  return Boolean(mainHudElement(props.layout, element).asset);
}

function countryVisualRequest(spriteName?: string): CountryVisualImagePreviewPayload | null {
  return spriteName && workspace.countryVisuals
    ? {
        resourceId: "project-country-visuals",
        selector: {
          descriptorFile: "selcountry_hd.xml",
          spriteName
        }
      }
    : null;
}
</script>

<template>
  <div class="country-select-new-page-preview" aria-hidden="true">
    <div
      v-if="isVisible('countrySelectNewBackground')"
      class="country-select-new-page-preview-background"
      :style="rect('countrySelectNewBackground')"
    >
      <ManagedImagePreviewSource
        :request="mainHudRequest('countrySelectNewBackground')"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
      <span class="country-select-new-page-map-fallback" />
    </div>

    <div
      v-if="isVisible('countrySelectNewFlagStrip')"
      class="country-select-new-page-preview-strip"
      :style="rect('countrySelectNewFlagStrip')"
    >
      <article
        v-for="(country, index) in countries"
        :key="country.id"
        class="country-select-new-page-card"
        :class="{
          'is-selected': country.id === previewCountry?.id,
          'has-new-flag': Boolean(country.newFlagSpriteName)
        }"
        :style="{ '--card-index': index }"
        @pointerdown.stop="selectedCountryId = country.id"
      >
        <span class="country-select-new-page-card-flag">
          <ManagedImagePreviewSource
            v-if="countryVisualRequest(country.newFlagSpriteName || country.flagSpriteName)"
            class="country-select-new-page-card-flag-source"
            :request="countryVisualRequest(country.newFlagSpriteName || country.flagSpriteName)"
            :revision="props.revision"
            alt=""
            loading-label=""
            unavailable-label=""
            error-label=""
            compact
            :interactive="false"
          />
          <span
            v-if="!countryVisualRequest(country.newFlagSpriteName || country.flagSpriteName)"
            class="country-select-new-page-card-flag-mark"
          >{{ country.id.slice(0, 2).toUpperCase() }}</span>
        </span>
        <small>{{ country.name }}</small>
      </article>
      <template v-if="!countries.length">
        <article v-for="index in 6" :key="index" class="country-select-new-page-card" :style="{ '--card-index': index - 1 }">
          <span class="country-select-new-page-card-flag"><span class="country-select-new-page-card-flag-mark">国</span></span>
        </article>
      </template>
    </div>

    <div
      v-if="isVisible('countrySelectNewPortrait')"
      class="country-select-new-page-preview-portrait"
      :style="rect('countrySelectNewPortrait')"
    >
      <ManagedImagePreviewSource
        :request="mainHudRequest('countrySelectNewPortrait')"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
      <span
        v-if="!hasCustomAsset('countrySelectNewPortrait')"
        class="country-select-new-page-portrait-fallback"
      >人物</span>
    </div>

    <div
      v-if="isVisible('countrySelectNewDescriptionBoard')"
      class="country-select-new-page-preview-board"
      :style="rect('countrySelectNewDescriptionBoard')"
    >
      <ManagedImagePreviewSource
        :request="mainHudRequest('countrySelectNewDescriptionBoard')"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
    </div>

    <div
      v-if="isVisible('countrySelectNewDescriptionImage') && hasCustomAsset('countrySelectNewDescriptionImage')"
      class="country-select-new-page-preview-board"
      :style="rect('countrySelectNewDescriptionImage')"
    >
      <ManagedImagePreviewSource
        :request="mainHudRequest('countrySelectNewDescriptionImage')"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
    </div>

    <strong
      v-if="isVisible('countrySelectNewTitleText')"
      class="country-select-new-page-title-text"
      :style="textRect('countrySelectNewTitleText', 14, 332, 22)"
    >{{ content?.title || previewCountry?.name || locale.t("main-hud.country-select-new.preview-title") }}</strong>

    <p
      v-if="page.descriptionVisible && isVisible('countrySelectNewDescriptionText')"
      class="country-select-new-page-description-text"
      :style="textRect('countrySelectNewDescriptionText', 12, 332, 114)"
    >{{ content?.description || page.descriptionText || defaultDescription || locale.t("main-hud.country-select-new.preview-description") }}</p>

    <div
      v-for="control in previewControls"
      v-show="isVisible(control.id)"
      :key="control.id"
      class="country-select-new-page-preview-control"
      :class="`is-${control.id}`"
      :style="rect(control.id)"
    >
      <ManagedImagePreviewSource
        :request="mainHudRequest(control.id)"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
      <span>{{ control.label }}</span>
    </div>
  </div>
</template>

<style scoped>
.country-select-new-page-preview {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  background: #1e2c2c;
}

.country-select-new-page-preview-background,
.country-select-new-page-preview-portrait,
.country-select-new-page-preview-board {
  position: absolute;
  overflow: hidden;
}

.country-select-new-page-preview-background {
  z-index: 0;
  background: #304848;
}

.country-select-new-page-preview-portrait,
.country-select-new-page-preview-board,
.country-select-new-page-preview-strip {
  z-index: 3;
}

.country-select-new-page-preview-background :deep(.managed-image-preview),
.country-select-new-page-preview-portrait :deep(.managed-image-preview),
.country-select-new-page-preview-board :deep(.managed-image-preview) {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  border: 0;
  border-radius: 0;
  background: transparent !important;
}

.country-select-new-page-preview-background :deep(.managed-image-preview:not([data-status="ready"])),
.country-select-new-page-preview-portrait :deep(.managed-image-preview:not([data-status="ready"])),
.country-select-new-page-preview-board :deep(.managed-image-preview:not([data-status="ready"])) {
  opacity: 0;
}

.country-select-new-page-preview-background :deep(img),
.country-select-new-page-preview-board :deep(img) {
  object-fit: fill;
}

.country-select-new-page-preview-portrait :deep(img) {
  object-fit: contain;
  object-position: center top;
}

.country-select-new-page-preview-background :deep(.managed-image-preview) {
  z-index: 1;
}

.country-select-new-page-preview-portrait :deep(.managed-image-preview),
.country-select-new-page-preview-board :deep(.managed-image-preview) {
  z-index: 1;
}

.country-select-new-page-map-fallback {
  position: absolute;
  inset: 0;
  z-index: 0;
  background:
    linear-gradient(115deg, rgba(220, 210, 168, 0.55), transparent 40%),
    repeating-linear-gradient(4deg, rgba(70, 89, 83, 0.62) 0 2px, rgba(40, 59, 56, 0.68) 2px 11px),
    #304848;
}

.country-select-new-page-preview-strip {
  position: absolute;
  z-index: 3;
  display: flex;
  align-items: stretch;
  gap: 8px;
  padding: 10px 8px 8px;
  background: transparent;
  overflow-x: auto;
  overflow-y: hidden;
}

.country-select-new-page-card {
  position: relative;
  z-index: 1;
  flex: 0 0 66px;
  min-width: 66px;
  height: 100%;
  display: grid;
  grid-template-rows: minmax(0, 1fr) 15px;
  gap: 3px;
  padding: 6px 2px 3px;
  overflow: hidden;
  border-bottom: 3px solid transparent;
  color: #efe7c4;
  filter: saturate(0.72) brightness(0.68);
}

.country-select-new-page-card.is-selected {
  filter: saturate(1.1) brightness(1.1);
  border-bottom-color: #f7d36b;
  transform: translateY(-2px);
}

.country-select-new-page-card-flag {
  position: relative;
  z-index: 2;
  min-width: 0;
  min-height: 0;
  display: grid;
  place-items: center;
  overflow: hidden;
  background: transparent;
}

.country-select-new-page-card-flag-mark {
  display: grid;
  height: 100%;
  place-items: center;
  color: rgba(255, 247, 210, 0.82);
  font-size: 0.65rem;
  font-weight: 800;
}

.country-select-new-page-card-flag-source {
  width: 100% !important;
  height: 100% !important;
  min-height: 0 !important;
  aspect-ratio: auto !important;
  border: 0 !important;
  border-radius: 0 !important;
  background: transparent !important;
}

.country-select-new-page-card-flag-source :deep(.managed-image-preview) {
  width: 100% !important;
  height: 100% !important;
  min-height: 0 !important;
  border: 0 !important;
  border-radius: 0 !important;
  background: transparent !important;
}

.country-select-new-page-card-flag-source :deep(img) {
  object-fit: contain;
}

.country-select-new-page-card.has-new-flag .country-select-new-page-card-flag-source :deep(img) {
  object-fit: fill;
}

.country-select-new-page-card > small {
  min-width: 0;
  overflow: hidden;
  font-size: 0.52rem;
  line-height: 15px;
  text-align: center;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.country-select-new-page-preview-portrait {
  background: transparent;
}

.country-select-new-page-portrait-fallback {
  position: absolute;
  inset: 0;
  z-index: 0;
  display: grid;
  place-items: center;
  color: rgba(244, 239, 214, 0.72);
  font-size: 0.7rem;
}

.country-select-new-page-preview-board {
  background: transparent;
}

.country-select-new-page-title-text,
.country-select-new-page-description-text {
  position: absolute;
  z-index: 5;
  min-width: 0;
  margin: 0;
  overflow: hidden;
  color: #27333a;
  overflow-wrap: anywhere;
}

.country-select-new-page-title-text {
  display: grid;
  place-items: center;
  line-height: 1.2;
  text-align: center;
}

.country-select-new-page-description-text {
  line-height: 1.55;
  white-space: pre-wrap;
}

.country-select-new-page-preview-control {
  position: absolute;
  z-index: 6;
  overflow: hidden;
  color: #fff1c4;
  font-size: 0.62rem;
  font-weight: 800;
  text-align: center;
  text-shadow: 0 1px 2px #1e1a0c;
}

.country-select-new-page-preview-control :deep(.managed-image-preview) {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  border: 0;
  border-radius: 0;
  background: transparent;
  z-index: 1;
}

.country-select-new-page-preview-control :deep(.managed-image-preview:not([data-status="ready"])) {
  opacity: 0;
}

.country-select-new-page-preview-control :deep(img) {
  object-fit: fill;
}

.country-select-new-page-preview-control > span {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  z-index: 0;
}

.country-select-new-page-preview-control.is-countrySelectBack,
.country-select-new-page-preview-control.is-countrySelectConfirm {
  border: 1px solid rgba(255, 240, 185, 0.72);
  border-radius: 3px;
  background: rgba(27, 38, 36, 0.82);
  box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.28), 0 1px 3px rgba(0, 0, 0, 0.48);
}

.country-select-new-page-preview-control.is-countrySelectConfirm {
  border-color: rgba(186, 230, 181, 0.82);
  background: rgba(39, 86, 55, 0.88);
}

.country-select-new-page-preview-control.is-countrySelectMedalCounter > span {
  justify-content: end;
  padding-right: 12%;
  font-size: 0.78rem;
}
</style>
