import type { ScenarioMode } from "../../types/contracts";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleCode,
  type LocaleMessageBundleContribution
} from "../contracts";

const zhCN = {
  label: "运行身份",
  description: "核对列表身份、场景 XML、运行 BIN 与当前编译入口",
  eyebrow: "资源证据",
  "state.verified": "证据完整",
  "state.unlisted": "未列入关卡入口",
  "mapping.unlisted": "保留资源，可编辑内容；不会自动开放关卡入口",
  "state.blocked": "操作阻断",
  "state.unavailable": "尚无报告",
  "mapping.conquest": "显示 #{displayIndex} → 资源 #{resourceIndex}",
  "mapping.battle": "系列 {series} · 关卡 {level}",
  "mapping.unknown": "当前场景未建立唯一资源映射",
  "files.count": "{count} 个运行文件",
  "evidence.count": "{count} 条证据",
  "evidence.open": "查看证据与阻断原因",
  "evidence.empty": "当前场景没有可展示的身份证据。",
  "evidence.source": "来源：{path}",
  "blockers.more": "另有 {count} 项阻断，请查看完整报告。",
  "unavailable.detail": "工程尚未返回 scenario-runtime-identity/v1 报告。",
  "host.loading": "正在加载{name}",
  "host.failed": "{name}加载失败",
  "host.retry": "重试",
  "host.empty": "当前场景没有已注册的运行规则。"
} as const;

const enUS: Record<keyof typeof zhCN, string> = {
  label: "Runtime identity",
  description: "Verify list identity, scenario XML, runtime BIN files, and the compiled entry point",
  eyebrow: "Resource evidence",
  "state.verified": "Evidence complete",
  "state.unlisted": "Not listed as a level",
  "mapping.unlisted": "Retained editable resource; no level entry is added automatically",
  "state.blocked": "Operation blocked",
  "state.unavailable": "Report unavailable",
  "mapping.conquest": "Display #{displayIndex} → resource #{resourceIndex}",
  "mapping.battle": "Series {series} · level {level}",
  "mapping.unknown": "This scenario has no unique resource mapping",
  "files.count": "{count} runtime files",
  "evidence.count": "{count} evidence records",
  "evidence.open": "View evidence and blockers",
  "evidence.empty": "No runtime identity evidence is available for this scenario.",
  "evidence.source": "Source: {path}",
  "blockers.more": "{count} more blockers are available in the full report.",
  "unavailable.detail": "The project has not returned a scenario-runtime-identity/v1 report.",
  "host.loading": "Loading {name}",
  "host.failed": "Failed to load {name}",
  "host.retry": "Retry",
  "host.empty": "No runtime rules are registered for this scenario."
};

export function scenarioRuntimeIdentityLocaleMessages(
  mode: ScenarioMode
): readonly LocaleMessageBundleContribution[] {
  const namespace = `scenario.rule.${mode}.runtime-identity`;
  return (["zh-CN", "en-US"] as const).map((locale) =>
    bundle(
      `scenario-${mode}-runtime-identity-rule`,
      locale,
      namespace,
      prefixMessages(namespace, locale === "zh-CN" ? zhCN : enUS)
    )
  );
}

function bundle(
  id: string,
  locale: LocaleCode,
  namespace: string,
  messages: Readonly<Record<string, string>>
): LocaleMessageBundleContribution {
  return {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id,
    locale,
    namespace,
    messages
  };
}

function prefixMessages(
  prefix: string,
  messages: Readonly<Record<string, string>>
): Readonly<Record<string, string>> {
  return Object.fromEntries(
    Object.entries(messages).map(([key, value]) => [`${prefix}.${key}`, value])
  );
}
