<script setup lang="ts">
import { BoxSelect, MousePointer2, Palette, Type } from "@lucide/vue";
import { computed, onScopeDispose, watch } from "vue";
import {
  cardUiElementBounds,
  cardUiSelectionLabelKey,
  validCardUiColor
} from "../../features/card-ui/model";
import { useCardUiStore } from "../../stores/card-ui";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalCardUiElement,
  CanonicalCardUiStat,
  CanonicalCardUiTitle
} from "../../types/contracts";

const workspace = useWorkspaceStore();
const cardUi = useCardUiStore();
const locale = useLocaleStore();
const detachHost = cardUi.attachHost();

const project = computed(() => workspace.cardUi);
const layout = computed(() => cardUi.draft);
const selectionLabel = computed(() => locale.t(cardUiSelectionLabelKey(cardUi.selection)));
const controlsDisabled = computed(() => Boolean(workspace.busyAction)
  && !(cardUi.saving && workspace.busyAction === "replace-card-ui-layout"));

watch([project, () => workspace.displayHistoryEpoch], ([value]) => cardUi.synchronize(value, workspace.displayHistoryEpoch), { immediate: true });
onScopeDispose(detachHost);

function patchElementNumber(
  field: keyof Pick<CanonicalCardUiElement, "x" | "y" | "width" | "height" | "rotation">,
  event: Event
): void {
  const id = cardUi.selection.kind === "element" ? cardUi.selection.id : null;
  if (!id) return;
  const value = readNumber(event);
  const current = layout.value?.elements[id];
  if (!current || value === null) return;
  if (field === "width") {
    cardUi.resizeElement(id, value, current.height);
  } else if (field === "height") {
    cardUi.resizeElement(id, current.width, value);
  } else {
    cardUi.patchElement(id, { [field]: value });
  }
}

function patchElementBoolean(field: "lockAspect", event: Event): void {
  const id = cardUi.selection.kind === "element" ? cardUi.selection.id : null;
  if (!id) return;
  cardUi.patchElement(id, { [field]: (event.currentTarget as HTMLInputElement).checked });
}

function patchTitleNumber(
  field: keyof Pick<CanonicalCardUiTitle, "x" | "y" | "width" | "height" | "fontSize" | "strokeWidth" | "shadowX" | "shadowY" | "shadowBlur">,
  event: Event
): void {
  const value = readNumber(event);
  if (value !== null) cardUi.patchTitle({ [field]: value });
}

function patchTitleText(
  field: keyof Pick<CanonicalCardUiTitle, "fontFamily" | "color" | "strokeColor" | "shadowColor">,
  event: Event
): void {
  cardUi.patchTitle({ [field]: (event.currentTarget as HTMLInputElement).value });
}

function patchStatNumber(
  field: keyof Pick<CanonicalCardUiStat, "x" | "y" | "fontSize">,
  event: Event
): void {
  const id = cardUi.selection.kind === "stat" ? cardUi.selection.id : null;
  const value = readNumber(event);
  if (id && value !== null) cardUi.patchStat(id, { [field]: value });
}

function patchStatColor(event: Event): void {
  const id = cardUi.selection.kind === "stat" ? cardUi.selection.id : null;
  if (id) cardUi.patchStat(id, { color: (event.currentTarget as HTMLInputElement).value });
}

function readNumber(event: Event): number | null {
  const input = event.currentTarget as HTMLInputElement;
  return input.value === "" || !input.validity.valid ? null : input.valueAsNumber;
}

function elementMaximum(field: "x" | "y" | "width" | "height"): number {
  const id = cardUi.selection.kind === "element" ? cardUi.selection.id : "background";
  const element = layout.value?.elements[id];
  const bounds = cardUiElementBounds(id);
  if (!element) return field === "x" || field === "width" ? bounds.width : bounds.height;
  if (field === "x") return bounds.width - element.width;
  if (field === "y") return bounds.height - element.height;
  if (field === "width") return bounds.width - element.x;
  return bounds.height - element.y;
}

function colorInvalid(value: string): boolean {
  return !validCardUiColor(value);
}
</script>

