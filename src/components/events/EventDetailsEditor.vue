<script setup lang="ts">
import {
  BellRing,
  ArrowLeft,
  ArrowRight,
  Eye,
  FolderPlus,
  GitBranch,
  ImagePlus,
  ListChecks,
  LockKeyhole,
  Pencil,
  Plus,
  Swords,
  Trash2
} from "@lucide/vue";
import { computed, nextTick, ref, watch } from "vue";
import HelpTip from "../ui/HelpTip.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ToggleSwitch from "../ui/ToggleSwitch.vue";
import { useEventLocalization } from "../../composables/use-event-localization";
import {
  eventDisplayName,
  eventPrerequisiteId,
  inferEventRoutingType,
  isEventDecisionEnabled,
  normalizeEventRouting
} from "../../event-nodes";
import {
  eventAssetSlotRegistry,
  type EventAssetAttachRequest,
  type EventAssetRole
} from "../../event-assets";
import type {
  CanonicalEventAction,
  CanonicalEventChoice,
  CanonicalEventCondition,
  CanonicalEventDefinition,
  CanonicalEventTriggerRules,
  CanonicalScenario,
  CanonicalScenarioArea,
  CanonicalScenarioCountry,
  CapabilityEntry,
  EventAssetSummary,
  EventAttributes,
  EventPopupStyle,
  ScenarioAreaEnableState
} from "../../types/contracts";
import EventInspectorHost from "./EventInspectorHost.vue";
import EventNodeAddControl from "./EventNodeAddControl.vue";
import EventNodeList from "./EventNodeList.vue";
import EventPopupPreviewDialog from "./EventPopupPreviewDialog.vue";

type EditorSection = "base" | "conditions" | "actions";

const props = defineProps<{
  event: CanonicalEventDefinition;
  disabled?: boolean;
  assetBusy?: boolean;
  capabilities: readonly CapabilityEntry[];
  busyAction?: string | null;
  assets?: readonly EventAssetSummary[];
  popupStyles?: readonly EventPopupStyle[];
  importId?: string;
  revision?: number;
  countries?: readonly CanonicalScenarioCountry[];
  events?: readonly CanonicalEventDefinition[];
  areas?: readonly CanonicalScenarioArea[];
  mapId?: number;
  scenario?: CanonicalScenario | null;
  areaEnableState?: ScenarioAreaEnableState | null;
  persistTrigger: (rules: CanonicalEventTriggerRules) => Promise<void>;
}>();
const emit = defineEmits<{
  update: [event: CanonicalEventDefinition];
  applyTrigger: [rules: CanonicalEventTriggerRules];
  requestAsset: [request: EventAssetAttachRequest];
}>();
const { t } = useEventLocalization();
const activeSection = ref<EditorSection>("conditions");
function selectSection(section: EditorSection): void {
  
  activeSection.value = section;
}
const popupPreviewOpen = ref(false);
const nameEditing = ref(false);
const nameDraft = ref("");
const nameInput = ref<HTMLInputElement | null>(null);
let nameEditingEventId = "";

const decision = computed(() => isEventDecisionEnabled(props.event));
const prerequisite = computed(() => eventPrerequisiteId(props.event));
const forcedSingleUse = computed(() => inferEventRoutingType(props.event) !== "condition");
const prerequisiteOptions = computed(() => (props.events ?? [])
  .map((candidate, index) => ({
    id: candidate.attributes.id ?? "",
    label: eventDisplayName(candidate, `事件 ${index + 1}`)
  }))
  .filter((candidate) => candidate.id
    && candidate.id !== props.event.attributes.id
    && !createsPrerequisiteCycle(candidate.id)));
const sections = computed(() => [
  { id: "conditions" as const, label: "触发条件", icon: ListChecks, count: props.event.conditions.length },
  { id: "actions" as const, label: "执行结果", icon: Swords, count: decision.value ? props.event.choices.length : props.event.actions.length },
  { id: "base" as const, label: "通知内容", icon: BellRing, count: null }
]);
const sectionIndex = computed(() => sections.value.findIndex(section => section.id === activeSection.value));
const selectedPopupStyle = computed(() => {
  const styles = props.popupStyles ?? [];
  const requested = props.event.notice.attributes.popupStyle || "system";
  return styles.find((style) => style.id === requested)
    ?? styles.find((style) => style.id === "system")
    ?? styles[0]
    ?? null;
});
const audioStopPolicy = computed(() => {
  if (!props.event.notice.attributes.audio) return "system";
  const value = props.event.notice.attributes.audioStopPolicy;
  return ["popupClose", "duration", "nextEvent", "nextAudio", "gameEnd"].includes(value ?? "")
    ? value!
    : "popupClose";
});
const mergedNoticeBody = computed(() => {
  const body = props.event.notice.attributes.body ?? props.event.notice.attributes.text ?? "";
  const effect = props.event.notice.attributes.effect ?? "";
  if (!effect) return body;
  return body ? `${body}\n\n${effect}` : effect;
});
const popupPreviewEvent = computed<CanonicalEventDefinition>(() => {
  if (!props.event.notice.attributes.effect) return props.event;
  const attributes: EventAttributes = {
    ...props.event.notice.attributes,
    body: mergedNoticeBody.value
  };
  delete attributes.text;
  delete attributes.effect;
  return {
    ...props.event,
    notice: { ...props.event.notice, attributes }
  };
});

