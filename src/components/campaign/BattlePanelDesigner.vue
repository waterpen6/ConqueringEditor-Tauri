<script setup lang="ts">
import {
  Flag,
  Minus,
  MoveRight,
  Plus,
  RotateCcw,
  Save,
  Trash2,
  X
} from "@lucide/vue";
import { computed, nextTick, ref, shallowRef } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useWorkspaceStore } from "../../stores/workspace";
import {
  MAX_BATTLE_MARKERS,
  appendBattlePresentationMarker,
  battlePresentationEqual,
  cloneBattlePresentation,
  removeBattlePresentationMarker,
  updateBattlePresentationMarker,
  validateBattlePresentationDraft,
  type BattlePresentationMarkerField
} from "../../features/battle-presentation/model";
import { standardCountryName } from "../../features/countries/model";
import { useLocaleStore } from "../../stores/locale";
import type {
  CanonicalBattlePresentation,
  CanonicalBattlePresentationMarker,
  CanonicalBattlePresentationMarkerList
} from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import IconButton from "../ui/IconButton.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";
import BattlePanelMapStage from "./BattlePanelMapStage.vue";

type MarkerKind = "flag" | "arrow";
type MarkerListKey = "flags" | "arrows";

const props = defineProps<{
  battle: CanonicalBattlePresentation;
  revision?: number;
  disabled: boolean;
}>();
const emit = defineEmits<{
  close: [];
  save: [battle: CanonicalBattlePresentation];
}>();

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const draft = shallowRef<CanonicalBattlePresentation>({
  ...cloneBattlePresentation(props.battle),
  panelMode: "original"
});
const markerTab = ref<MarkerKind>("flag");
const selectedMarkerIndex = ref(0);
const zoom = ref(1);
const rangeWidth = ref(568);
const rangeHeight = ref(320);

const issues = computed(() => validateBattlePresentationDraft(draft.value, props.battle));
const dirty = computed(() => !battlePresentationEqual(draft.value, props.battle));
const activeListKey = computed<MarkerListKey>(() => markerTab.value === "flag" ? "flags" : "arrows");
const activeList = computed(() => draft.value[activeListKey.value]);
const activeMarkers = computed(() => activeList.value.markers);
const listDisabled = computed(() => props.disabled || Boolean(activeList.value.editingBlockedReason));
const firstIssue = computed(() => {
  const issue = issues.value[0];
  return issue
    ? locale.t(issue.messageKey, issue.messageParams ?? {})
    : "";
});

const countryCodes = Object.freeze([
  "de", "ru", "gb", "fr", "it", "pl", "es", "yu", "ro", "gr", "bg", "hu",
  "fl", "dk", "nl", "be", "no", "tr", "pt", "se", "ch", "am", "cn", "tw",
  "ja", "au", "ca", "mx", "nk", "rk", "in", "ne"
]);
const arrowOptions = Object.freeze([
  { value: "red_01", label: "红色箭头一" },
  { value: "red_02", label: "红色箭头二" },
  { value: "red_03", label: "红色箭头三" },
  { value: "red_04", label: "红色箭头四" },
  { value: "blue_01", label: "蓝色箭头一" },
  { value: "blue_02", label: "蓝色箭头二" },
  { value: "blue_03", label: "蓝色箭头三" },
  { value: "blue_04", label: "蓝色箭头四" }
]);

function replaceDraft(value: CanonicalBattlePresentation): void {
  draft.value = value;
}

function updateAge(event: Event): void {
  draft.value = {
    ...draft.value,
    age: (event.currentTarget as HTMLInputElement).value
  };
}

function setMarkerTab(kind: MarkerKind): void {
  markerTab.value = kind;
  selectedMarkerIndex.value = 0;
}

function selectMarker(kind: MarkerKind, index: number): void {
  markerTab.value = kind;
  selectedMarkerIndex.value = index;
  void nextTick(() => {
    document.getElementById(markerRowId(kind, index))?.scrollIntoView({
      block: "nearest"
    });
  });
}

