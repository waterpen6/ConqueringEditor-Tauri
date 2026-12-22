<script setup lang="ts">
import { ChevronDown, ChevronUp, LockKeyhole, Trash2 } from "@lucide/vue";
import { computed } from "vue";
import { useEventLocalization } from "../../composables/use-event-localization";
import {
  eventNodeRegistry,
  replaceNodeType,
  type EventNodeKind
} from "../../event-nodes";
import type {
  CanonicalEventAction,
  CanonicalEventCondition,
  CanonicalEventDefinition,
  CanonicalScenario,
  CanonicalScenarioArea,
  CanonicalScenarioCountry,
  EventAttributes,
  ScenarioAreaEnableState
} from "../../types/contracts";
import { useWorkspaceStore } from "../../stores/workspace";
import EventSchemaFields from "./EventSchemaFields.vue";
import ToggleSwitch from "../ui/ToggleSwitch.vue";

const props = defineProps<{
  kind: EventNodeKind;
  node: CanonicalEventCondition | CanonicalEventAction;
  index: number;
  count: number;
  disabled?: boolean;
  countries?: readonly CanonicalScenarioCountry[];
  events?: readonly CanonicalEventDefinition[];
  currentEventId?: string;
  conditionIds?: readonly string[];
  conditionGroups?: readonly string[];
  removeDisabled?: boolean;
  removeReason?: string;
  areas?: readonly CanonicalScenarioArea[];
  mapId?: number;
  scenario?: CanonicalScenario | null;
  areaEnableState?: ScenarioAreaEnableState | null;
}>();
const { locale, t, text } = useEventLocalization();
const workspace = useWorkspaceStore();
const emit = defineEmits<{
  update: [node: CanonicalEventCondition | CanonicalEventAction];
  remove: [];
  moveUp: [];
  moveDown: [];
}>();

const contribution = computed(() => {
  void eventNodeRegistry.revision.value;
  return eventNodeRegistry.get(props.kind, props.node.attributes.type ?? "");
});
const contributions = computed(() => {
  void eventNodeRegistry.revision.value;
  return eventNodeRegistry.list(props.kind);
});
const kindLabel = computed(() => t(`node.kind.${props.kind}`, {}, props.kind));
const unknownAttributes = computed(() => {
  const known = new Set([
    "type",
    ...(props.kind === "condition" ? ["id", "negate"] : []),
    ...(contribution.value?.fields.map((field) => field.name) ?? [])
  ]);
  return Object.entries(props.node.attributes).filter(([name]) => !known.has(name));
});

function updateAttributes(attributes: EventAttributes): void {
  emit("update", { attributes });
}

function updateAttribute(name: string, value: string): void {
  updateAttributes({ ...props.node.attributes, [name]: value });
}

function changeType(event: Event): void {
  const type = (event.target as HTMLSelectElement).value;
  updateAttributes(replaceNodeType(eventNodeRegistry, props.kind, props.node.attributes, type));
}

function changeConditionId(event: Event): void {
  const input = event.target as HTMLInputElement;
  const id = input.value.trim();
  const current = props.node.attributes.id?.trim() ?? "";
  const duplicate = id !== current && (props.conditionIds ?? []).includes(id);
  const error = !id
    ? "条件 ID 不能为空。"
    : new TextEncoder().encode(id).length >= 64 || /\p{Cc}/u.test(id)
      ? "条件 ID 必须少于 64 字节且不能包含控制字符。"
      : duplicate
        ? `条件 ID ${id} 已存在。`
        : "";
  input.setCustomValidity(error);
  if (error) {
    input.reportValidity();
    input.value = current;
    return;
  }
  input.setCustomValidity("");
  updateAttribute("id", id);
}
</script>

