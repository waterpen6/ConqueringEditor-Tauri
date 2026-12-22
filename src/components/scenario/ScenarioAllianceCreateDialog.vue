<script setup lang="ts">
import { Check, Plus, Shield, X } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import {
  countryDisplayName,
  SCENARIO_FACTION_CODES
} from "../../features/countries/model";
import { scenarioArmyBaseHex } from "../../rendering/scenario-visuals";
import { customAllianceCode } from "../../features/countries/alliance";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalScenario } from "../../types/contracts";

const props = defineProps<{
  scenario: CanonicalScenario;
  countryId: string;
  allowCountrySelection?: boolean;
  disabled: boolean;
}>();

const emit = defineEmits<{
  close: [];
  confirm: [alliance: string, countryId: string];
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const dialog = ref<HTMLElement | null>(null);
const selectedAlliance = ref("");
const customColor = ref("#ffffff");
const selectedCountryId = ref(props.countryId);
watch(() => props.countryId, (id) => { selectedCountryId.value = id; });
const duplicateColor = computed(() => props.scenario.countries.some(
  (candidate) => candidate.alliance === selectedAlliance.value
));
const country = computed(() => props.scenario.countries.find(
  (candidate) => candidate.id === selectedCountryId.value
) ?? null);
const options = computed(() => {
  const used = new Set(props.scenario.countries.map((candidate) => candidate.alliance));
  return SCENARIO_FACTION_CODES
    .filter((code) => !used.has(code))
    .map((code) => ({ code, color: allianceBaseColor(code) }));
});
const localizedError = computed(() => workspace.countryEditMessage
  ? locale.localizeMessage(workspace.countryEditMessage)
  : workspace.countryEditError
);
const { trapFocus } = useDialogFocus(dialog, () =>
  dialog.value?.querySelector<HTMLButtonElement>("[data-alliance-option][aria-checked='true']")
  ?? null
);

watch(
  options,
  (available) => {
    if (!selectedAlliance.value) {
      selectedAlliance.value = available[0]?.code ?? customAllianceCode("#ffffff");
      customColor.value = available[0]?.color ?? "#ffffff";
    }
  },
  { immediate: true }
);

function allianceBaseColor(alliance: string): string {
  const color = scenarioArmyBaseHex({ alliance });
  return `#${color.toString(16).padStart(6, "0")}`;
}

function countryName(): string {
  return country.value ? countryDisplayName(country.value, country.value.id) : props.countryId;
}

function selectExistingAlliance(code: string, color: string): void {
  selectedAlliance.value = code;
  customColor.value = color;
}

function selectCustomAlliance(event: Event): void {
  const value = (event.currentTarget as HTMLInputElement).value;
  customColor.value = value;
  selectedAlliance.value = customAllianceCode(value);
}

function requestClose(): void {
  if (!props.disabled) emit("close");
}

function confirm(): void {
  if (!props.disabled && country.value && selectedAlliance.value && !duplicateColor.value) {
    emit("confirm", selectedAlliance.value, country.value.id);
  }
}
</script>

<template>
  <Teleport to="body">
    <div class="scenario-alliance-create-backdrop" @click.self="requestClose">
      <section
        ref="dialog"
        class="scenario-alliance-create-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="scenario-alliance-create-title"
        aria-describedby="scenario-alliance-create-description"
        :aria-busy="disabled"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="requestClose"
      >
        <header class="scenario-alliance-create-dialog__header">
          <div class="scenario-alliance-create-dialog__heading">
            <span class="scenario-alliance-create-dialog__mark" aria-hidden="true">
              <Shield :size="20" />
            </span>
            <div>
              <p class="eyebrow">地图阵营</p>
              <h2 id="scenario-alliance-create-title">新增阵营</h2>
              <p id="scenario-alliance-create-description">
                {{ countryName() }} 将转入新阵营；可选颜色与地图中的阵营底座严格一致。
              </p>
            </div>
          </div>
          <button
            class="icon-button"
            type="button"
            data-tooltip-disabled="true"
            :disabled="disabled"
            aria-label="关闭新增阵营"
            @click="requestClose"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <div class="scenario-alliance-create-dialog__body">
          <label v-if="allowCountrySelection" class="scenario-alliance-country">
            <span>加入新阵营的国家</span>
            <select v-model="selectedCountryId" :disabled="disabled">
              <option v-for="candidate in scenario.countries" :key="candidate.id" :value="candidate.id">{{ countryDisplayName(candidate, candidate.id) }}</option>
            </select>
          </label>
          <label class="scenario-alliance-custom-color">
            <span>
              <strong>调色盘</strong>
              <small>{{ customColor.toUpperCase() }}</small>
            </span>
            <input
              type="color"
              :value="customColor"
              :disabled="disabled"
              aria-label="选择阵营颜色"
              @input="selectCustomAlliance"
            />
          </label>
          <div class="scenario-alliance-create-dialog__section-heading">
            <strong>阵营底座颜色</strong>
            <span>{{ options.length }} 种可用</span>
          </div>
          <div
            v-if="options.length"
            class="scenario-alliance-create-options"
            role="radiogroup"
            aria-label="选择阵营底座颜色"
          >
            <button
              v-for="option in options"
              :key="option.code"
              class="scenario-alliance-create-option"
              :class="{ 'is-selected': selectedAlliance === option.code }"
              type="button"
              role="radio"
              data-alliance-option
              :aria-checked="selectedAlliance === option.code"
              :aria-label="`阵营 ${option.code.toUpperCase()}，底座颜色 ${option.color}`"
              :disabled="disabled"
              @click="selectExistingAlliance(option.code, option.color)"
            >
              <span class="scenario-alliance-create-option__swatch" :style="{ backgroundColor: option.color }">
                <Check v-if="selectedAlliance === option.code" :size="17" aria-hidden="true" />
              </span>
              <strong>阵营 {{ option.code.toUpperCase() }}</strong>
            </button>
          </div>
          <p v-else class="scenario-alliance-create-dialog__empty" role="status">
            预设颜色已用完。
          </p>
          <p v-if="duplicateColor" class="scenario-alliance-create-dialog__error" role="alert">该颜色的阵营已存在，请选择其他颜色。</p>
          <p v-if="localizedError" class="scenario-alliance-create-dialog__error" role="alert">
            {{ localizedError }}
          </p>
        </div>

        <footer class="scenario-alliance-create-dialog__actions">
          <button class="button button--quiet" type="button" :disabled="disabled" @click="requestClose">
            取消
          </button>
          <button
            class="button button--primary"
            type="button"
            :disabled="disabled || !selectedAlliance || !country || duplicateColor"
            @click="confirm"
          >
            <Plus :size="17" aria-hidden="true" />新增阵营
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.scenario-alliance-create-backdrop {
  position: fixed;
  z-index: 270;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 20px;
  background: var(--overlay-backdrop);
}

.scenario-alliance-create-dialog {
  width: min(620px, 100%);
  max-height: min(720px, calc(100dvh - 40px));
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  overflow: hidden;
  border-radius: 8px;
  box-shadow: var(--shadow-modal);
}

.scenario-alliance-create-dialog__header {
  min-width: 0;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding: 17px 18px;
  border-bottom: 1px solid var(--border-subtle);
}

.scenario-alliance-create-dialog__heading {
  min-width: 0;
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.scenario-alliance-create-dialog__heading > div {
  min-width: 0;
}

.scenario-alliance-create-dialog__mark {
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-inset);
  color: var(--accent-strong);
}

.scenario-alliance-create-dialog__header h2 {
  margin: 2px 0 4px;
  font-size: 1.0625rem;
  letter-spacing: 0;
}

.scenario-alliance-create-dialog__header p:last-child {
  max-width: 460px;
  color: var(--text-secondary);
  font-size: 0.75rem;
  line-height: 1.55;
}

.scenario-alliance-create-dialog__header .icon-button {
  width: 44px;
  height: 44px;
  flex: 0 0 44px;
}

.scenario-alliance-create-dialog__body {
  min-height: 0;
  overflow: auto;
  padding: 16px 18px;
  scrollbar-gutter: stable;
}

.scenario-alliance-create-dialog__section-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
  font-size: 0.75rem;
}

