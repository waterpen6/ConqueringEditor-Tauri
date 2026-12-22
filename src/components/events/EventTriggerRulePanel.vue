<script setup lang="ts">
import { ChevronDown, Plus, X } from "@lucide/vue";
import { computed, nextTick, reactive, ref, watch, type DeepReadonly } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import type {
  CanonicalEventDefinition,
  CanonicalEventTriggerRules,
  CanonicalScenarioCountry,
  EventLifecyclePhase,
  EventTriggerMode
} from "../../types/contracts";
import { countryDisplayName } from "../../features/countries/model";
import { eventDisplayName, eventPrerequisiteId, eventUsesOpeningTrigger } from "../../event-nodes";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import CountryPickerGrid from "../ui/CountryPickerGrid.vue";
import HelpTip from "../ui/HelpTip.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

interface TriggerDraft {
  mode: EventTriggerMode;
  round: string;
  rounds: string;
  chance: string;
  period: string;
  randomStart: string;
  randomEnd: string;
  sustainTurns: string;
  country: string;
  phase: EventLifecyclePhase | "";
  area: string;
  sourceCountry: string;
  targetCountry: string;
  eventId: string;
  choiceId: string;
  army: string;
}

interface TriggerValidation {
  rules: CanonicalEventTriggerRules | null;
  error: string;
}

type TriggerValueField = Exclude<keyof TriggerDraft, "mode" | "phase">;

const props = defineProps<{
  event: DeepReadonly<CanonicalEventDefinition>;
  disabled?: boolean;
  supported?: boolean;
  busy?: boolean;
  countries?: readonly CanonicalScenarioCountry[];
  events?: DeepReadonly<CanonicalEventDefinition[]>;
  persist: (rules: CanonicalEventTriggerRules) => Promise<void>;
}>();
defineEmits<{ apply: [rules: CanonicalEventTriggerRules] }>();
const initialDraft = ref("");
const draft = reactive<TriggerDraft>(emptyDraft());
const countryPickerOpen = ref(false);
let submittedDraft: string | null = null;
let submittedEventId: string | undefined;

const scheduleModes: ReadonlyArray<{ value: EventTriggerMode; label: string }> = [
  { value: "conditions", label: "不限时间，满足条件时" },
  { value: "opening", label: "游戏开局时" },
  { value: "exact", label: "到指定回合时" },
  { value: "rounds", label: "在多个指定回合" },
  { value: "periodic", label: "每隔几个回合" },
  { value: "random", label: "在范围内随机选一个回合" },
  { value: "lifecycle", label: "发生指定游戏事件时" }
];
const lifecyclePhases: ReadonlyArray<{ value: EventLifecyclePhase; label: string }> = [
  { value: "roundStart", label: "全局回合开始" },
  { value: "countryTurnStart", label: "国家回合开始" },
  { value: "countryTurnEnd", label: "国家回合结束" },
  { value: "territoryChanged", label: "地块归属改变" },
  { value: "countryDefeated", label: "国家战败" },
  { value: "unitSpawned", label: "部队生成" },
  { value: "unitRemoved", label: "部队移除" },
  { value: "combatResolved", label: "战斗结算" },
  { value: "constructionChanged", label: "建筑改变" },
  { value: "eventResolved", label: "事件完成" }
];
const lifecycleFilters: Readonly<Record<EventLifecyclePhase, readonly TriggerValueField[]>> = {
  roundStart: [],
  countryTurnStart: [],
  countryTurnEnd: [],
  territoryChanged: ["area", "sourceCountry", "targetCountry"],
  countryDefeated: ["targetCountry"],
  unitSpawned: ["area", "targetCountry", "army"],
  unitRemoved: ["area", "targetCountry", "army"],
  combatResolved: ["area", "sourceCountry", "targetCountry"],
  constructionChanged: ["area"],
  eventResolved: ["eventId", "choiceId"]
};
const validation = computed<TriggerValidation>(() => validateDraft(draft));
const dirty = computed(() => JSON.stringify(draft) !== initialDraft.value);
const submitDisabled = computed(
  () => props.disabled || props.busy || !props.supported || !dirty.value || !validation.value.rules
);
const countryOptions = computed(() => (props.countries ?? []).map((country) => ({
  id: country.id,
  label: countryDisplayName(country, "未命名国家")
})));
const selectedCountry = computed(() => (props.countries ?? []).find((country) => country.id === draft.country) ?? null);
const eventOptions = computed(() => (props.events ?? []).flatMap((event, index) => {
  const id = event.attributes.id?.trim() ?? "";
  return id && id !== props.event.attributes.id?.trim()
    ? [{ id, label: eventDisplayName(event, `事件 ${index + 1}`) }]
    : [];
}));
const choiceOptions = computed(() => (props.events ?? [])
  .find((event) => event.attributes.id?.trim() === draft.eventId)
  ?.choices.flatMap((choice, index) => {
    const id = choice.attributes.id?.trim() ?? "";
    return id ? [{ id, label: choice.attributes.text?.trim() || choice.attributes.name?.trim() || `选项 ${index + 1}` }] : [];
  }) ?? []);