<template>
  <article class="event-node-editor" :class="{ 'is-disabled': disabled }">
    <header>
      <div class="event-node-kind">
        <component :is="contribution?.icon" v-if="contribution?.icon" :size="16" aria-hidden="true" />
        <span>{{ t("node.editor.position", { kind: kindLabel, index: index + 1 }, `${kindLabel} ${index + 1}`) }}</span>
      </div>
      <div class="event-node-actions">
        <button class="icon-button" type="button" :disabled="disabled || index === 0" :aria-label="t('node.editor.move-up', {}, '上移')" :title="t('node.editor.move-up', {}, '上移')" @click="emit('moveUp')">
          <ChevronUp :size="17" />
        </button>
        <button class="icon-button" type="button" :disabled="disabled || index === count - 1" :aria-label="t('node.editor.move-down', {}, '下移')" :title="t('node.editor.move-down', {}, '下移')" @click="emit('moveDown')">
          <ChevronDown :size="17" />
        </button>
        <button class="icon-button event-node-remove" type="button" :disabled="disabled || removeDisabled" :aria-label="t('node.editor.remove', {}, '删除')" :title="removeReason || t('node.editor.remove', {}, '删除')" @click="emit('remove')">
          <Trash2 :size="17" />
        </button>
      </div>
    </header>

    <div class="event-node-primary">
      <label class="field">
        <span>{{ t("node.editor.type", {}, "类型") }}</span>
        <select :value="node.attributes.type ?? ''" :disabled="disabled || (removeDisabled && node.attributes.type === 'conditionGroup')" @change="changeType">
          <option v-if="!contribution" :value="node.attributes.type">{{ t("node.editor.unregistered", { type: node.attributes.type ?? "" }, `未注册 · ${node.attributes.type ?? ""}`) }}</option>
          <option v-for="item in contributions" :key="item.type" :value="item.type">{{ text(item.labelKey, item.label) }}</option>
        </select>
      </label>
      <label v-if="kind === 'condition'" class="field">
        <span>条件 ID</span>
        <input :value="node.attributes.id ?? ''" maxlength="63" autocomplete="off" :disabled="disabled" @change="changeConditionId" />
      </label>
      <div v-if="kind === 'condition' && contribution?.allowNegate !== false" class="field event-node-negate">
        <span>{{ t("node.editor.negate", {}, "反向判断") }}</span>
        <ToggleSwitch
          :model-value="node.attributes.negate === '1' || node.attributes.negate === 'true'"
          :label="node.attributes.negate === '1' || node.attributes.negate === 'true' ? t('common.enabled', {}, '启用') : t('common.disabled', {}, '停用')"
          :disabled="disabled"
          @update="updateAttribute('negate', $event ? '1' : '0')"
        />
      </div>
    </div>

    <component
      :is="contribution.editor"
      v-if="contribution?.editor"
      :attributes="node.attributes"
      :disabled="disabled"
      :locale="locale.locale"
      :translate="locale.t"
      @update="updateAttributes"
    />
    <EventSchemaFields
      v-else-if="contribution"
      :attributes="node.attributes"
      :fields="contribution.fields"
      :disabled="disabled"
      :countries="countries ?? workspace.importedScenarioArtifact?.scenario?.countries ?? []"
      :events="events ?? []"
      :current-event-id="currentEventId"
      :condition-groups="conditionGroups"
      :areas="areas"
      :map-id="mapId"
      :scenario="scenario"
      :area-enable-state="areaEnableState"
      @update="updateAttributes"
    />
    <div v-else class="event-node-unregistered" role="status">
      <LockKeyhole :size="16" aria-hidden="true" />{{ t("node.editor.extension-missing", {}, "该节点由未加载的扩展提供，属性保持原样。") }}
    </div>

    <details v-if="unknownAttributes.length" class="event-preserved-attributes">
      <summary>{{ t("node.editor.preserved", { count: unknownAttributes.length }, `保留属性 · ${unknownAttributes.length}`) }}</summary>
      <dl>
        <template v-for="[name, value] in unknownAttributes" :key="name">
          <dt>{{ name }}</dt><dd>{{ value }}</dd>
        </template>
      </dl>
    </details>
  </article>
</template>
