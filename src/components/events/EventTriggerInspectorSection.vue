<script setup lang="ts">
import { computed } from "vue";
import { useEventInspectorContext } from "../../event-inspectors";
import EventTriggerRulePanel from "./EventTriggerRulePanel.vue";

const context = useEventInspectorContext();
const event = computed(() => context.event.value);
const disabled = computed(() => context.disabled.value);
const supported = computed(() =>
  context.isCapabilitySupported("scenario-event-trigger-edit")
);
const busy = computed(() => context.busyAction.value === "set-event-trigger");
</script>

<template>
  <div class="event-trigger-inspector">
    <EventTriggerRulePanel
      :event="event"
      :disabled="disabled"
      :supported="supported"
      :busy="busy"
      :countries="context.countries.value"
      :events="context.events.value"
      @apply="context.applyTrigger"
      :persist="context.applyTrigger"
    />
  </div>
</template>
