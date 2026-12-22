import { scenarioWorldWrapLocaleMessages } from "../i18n/bundles/scenario-world-wrap";
import { scenarioRuntimeIdentityLocaleMessages } from "../i18n/bundles/scenario-runtime-identity";
import { scenarioMaintenanceLocaleMessages } from "../i18n/bundles/scenario-maintenance";
import { scenarioTaxLocaleMessages } from "../i18n/bundles/scenario-tax";
import type { ScenarioMode } from "../types/contracts";
import {
  SCENARIO_RULE_API_VERSION,
  type ScenarioRuleContribution
} from "./contracts";

export function coreScenarioRules(mode: ScenarioMode): readonly ScenarioRuleContribution[] {
  const identityNamespace = `scenario.rule.${mode}.runtime-identity`;
  const worldWrapNamespace = `scenario.rule.${mode}.world-wrap`;
  const maintenanceNamespace = `scenario.rule.${mode}.maintenance`;
  const taxNamespace = `scenario.rule.${mode}.tax`;
  return [
    {
      apiVersion: SCENARIO_RULE_API_VERSION,
      id: "spectator",
      mode,
      label: "看海模式",
      description: "由 AI 控制所有国家，旁观整局对战",
      order: 35,
      component: () => import("../components/scenario/ScenarioSpectatorRulePanel.vue").then(loaded => loaded.default)
    },
    {
      apiVersion: SCENARIO_RULE_API_VERSION,
      id: "llm",
      mode,
      label: "大模型指挥",
      description: "配置其它国家的大模型接管与剧本角色背景",
      order: 40,
      component: () => import("../components/scenario/ScenarioLlmRulePanel.vue").then(loaded => loaded.default)
    },
    {
      apiVersion: SCENARIO_RULE_API_VERSION,
      id: "runtime-identity",
      mode,
      label: "运行身份",
      labelKey: `${identityNamespace}.label`,
      description: "核对列表身份、场景 XML、运行 BIN 与当前编译入口",
      descriptionKey: `${identityNamespace}.description`,
      order: 0,
      component: () =>
        import("../components/scenario/ScenarioRuntimeIdentityPanel.vue").then(
          (loaded) => loaded.default
        ),
      localeMessages: scenarioRuntimeIdentityLocaleMessages(mode)
    },
    {
      apiVersion: SCENARIO_RULE_API_VERSION,
      id: "world-wrap",
      mode,
      label: "地图循环",
      labelKey: `${worldWrapNamespace}.label`,
      description: "配置 WC2 水平世界循环规则与运行资格",
      descriptionKey: `${worldWrapNamespace}.description`,
      order: 10,
      component: () =>
        import("../components/scenario/WorldWrapRulePanel.vue").then(
          (loaded) => loaded.default
        ),
      localeMessages: scenarioWorldWrapLocaleMessages(mode),
      capability: "scenario-world-wrap-edit"
    },
    {
      apiVersion: SCENARIO_RULE_API_VERSION,
      id: "maintenance",
      mode,
      label: "维护费",
      labelKey: `${maintenanceNamespace}.label`,
      description: "配置场景资金与工业维护费规则",
      descriptionKey: `${maintenanceNamespace}.description`,
      order: 20,
      component: () =>
        import("../components/scenario/ScenarioMaintenanceRulePanel.vue").then(
          (loaded) => loaded.default
        ),
      localeMessages: scenarioMaintenanceLocaleMessages(mode),
      capability: "scenario-maintenance-edit"
    },
    {
      apiVersion: SCENARIO_RULE_API_VERSION,
      id: "tax",
      mode,
      label: "场景收入",
      labelKey: `${taxNamespace}.label`,
      description: "配置场景独立税收与工业覆盖",
      descriptionKey: `${taxNamespace}.description`,
      order: 30,
      component: () =>
        import("../components/scenario/ScenarioTaxRulePanel.vue").then(
          (loaded) => loaded.default
        ),
      localeMessages: scenarioTaxLocaleMessages(mode),
      capability: "scenario-tax-edit"
    }
  ];
}
