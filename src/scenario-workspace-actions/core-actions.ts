import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../i18n/contracts";
import type { ScenarioMode } from "../types/contracts";
import {
  SCENARIO_WORKSPACE_ACTION_API_VERSION,
  type ScenarioWorkspaceActionContribution
} from "./contracts";

export function scenarioLifecycleWorkspaceAction(
  mode: ScenarioMode
): ScenarioWorkspaceActionContribution {
  const namespace = `scenario.workspace-action.${mode}.lifecycle`;
  return {
    apiVersion: SCENARIO_WORKSPACE_ACTION_API_VERSION,
    id: "lifecycle",
    mode,
    label: "场景生命周期",
    labelKey: `${namespace}.label`,
    description: "创建、切换和删除剧本编辑副本",
    descriptionKey: `${namespace}.description`,
    order: 10,
    component: () =>
      import("../components/scenario/ScenarioLifecycleControls.vue").then(
        (loaded) => loaded.default
      ),
    localeMessages: lifecycleLocaleMessages(mode, namespace)
  };
}

function lifecycleLocaleMessages(
  mode: ScenarioMode,
  namespace: string
): readonly LocaleMessageBundleContribution[] {
  const messages = {
    "zh-CN": {
      [`${namespace}.label`]: "场景生命周期",
      [`${namespace}.description`]: "创建、切换和删除剧本编辑副本"
    },
    "en-US": {
      [`${namespace}.label`]: "Scenario lifecycle",
      [`${namespace}.description`]: "Create, switch, and delete controlled scenario working copies"
    }
  } as const;
  return (["zh-CN", "en-US"] as const).map((locale) => ({
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: `scenario-workspace-${mode}-lifecycle`,
    locale,
    namespace,
    messages: messages[locale]
  }));
}