const roundValues = computed(() => draft.rounds.split(/[\s,;，；]+/u).filter(Boolean));

useWorkspaceLeaveGuard({
  id: "events.trigger-rule-draft",
  moduleId: "events",
  label: "触发条件",
  labelKey: "events.unsaved.trigger.title",
  description: "Trigger rule changes have not been applied to the event working copy.",
  descriptionKey: "events.unsaved.trigger.description",
  isBlocking: () => dirty.value,
  canSave: () => !submitDisabled.value,
  savePriority: -10,
  save: applyRules,
  discard: resetDraft
});

watch(() => JSON.stringify([
  props.event.attributes.id,
  props.event.triggerAttributes,
  ["round", "rounds", "chance", "period", "randomStart", "randomEnd"]
    .map(key => props.event.attributes[key])
]), resetDraft, { immediate: true });

watch(() => props.event.attributes.type, () => {
  
  if (!dirty.value) resetDraft();
});

function emptyDraft(): TriggerDraft {
  return {
    mode: "conditions",
    round: "",
    rounds: "",
    chance: "100",
    period: "",
    randomStart: "",
    randomEnd: "",
    sustainTurns: "1",
    country: "",
    phase: "",
    area: "",
    sourceCountry: "",
    targetCountry: "",
    eventId: "",
    choiceId: "",
    army: ""
  };
}

function resetDraft(): void {
  const pendingInput = submittedDraft !== null && props.event.attributes.id === submittedEventId
    && JSON.stringify(draft) !== submittedDraft
    ? { ...draft } : null;
  const trigger = props.event.triggerAttributes;
  Object.assign(draft, {
    mode: inferMode(),
    round: normalizeOptional(effectiveValue("round")),
    rounds: effectiveValue("rounds"),
    chance: effectiveValue("chance") || "100",
    period: normalizeOptional(effectiveValue("period"), "0"),
    randomStart: normalizeOptional(effectiveValue("randomStart")),
    randomEnd: normalizeOptional(effectiveValue("randomEnd")),
    sustainTurns: trigger.sustainTurns || "1",
    country: trigger.country ?? "",
    phase: trigger.phase ?? "",
    area: trigger.area ?? "",
    sourceCountry: trigger.sourceCountry ?? "",
    targetCountry: trigger.targetCountry ?? "",
    eventId: trigger.eventId ?? "",
    choiceId: trigger.choiceId ?? "",
    army: trigger.army ?? ""
  });
  initialDraft.value = JSON.stringify(draft);
  if (pendingInput) Object.assign(draft, pendingInput);
}

function inferMode(): EventTriggerMode {
  const explicit = props.event.triggerAttributes.mode as EventTriggerMode | undefined;
  if (scheduleModes.some((mode) => mode.value === explicit)) return explicit!;
  if (props.event.triggerAttributes.phase) return "lifecycle";
  if (eventUsesOpeningTrigger(props.event)) return "opening";
  if (active(effectiveValue("randomStart"), "-1") || active(effectiveValue("randomEnd"), "-1")) return "random";
  if (active(effectiveValue("period"), "0")) return "periodic";
  if (effectiveValue("rounds").trim()) return "rounds";
  if (active(effectiveValue("round"), "-1")) return "exact";
  return "conditions";
}