function updateMarker(
  index: number,
  field: BattlePresentationMarkerField,
  event: Event
): void {
  const value = (event.currentTarget as HTMLInputElement | HTMLSelectElement).value;
  const listKey = activeListKey.value;
  draft.value = {
    ...draft.value,
    [listKey]: updateBattlePresentationMarker(draft.value[listKey], index, field, value)
  };
}

function updateMarkerValue(
  index: number,
  field: BattlePresentationMarkerField,
  value: string
): void {
  const listKey = activeListKey.value;
  draft.value = {
    ...draft.value,
    [listKey]: updateBattlePresentationMarker(draft.value[listKey], index, field, value)
  };
}

function addMarker(): void {
  if (listDisabled.value || activeMarkers.value.length >= MAX_BATTLE_MARKERS) return;
  const listKey = activeListKey.value;
  const appended = appendBattlePresentationMarker(draft.value[listKey]);
  const markers = appended.markers.slice();
  const index = markers.length - 1;
  const marker = markers[index];
  if (!marker) return;
  markers[index] = {
    ...marker,
    name: markerTab.value === "flag" ? "de" : "red_01",
    x: draft.value.centerX ?? "1000",
    y: draft.value.centerY ?? "500",
    rotation: "0",
    scale: "1"
  };
  draft.value = { ...draft.value, [listKey]: { ...appended, markers } };
  selectedMarkerIndex.value = index;
  void nextTick(() => document.getElementById(markerRowId(markerTab.value, index))?.scrollIntoView({
    block: "nearest"
  }));
}

function removeMarker(index: number): void {
  if (listDisabled.value) return;
  const listKey = activeListKey.value;
  draft.value = {
    ...draft.value,
    [listKey]: removeBattlePresentationMarker(draft.value[listKey], index)
  };
  selectedMarkerIndex.value = Math.max(0, Math.min(index, draft.value[listKey].markers.length - 1));
}

function markerField(
  marker: CanonicalBattlePresentationMarker,
  field: BattlePresentationMarkerField,
  fallback = ""
): string {
  return marker[field] ?? fallback;
}

function markerRowId(kind: MarkerKind, index: number): string {
  return `battle-panel-${kind}-${index}`;
}

function markerTitle(marker: CanonicalBattlePresentationMarker, index: number): string {
  const name = marker.name?.trim();
  if (markerTab.value === "flag") {
    return `${standardCountryName(name ?? "") || "自定义国家"} ${index + 1}`;
  }
  return `${arrowOptions.find((entry) => entry.value === name)?.label ?? "自定义箭头"} ${index + 1}`;
}

function selectOptions(list: CanonicalBattlePresentationMarkerList): readonly string[] {
  const configured = list.markers.map((marker) => marker.name?.trim() ?? "").filter(Boolean);
  return [...new Set([...countryCodes, ...configured])];
}

function countrySelectOptions(list: CanonicalBattlePresentationMarkerList): readonly {
  value: string;
  label: string;
  description: string;
}[] {
  return selectOptions(list).map((code) => ({
    value: code,
    label: standardCountryName(code) || "自定义国家",
    description: code
  }));
}

function adjustZoom(delta: number): void {
  zoom.value = Math.max(0.55, Math.min(2, Math.round((zoom.value + delta) * 100) / 100));
}

function resetDraft(): void {
  draft.value = { ...cloneBattlePresentation(props.battle), panelMode: "original" };
  zoom.value = 1;
  rangeWidth.value = 568;
  rangeHeight.value = 320;
}

async function save(): Promise<void> {
  if (props.disabled || issues.value.length || !dirty.value) return;
  await workspace.replaceBattlePresentation(cloneBattlePresentation(draft.value));
}
useWorkspaceLeaveGuard({
  id: "campaign.battle-panel-draft", moduleId: "campaign", label: "战役面板设计",
  description: "战役面板调整尚未保存。", isBlocking: () => dirty.value,
  save, discard: resetDraft
});
async function close(): Promise<void> {
  if (dirty.value) await save();
  if (!dirty.value) emit("close");
}
</script>