.scenario-alliance-custom-color {
  min-width: 0;
  min-height: 58px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  margin-bottom: 14px;
  padding: 8px 10px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  background: var(--surface-raised);
}

.scenario-alliance-country {
  display: grid;
  gap: 6px;
  margin-bottom: 14px;
  font-size: 0.75rem;
}

.scenario-alliance-country select {
  width: 100%;
  min-width: 0;
  min-height: 40px;
  color: var(--text-primary);
  background: var(--surface-raised);
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
}

.scenario-alliance-custom-color > span {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.scenario-alliance-custom-color strong {
  font-size: 0.75rem;
}

.scenario-alliance-custom-color small {
  color: var(--text-muted);
  font-size: 0.625rem;
  line-height: 1.4;
}

.scenario-alliance-custom-color input {
  width: 54px;
  height: 36px;
  flex: 0 0 54px;
  padding: 2px;
  border: 1px solid var(--border-strong);
  border-radius: 5px;
  background: var(--surface-solid);
}

.scenario-alliance-create-dialog__section-heading span {
  color: var(--text-muted);
  font-size: 0.6875rem;
}

.scenario-alliance-create-options {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}

.scenario-alliance-create-option {
  min-width: 0;
  min-height: 72px;
  display: grid;
  grid-template-columns: 34px minmax(0, 1fr);
  align-items: center;
  gap: 9px;
  padding: 9px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  background: var(--surface-raised);
  color: var(--text-secondary);
  text-align: left;
  cursor: pointer;
  transition: border-color 180ms ease, background-color 180ms ease, color 180ms ease;
}

.scenario-alliance-create-option:hover:not(:disabled),
.scenario-alliance-create-option.is-selected {
  border-color: color-mix(in srgb, var(--accent) 48%, var(--border-strong));
  background: var(--accent-soft);
  color: var(--text-primary);
}

.scenario-alliance-create-option:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.scenario-alliance-create-option__swatch {
  width: 34px;
  height: 34px;
  display: grid;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--text-primary) 38%, var(--border-strong));
  border-radius: 5px;
  color: rgb(8 11 15 / 84%);
  box-shadow:
    inset 0 0 0 1px rgb(255 255 255 / 18%),
    0 1px 2px rgb(0 0 0 / 20%);
}