function effectiveValue(name: string): string {
  return props.event.triggerAttributes[name] ?? props.event.attributes[name] ?? "";
}

function normalizeOptional(value: string, disabled = "-1"): string {
  return value.trim() === disabled ? "" : value;
}

function active(value: string, disabled: string): boolean {
  return Boolean(value.trim() && value.trim() !== disabled);
}

function validateDraft(value: TriggerDraft): TriggerValidation {
  try {
    let round: number | null = null;
    let rounds: number[] | null = null;
    let period: number | null = null;
    let randomStart: number | null = null;
    let randomEnd: number | null = null;
    if (value.mode === "opening") round = 0;
    if (value.mode === "exact") round = requiredInteger(value.round, "指定回合", 1, 2_147_483_647);
    if (value.mode === "rounds") {
      rounds = optionalRounds(value.rounds);
      if (!rounds?.length) throw new Error("回合集合至少需要一个回合。");
    }
    if (value.mode === "periodic") {
      round = requiredInteger(value.round, "周期起始回合", 1, 2_147_483_647);
      period = requiredInteger(value.period, "周期", 1, 2_147_483_647);
    }
    if (value.mode === "random") {
      randomStart = requiredInteger(value.randomStart, "随机起始回合", 1, 2_147_483_647);
      randomEnd = requiredInteger(value.randomEnd, "随机结束回合", 1, 2_147_483_647);
      if (randomEnd < randomStart) throw new Error("随机结束回合不能小于起始回合。");
    }
    if (value.mode === "conditions" && !props.event.conditions.length
        && !eventPrerequisiteId(props.event) && !value.country.trim()) {
      throw new Error("请添加至少一项条件，或指定当前国家、前置事件。");
    }
    if (value.mode === "lifecycle" && !value.phase) throw new Error("请选择要等待发生的游戏事件。");
    if (value.mode === "lifecycle" && value.phase) {
      const allowed = lifecycleFilters[value.phase];
      for (const field of ["area", "sourceCountry", "targetCountry", "eventId", "choiceId", "army"] as const) {
        if (value[field].trim() && !allowed.includes(field)) {
          throw new Error(`${field} 不能用于当前游戏事件。`);
        }
      }
      if (value.choiceId.trim() && !value.eventId.trim()) {
        throw new Error("按选项过滤时必须同时指定事件 ID。");
      }
    }
    const sustainTurns = optionalInteger(value.sustainTurns, "持续满足", 1, 999);
    if ((sustainTurns ?? 1) > 1 && !["conditions", "periodic"].includes(value.mode)) {
      throw new Error("只有不限时间或每隔几个回合时，才能要求条件连续满足多个回合。");
    }
    const country = checkedText(value.country, "限定国家", 15);
    return {
      rules: {
        mode: value.mode,
        round,
        rounds,
        chance: optionalInteger(value.chance, "触发概率", 1, 100),
        period,
        randomStart,
        randomEnd,
        sustainTurns,
        country,
        phase: value.mode === "lifecycle" ? value.phase || null : null,
        area: value.mode === "lifecycle" ? optionalInteger(value.area, "地块", 0, 2_147_483_647) : null,
        sourceCountry: value.mode === "lifecycle" ? checkedText(value.sourceCountry, "来源国家", 15) : null,
        targetCountry: value.mode === "lifecycle" ? checkedText(value.targetCountry, "目标国家", 15) : null,
        eventId: value.mode === "lifecycle" ? checkedText(value.eventId, "事件 ID", 63) : null,
        choiceId: value.mode === "lifecycle" ? checkedText(value.choiceId, "选项 ID", 63) : null,
        army: value.mode === "lifecycle" ? checkedText(value.army, "兵种", 63) : null
      },
      error: ""
    };
  } catch (error) {
    return { rules: null, error: error instanceof Error ? error.message : String(error) };
  }
}

