<script setup lang="ts">
import { BatteryCharging, Gauge, MemoryStick, SlidersHorizontal, Zap } from "@lucide/vue";
import { computed } from "vue";
import type { ResourceMode } from "../../performance/resource-policy-model";
import { useLocaleStore } from "../../stores/locale";
import { useResourcePolicyStore } from "../../stores/resource-policy";

const props = withDefaults(defineProps<{
  idPrefix?: string;
}>(), {
  idPrefix: "resource-mode"
});
const locale = useLocaleStore();
const resourcePolicy = useResourcePolicyStore();

const customLimitAvailable = computed(() =>
  resourcePolicy.maximumCustomMemoryLimitBytes > 0
);
const customUsagePercent = computed(() =>
  Math.min(100, resourcePolicy.memoryUsageRatio * 100)
);
const statusTitle = computed(() => {
  if (resourcePolicy.mode === "economy") return locale.t("performance.policy.status.economy");
  if (resourcePolicy.mode === "performance") {
    return locale.t(`performance.policy.status.preload.${resourcePolicy.modulePreloadStatus}`);
  }
  return locale.t(resourcePolicy.memoryPressureActive
    ? "performance.policy.status.releasing"
    : "performance.policy.status.custom");
});
const statusDetail = computed(() => {
  if (resourcePolicy.mode === "economy") {
    return locale.t("performance.policy.status.economy-detail");
  }
  if (resourcePolicy.mode === "performance") {
    return locale.t("performance.policy.status.preload-detail", {
      completed: resourcePolicy.modulePreloadCompleted,
      total: resourcePolicy.modulePreloadTotal,
      failures: resourcePolicy.modulePreloadFailures
    });
  }
  if (resourcePolicy.memoryPressureActive) {
    return locale.t("performance.policy.status.releasing-detail", {
      current: bytesLabel(resourcePolicy.processPhysicalMemoryBytes),
      limit: bytesLabel(resourcePolicy.customMemoryLimitBytes),
      count: resourcePolicy.releaseCount
    });
  }
  return locale.t("performance.policy.status.custom-detail", {
    current: bytesLabel(resourcePolicy.processPhysicalMemoryBytes),
    limit: bytesLabel(resourcePolicy.customMemoryLimitBytes)
  });
});

function selectMode(mode: ResourceMode): void {
  resourcePolicy.setMode(mode);
}

function setCustomLimit(event: Event): void {
  const input = event.currentTarget as HTMLInputElement;
  resourcePolicy.setCustomMemoryLimit(Number(input.value));
}

function bytesLabel(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return locale.t("performance.value.none");
  const gibibytes = value / (1024 ** 3);
  if (gibibytes >= 1) {
    return `${new Intl.NumberFormat(locale.locale, {
      maximumFractionDigits: gibibytes >= 10 ? 1 : 2
    }).format(gibibytes)} GB`;
  }
  return `${new Intl.NumberFormat(locale.locale, { maximumFractionDigits: 0 }).format(
    value / (1024 ** 2)
  )} MB`;
}
</script>

<template>
  <section class="performance-section" :aria-labelledby="`${props.idPrefix}-policy-title`">
    <div class="performance-section-heading">
      <SlidersHorizontal :size="20" aria-hidden="true" />
      <div>
        <h3 :id="`${props.idPrefix}-policy-title`">{{ locale.t("performance.policy.title") }}</h3>
      </div>
    </div>

    <div class="resource-mode-control">
      <fieldset class="resource-mode-fieldset">
        <legend class="visually-hidden">{{ locale.t("performance.policy.mode-label") }}</legend>
        <div class="resource-mode-selector">
          <label class="resource-mode-option resource-mode-option--economy" :class="{ 'is-selected': resourcePolicy.mode === 'economy' }">
            <input
              type="radio"
              :name="`${props.idPrefix}-resource-mode`"
              value="economy"
              :checked="resourcePolicy.mode === 'economy'"
              @change="selectMode('economy')"
            />
            <BatteryCharging :size="19" aria-hidden="true" />
            <span>
              <strong>{{ locale.t("performance.policy.mode.economy") }}</strong>
            </span>
          </label>

          <label class="resource-mode-option resource-mode-option--performance" :class="{ 'is-selected': resourcePolicy.mode === 'performance' }">
            <input
              type="radio"
              :name="`${props.idPrefix}-resource-mode`"
              value="performance"
              :checked="resourcePolicy.mode === 'performance'"
              @change="selectMode('performance')"
            />
            <Zap :size="19" aria-hidden="true" />
            <span>
              <strong>{{ locale.t("performance.policy.mode.performance") }}</strong>
            </span>
          </label>

          <label class="resource-mode-option resource-mode-option--custom" :class="{ 'is-selected': resourcePolicy.mode === 'custom' }">
            <input
              type="radio"
              :name="`${props.idPrefix}-resource-mode`"
              value="custom"
              :checked="resourcePolicy.mode === 'custom'"
              @change="selectMode('custom')"
            />
            <Gauge :size="19" aria-hidden="true" />
            <span>
              <strong>{{ locale.t("performance.policy.mode.custom") }}</strong>
            </span>
          </label>
        </div>
      </fieldset>

      <div v-if="resourcePolicy.mode === 'custom'" class="resource-custom-limit">
        <div class="resource-custom-limit-heading">
          <label :for="`${props.idPrefix}-memory-limit`">
            {{ locale.t("performance.policy.limit.label") }}
          </label>
          <output :for="`${props.idPrefix}-memory-limit`">
            {{ bytesLabel(resourcePolicy.customMemoryLimitBytes) }}
          </output>
        </div>
        <input
          :id="`${props.idPrefix}-memory-limit`"
          class="resource-memory-slider"
          type="range"
          :min="resourcePolicy.minimumCustomMemoryLimitBytes"
          :max="resourcePolicy.maximumCustomMemoryLimitBytes || resourcePolicy.customMemoryLimitBytes"
          :step="resourcePolicy.memoryLimitStepBytes"
          :value="resourcePolicy.customMemoryLimitBytes"
          :disabled="!customLimitAvailable"
          :aria-describedby="`${props.idPrefix}-memory-limit-detail`"
          @input="setCustomLimit"
        />
        <div :id="`${props.idPrefix}-memory-limit-detail`" class="resource-custom-limit-meta">
          <span>{{ locale.t("performance.policy.limit.current", {
            value: bytesLabel(resourcePolicy.processPhysicalMemoryBytes)
          }) }}</span>
          <span>{{ locale.t("performance.policy.limit.maximum", {
            value: bytesLabel(resourcePolicy.maximumCustomMemoryLimitBytes)
          }) }}</span>
        </div>
        <progress
          :class="{ 'is-pressure': resourcePolicy.memoryPressureActive }"
          :value="customUsagePercent"
          max="100"
          :aria-label="locale.t('performance.policy.limit.usage')"
        />
        <p>{{ locale.t(customLimitAvailable
          ? "performance.policy.limit.hint"
          : "performance.policy.limit.unavailable") }}</p>
      </div>

      <div
        v-if="resourcePolicy.mode === 'performance' && resourcePolicy.modulePreloadFailures > 0"
        class="resource-policy-status"
        :class="{ 'is-pressure': resourcePolicy.memoryPressureActive }"
        role="status"
        aria-live="polite"
      >
        <MemoryStick :size="18" aria-hidden="true" />
        <div>
          <strong>{{ statusTitle }}</strong>
          <span>{{ statusDetail }}</span>
        </div>
      </div>
    </div>
  </section>
</template>