<template>
  <Teleport to="body">
    <div class="battle-panel-designer-dialog" @pointerdown.self="close">
      <section
        class="battle-panel-designer-panel solid-surface"
        role="dialog"
        aria-modal="true"
        aria-labelledby="battle-panel-designer-title"
      >
        <header class="battle-panel-designer-header">
          <div>
            <h2 id="battle-panel-designer-title">原版战役面板</h2>
          </div>
          <IconButton label="关闭战役面板设计" @click="close">
            <X :size="18" aria-hidden="true" />
          </IconButton>
        </header>

        <div class="battle-panel-designer-body">
          <div class="battle-panel-designer-stage-column">
            <div class="battle-panel-designer-toolbar">
              <div>
                <strong>{{ battle.title || battle.name }}</strong>
                <span>992 × 640</span>
              </div>
              <div class="battle-panel-designer-zoom" aria-label="预览缩放">
                <IconButton label="缩小地图" :disabled="zoom <= 0.55" @click="adjustZoom(-0.08)">
                  <Minus :size="16" aria-hidden="true" />
                </IconButton>
                <button type="button" @click="zoom = 1">{{ Math.round(zoom * 100) }}%</button>
                <IconButton label="放大地图" :disabled="zoom >= 2" @click="adjustZoom(0.08)">
                  <Plus :size="16" aria-hidden="true" />
                </IconButton>
              </div>
            </div>
            <div class="battle-panel-designer-stage-wrap" data-wheel-interaction>
              <BattlePanelMapStage
                :battle="draft"
                :revision="revision"
                editable
                show-range
                :zoom="zoom"
                :range-width="rangeWidth"
                :range-height="rangeHeight"
                @update:battle="replaceDraft"
                @update:range-width="rangeWidth = $event"
                @update:range-height="rangeHeight = $event"
                @select-marker="selectMarker"
              />
            </div>
            <dl class="battle-panel-designer-coordinates">
              <div><dt>面板中心</dt><dd>{{ draft.centerX ?? "0" }}, {{ draft.centerY ?? "0" }}</dd></div>
              <div><dt>年份位置</dt><dd>{{ draft.ageX ?? "0" }}, {{ draft.ageY ?? "0" }}</dd></div>
              <div><dt>显示范围</dt><dd>{{ rangeWidth }} × {{ rangeHeight }}</dd></div>
            </dl>
          </div>

          <aside class="battle-panel-designer-inspector">
            <label class="battle-panel-designer-age-field">
              <span>年份显示</span>
              <input
                type="text"
                :value="draft.age ?? ''"
                :disabled="disabled"
                autocomplete="off"
                @input="updateAge"
              />
            </label>

            <div class="battle-panel-marker-tabs" role="tablist" aria-label="战役面板标记类型">
              <button
                type="button"
                role="tab"
                :aria-selected="markerTab === 'flag'"
                :class="{ 'is-active': markerTab === 'flag' }"
                @click="setMarkerTab('flag')"
              >
                <Flag :size="16" aria-hidden="true" />入口旗帜
                <span>{{ draft.flags.markers.length }}</span>
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="markerTab === 'arrow'"
                :class="{ 'is-active': markerTab === 'arrow' }"
                @click="setMarkerTab('arrow')"
              >
                <MoveRight :size="16" aria-hidden="true" />入口箭头
                <span>{{ draft.arrows.markers.length }}</span>
              </button>
            </div>

            <div class="battle-panel-marker-list-header">
              <div>
                <strong>{{ markerTab === "flag" ? "入口旗帜" : "入口箭头" }}</strong>
                <span>可直接在地图上拖动调整位置</span>
              </div>
              <button
                class="button button--quiet"
                type="button"
                :disabled="listDisabled || activeMarkers.length >= MAX_BATTLE_MARKERS"
                @click="addMarker"
              >
                <Plus :size="16" aria-hidden="true" />新增
              </button>
            </div>

            <p v-if="activeList.editingBlockedReason" class="battle-panel-marker-blocker" role="alert">
              {{ activeList.editingBlockedReason }}
            </p>
            <div v-else-if="activeMarkers.length" class="battle-panel-designer-marker-list">
              <article
                v-for="(marker, index) in activeMarkers"
                :id="markerRowId(markerTab, index)"
                :key="marker.sourceOrdinal ?? `new-${index}`"
                :class="{ 'is-selected': selectedMarkerIndex === index }"
                @click="selectedMarkerIndex = index"
              >
                <header>
                  <strong>{{ markerTitle(marker, index) }}</strong>
                  <IconButton
                    :label="`删除${markerTab === 'flag' ? '入口旗帜' : '入口箭头'} ${index + 1}`"
                    :disabled="listDisabled"
                    @click.stop="removeMarker(index)"
                  >
                    <Trash2 :size="15" aria-hidden="true" />
                  </IconButton>
                </header>
                <div class="battle-panel-marker-fields">
                  <label class="is-wide">
                    <span>{{ markerTab === "flag" ? "旗帜国家" : "箭头样式" }}</span>
                    <VisualResourceSelect
                      v-if="markerTab === 'flag'"
                      :model-value="markerField(marker, 'name', 'de')"
                      :options="countrySelectOptions(activeList)"
                      :ariaLabel="`旗帜国家 ${index + 1}`"
                      :disabled="listDisabled"
                      compact
                      @update:model-value="updateMarkerValue(index, 'name', $event)"
                    >
                      <template #visual="{ option, selected }">
                        <CountryFlagThumbnail
                          v-if="option"
                          :country-id="option.value"
                          alt=""
                          :eager="selected"
                          :interactive="false"
                        />
                        <Flag v-else :size="16" aria-hidden="true" />
                      </template>
                    </VisualResourceSelect>
                    <select
                      v-else
                      :value="markerField(marker, 'name', 'red_01')"
                      :disabled="listDisabled"
                      @change="updateMarker(index, 'name', $event)"
                    >
                      <option v-for="option in arrowOptions" :key="option.value" :value="option.value">
                        {{ option.label }}
                      </option>
                    </select>
                  </label>
                  <label><span>地图 X</span><input type="number" step="1" :value="markerField(marker, 'x')" :disabled="listDisabled" @input="updateMarker(index, 'x', $event)" /></label>
                  <label><span>地图 Y</span><input type="number" step="1" :value="markerField(marker, 'y')" :disabled="listDisabled" @input="updateMarker(index, 'y', $event)" /></label>
                  <label><span>显示大小</span><input type="number" min="0.35" max="3" step="0.1" :value="markerField(marker, 'scale', '1')" :disabled="listDisabled" @input="updateMarker(index, 'scale', $event)" /></label>
                  <label><span>旋转角度</span><input type="number" step="1" :value="markerField(marker, 'rotation', '0')" :disabled="listDisabled" @input="updateMarker(index, 'rotation', $event)" /></label>
                </div>
              </article>
            </div>
            <p v-else class="battle-panel-designer-empty">
              当前没有{{ markerTab === "flag" ? "入口旗帜" : "入口箭头" }}
            </p>
          </aside>
        </div>

        <footer class="battle-panel-designer-footer">
          <p :class="{ 'is-error': Boolean(firstIssue) }" aria-live="polite">
            {{ firstIssue || (dirty ? "面板调整尚未保存" : "面板数据未修改") }}
          </p>
          <div>
            <button class="button button--quiet" type="button" :disabled="disabled || !dirty" @click="resetDraft">
              <RotateCcw :size="16" aria-hidden="true" />重置
            </button>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
