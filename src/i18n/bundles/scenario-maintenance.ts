import type { ScenarioMode } from "../../types/contracts";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleCode,
  type LocaleMessageBundleContribution
} from "../contracts";

const zhCN = {
  label: "维护费",
  description: "配置场景资金与工业维护费规则",
  eyebrow: "经济规则",
  "state.active": "规则生效",
  "state.inactive": "规则关闭",
  "state.unsaved": "待应用",
  "resource.money": "资金维护",
  "resource.money-description": "按单位价值从所属国家扣除资金",
  "resource.industry": "工业维护",
  "resource.industry-description": "按单位工业成本从所属国家扣除工业",
  "field.enabled": "启用{name}",
  "field.rate": "{name}费率",
  "field.percent": "%",
  apply: "应用规则",
  reload: "重新载入",
  applying: "正在应用维护费规则",
  "conflict.title": "源文件已变化",
  "conflict.description": "撤销、重做或其它操作更新了当前场景。重新载入后再编辑，避免覆盖新状态。",
  "error.rate": "资金与工业维护费率必须是 0 到 100 的整数。",
  "error.unsupported": "当前剧本不支持维护费规则编辑。",
  "error.preview": "浏览器预览不能写入维护费规则，请在 Tauri 应用中编辑。",
  "host.loading": "正在加载{name}",
  "host.failed": "{name}加载失败",
  "host.retry": "重试"
} as const;

const enUS: Record<keyof typeof zhCN, string> = {
  label: "Maintenance",
  description: "Configure scenario money and industry upkeep rules",
  eyebrow: "Economy rule",
  "state.active": "Rule active",
  "state.inactive": "Rule off",
  "state.unsaved": "Pending changes",
  "resource.money": "Money upkeep",
  "resource.money-description": "Deduct money from each country based on its units' value",
  "resource.industry": "Industry upkeep",
  "resource.industry-description": "Deduct industry from each country based on its units' industry cost",
  "field.enabled": "Enable {name}",
  "field.rate": "{name} rate",
  "field.percent": "%",
  apply: "Apply rules",
  reload: "Reload",
  applying: "Applying maintenance rules",
  "conflict.title": "Authoritative state changed",
  "conflict.description": "Undo, redo, or another operation updated this scenario. Reload before editing to avoid overwriting the new state.",
  "error.rate": "Money and industry maintenance rates must be integers from 0 to 100.",
  "error.unsupported": "This working copy does not support maintenance-rule editing.",
  "error.preview": "The browser preview cannot write maintenance rules. Edit them in the Tauri app.",
  "host.loading": "Loading {name}",
  "host.failed": "Failed to load {name}",
  "host.retry": "Retry"
};

export function scenarioMaintenanceLocaleMessages(
  mode: ScenarioMode
): readonly LocaleMessageBundleContribution[] {
  const namespace = `scenario.rule.${mode}.maintenance`;
  return (["zh-CN", "en-US"] as const).map((locale) => ({
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: `scenario-${mode}-maintenance-rule`,
    locale: locale as LocaleCode,
    namespace,
    messages: Object.fromEntries(
      Object.entries(locale === "zh-CN" ? zhCN : enUS).map(([key, value]) => [
        `${namespace}.${key}`,
        value
      ])
    )
  }));
}