watch(
  () => props.event.attributes.name,
  (name) => {
    if (!nameEditing.value) nameDraft.value = name ?? "";
  },
  { immediate: true }
);
watch(() => props.event.attributes.id, () => {
  activeSection.value = "conditions";
  nameEditing.value = false;
  nameEditingEventId = "";
  nameDraft.value = props.event.attributes.name ?? "";
});

function update(patch: Partial<CanonicalEventDefinition>): void {
  emit("update", normalizeEventRouting({ ...props.event, ...patch }));
}

function setAttribute(name: string, value: string): void {
  update({ attributes: { ...props.event.attributes, [name]: value } });
}

function beginNameEdit(): void {
  if (props.disabled) return;
  nameDraft.value = props.event.attributes.name ?? "";
  nameEditingEventId = props.event.attributes.id ?? "";
  nameEditing.value = true;
  void nextTick(() => {
    nameInput.value?.focus();
    nameInput.value?.select();
  });
}

function commitNameEdit(): void {
  if (!nameEditing.value) return;
  nameEditing.value = false;
  if (nameEditingEventId !== (props.event.attributes.id ?? "")) {
    nameEditingEventId = "";
    nameDraft.value = props.event.attributes.name ?? "";
    return;
  }
  nameEditingEventId = "";
  const name = nameDraft.value.trim();
  if (name !== (props.event.attributes.name ?? "")) setAttribute("name", name);
}

function cancelNameEdit(): void {
  nameEditing.value = false;
  nameEditingEventId = "";
  nameDraft.value = props.event.attributes.name ?? "";
}

function handleNameKeydown(event: KeyboardEvent): void {
  if (event.key === "Enter") {
    event.preventDefault();
    commitNameEdit();
  } else if (event.key === "Escape") {
    event.preventDefault();
    cancelNameEdit();
  }
}

function setPrerequisite(value: string): void {
  const attributes = { ...props.event.attributes };
  delete attributes.prerequisiteId;
  if (value) {
    attributes.prerequisite = value;
    attributes.once = "1";
    attributes.cooldown = "0";
  } else {
    delete attributes.prerequisite;
    attributes.delay = "0";
  }
  update({ attributes });
}

function createsPrerequisiteCycle(candidateId: string): boolean {
  const currentId = props.event.attributes.id?.trim();
  if (!currentId) return false;
  const eventsById = new Map(
    (props.events ?? []).flatMap((event) => {
      const id = event.attributes.id?.trim();
      return id ? [[id, event] as const] : [];
    })
  );
  const visited = new Set<string>();
  let id = candidateId;
  while (id && !visited.has(id)) {
    if (id === currentId) return true;
    visited.add(id);
    const parent = eventsById.get(id);
    id = parent ? eventPrerequisiteId(parent) : "";
  }
  return false;
}

function setBooleanAttribute(name: string, value: boolean): void {
  setAttribute(name, value ? "1" : "0");
}

function setNotice(name: string, value: string): void {
  update({
    notice: {
      ...props.event.notice,
      attributes: { ...props.event.notice.attributes, [name]: value }
    }
  });
}

function setAudio(value: string): void {
  const attributes = { ...props.event.notice.attributes };
  if (!value) {
    delete attributes.audio;
    delete attributes.audioMode;
    delete attributes.audioStopPolicy;
    delete attributes.audioDurationTurns;
    delete attributes.audioLoop;
    delete attributes.bgmPolicy;
  } else {
    attributes.audio = value;
    attributes.audioMode = attributes.audioMode === "effect" ? "effect" : "bgm";
    attributes.audioStopPolicy = audioStopPolicy.value === "system"
      ? "popupClose"
      : audioStopPolicy.value;
    attributes.bgmPolicy = attributes.audioStopPolicy === "popupClose" ? "restore" : "keep";
    attributes.audioLoop = attributes.audioMode === "effect" ? "0" : (attributes.audioLoop ?? "1");
  }
  update({ notice: { ...props.event.notice, attributes } });
}

function setAudioMode(value: string): void {
  const attributes: EventAttributes = { ...props.event.notice.attributes, audioMode: value };
  if (value === "effect") {
    attributes.audioLoop = "0";
    delete attributes.audioStopPolicy;
    delete attributes.audioDurationTurns;
    delete attributes.bgmPolicy;
  } else {
    attributes.audioLoop = attributes.audioLoop ?? "1";
    attributes.audioStopPolicy = audioStopPolicy.value === "system"
      ? "popupClose"
      : audioStopPolicy.value;
    attributes.bgmPolicy = attributes.audioStopPolicy === "popupClose" ? "restore" : "keep";
  }
  update({ notice: { ...props.event.notice, attributes } });
}

function setAudioStopPolicy(value: string): void {
  if (value === "system") {
    setAudio("");
    return;
  }
  const attributes: EventAttributes = {
    ...props.event.notice.attributes,
    audioStopPolicy: value,
    bgmPolicy: value === "popupClose" ? "restore" : "keep",
    audioLoop: props.event.notice.attributes.audioLoop ?? "1"
  };
  if (value !== "duration") delete attributes.audioDurationTurns;
  update({ notice: { ...props.event.notice, attributes } });
}

function setMergedNoticeBody(value: string): void {
  const attributes: EventAttributes = { ...props.event.notice.attributes, body: value };
  delete attributes.text;
  delete attributes.effect;
  update({ notice: { ...props.event.notice, attributes } });
}

