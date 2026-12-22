import type { ScenarioMode } from "../../types/contracts";
import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleCode,
  type LocaleMessageBundleContribution
} from "../contracts";

const zhCN = {
  label: "地图循环",
  description: "配置 WC2 水平世界循环规则与运行资格",
  eyebrow: "运行规则",
  "state.enabled": "已启用",
  "state.disabled": "未启用",
  "state.eligible": "资格有效",
  "state.blocked": "资格阻断",
  toggle: "切换地图水平循环",
  updating: "正在更新地图循环",
  "evidence.map": "Map #{mapId}",
  "evidence.file": "启用表 {fileName}",
  "evidence.count": "{enabledCount} / {areaCount} 地块启用",
  "evidence.unavailable": "运行证据不完整",
  "error.unsupported": "当前地图不支持循环边界编辑。",
  "error.preview": "浏览器预览不能写入地图循环规则，请在 Tauri 应用中编辑。",
  "reason.eligible": "剧本绑定的地图已通过地块数据检查。",
  "reason.map-id-unsupported": "旧版报告限制了地图编号，请重新读取地图。",
  "reason.missing-areas-enable-reference": "场景缺少地块启用表配置。",
  "reason.unsafe-areas-enable-reference": "地块启用表必须使用同一目录下的 .bin 文件。",
  "reason.areas-enable-name-too-long": "地块启用表文件名超过游戏支持的 31 字节上限。",
  "reason.areas-enable-file-missing": "场景配置的地块启用表文件不存在。",
  "reason.map-area-file-missing": "对应的地图地块表缺失。",
  "reason.area-count-mismatch": "地块启用表与地图地块表的数量不一致。",
  "reason.disabled-areas": "旧版地图循环资格报告，请重新载入场景以更新运行证据。",
  "host.loading": "正在加载{name}",
  "host.failed": "{name}加载失败",
  "host.retry": "重试",
  "host.empty": "当前场景没有已注册的运行规则。"
} as const;

const enUS: Record<keyof typeof zhCN, string> = {
  label: "World wrap",
  description: "Configure horizontal world wrapping and its WC2 runtime eligibility",
  eyebrow: "Runtime rule",
  "state.enabled": "Enabled",
  "state.disabled": "Disabled",
  "state.eligible": "Eligible",
  "state.blocked": "Blocked",
  toggle: "Toggle horizontal world wrap",
  updating: "Updating world wrap",
  "evidence.map": "Map #{mapId}",
  "evidence.file": "Enable table {fileName}",
  "evidence.count": "{enabledCount} / {areaCount} areas enabled",
  "evidence.unavailable": "Runtime evidence is incomplete",
  "error.unsupported": "This working copy does not support world-wrap editing.",
  "error.preview": "The browser preview cannot write world-wrap rules. Edit them in the Tauri app.",
  "reason.eligible": "The scenario's map area data passed validation.",
  "reason.map-id-unsupported": "Reload the map to refresh its legacy eligibility report.",
  "reason.missing-areas-enable-reference": "The scenario has no area-enable table configured.",
  "reason.unsafe-areas-enable-reference": "The area-enable table must be a .bin file in the same directory.",
  "reason.areas-enable-name-too-long": "The area-enable table file name exceeds the game's 31-byte limit.",
  "reason.areas-enable-file-missing": "The configured area-enable table file is missing.",
  "reason.map-area-file-missing": "The matching map area table is missing.",
  "reason.area-count-mismatch": "The enable table and map area table contain different counts.",
  "reason.disabled-areas": "Legacy world-wrap report. Reload the scenario to refresh runtime evidence.",
  "host.loading": "Loading {name}",
  "host.failed": "Failed to load {name}",
  "host.retry": "Retry",
  "host.empty": "No runtime rules are registered for this scenario."
};

export function scenarioWorldWrapLocaleMessages(
  mode: ScenarioMode
): readonly LocaleMessageBundleContribution[] {
  const namespace = `scenario.rule.${mode}.world-wrap`;
  return (["zh-CN", "en-US"] as const).map((locale) =>
    bundle(
      `scenario-${mode}-world-wrap-rule`,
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
