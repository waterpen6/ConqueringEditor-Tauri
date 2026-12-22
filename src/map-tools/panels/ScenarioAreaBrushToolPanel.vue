<script setup lang="ts">
import { computed } from "vue";
import { Minus, Paintbrush, Plus, X } from "@lucide/vue";
import { countryDisplayName } from "../../features/countries/model";
import type { CanonicalScenarioCountry } from "../../types/contracts";
import CountryFlagThumbnail from "../../components/common/CountryFlagThumbnail.vue";
import VisualResourceSelect from "../../components/ui/VisualResourceSelect.vue";
import type { MapToolTranslate } from "../contracts";
import {
  SCENARIO_AREA_BRUSH_CLOSED,
  SCENARIO_AREA_BRUSH_OPEN,
  SCENARIO_AREA_BRUSH_NEUTRAL,
  type ScenarioAreaBrushToolController
} from "../controllers/scenario-area-brush";

const props = defineProps<{
  controller: ScenarioAreaBrushToolController;
  translate: MapToolTranslate;
}>();

defineEmits<{
  close: [];
}>();

const prefix = computed(() => `map.tool.${props.controller.toolId}`);
const availabilityOnly = computed(() => props.controller.countryId.value === SCENARIO_AREA_BRUSH_OPEN
  || props.controller.countryId.value === SCENARIO_AREA_BRUSH_CLOSED);
const selectedCountry = computed(() =>
  props.controller.countries.value.find(
    (country) => country.id === props.controller.countryId.value
  ) ?? null
);
const selectedCountryColor = computed(() =>
  props.controller.countryId.value === SCENARIO_AREA_BRUSH_NEUTRAL
    ? "#8b8f92"
    : props.controller.countryId.value === SCENARIO_AREA_BRUSH_OPEN
      ? "#70a780"
      : props.controller.countryId.value === SCENARIO_AREA_BRUSH_CLOSED
        ? "#e0e0e0"
        : selectedCountry.value
          ? countryColor(selectedCountry.value)
          : "transparent"
);
const countryOptions = computed(() => [
  {
    value: SCENARIO_AREA_BRUSH_OPEN,
    label: t("panel.opened", "开放地块（保留归属）")
  },
  {
    value: SCENARIO_AREA_BRUSH_NEUTRAL,
    label: t("panel.neutral", "无归属国家")
  },
  {
    value: SCENARIO_AREA_BRUSH_CLOSED,
    label: t("panel.closed", "关闭地块")
  },
  ...props.controller.countries.value.map((country) => ({
    value: country.id,
    label: targetCountryName(country)
  }))
]);
const diameterLabel = computed(() =>
  `${Number((props.controller.radiusPercent.value * 2).toFixed(1))}%`
);

function t(key: string, fallback: string): string {
  return props.translate(`${prefix.value}.${key}`, {}, fallback);
}

function onRadiusInput(event: Event): void {
  props.controller.setRadiusPercent(Number((event.currentTarget as HTMLInputElement).value));
}

function countryColor(country: CanonicalScenarioCountry): string {
  const red = colorChannel(country.red, 128);
  const green = colorChannel(country.green, 128);
  const blue = colorChannel(country.blue, 128);
  const alpha = colorChannel(country.alpha, 255) / 255;
  return `rgb(${red} ${green} ${blue} / ${alpha})`;
}

function colorChannel(value: string, fallback: number): number {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? Math.min(255, Math.max(0, Math.round(parsed))) : fallback;
}

function countryForTarget(value: string | undefined): CanonicalScenarioCountry | null {
  if (!value) return null;
  return props.controller.countries.value.find((country) => country.id === value) ?? null;
}

function targetCountryName(country: CanonicalScenarioCountry): string {
  const fallback = t("panel.unnamed-country", "未命名国家");
  const resolved = countryDisplayName(country, fallback).trim();
  return resolved && resolved.toLocaleLowerCase() !== country.id.trim().toLocaleLowerCase()
    ? resolved
    : fallback;
}