function checkedText(raw: string, label: string, maximumBytes = 128): string | null {
  const value = raw.trim();
  if (!value) return null;
  if (/\p{Cc}/u.test(value) || new TextEncoder().encode(value).length > maximumBytes) {
    throw new Error(`${label}超出长度或包含控制字符。`);
  }
  return value;
}

function requiredInteger(raw: string, label: string, minimum: number, maximum: number): number {
  const value = optionalInteger(raw, label, minimum, maximum);
  if (value === null) throw new Error(`${label}不能为空。`);
  return value;
}

function optionalInteger(raw: string, label: string, minimum: number, maximum: number): number | null {
  const value = raw.trim();
  if (!value) return null;
  if (!/^-?\d+$/u.test(value)) throw new Error(`${label}必须是整数。`);
  const parsed = Number(value);
  if (!Number.isSafeInteger(parsed) || parsed < minimum || parsed > maximum) {
    throw new Error(`${label}必须位于 ${minimum} 到 ${maximum} 之间。`);
  }
  return parsed;
}

function optionalRounds(raw: string): number[] | null {
  const value = raw.trim();
  if (!value) return null;
  const values = value.split(/[\s,;，；]+/u).filter(Boolean)
    .map((part) => requiredInteger(part, "指定回合集合", 1, 2_147_483_647));
  if (values.length > 1_024) throw new Error("指定回合集合最多包含 1024 项。");
  if (values.some((item, index) => index > 0 && item <= values[index - 1]!)) {
    throw new Error("指定回合必须严格递增且不能重复。");
  }
  return values;
}

function setMode(mode: EventTriggerMode): void {
  draft.mode = mode;
  draft.round = mode === "opening" ? "0" : (["exact", "periodic"].includes(mode) ? draft.round || "1" : "");
  draft.rounds = mode === "rounds" ? draft.rounds : "";
  draft.period = mode === "periodic" ? draft.period || "1" : "";
  draft.randomStart = mode === "random" ? draft.randomStart || "1" : "";
  draft.randomEnd = mode === "random" ? draft.randomEnd || draft.randomStart : "";
  draft.sustainTurns = ["conditions", "periodic"].includes(mode) ? draft.sustainTurns || "1" : "1";
  if (mode !== "lifecycle") {
    draft.phase = "";
    draft.area = "";
    draft.sourceCountry = "";
    draft.targetCountry = "";
    draft.eventId = "";
    draft.choiceId = "";
    draft.army = "";
  }
}

function selectMode(event: Event): void {
  setMode((event.target as HTMLSelectElement).value as EventTriggerMode);
}

function setNumber(field: TriggerValueField, value: string): void {
  draft[field] = value;
}

function addRound(): void {
  const values = roundValues.value.map(Number).filter(Number.isFinite);
  const next = values.length ? Math.max(...values) + 1 : 1;
  draft.rounds = [...values, next].sort((left, right) => left - right).join(",");
}

function removeRound(index: number): void {
  draft.rounds = roundValues.value.filter((_, candidate) => candidate !== index).join(",");
}

function chooseCountry(value: string): void {
  draft.country = value;
  countryPickerOpen.value = false;
}

function lifecycleAllows(field: TriggerValueField): boolean {
  return Boolean(draft.phase && lifecycleFilters[draft.phase].includes(field));
}

function setLifecyclePhase(event: Event): void {
  draft.phase = (event.target as HTMLSelectElement).value as EventLifecyclePhase | "";
  for (const field of ["area", "sourceCountry", "targetCountry", "eventId", "choiceId", "army"] as const) {
    if (!lifecycleAllows(field)) draft[field] = "";
  }
}

function setLifecycleEvent(event: Event): void {
  draft.eventId = (event.target as HTMLSelectElement).value;
  if (!choiceOptions.value.some((choice) => choice.id === draft.choiceId)) draft.choiceId = "";
}

async function applyRules(): Promise<boolean> {
  if (!dirty.value) return true;
  if (!validation.value.rules || submitDisabled.value) return false;
  const previousBaseline = initialDraft.value;
  submittedDraft = JSON.stringify(draft);
  submittedEventId = props.event.attributes.id;
  try {
    await props.persist(validation.value.rules);
    await nextTick();
    return !dirty.value || initialDraft.value !== previousBaseline;
  } finally {
    submittedDraft = null;
    submittedEventId = undefined;
  }
}
</script>