.scenario-alliance-create-option strong {
  min-width: 0;
  overflow: hidden;
  font-size: 0.75rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.scenario-alliance-create-dialog__empty,
.scenario-alliance-create-dialog__error {
  margin: 0;
  padding: 12px;
  border-radius: 6px;
  font-size: 0.75rem;
  line-height: 1.5;
}

.scenario-alliance-create-dialog__empty {
  background: var(--surface-inset);
  color: var(--text-muted);
}

.scenario-alliance-create-dialog__error {
  margin-top: 12px;
  background: color-mix(in srgb, var(--danger) 12%, var(--surface-raised));
  color: var(--danger);
}

.scenario-alliance-create-dialog__actions {
  min-height: 68px;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 18px;
  border-top: 1px solid var(--border-subtle);
}

.scenario-alliance-create-dialog__actions .button {
  min-height: 44px;
}

@media (max-width: 620px) {
  .scenario-alliance-create-backdrop {
    padding: 8px;
  }

  .scenario-alliance-create-dialog {
    max-height: calc(100dvh - 16px);
  }

  .scenario-alliance-create-dialog__header,
  .scenario-alliance-create-dialog__body,
  .scenario-alliance-create-dialog__actions {
    padding-right: 12px;
    padding-left: 12px;
  }

  .scenario-alliance-create-options {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (prefers-reduced-motion: reduce) {
  .scenario-alliance-create-option {
    transition: none;
  }
}
</style>