<template>
  <aside class="inspector-dock glass-panel card-ui-inspector" aria-labelledby="card-ui-inspector-title">
    <header class="inspector-heading">
      <div>
        <p class="eyebrow">{{ locale.t("card-ui.inspector.eyebrow") }}</p>
        <h2 id="card-ui-inspector-title">{{ locale.t("card-ui.inspector.title") }}</h2>
        <span v-if="layout">{{ selectionLabel }}</span>
      </div>
    </header>

    <div v-if="!project || !layout" class="inspector-empty">
      <MousePointer2 :size="22" aria-hidden="true" />
      <span>{{ locale.t("card-ui.inspector.empty") }}</span>
    </div>

    <template v-else>
      <fieldset class="inspector-fieldset" :disabled="controlsDisabled">
        <legend class="visually-hidden">{{ locale.t("card-ui.inspector.title") }}</legend>

        <section v-if="cardUi.selectedElement" class="inspector-section">
          <h3><BoxSelect :size="17" aria-hidden="true" />{{ locale.t("card-ui.inspector.section.geometry") }}</h3>
          <div class="field-grid">
            <label v-for="field in ['x', 'y'] as const" :key="field" class="field field--flush" :for="`card-ui-element-${field}`">
              <span>{{ locale.t(`card-ui.inspector.${field}`) }}</span>
              <input
                :id="`card-ui-element-${field}`"
                :value="cardUi.selectedElement[field]"
                type="number"
                min="0"
                :max="elementMaximum(field)"
                step="1"
                inputmode="numeric"
                @input="patchElementNumber(field, $event)"
              />
            </label>
            <label v-for="field in ['width', 'height'] as const" :key="field" class="field field--flush" :for="`card-ui-element-${field}`">
              <span>{{ locale.t(`card-ui.inspector.${field}`) }}</span>
              <input
                :id="`card-ui-element-${field}`"
                :value="cardUi.selectedElement[field]"
                type="number"
                min="16"
                :max="elementMaximum(field)"
                step="1"
                inputmode="numeric"
                @input="patchElementNumber(field, $event)"
              />
            </label>
          </div>
          <label class="field" for="card-ui-element-rotation">
            <span>{{ locale.t("card-ui.inspector.rotation") }}</span>
            <input id="card-ui-element-rotation" :value="cardUi.selectedElement.rotation" type="number" min="-180" max="180" step="1" inputmode="numeric" @input="patchElementNumber('rotation', $event)" />
          </label>
          <label class="inspector-toggle">
            <input :checked="cardUi.selectedElement.lockAspect" type="checkbox" @change="patchElementBoolean('lockAspect', $event)" />
            <span class="toggle-track" aria-hidden="true"><span /></span>
            <span>{{ locale.t("card-ui.inspector.lock-aspect") }}</span>
          </label>
        </section>

        <section v-else-if="cardUi.selectedTitle" class="inspector-section">
          <h3><Type :size="17" aria-hidden="true" />{{ locale.t("card-ui.inspector.section.geometry") }}</h3>
          <div class="field-grid">
            <label v-for="field in ['x', 'y'] as const" :key="field" class="field field--flush" :for="`card-ui-title-${field}`">
              <span>{{ locale.t(`card-ui.inspector.${field}`) }}</span>
              <input :id="`card-ui-title-${field}`" :value="cardUi.selectedTitle[field]" type="number" min="-100" max="200" step="1" inputmode="numeric" @input="patchTitleNumber(field, $event)" />
            </label>
            <label v-for="field in ['width', 'height'] as const" :key="field" class="field field--flush" :for="`card-ui-title-${field}`">
              <span>{{ locale.t(`card-ui.inspector.${field}`) }}</span>
              <input :id="`card-ui-title-${field}`" :value="cardUi.selectedTitle[field]" type="number" :min="field === 'width' ? 16 : 8" :max="field === 'width' ? 300 : 120" step="1" inputmode="numeric" @input="patchTitleNumber(field, $event)" />
            </label>
          </div>

          <h3 class="card-ui-subheading"><Palette :size="17" aria-hidden="true" />{{ locale.t("card-ui.inspector.section.appearance") }}</h3>
          <label class="field" for="card-ui-title-font-family">
            <span>{{ locale.t("card-ui.inspector.font-family") }}</span>
            <input id="card-ui-title-font-family" :value="cardUi.selectedTitle.fontFamily" type="text" maxlength="120" autocomplete="off" @input="patchTitleText('fontFamily', $event)" />
          </label>
          <label class="field" for="card-ui-title-font-size">
            <span>{{ locale.t("card-ui.inspector.font-size") }}</span>
            <input id="card-ui-title-font-size" :value="cardUi.selectedTitle.fontSize" type="number" min="6" max="72" step="1" inputmode="numeric" @input="patchTitleNumber('fontSize', $event)" />
          </label>
          <label v-for="field in ['color', 'strokeColor', 'shadowColor'] as const" :key="field" class="field" :for="`card-ui-title-${field}`">
            <span>{{ locale.t(`card-ui.inspector.${field === 'color' ? 'color' : field === 'strokeColor' ? 'stroke-color' : 'shadow-color'}`) }}</span>
            <span class="inspector-color-field">
              <input class="card-ui-native-color" type="color" :value="validCardUiColor(cardUi.selectedTitle[field]) ? cardUi.selectedTitle[field] : '#000000'" tabindex="-1" aria-hidden="true" @input="patchTitleText(field, $event)" />
              <input :id="`card-ui-title-${field}`" :value="cardUi.selectedTitle[field]" type="text" maxlength="7" spellcheck="false" autocomplete="off" :aria-invalid="colorInvalid(cardUi.selectedTitle[field])" @input="patchTitleText(field, $event)" />
            </span>
          </label>
          <div class="field-grid card-ui-effect-grid">
            <label v-for="field in ['strokeWidth', 'shadowX', 'shadowY', 'shadowBlur'] as const" :key="field" class="field field--flush" :for="`card-ui-title-${field}`">
              <span>{{ locale.t(`card-ui.inspector.${field === 'strokeWidth' ? 'stroke-width' : field === 'shadowX' ? 'shadow-x' : field === 'shadowY' ? 'shadow-y' : 'shadow-blur'}`) }}</span>
              <input :id="`card-ui-title-${field}`" :value="cardUi.selectedTitle[field]" type="number" :min="field === 'shadowX' || field === 'shadowY' ? -12 : 0" :max="field === 'strokeWidth' ? 8 : field === 'shadowBlur' ? 16 : 12" step="1" inputmode="numeric" @input="patchTitleNumber(field, $event)" />
            </label>
          </div>
        </section>

        <section v-else-if="cardUi.selectedStat" class="inspector-section">
          <h3><Type :size="17" aria-hidden="true" />{{ locale.t("card-ui.inspector.section.geometry") }}</h3>
          <div class="field-grid">
            <label v-for="field in ['x', 'y'] as const" :key="field" class="field field--flush" :for="`card-ui-stat-${field}`">
              <span>{{ locale.t(`card-ui.inspector.${field}`) }}</span>
              <input :id="`card-ui-stat-${field}`" :value="cardUi.selectedStat[field]" type="number" min="-100" max="300" step="1" inputmode="numeric" @input="patchStatNumber(field, $event)" />
            </label>
          </div>
          <label class="field" for="card-ui-stat-font-size">
            <span>{{ locale.t("card-ui.inspector.font-size") }}</span>
            <input id="card-ui-stat-font-size" :value="cardUi.selectedStat.fontSize" type="number" min="6" max="48" step="1" inputmode="numeric" @input="patchStatNumber('fontSize', $event)" />
          </label>
          <label class="field" for="card-ui-stat-color">
            <span>{{ locale.t("card-ui.inspector.color") }}</span>
            <span class="inspector-color-field">
              <input class="card-ui-native-color" type="color" :value="validCardUiColor(cardUi.selectedStat.color) ? cardUi.selectedStat.color : '#000000'" tabindex="-1" aria-hidden="true" @input="patchStatColor" />
              <input id="card-ui-stat-color" :value="cardUi.selectedStat.color" type="text" maxlength="7" spellcheck="false" autocomplete="off" :aria-invalid="colorInvalid(cardUi.selectedStat.color)" @input="patchStatColor" />
            </span>
          </label>
        </section>

        <section class="inspector-section">
          <h3><Palette :size="17" aria-hidden="true" />{{ locale.t("card-ui.inspector.material-mode") }}</h3>
          <div class="inspector-segmented" role="group" :aria-label="locale.t('card-ui.inspector.material-mode')">
            <button v-for="mode in ['overlay', 'replace'] as const" :key="mode" type="button" :class="{ 'is-active': layout.materialMode === mode }" :aria-pressed="layout.materialMode === mode" @click="cardUi.setMaterialMode(mode)">
              {{ locale.t(`card-ui.inspector.material.${mode}`) }}
            </button>
          </div>
        </section>
      </fieldset>
    </template>
  </aside>
</template>