<template>
  <form class="event-trigger-panel" :aria-busy="busy" @submit.prevent="applyRules">
    <div class="event-trigger-grid">
      <label class="field event-trigger-when">
        <span class="event-field-label">时间或游戏事件<HelpTip floating text="这里的时间、游戏事件和国家限制始终需要满足。下方的“全部满足 / 至少满足一项”只作用于具体条件；游戏事件表示一次发生的事情，不等于持续状态。" /></span>
        <select :value="draft.mode" :disabled="disabled || !supported" @change="selectMode">
          <option v-for="mode in scheduleModes" :key="mode.value" :value="mode.value" :disabled="mode.value === 'opening' && Boolean(eventPrerequisiteId(event))">{{ mode.label }}</option>
        </select>
      </label>
      <div v-if="draft.mode === 'exact' || draft.mode === 'periodic'" class="field"><span>{{ draft.mode === "periodic" ? "周期起始回合" : "指定回合" }}</span><SmartNumberControl :model-value="draft.round" :min="1" :max="2147483647" :step="1" :disabled="disabled || !supported" @update="setNumber('round', $event)" /></div>
      <div v-if="draft.mode === 'rounds'" class="field event-trigger-rounds"><span>指定回合集合</span><input v-model="draft.rounds" class="event-round-input" type="text" inputmode="numeric" autocomplete="off" placeholder="如 2,4,6" :disabled="disabled || !supported" /><div class="event-round-chips"><button v-for="(round, index) in roundValues" :key="`${round}-${index}`" type="button" :disabled="disabled || !supported" :aria-label="`移除第 ${round} 回合`" @click="removeRound(index)">{{ round }}<X :size="13" /></button><button class="event-round-add" type="button" :disabled="disabled || !supported" @click="addRound"><Plus :size="14" />添加</button></div></div>
      <div v-if="draft.mode === 'periodic'" class="field"><span>间隔回合</span><SmartNumberControl :model-value="draft.period" :min="1" :max="2147483647" :step="1" :disabled="disabled || !supported" @update="setNumber('period', $event)" /></div>
      <div v-if="draft.mode === 'random'" class="field"><span>随机起始回合</span><SmartNumberControl :model-value="draft.randomStart" :min="1" :max="2147483647" :step="1" :disabled="disabled || !supported" @update="setNumber('randomStart', $event)" /></div>
      <div v-if="draft.mode === 'random'" class="field"><span>随机结束回合</span><SmartNumberControl :model-value="draft.randomEnd" :min="1" :max="2147483647" :step="1" :disabled="disabled || !supported" @update="setNumber('randomEnd', $event)" /></div>
      <label v-if="draft.mode === 'lifecycle'" class="field"><span>发生的游戏事件</span><select :value="draft.phase" :disabled="disabled || !supported" @change="setLifecyclePhase"><option value="">请选择游戏事件</option><option v-for="phase in lifecyclePhases" :key="phase.value" :value="phase.value">{{ phase.label }}</option></select></label>
      <div v-if="draft.mode === 'lifecycle' && lifecycleAllows('area')" class="field"><span>地块过滤</span><SmartNumberControl :model-value="draft.area" :min="0" :max="2147483647" :step="1" optional empty-label="不限地块" :disabled="disabled || !supported" @update="setNumber('area', $event)" /></div>
      <label v-if="draft.mode === 'lifecycle' && lifecycleAllows('sourceCountry')" class="field"><span>来源国家</span><select v-model="draft.sourceCountry" :disabled="disabled || !supported"><option value="">不限定</option><option v-for="country in countryOptions" :key="country.id" :value="country.id">{{ country.label }}</option></select></label>
      <label v-if="draft.mode === 'lifecycle' && lifecycleAllows('targetCountry')" class="field"><span>目标国家</span><select v-model="draft.targetCountry" :disabled="disabled || !supported"><option value="">不限定</option><option v-for="country in countryOptions" :key="country.id" :value="country.id">{{ country.label }}</option></select></label>
      <label v-if="draft.mode === 'lifecycle' && lifecycleAllows('eventId')" class="field"><span>事件</span><select :value="draft.eventId" :disabled="disabled || !supported" @change="setLifecycleEvent"><option value="">不限定</option><option v-for="option in eventOptions" :key="option.id" :value="option.id">{{ option.label }}</option></select></label>
      <label v-if="draft.mode === 'lifecycle' && lifecycleAllows('choiceId')" class="field"><span>选项</span><select v-model="draft.choiceId" :disabled="disabled || !supported || !draft.eventId"><option value="">不限定</option><option v-for="option in choiceOptions" :key="option.id" :value="option.id">{{ option.label }}</option></select></label>
      <label v-if="draft.mode === 'lifecycle' && lifecycleAllows('army')" class="field"><span>兵种</span><input v-model="draft.army" type="text" :disabled="disabled || !supported" /></label>
      <div class="field"><span>触发概率</span><SmartNumberControl :model-value="draft.chance" :min="1" :max="100" :step="1" value-suffix="%" :disabled="disabled || !supported" @update="setNumber('chance', $event)" /></div>
      <div v-if="draft.mode === 'conditions' || draft.mode === 'periodic'" class="field"><span>条件连续满足</span><SmartNumberControl :model-value="draft.sustainTurns" :min="1" :max="999" :step="1" value-suffix=" 回合" :disabled="disabled || !supported" @update="setNumber('sustainTurns', $event)" /></div>
      <div class="field"><span>限定当前国家</span><button class="visual-select" type="button" :disabled="disabled || !supported" @click="countryPickerOpen = true"><CountryFlagThumbnail v-if="selectedCountry" :country-id="selectedCountry.id" /><span v-else class="visual-select-empty">全部</span><strong>{{ selectedCountry ? countryDisplayName(selectedCountry, "未命名国家") : "不限定" }}</strong><ChevronDown :size="17" /></button></div>
    </div>

    <footer class="event-trigger-footer">
      <p v-if="validation.error" class="event-trigger-error" role="alert">{{ validation.error }}</p>
      <p v-else-if="!supported" class="event-trigger-note" role="status">当前剧本的时间与游戏事件限制仅可查看。</p>
    </footer>
  </form>
  <CountryPickerGrid v-if="countryPickerOpen" :model-value="draft.country" :options="countryOptions" allow-empty title="限定当前国家" :disabled="disabled || !supported" @close="countryPickerOpen = false" @confirm="chooseCountry" />