function enableDecision(): void {
  const choices = [...props.event.choices];
  while (choices.length < 2) choices.push(createChoice(choices));
  update({
    choices,
    choicesAttributes: { ...props.event.choicesAttributes, enabled: "1" },
    notice: {
      ...props.event.notice,
      attributes: { ...props.event.notice.attributes, enabled: "1" }
    }
  });
}

function disableDecision(): void {
  update({
    choicesAttributes: { ...props.event.choicesAttributes, enabled: "0" }
  });
}

function updateConditions(nodes: Array<CanonicalEventCondition | CanonicalEventAction>): void {
  update({ conditions: nodes as CanonicalEventCondition[] });
}

function updateActions(nodes: Array<CanonicalEventCondition | CanonicalEventAction>): void {
  update({ actions: nodes as CanonicalEventAction[] });
}

function addCondition(node: CanonicalEventCondition | CanonicalEventAction): void {
  updateConditions([...props.event.conditions, node as CanonicalEventCondition]);
}

function addAction(node: CanonicalEventCondition | CanonicalEventAction): void {
  updateActions([...props.event.actions, node as CanonicalEventAction]);
}

function addImage(): void {
  if (props.event.notice.images.length >= 3) return;
  const first = assetsFor("notice-image")[0];
  if (!first) {
    requestAsset("notice-image", null);
    return;
  }
  update({
    notice: {
      ...props.event.notice,
      images: [
        ...props.event.notice.images,
        { attributes: { src: first.relativePath, fit: "contain" } }
      ]
    }
  });
}

function assetsFor(role: EventAssetRole): readonly EventAssetSummary[] {
  void eventAssetSlotRegistry.revision.value;
  const slot = eventAssetSlotRegistry.get(role);
  if (!slot) return [];
  return (props.assets ?? []).filter((asset) => slot.acceptedKinds.includes(asset.kind));
}

function hasAsset(role: EventAssetRole, relativePath: string): boolean {
  return assetsFor(role).some((asset) => asset.relativePath === relativePath);
}

function requestAsset(role: EventAssetRole, imageIndex: number | null): void {
  emit("requestAsset", { role, imageIndex, attach: true });
}

function updateImage(index: number, attributes: EventAttributes): void {
  const images = [...props.event.notice.images];
  images[index] = { attributes };
  update({ notice: { ...props.event.notice, images } });
}

function removeImage(index: number): void {
  update({
    notice: {
      ...props.event.notice,
      images: props.event.notice.images.filter((_, candidate) => candidate !== index)
    }
  });
}

function addChoice(): void {
  update({ choices: [...props.event.choices, createChoice(props.event.choices)] });
}

function updateChoice(index: number, choice: CanonicalEventChoice): void {
  const choices = [...props.event.choices];
  choices[index] = choice;
  update({ choices });
}

function removeChoice(index: number): void {
  const choiceId = props.event.choices[index]?.attributes.id?.trim() ?? "";
  if (choiceId && choiceReferenceCount(choiceId) > 0) return;
  update({ choices: props.event.choices.filter((_, candidate) => candidate !== index) });
}

function choiceReferenceCount(choiceId: string): number {
  const eventId = props.event.attributes.id?.trim() ?? "";
  if (!eventId || !choiceId) return 0;
  let count = 0;
  for (const candidate of props.events ?? []) {
    if (candidate.triggerAttributes.eventId?.trim() === eventId
        && candidate.triggerAttributes.choiceId?.trim() === choiceId) count += 1;
    for (const condition of candidate.conditions) {
      const referencedEvent = condition.attributes.eventId?.trim()
        || condition.attributes.event?.trim()
        || "";
      if (condition.attributes.type === "eventChoice"
          && referencedEvent === eventId
          && condition.attributes.choiceId?.trim() === choiceId) count += 1;
    }
  }
  return count;
}

function updateChoiceAttribute(index: number, name: string, value: string): void {
  const choice = props.event.choices[index];
  if (!choice) return;
  updateChoice(index, { ...choice, attributes: { ...choice.attributes, [name]: value } });
}

function updateChoiceActions(
  index: number,
  nodes: Array<CanonicalEventCondition | CanonicalEventAction>
): void {
  const choice = props.event.choices[index];
  if (!choice) return;
  updateChoice(index, { ...choice, actions: nodes as CanonicalEventAction[] });
}

function createChoice(existing: readonly CanonicalEventChoice[]): CanonicalEventChoice {
  const index = existing.length + 1;
  const ids = new Set(existing.map((choice) => choice.attributes.id));
  let idIndex = index;
  while (ids.has(`choice-${idIndex}`)) idIndex += 1;
  return {
    attributes: {
      id: `choice-${idIndex}`,
      text: t("details.choices.default-text", { index }, `选项 ${index}`)
    },
    actionsAttributes: {},
    actions: []
  };
}

function inputValue(event: Event): string {
  return (event.target as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement).value;
}
</script>

