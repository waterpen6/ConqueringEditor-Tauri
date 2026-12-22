import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../contracts";
import type { ScenarioMode } from "../../types/contracts";

export function scenarioAreaBrushLocaleMessages(
  mode: ScenarioMode,
  toolId: string
): readonly LocaleMessageBundleContribution[] {
  const namespace = `map.tool.${toolId}`;
  const scenarioName = mode === "conquest" ? "征服" : "战役";
  const scenarioNameEn = mode === "conquest" ? "conquest" : "battle";
  return [
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `scenario-area-brush-${toolId}`,
      locale: "zh-CN",
      namespace,
      messages: {
        [`${namespace}.label`]: "快速填色",
        [`${namespace}.description`]: `连续设置${scenarioName}地块国家归属，并自动启用覆盖地块`,
        [`${namespace}.disabled.no-scenario`]: "请先载入匹配的场景 XML",
        [`${namespace}.disabled.unsupported`]: "当前场景缺少可验证的地块启用表",
        [`${namespace}.disabled.no-map`]: "请先载入场景引用的地图",
        [`${namespace}.disabled.no-countries`]: "场景没有可用国家",
        [`${namespace}.disabled.busy`]: "当前操作完成后才能继续快速填色",
        [`${namespace}.disabled.ready`]: "按住并拖动快速填色",
        [`${namespace}.feedback.submitting`]: "正在提交 {count} 个地块",
        [`${namespace}.feedback.neutral`]: "目标为中立地块，笔刷直径为地图短边的 {diameter}",
        [`${namespace}.feedback.closed`]: "按住左键批量关闭地块，保留归属与驻军；笔刷直径 {diameter}",
        [`${namespace}.feedback.opened`]: "按住左键批量开放地块，保留归属与驻军；笔刷直径 {diameter}",
        [`${namespace}.feedback.availability-success`]: "已更新 {count} 个地块的开放状态",
        [`${namespace}.panel.availability-title`]: "批量开放或关闭地块",
        [`${namespace}.panel.target`]: "操作目标",
        [`${namespace}.panel.opened`]: "开放地块（保留归属）",
        [`${namespace}.feedback.ready`]: "目标国家 {name}，笔刷直径为地图短边的 {diameter}",
        [`${namespace}.feedback.select-country`]: "请选择快速填色的目标国家",
        [`${namespace}.feedback.success`]: "已快速填色 {count} 个地块",
        [`${namespace}.panel.title`]: `${scenarioName}快速填色`,
        [`${namespace}.panel.country`]: "目标国家",
        [`${namespace}.panel.neutral`]: "无归属国家",
        [`${namespace}.panel.closed`]: "关闭地块",
        [`${namespace}.panel.unnamed-country`]: "未命名国家",
        [`${namespace}.panel.select-country`]: "请选择目标国家",
        [`${namespace}.panel.radius`]: "笔刷直径",
        [`${namespace}.panel.decrease-radius`]: "减小快速填色笔刷",
        [`${namespace}.panel.increase-radius`]: "增大快速填色笔刷",
        [`${namespace}.panel.exit`]: "退出快速填色"
      }
    },
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `scenario-area-brush-${toolId}`,
      locale: "en-US",
      namespace,
      messages: {
        [`${namespace}.label`]: "Quick paint",
        [`${namespace}.description`]: `Continuously assign ${scenarioNameEn} areas to a country and enable covered areas`,
        [`${namespace}.disabled.no-scenario`]: "Load the matching scenario XML first",
        [`${namespace}.disabled.unsupported`]: "This scenario has no verified area-enable table",
        [`${namespace}.disabled.no-map`]: "Load the map referenced by this scenario first",
        [`${namespace}.disabled.no-countries`]: "This scenario has no available countries",
        [`${namespace}.disabled.busy`]: "Wait for the current operation before quick painting",
        [`${namespace}.disabled.ready`]: "Hold and drag to quick paint",
        [`${namespace}.feedback.submitting`]: "Submitting {count} areas",
        [`${namespace}.feedback.neutral`]: "Targeting neutral areas; brush diameter is {diameter} of the map's short side",
        [`${namespace}.feedback.closed`]: "Hold and paint to close areas, preserving ownership and units; diameter {diameter}",
        [`${namespace}.feedback.opened`]: "Hold and paint to open areas, preserving ownership and units; diameter {diameter}",
        [`${namespace}.feedback.availability-success`]: "Updated availability for {count} areas",
        [`${namespace}.panel.availability-title`]: "Batch open or close areas",
        [`${namespace}.panel.target`]: "Target",
        [`${namespace}.panel.opened`]: "Open areas (keep ownership)",
        [`${namespace}.feedback.ready`]: "Target country {name}; brush diameter is {diameter} of the map's short side",
        [`${namespace}.feedback.select-country`]: "Select a target country for quick paint",
        [`${namespace}.feedback.success`]: "Quick-painted {count} areas",
        [`${namespace}.panel.title`]: `${scenarioNameEn === "conquest" ? "Conquest" : "Battle"} quick paint`,
        [`${namespace}.panel.country`]: "Target country",
        [`${namespace}.panel.neutral`]: "Unowned country",
        [`${namespace}.panel.closed`]: "Closed areas",
        [`${namespace}.panel.unnamed-country`]: "Unnamed country",
        [`${namespace}.panel.select-country`]: "Select a target country",
        [`${namespace}.panel.radius`]: "Brush diameter",
        [`${namespace}.panel.decrease-radius`]: "Decrease quick-paint brush",
        [`${namespace}.panel.increase-radius`]: "Increase quick-paint brush",
        [`${namespace}.panel.exit`]: "Exit quick paint"
      }
    }
  ];
}
