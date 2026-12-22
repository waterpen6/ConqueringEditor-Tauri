<script setup lang="ts">
import { AlertTriangle, LoaderCircle, Repeat2, X } from "@lucide/vue";
import type { MapToolTranslate } from "../contracts";
import type { MapRulesToolController } from "../controllers/rules";

const props = defineProps<{
  controller: MapRulesToolController;
  translate: MapToolTranslate;
}>();

defineEmits<{
  close: [];
}>();

async function onToggle(event: Event): Promise<void> {
  const input = event.currentTarget as HTMLInputElement;
  const applied = await props.controller.setWrapX(input.checked);
  if (!applied) input.checked = props.controller.wrapX.value ?? false;
}
</script>

<template>
  <aside
    class="map-rules-control glass-map-tool"
    :class="{
      'is-error': controller.error.value,
      'is-unsupported': !controller.supported.value
    }"
    :aria-busy="controller.busy.value"
    :aria-label="translate('map.panel.rules.title', {}, '地图规则')"
  >
    <AlertTriangle v-if="controller.error.value" :size="18" aria-hidden="true" />
    <Repeat2 v-else :size="18" aria-hidden="true" />
    <div class="map-rules-copy">
      <div class="map-rules-heading">
        <strong>{{ translate("map.panel.rules.title", {}, "地图规则") }}</strong>
        <span
          class="map-rule-state"
          :class="{ 'is-active': controller.supported.value && controller.wrapX.value }"
        >
          {{ controller.stateLabel.value }}
        </span>
      </div>
      <span
        id="map-wrap-x-feedback"
        :role="controller.error.value ? 'alert' : 'status'"
        :aria-live="controller.error.value ? 'assertive' : 'polite'"
      >
        {{ controller.feedback.value }}
      </span>
    </div>
    <label class="map-rule-switch">
      <input
        type="checkbox"
        role="switch"
        :checked="controller.wrapX.value ?? false"
        :disabled="!controller.supported.value || controller.busy.value"
        :aria-label="translate('map.panel.rules.wrap-x', {}, '切换地图横向循环')"
        aria-describedby="map-wrap-x-feedback"
        @change="onToggle"
      />
      <span class="map-rule-switch-track" aria-hidden="true"><span /></span>
      <span class="map-rule-switch-label">
        {{ translate("map.panel.rules.wrap-x-short", {}, "横向循环") }}
      </span>
      <LoaderCircle
        v-if="controller.busy.value"
        class="operation-spinner"
        :size="17"
        aria-hidden="true"
      />
    </label>
    <button
      class="icon-button"
      type="button"
      :disabled="controller.busy.value"
      :aria-label="translate('map.panel.rules.exit', {}, '退出地图规则')"
      :title="translate('map.panel.rules.exit', {}, '退出地图规则')"
      @click="$emit('close')"
    >
      <X :size="17" />
    </button>
  </aside>
</template>