<template>
  <section
    class="event-details-editor"
    :class="{ 'has-extension-lock': event.extensionLocked }"
    :aria-labelledby="`event-editor-${event.attributes.id}`"
    tabindex="-1"
  >
    <header class="event-details-heading">
      <h2 :id="`event-editor-${event.attributes.id}`" class="event-name-heading">
        <input
          v-if="nameEditing"
          ref="nameInput"
          v-model="nameDraft"
          class="event-name-input"
          type="text"
          autocomplete="off"
          :aria-label="t('details.name.edit', {}, '修改事件名称')"
          :disabled="disabled"
          @blur="commitNameEdit"
          @keydown="handleNameKeydown"
        />
        <button
          v-else
          class="event-name-button"
          type="button"
          :disabled="disabled"
          :aria-label="t('details.name.edit', {}, '修改事件名称')"
          :title="t('details.name.edit-hint', {}, '单击修改事件名称')"
          @click="beginNameEdit"
        >
          <span>{{ event.attributes.name || event.attributes.id || t("details.unnamed", {}, "未命名事件") }}</span>
          <Pencil :size="15" aria-hidden="true" />
        </button>
      </h2>
      <span v-if="event.extensionLocked" class="event-lock-badge"><LockKeyhole :size="15" />{{ t("details.extension-locked", {}, "扩展锁定") }}</span>
    </header>

    <div v-if="event.extensionLocked" class="event-extension-lock" role="status">
      <LockKeyhole :size="17" aria-hidden="true" />
      <span>{{ t("details.extension-lock-description", {}, "该事件包含暂不支持的内容，已自动保护；仍可调整顺序。") }}</span>
    </div>

    <nav class="event-editor-tabs" :aria-label="t('details.editor-aria', {}, '事件编辑区')">
      <button
        v-for="(section, index) in sections"
        :key="section.id"
        type="button"
        :class="{ 'is-active': activeSection === section.id }"
        :aria-current="activeSection === section.id ? 'page' : undefined"
        :title="section.label"
        @click="selectSection(section.id)"
      >
        <span class="event-step-number" aria-hidden="true">{{ index + 1 }}</span>
        <component :is="section.icon" :size="16" aria-hidden="true" />{{ section.label }}
        <span v-if="section.count !== null" class="event-editor-tab-state">{{ section.count }}</span>
      </button>
    </nav>

    <div class="event-details-scroll">
      <template v-if="activeSection === 'base'">
        <section class="event-editor-section">
          <header>
            <div><h3>事件通知</h3></div>
            <div class="event-editor-section-actions">
              <button class="button button--quiet" type="button" :disabled="!selectedPopupStyle" @click="popupPreviewOpen = true"><Eye :size="16" />预览事件弹窗</button>
            </div>
          </header>
          <div class="event-toggle-row"><ToggleSwitch :model-value="decision || event.notice.attributes.enabled === '1' || event.notice.attributes.enabled === 'true'" label="显示通知弹窗" :disabled="disabled || decision" @update="setNotice('enabled', $event ? '1' : '0')" /><span v-if="decision" class="event-feature-status">玩家选择需要显示弹窗</span></div>
          <div class="event-field-grid event-field-grid--notice">
            <label class="field"><span>{{ t("details.notice.heading", {}, "标题") }}</span><input :value="event.notice.attributes.title ?? ''" :disabled="disabled" @input="setNotice('title', inputValue($event))" /></label>
            <label class="field"><span>{{ t("details.notice.popup-style", {}, "弹窗样式") }}</span><select :value="event.notice.attributes.popupStyle || 'system'" :disabled="disabled" @change="setNotice('popupStyle', inputValue($event))"><option v-if="event.notice.attributes.popupStyle && !(popupStyles ?? []).some((style) => style.id === event.notice.attributes.popupStyle)" :value="event.notice.attributes.popupStyle">{{ t("common.missing", { value: event.notice.attributes.popupStyle }, `缺失 · ${event.notice.attributes.popupStyle}`) }}</option><option v-for="style in popupStyles ?? []" :key="style.id" :value="style.id">{{ style.name }}</option></select></label>
            <label class="field event-notice-body"><span>{{ t("details.notice.body", {}, "正文") }}</span><textarea rows="8" :value="mergedNoticeBody" :disabled="disabled" @input="setMergedNoticeBody(inputValue($event))" /></label>
          </div>
          <details class="event-media-settings">
            <summary>背景与音频</summary>
            <div class="event-field-grid event-field-grid--notice">
            <div class="event-asset-field"><div class="field"><span class="event-field-label">{{ t("details.notice.event-background", {}, "全屏事件背景") }}<HelpTip floating :text="t('details.notice.event-background-help', {}, '显示在整个事件界面后方，并覆盖到窗口边缘。')" /></span><select :aria-label="t('details.notice.event-background', {}, '全屏事件背景')" :value="event.notice.attributes.background ?? ''" :disabled="disabled" @change="setNotice('background', inputValue($event))"><option value="">不设置</option><option v-if="event.notice.attributes.background && !hasAsset('background', event.notice.attributes.background)" :value="event.notice.attributes.background">缺失 · {{ event.notice.attributes.background }}</option><option v-for="asset in assetsFor('background')" :key="asset.relativePath" :value="asset.relativePath">{{ asset.relativePath }}</option></select></div><button class="icon-button" type="button" :disabled="disabled || assetBusy" :aria-label="t('details.notice.import-event-background', {}, '导入全屏事件背景')" :title="t('details.notice.import-event-background', {}, '导入全屏事件背景')" @click="requestAsset('background', null)"><FolderPlus :size="17" /></button></div>
            <div class="event-asset-field"><div class="field"><span class="event-field-label">{{ t("details.notice.panel-background", {}, "弹窗面板背景") }}<HelpTip floating :text="t('details.notice.panel-background-help', {}, '只替换承载标题、正文与按钮的中央弹窗面板。')" /></span><select :aria-label="t('details.notice.panel-background', {}, '弹窗面板背景')" :value="event.notice.attributes.popupBackground ?? ''" :disabled="disabled" @change="setNotice('popupBackground', inputValue($event))"><option value="">不设置</option><option v-if="event.notice.attributes.popupBackground && !hasAsset('popup-background', event.notice.attributes.popupBackground)" :value="event.notice.attributes.popupBackground">缺失 · {{ event.notice.attributes.popupBackground }}</option><option v-for="asset in assetsFor('popup-background')" :key="asset.relativePath" :value="asset.relativePath">{{ asset.relativePath }}</option></select></div><button class="icon-button" type="button" :disabled="disabled || assetBusy" :aria-label="t('details.notice.import-panel-background', {}, '导入弹窗面板背景')" :title="t('details.notice.import-panel-background', {}, '导入弹窗面板背景')" @click="requestAsset('popup-background', null)"><FolderPlus :size="17" /></button></div>
            <div class="event-asset-field">
              <label class="field"><span>{{ t("details.notice.audio", {}, "音乐") }}</span><select :value="event.notice.attributes.audio ?? ''" :disabled="disabled" @change="setAudio(inputValue($event))"><option value="">{{ t("details.notice.audio-system", {}, "使用系统默认音乐") }}</option><option v-if="event.notice.attributes.audio && !hasAsset('audio', event.notice.attributes.audio)" :value="event.notice.attributes.audio">{{ t("common.missing", { value: event.notice.attributes.audio }, `缺失 · ${event.notice.attributes.audio}`) }}</option><option v-for="asset in assetsFor('audio')" :key="asset.relativePath" :value="asset.relativePath">{{ asset.relativePath }}</option></select></label>
              <button class="icon-button" type="button" :disabled="disabled || assetBusy" :aria-label="t('details.notice.import-audio', {}, '导入事件音频')" :title="t('details.notice.import-audio', {}, '导入事件音频')" @click="requestAsset('audio', null)"><FolderPlus :size="17" aria-hidden="true" /></button>
            </div>
            <label class="field"><span>{{ t("details.notice.audio-stop-policy", {}, "音频停止时机") }}</span><select :value="audioStopPolicy" :disabled="disabled || !event.notice.attributes.audio || event.notice.attributes.audioMode === 'effect'" @change="setAudioStopPolicy(inputValue($event))"><option value="system">{{ t("details.notice.audio-system", {}, "不播放，使用系统默认音乐") }}</option><option value="gameEnd">{{ t("details.notice.audio-always", {}, "一直播放") }}</option><option value="popupClose">{{ t("details.notice.audio-popup-close", {}, "弹窗消失时停止") }}</option><option value="duration">指定回合后停止</option><option value="nextEvent">{{ t("details.notice.audio-next-event", {}, "下一事件触发时停止") }}</option><option value="nextAudio">{{ t("details.notice.audio-next-audio", {}, "下一条带音频事件触发时替换") }}</option></select></label>
            <label class="field"><span>音频模式</span><select :value="event.notice.attributes.audioMode ?? 'bgm'" :disabled="disabled || !event.notice.attributes.audio" @change="setAudioMode(inputValue($event))"><option value="bgm">背景音乐</option><option value="effect">一次性音效</option></select></label>
            <label v-if="audioStopPolicy === 'duration'" class="field"><span>播放回合数</span><SmartNumberControl :model-value="event.notice.attributes.audioDurationTurns ?? '1'" :min="1" :max="999" :step="1" :disabled="disabled" @update="setNotice('audioDurationTurns', $event)" /></label>
            <div class="field"><span>循环播放</span><ToggleSwitch :model-value="event.notice.attributes.audioLoop !== '0' && event.notice.attributes.audioLoop !== 'false'" label="循环播放" :disabled="disabled || !event.notice.attributes.audio || event.notice.attributes.audioMode === 'effect'" @update="setNotice('audioLoop', $event ? '1' : '0')" /></div>
          </div>
          </details>
          <header class="event-media-heading">
            <h3>通知插图 <small>{{ event.notice.images.length }} / 3</small></h3>
            <button class="button button--quiet" type="button" :disabled="disabled || event.notice.images.length >= 3" @click="addImage"><ImagePlus :size="16" />添加通知插图</button>
          </header>
          <div v-if="event.notice.images.length" class="event-image-list">
            <div v-for="(image, index) in event.notice.images" :key="index" class="event-image-row">
              <BellRing :size="16" aria-hidden="true" />
              <label class="field"><span class="visually-hidden">{{ t("details.notice.image-path", { index: index + 1 }, `图片 ${index + 1} 路径`) }}</span><select :value="image.attributes.src ?? ''" :disabled="disabled" @change="updateImage(index, { ...image.attributes, src: inputValue($event) })"><option v-if="image.attributes.src && !hasAsset('notice-image', image.attributes.src)" :value="image.attributes.src">{{ t("common.missing", { value: image.attributes.src }, `缺失 · ${image.attributes.src}`) }}</option><option v-for="asset in assetsFor('notice-image')" :key="asset.relativePath" :value="asset.relativePath">{{ asset.relativePath }}</option></select></label>
              <label class="field"><span class="visually-hidden">{{ t("details.notice.image-fit", { index: index + 1 }, `图片 ${index + 1} 适配`) }}</span><select :value="image.attributes.fit ?? 'contain'" :disabled="disabled" @change="updateImage(index, { ...image.attributes, fit: inputValue($event) })"><option value="contain">{{ t("details.notice.fit-contain", {}, "完整") }}</option><option value="cover">裁切填满</option></select></label>
              <button class="icon-button" type="button" :disabled="disabled || assetBusy" :aria-label="t('details.notice.import-image', { index: index + 1 }, `导入图片 ${index + 1}`)" :title="t('details.notice.import-image-title', {}, '导入并绑定图片')" @click="requestAsset('notice-image', index)"><FolderPlus :size="17" aria-hidden="true" /></button>
              <button class="icon-button event-node-remove" type="button" :disabled="disabled" :aria-label="t('details.notice.remove-image', { index: index + 1 }, `删除图片 ${index + 1}`)" :title="t('details.notice.remove-image-title', {}, '删除图片')" @click="removeImage(index)"><Trash2 :size="17" /></button>
            </div>
          </div>
        </section>

      </template>

      <section v-show="activeSection === 'conditions'" class="event-editor-section event-editor-section--nodes">
        <EventInspectorHost
          :event="event"
          :capabilities="capabilities"
          :disabled="disabled"
          :busy-action="busyAction"
          :countries="countries"
          :events="events"
          @update="update($event)"
          @apply-trigger="emit('applyTrigger', $event)"
          :persist-trigger="persistTrigger"
        />
        <header class="event-node-section-header event-condition-heading">
          <div class="event-condition-title"><h3>需要满足</h3><span>{{ event.conditions.length }} 项</span></div>
          <label class="field event-join-field"><span>以下条件</span><select :value="event.conditionsAttributes.join ?? 'all'" :disabled="disabled" @change="update({ conditionsAttributes: { ...event.conditionsAttributes, join: inputValue($event) } })"><option value="all">全部满足</option><option value="any">至少满足一项</option></select></label>
          <EventNodeAddControl class="event-condition-add" inline kind="condition" :show-type-picker="false" :nodes="event.conditions" :disabled="disabled" @add="addCondition" />
        </header>
        <EventNodeList v-if="event.conditions.length" kind="condition" label="需要满足的条件" :nodes="event.conditions" :disabled="disabled" :show-adder="false" :countries="countries" :events="events" :current-event-id="event.attributes.id" :areas="areas" :map-id="mapId" :scenario="scenario" :area-enable-state="areaEnableState" @update="updateConditions" />
        <p v-else class="event-inline-empty">未添加额外条件</p>
        <div class="event-repeat-settings">
          <div class="event-toggle-setting"><ToggleSwitch :model-value="forcedSingleUse || event.attributes.once === '1' || event.attributes.once === 'true'" label="仅触发一次" :disabled="disabled || forcedSingleUse" @update="setBooleanAttribute('once', $event)" /><HelpTip v-if="forcedSingleUse" floating text="开局、前置事件链和玩家选择固定只触发一次。" /></div>
          <label v-if="!forcedSingleUse && !['1', 'true'].includes(event.attributes.once ?? '')" class="field"><span>再次触发前等待</span><SmartNumberControl :model-value="event.attributes.cooldown ?? '0'" :min="0" :max="999" :step="1" value-suffix=" 回合" :disabled="disabled" @update="setAttribute('cooldown', $event)" /></label>
        </div>
        <details class="event-advanced-settings">
          <summary>高级设置</summary>
          <div class="event-field-grid event-field-grid--identity">
            <div class="field"><span class="event-field-label">{{ t("details.identity.priority", {}, "优先级") }}<HelpTip floating :text="t('details.identity.priority-help', {}, '数值越小越先执行；同一轮的互斥分支会优先采用先执行的事件。')" /></span><SmartNumberControl :aria-label="t('details.identity.priority', {}, '优先级')" :model-value="event.attributes.priority ?? '100'" :min="-2147483648" :max="2147483647" :step="1" :disabled="disabled" @update="setAttribute('priority', $event)" /></div>
            <label class="field"><span>等待哪个事件完成</span><select :value="prerequisite" :disabled="disabled" @change="setPrerequisite(inputValue($event))"><option value="">不等待其他事件</option><option v-for="option in prerequisiteOptions" :key="option.id" :value="option.id">{{ option.label }}</option></select></label>
            <label class="field"><span>多个后续事件都满足时</span><select :value="event.attributes.branchMode ?? 'exclusive'" :disabled="disabled || !prerequisite" @change="setAttribute('branchMode', inputValue($event))"><option value="exclusive">只执行优先级最高的一个</option><option value="weighted">按权重随机选一个</option><option value="independent">各自独立执行</option></select></label>
            <label v-if="event.attributes.branchMode === 'weighted'" class="field"><span>分支权重</span><SmartNumberControl :model-value="event.attributes.weight ?? '1'" :min="1" :max="1000000" :step="1" :disabled="disabled" @update="setAttribute('weight', $event)" /></label>
            <label class="field"><span>效果不可执行时</span><select :value="event.attributes.failurePolicy ?? 'wait'" :disabled="disabled" @change="setAttribute('failurePolicy', inputValue($event))"><option value="wait">等待后续重试</option><option value="skip">跳过效果并完成</option><option value="cancel">取消并停用事件</option><option value="fallback">转入备用事件</option></select></label>
            <div v-if="(event.attributes.failurePolicy ?? 'wait') === 'wait'" class="field"><span class="event-field-label">{{ t("details.identity.failure-timeout", {}, "等待超时") }}<HelpTip floating :text="t('details.identity.failure-timeout-help', {}, '效果执行前校验失败后开始计时，后续求值会继续重试；0 表示永不超时，达到期限后停用该事件。')" /></span><SmartNumberControl :aria-label="t('details.identity.failure-timeout', {}, '等待超时')" :model-value="event.attributes.failureTimeout ?? '0'" :min="0" :max="999" :step="1" value-suffix=" 回合" :disabled="disabled" @update="setAttribute('failureTimeout', $event)" /></div>
            <label v-if="event.attributes.failurePolicy === 'fallback'" class="field"><span>备用事件</span><select :value="event.attributes.fallbackEventId ?? ''" :disabled="disabled" @change="setAttribute('fallbackEventId', inputValue($event))"><option value="">不指定</option><option v-for="option in prerequisiteOptions" :key="option.id" :value="option.id">{{ option.label }}</option></select></label>
            <div class="field"><span class="event-field-label">前置事件完成后再等待<HelpTip floating text="从前置事件完成的回合开始计时，等待结束后仍需满足本事件的条件。" /></span><SmartNumberControl aria-label="前置事件完成后等待回合数" :model-value="event.attributes.delay ?? ''" :default-value="0" :min="0" :max="999" :step="1" value-suffix=" 回合" optional :disabled="disabled || !prerequisite" @update="setAttribute('delay', $event)" /></div>
          </div>
          <div class="event-toggle-row">
            <div class="event-toggle-setting"><ToggleSwitch :model-value="event.attributes.hidden === '1' || event.attributes.hidden === 'true'" :label="t('details.identity.hidden', {}, '不在事件指南显示')" :disabled="disabled" @update="setBooleanAttribute('hidden', $event)" /><HelpTip floating :text="t('details.identity.hidden-help', {}, '只从游戏内事件指南隐藏；触发器、效果、决议和弹窗仍会正常执行。')" /></div>
          </div>
        </details>
      </section>

      <section v-if="activeSection === 'actions'" class="event-editor-section event-editor-section--nodes">
        <fieldset class="event-result-mode" :disabled="disabled">
          <legend>条件满足后<HelpTip floating text="只执行当前方式中的效果。切换方式不会删除已有的直接效果或玩家选项。" /></legend>
          <div class="event-result-mode-options">
            <label :class="{ 'is-active': !decision }"><input type="radio" :name="`event-result-${event.attributes.id}`" value="direct" :checked="!decision" @change="disableDecision" /><Swords :size="17" aria-hidden="true" /><span>直接执行</span></label>
            <label :class="{ 'is-active': decision }"><input type="radio" :name="`event-result-${event.attributes.id}`" value="choice" :checked="decision" @change="enableDecision" /><GitBranch :size="17" aria-hidden="true" /><span>由玩家选择</span></label>
          </div>
        </fieldset>
        <template v-if="!decision">
          <header class="event-node-section-header"><div class="event-node-section-heading"><h3>执行效果</h3><span>{{ event.actions.length }} 项</span><EventNodeAddControl inline kind="action" :nodes="event.actions" :disabled="disabled" @add="addAction" /></div></header>
          <EventNodeList kind="action" :label="t('details.actions.aria', {}, '事件效果')" :nodes="event.actions" :disabled="disabled" :show-adder="false" :countries="countries" :events="events" :current-event-id="event.attributes.id" :areas="areas" :map-id="mapId" :scenario="scenario" :area-enable-state="areaEnableState" @update="updateActions" />
        </template>
        <template v-else>
          <header>
            <div><h3>玩家选项</h3><span>{{ event.choices.length }} 项</span></div>
            <div class="event-editor-section-actions">
              <button class="button button--quiet" type="button" :disabled="disabled" @click="addChoice"><Plus :size="16" />添加选项</button>
            </div>
          </header>
          <article v-for="(choice, index) in event.choices" :key="`${choice.attributes.id}:${index}`" class="event-choice-editor">
            <span class="event-choice-order" :aria-label="t('details.choices.item', { index: index + 1 }, `选项 ${index + 1}`)">{{ index + 1 }}</span>
            <label class="field event-choice-text-field">
              <span>{{ t("details.choices.button-text", {}, "按钮文字") }}</span>
              <input :value="choice.attributes.text ?? choice.attributes.name ?? ''" :disabled="disabled" @input="updateChoiceAttribute(index, 'text', inputValue($event))" />
            </label>
            <div class="event-choice-effect-field">
              <span class="event-choice-field-label">选择后执行</span>
              <EventNodeList class="event-choice-action-list" kind="action" :label="t('details.choices.actions-aria', { index: index + 1 }, `选项 ${index + 1} 效果`)" :nodes="choice.actions" :disabled="disabled" :countries="countries" :events="events" :current-event-id="event.attributes.id" :areas="areas" :map-id="mapId" :scenario="scenario" :area-enable-state="areaEnableState" @update="updateChoiceActions(index, $event)" />
            </div>
            <button class="icon-button event-node-remove event-choice-remove" type="button" :disabled="disabled || event.choices.length <= 2 || choiceReferenceCount(choice.attributes.id ?? '') > 0" :aria-label="t('details.choices.remove', {}, '删除选项')" :title="choiceReferenceCount(choice.attributes.id ?? '') > 0 ? `该选项仍有 ${choiceReferenceCount(choice.attributes.id ?? '')} 处引用` : t('details.choices.remove', {}, '删除选项')" @click="removeChoice(index)"><Trash2 :size="17" /></button>
          </article>
        </template>
      </section>
    </div>
    <footer class="event-details-navigation">
      <button class="button button--quiet" type="button" :disabled="sectionIndex === 0" @click="selectSection(sections[sectionIndex - 1]!.id)"><ArrowLeft :size="16" />上一项</button>
      <span>{{ sectionIndex + 1 }} / {{ sections.length }}</span>
      <button v-if="sectionIndex < sections.length - 1" class="button button--primary" type="button" @click="selectSection(sections[sectionIndex + 1]!.id)">{{ sections[sectionIndex + 1]?.label }}<ArrowRight :size="16" /></button>
      <button v-else class="button button--quiet" type="button" :disabled="!selectedPopupStyle" @click="popupPreviewOpen = true"><Eye :size="16" />预览事件弹窗</button>
    </footer>
    <EventPopupPreviewDialog
      v-if="selectedPopupStyle"
      :open="popupPreviewOpen"
      :event="popupPreviewEvent"
      :style="selectedPopupStyle"
      :assets="assets ?? []"
      :import-id="importId"
      :revision="revision"
      @close="popupPreviewOpen = false"
    />
  </section>