</template>

<style scoped>
.event-trigger-panel { margin-top: 0; padding-top: 0; border-bottom: 0; }
.event-trigger-grid { margin-top: 0; grid-template-columns: repeat(auto-fit, minmax(min(100%, 240px), 1fr)); gap: 14px 16px; }
.event-trigger-when { grid-column: 1 / -1; }
.event-trigger-when select { width: 100%; min-width: 0; }
.event-round-input { width: 100%; min-height: 38px; padding: 0 10px; border: 1px solid var(--border-subtle); border-radius: 7px; color: var(--text-primary); background: var(--surface-solid); font: inherit; }
.event-round-input:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.event-round-chips { min-height: 40px; display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.event-round-chips button { min-height: 32px; display: inline-flex; align-items: center; gap: 4px; padding: 0 9px; border: 1px solid var(--border-subtle); border-radius: 6px; color: var(--text-primary); background: var(--surface-raised); cursor: pointer; }
.event-round-chips button:hover:not(:disabled) { border-color: var(--accent); }
.event-round-chips .event-round-add { border-style: dashed; color: var(--text-secondary); }
.visual-select-empty { width: 42px; height: 30px; display: grid; place-items: center; border: 1px dashed var(--border-subtle); border-radius: 5px; color: var(--text-muted); font-size: 0.68rem; }
.event-trigger-panel :deep(.smart-number) { grid-template-columns: 38px minmax(84px, 1fr) 38px; gap: 7px; }
.event-trigger-panel :deep(.smart-number > button) { width: 38px; height: 38px; border-color: var(--border-strong); background: var(--surface-solid); }
</style>
