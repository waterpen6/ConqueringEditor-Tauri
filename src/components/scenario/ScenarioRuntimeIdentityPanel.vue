<script setup lang="ts">
import { computed } from "vue";
import { AlertTriangle, ChevronDown, FileCheck2, ShieldCheck } from "@lucide/vue";
import { useScenarioRuleContext } from "../../scenario-rules";

const context = useScenarioRuleContext();
const namespace = computed(() => `scenario.rule.${context.mode.value}.runtime-identity`);
const report = computed(() => context.runtimeIdentity.value);
const entry = computed(() => {
  const fileName = context.scenario.value.fileName.toLocaleLowerCase();
  const matches = report.value?.entries.filter(
    (candidate) =>
      candidate.mode === context.mode.value
      && candidate.scenarioFileName.toLocaleLowerCase() === fileName
  ) ?? [];
  return matches.length === 1 ? matches[0] : null;
});
const verified = computed(
  () => entry.value?.status === "verified" && !entry.value.blockers?.length
);
const unlisted = computed(() => entry.value?.status === "orphan" && !entry.value.blockers?.length);
const blockers = computed(() => {
  if (entry.value) return entry.value.blockers ?? [];
  return report.value?.blockers ?? [];
});
const visibleBlockers = computed(() => blockers.value.slice(0, 3));
const remainingBlockers = computed(() => Math.max(0, blockers.value.length - 3));
const evidence = computed(() => entry.value?.evidence ?? []);
const statusText = computed(() => {
  if (!report.value) return t("state.unavailable", {}, "尚无报告");
  if (unlisted.value) return t("state.unlisted", {}, "未列入关卡入口");
  return verified.value
    ? t("state.verified", {}, "证据完整")
    : t("state.blocked", {}, "操作阻断");
});
const mappingText = computed(() => {
  const current = entry.value;
  if (!current) return t("mapping.unknown", {}, "当前场景未建立唯一资源映射");
  if (unlisted.value) return t("mapping.unlisted", {}, "保留资源，可编辑内容；不会自动开放关卡入口");
  if (
    current.mode === "conquest"
    && current.displayIndex !== undefined
    && current.resourceIndex !== undefined
  ) {
    return t(
      "mapping.conquest",
      { displayIndex: current.displayIndex, resourceIndex: current.resourceIndex },
      `显示 #${current.displayIndex} → 资源 #${current.resourceIndex}`
    );
  }
  if (current.mode === "battle" && current.series && current.level !== undefined) {
    return t(
      "mapping.battle",
      { series: current.series, level: current.level },
      `系列 ${current.series} · 关卡 ${current.level}`
    );
  }
  return t("mapping.unknown", {}, "当前场景未建立唯一资源映射");
});

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return context.translate(`${namespace.value}.${key}`, params, fallback);
}
</script>

<template>
  <div
    class="scenario-runtime-identity-rule"
    :class="verified ? 'scenario-runtime-identity-rule--verified' : ''"
    role="status"
  >
    <div class="scenario-runtime-identity-copy">
      <p class="eyebrow">{{ t("eyebrow", {}, "资源证据") }}</p>
      <div class="scenario-runtime-identity-title">
        <h2>{{ t("label", {}, "运行身份") }}</h2>
        <span class="scenario-rule-status" :class="verified ? 'scenario-rule-status--active' : ''">
          {{ statusText }}
        </span>
      </div>
      <p>{{ t("description", {}, "核对列表身份、场景 XML、运行 BIN 与当前编译入口") }}</p>
    </div>

    <div class="scenario-runtime-identity-mapping">
      <FileCheck2 :size="18" aria-hidden="true" />
      <div>
        <strong>{{ mappingText }}</strong>
        <span>
          {{ t("files.count", { count: entry?.runtimeFileNames?.length ?? 0 }, `${entry?.runtimeFileNames?.length ?? 0} 个运行文件`) }}
          ·
          {{ t("evidence.count", { count: evidence.length }, `${evidence.length} 条证据`) }}
        </span>
      </div>
    </div>

    <div class="scenario-runtime-identity-state" aria-live="polite">
      <ShieldCheck v-if="verified" :size="19" aria-hidden="true" />
      <FileCheck2 v-else-if="unlisted" :size="19" aria-hidden="true" />
      <AlertTriangle v-else :size="19" aria-hidden="true" />
      <strong>{{ statusText }}</strong>
    </div>

    <details class="scenario-runtime-identity-details">
      <summary>
        <ChevronDown :size="17" aria-hidden="true" />
        {{ t("evidence.open", {}, "查看证据与阻断原因") }}
      </summary>
      <div class="scenario-runtime-identity-detail-grid">
        <ul v-if="visibleBlockers.length" class="scenario-runtime-identity-blockers">
          <li v-for="blocker in visibleBlockers" :key="blocker">{{ blocker }}</li>
          <li v-if="remainingBlockers">
            {{ t("blockers.more", { count: remainingBlockers }, `另有 ${remainingBlockers} 项阻断，请查看完整报告。`) }}
          </li>
        </ul>
        <p v-else-if="!report" class="scenario-runtime-identity-empty">
          {{ t("unavailable.detail", {}, "工程尚未返回 scenario-runtime-identity/v1 报告。") }}
        </p>
        <ol v-if="evidence.length" class="scenario-runtime-identity-evidence">
          <li v-for="item in evidence" :key="`${item.kind}:${item.sourcePath}:${item.detail}`">
            <strong>{{ item.detail }}</strong>
            <span>{{ t("evidence.source", { path: item.sourcePath }, `来源：${item.sourcePath}`) }}</span>
          </li>
        </ol>
        <p v-else class="scenario-runtime-identity-empty">
          {{ t("evidence.empty", {}, "当前场景没有可展示的身份证据。") }}
        </p>
      </div>
    </details>
  </div>
</template>