</template>

<style scoped>
.event-details-editor { container-type: inline-size; container-name: event-editor; }
.event-editor-tabs { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 4px; }
.event-editor-tabs button { min-width: 0; padding: 8px 6px; flex-wrap: wrap; white-space: normal; overflow-wrap: anywhere; }
.event-editor-tab-state { min-width: 24px; }
.event-condition-heading { display: grid; grid-template-columns: auto minmax(140px, 180px) minmax(0, 1fr); align-items: end !important; gap: 12px; padding-top: 12px; border-top: 1px solid var(--border-subtle); }
.event-condition-title { align-self: center; white-space: nowrap; }
.event-condition-heading .event-join-field { width: 100%; min-width: 0; }
.event-condition-heading .event-condition-add { width: auto; min-width: 0; justify-self: end; }
.event-repeat-settings { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 240px), 1fr)); align-items: center; gap: 12px 16px; margin-top: 16px; padding: 16px 0; border-top: 1px solid var(--border-subtle); }
.event-advanced-settings { border-top: 1px solid var(--border-subtle); }
.event-advanced-settings > summary { padding: 14px 0; color: var(--text-secondary); font-size: 0.8125rem; font-weight: 600; cursor: pointer; }
.event-advanced-settings > summary:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.event-field-grid--identity, .event-field-grid--notice { grid-template-columns: repeat(auto-fit, minmax(min(100%, 240px), 1fr)); gap: 14px 16px; }
.event-result-mode { min-width: 0; margin: 0 0 20px; padding: 0 0 18px; border: 0; border-bottom: 1px solid var(--border-subtle); }
.event-result-mode legend { display: flex; align-items: center; gap: 4px; margin-bottom: 10px; padding: 0; color: var(--text-primary); font-size: 0.875rem; font-weight: 600; }
.event-result-mode-options { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
.event-result-mode-options label { display: flex; align-items: center; justify-content: center; gap: 8px; min-width: 0; min-height: 44px; padding: 8px; border: 1px solid var(--border-subtle); border-radius: 6px; background: var(--surface-solid); color: var(--text-secondary); font-size: 0.8125rem; cursor: pointer; }
.event-result-mode-options label.is-active { border-color: var(--accent); background: var(--accent-soft); color: var(--text-primary); }
.event-result-mode-options label:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
.event-result-mode-options input { flex: 0 0 auto; width: 16px; height: 16px; accent-color: var(--accent); }
.event-result-mode-options span { overflow-wrap: anywhere; }
.event-result-mode-options svg { flex: 0 0 auto; }
.event-result-mode:disabled label { opacity: 0.65; cursor: not-allowed; }
.event-choice-editor { grid-template-columns: 32px minmax(0, 1fr) 44px; gap: 10px 12px; padding: 18px 0; }
.event-choice-order { grid-column: 1; grid-row: 1; }
.event-choice-text-field { grid-column: 2; grid-row: 1; }
.event-choice-effect-field { grid-column: 2 / -1; grid-row: 2; margin-top: 0; }
.event-choice-remove { grid-column: 3; grid-row: 1; }
.event-details-navigation { gap: 8px; }
.event-details-navigation .button { min-width: 0; white-space: normal; overflow-wrap: anywhere; }
@container event-editor (max-width: 420px) {
  .event-condition-heading { grid-template-columns: minmax(0, 1fr) auto; }
  .event-condition-title { grid-column: 1 / -1; }
  .event-editor-tabs button { gap: 4px; font-size: 0.75rem; }
  .event-editor-tabs button > svg, .event-editor-tab-state { display: none; }
  .event-choice-effect-field { grid-column: 1 / -1; }
  .event-result-mode-options label { gap: 6px; }
}
</style>