function targetColor(value: string | undefined): string {
  if (value === props.controller.countryId.value) return selectedCountryColor.value;
  if (value === SCENARIO_AREA_BRUSH_NEUTRAL) return "#8b8f92";
  if (value === SCENARIO_AREA_BRUSH_CLOSED) return "#e0e0e0";
  if (value === SCENARIO_AREA_BRUSH_OPEN) return "#70a780";
  const country = countryForTarget(value);
  return country ? countryColor(country) : "transparent";
}
</script>

<template>
  <aside
    class="scenario-area-brush-panel glass-map-tool"
    :class="{ 'is-error': controller.error.value }"
    :role="controller.error.value ? 'alert' : 'status'"
    aria-live="polite"
  >
    <Paintbrush :size="18" aria-hidden="true" />
    <div class="scenario-area-brush-copy">
      <strong>{{ availabilityOnly ? t("panel.availability-title", "批量开放或关闭地块") : t("panel.title", "场景快速填色") }}</strong>
      <span>{{ controller.feedback.value }}</span>
    </div>

    <div class="scenario-area-brush-field scenario-area-brush-country">
      <span>{{ t("panel.target", "操作目标") }}</span>
      <VisualResourceSelect
        class="scenario-area-brush-select"
        compact
        selection-tone="neutral"
        :model-value="controller.countryId.value"
        :options="countryOptions"
        :ariaLabel="t('panel.target', '操作目标')"
        :placeholder="t('panel.select-country', '请选择目标国家')"
        :disabled="controller.disabled.value"
        @update:model-value="controller.setCountry"
      >
        <template #visual="{ option }">
          <CountryFlagThumbnail
            v-if="countryForTarget(option?.value)"
            :country-id="option?.value ?? ''"
            :alt="option?.label"
            :interactive="false"
          />
          <i
            v-else
            class="scenario-area-brush-target-swatch"
            :style="{ backgroundColor: targetColor(option?.value) }"
            aria-hidden="true"
          />
        </template>
      </VisualResourceSelect>
    </div>

    <div
      class="scenario-area-brush-field scenario-area-brush-radius"
      role="group"
      :aria-labelledby="`${controller.toolId}-radius-label`"
    >
      <span :id="`${controller.toolId}-radius-label`">
        {{ t("panel.radius", "笔刷直径") }} · {{ diameterLabel }}
      </span>
      <span class="scenario-area-brush-radius-control">
        <button
          class="icon-button"
          type="button"
          :disabled="controller.radiusPercent.value <= controller.minimumRadiusPercent"
          :aria-label="t('panel.decrease-radius', '减小快速填色笔刷')"
          :title="t('panel.decrease-radius', '减小快速填色笔刷')"
          @click="controller.adjustAreaBrushRadius?.(-1)"
        >
          <Minus :size="16" aria-hidden="true" />
        </button>
        <input
          :value="controller.radiusPercent.value"
          type="range"
          :aria-labelledby="`${controller.toolId}-radius-label`"
          :min="controller.minimumRadiusPercent"
          :max="controller.maximumRadiusPercent"
          step="1.25"
          :disabled="controller.disabled.value"
          @input="onRadiusInput"
        />
        <button
          class="icon-button"
          type="button"
          :disabled="controller.radiusPercent.value >= controller.maximumRadiusPercent"
          :aria-label="t('panel.increase-radius', '增大快速填色笔刷')"
          :title="t('panel.increase-radius', '增大快速填色笔刷')"
          @click="controller.adjustAreaBrushRadius?.(1)"
        >
          <Plus :size="16" aria-hidden="true" />
        </button>
      </span>
    </div>

    <button
      class="icon-button scenario-area-brush-close"
      type="button"
      :aria-label="t('panel.exit', '退出快速填色')"
      :title="t('panel.exit', '退出快速填色')"
      @click="$emit('close')"
    >
      <kbd>Esc</kbd>
      <X :size="17" aria-hidden="true" />
    </button>
  </aside>
</template>
