<script setup lang="ts">
import { Plus } from "@lucide/vue";
import { computed, ref } from "vue";
import { useEventLocalization } from "../../composables/use-event-localization";
import {
  createNode,
  eventNodeRegistry,
  type EventNodeKind
} from "../../event-nodes";
import type {
  CanonicalEventAction,
  CanonicalEventCondition
} from "../../types/contracts";

const props = withDefaults(defineProps<{
  kind: EventNodeKind;
  nodes: Array<CanonicalEventCondition | CanonicalEventAction>;
  disabled?: boolean;
  inline?: boolean;
  showTypePicker?: boolean;
}>(), {
  disabled: false,
  inline: false,
  showTypePicker: true
});
const emit = defineEmits<{
  add: [node: CanonicalEventCondition | CanonicalEventAction];
}>();
const { t, text } = useEventLocalization();
const selectedType = ref("");

const contributions = computed(() => {
  void eventNodeRegistry.revision.value;
  return eventNodeRegistry.list(props.kind);
});
const addType = computed(() => (props.showTypePicker ? selectedType.value : "") || contributions.value[0]?.type || "");
const kindLabel = computed(() => t(`node.kind.${props.kind}`, {}, props.kind));

function add(): void {
  if (props.disabled || !addType.value) return;
  const node = props.kind === "condition"
    ? createNode(eventNodeRegistry, "condition", addType.value, nextConditionId())
    : createNode(eventNodeRegistry, "action", addType.value);
  emit("add", node);
}

function nextConditionId(): string {
  const ids = new Set(props.nodes.map((node) => node.attributes.id));
  let index = props.nodes.length + 1;
  while (ids.has(`condition-${index}`)) index += 1;
  return `condition-${index}`;
}
</script>

<template>
  <div class="event-node-adder event-node-add-control" :class="{ 'is-inline': inline }">
    <label v-if="showTypePicker" class="field">
      <span class="visually-hidden">{{ t("node.list.add-type", { kind: kindLabel }, `新增${kindLabel}类型`) }}</span>
      <select v-model="selectedType" :disabled="disabled || contributions.length === 0">
        <option value="">{{ contributions[0] ? text(contributions[0].labelKey, contributions[0].label) : t("node.list.unavailable", {}, "没有可用节点") }}</option>
        <option v-for="item in contributions.slice(1)" :key="item.type" :value="item.type">{{ text(item.labelKey, item.label) }}</option>
      </select>
    </label>
    <button class="button button--quiet" type="button" :disabled="disabled || !addType" @click="add">
      <Plus :size="17" aria-hidden="true" />{{ t("node.list.add", { kind: kindLabel }, `新增${kindLabel}`) }}
    </button>
  </div>
</template>
