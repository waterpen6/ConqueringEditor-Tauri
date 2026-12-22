<script setup lang="ts">
import { computed } from "vue";
import { useEventLocalization } from "../../composables/use-event-localization";
import {
  moveItem,
  type EventNodeKind
} from "../../event-nodes";
import type {
  CanonicalEventAction,
  CanonicalEventCondition,
  CanonicalEventDefinition,
  CanonicalScenario,
  CanonicalScenarioArea,
  CanonicalScenarioCountry,
  ScenarioAreaEnableState
} from "../../types/contracts";
import EventNodeAddControl from "./EventNodeAddControl.vue";
import EventNodeEditor from "./EventNodeEditor.vue";

const props = withDefaults(defineProps<{
  kind: EventNodeKind;
  nodes: Array<CanonicalEventCondition | CanonicalEventAction>;
  disabled?: boolean;
  showAdder?: boolean;
  label: string;
  countries?: readonly CanonicalScenarioCountry[];
  events?: readonly CanonicalEventDefinition[];
  currentEventId?: string;
  areas?: readonly CanonicalScenarioArea[];
  mapId?: number;
  scenario?: CanonicalScenario | null;
  areaEnableState?: ScenarioAreaEnableState | null;
}>(), {
  showAdder: true
});
const { t } = useEventLocalization();
const emit = defineEmits<{
  update: [nodes: Array<CanonicalEventCondition | CanonicalEventAction>];
}>();

const kindLabel = computed(() => t(`node.kind.${props.kind}`, {}, props.kind));
const conditionIds = computed(() => props.kind === "condition"
  ? props.nodes.flatMap((node) => {
    const id = (node.attributes.id ?? "").trim();
    return id ? [id] : [];
  })
  : []);
const conditionGroups = computed(() => props.kind === "condition"
  ? props.nodes.flatMap((node) => {
    const id = (node.attributes.id ?? "").trim();
    return node.attributes.type === "conditionGroup" && id ? [id] : [];
  })
  : []);

function update(index: number, node: CanonicalEventCondition | CanonicalEventAction): void {
  const nodes = [...props.nodes];
  const previous = nodes[index];
  if (props.kind === "condition" && previous) {
    const previousId = previous.attributes.id?.trim() ?? "";
    const nextId = node.attributes.id?.trim() ?? "";
    const referenced = previous.attributes.type === "conditionGroup"
      && groupReferenceCount(previousId) > 0;
    if (referenced && node.attributes.type !== "conditionGroup") return;
    if (previousId && nextId && previousId !== nextId && previous.attributes.type === "conditionGroup") {
      for (let candidate = 0; candidate < nodes.length; candidate += 1) {
        if (candidate === index) continue;
        const attributes = { ...nodes[candidate]!.attributes };
        if (attributes.group?.trim() === previousId) attributes.group = nextId;
        if (attributes.parent?.trim() === previousId) attributes.parent = nextId;
        nodes[candidate] = { ...nodes[candidate]!, attributes };
      }
    }
  }
  nodes[index] = node;
  emit("update", nodes);
}

function remove(index: number): void {
  const id = props.nodes[index]?.attributes.id?.trim() ?? "";
  if (props.kind === "condition" && groupReferenceCount(id) > 0) return;
  emit("update", props.nodes.filter((_, candidate) => candidate !== index));
}

function groupReferenceCount(groupId: string): number {
  if (!groupId) return 0;
  return props.nodes.filter((node) =>
    node.attributes.group?.trim() === groupId || node.attributes.parent?.trim() === groupId
  ).length;
}

function availableConditionGroups(node: CanonicalEventCondition | CanonicalEventAction): string[] {
  if (props.kind !== "condition" || node.attributes.type !== "conditionGroup") {
    return conditionGroups.value;
  }
  const currentId = node.attributes.id?.trim() ?? "";
  if (!currentId) return conditionGroups.value;
  const parents = new Map(
    props.nodes.flatMap((candidate) => {
      const id = candidate.attributes.id?.trim() ?? "";
      return candidate.attributes.type === "conditionGroup" && id
        ? [[id, candidate.attributes.parent?.trim() ?? ""] as const]
        : [];
    })
  );
  return conditionGroups.value.filter((candidateId) => {
    let cursor = candidateId;
    const visited = new Set<string>();
    while (cursor && !visited.has(cursor)) {
      if (cursor === currentId) return false;
      visited.add(cursor);
      cursor = parents.get(cursor) ?? "";
    }
    return true;
  });
}

function move(index: number, target: number): void {
  emit("update", moveItem(props.nodes, index, target));
}

function append(node: CanonicalEventCondition | CanonicalEventAction): void {
  emit("update", [...props.nodes, node]);
}
</script>

<template>
  <section class="event-node-list" :aria-label="label">
    <div v-if="nodes.length" class="event-node-stack">
      <EventNodeEditor
        v-for="(node, index) in nodes"
        :key="`${node.attributes.id ?? node.attributes.type}:${index}`"
        :kind="kind"
        :node="node"
        :index="index"
        :count="nodes.length"
        :disabled="disabled"
        :countries="countries"
        :events="events"
        :current-event-id="currentEventId"
        :condition-ids="conditionIds"
        :condition-groups="availableConditionGroups(node)"
        :remove-disabled="kind === 'condition' && node.attributes.type === 'conditionGroup' && groupReferenceCount(node.attributes.id ?? '') > 0"
        :remove-reason="kind === 'condition' && node.attributes.type === 'conditionGroup' && groupReferenceCount(node.attributes.id ?? '') > 0 ? '先移出或删除该组中的子条件' : ''"
        :areas="areas"
        :map-id="mapId"
        :scenario="scenario"
        :area-enable-state="areaEnableState"
        @update="update(index, $event)"
        @remove="remove(index)"
        @move-up="move(index, index - 1)"
        @move-down="move(index, index + 1)"
      />
    </div>
    <div v-else class="event-inline-empty">{{ t("node.list.empty", { kind: kindLabel }, `尚未配置${kindLabel}`) }}</div>
    <EventNodeAddControl v-if="showAdder" :kind="kind" :nodes="nodes" :disabled="disabled" @add="append" />
  </section>
</template>
