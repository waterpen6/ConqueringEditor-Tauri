import { inject, provide, type InjectionKey } from "vue";
import type { ScenarioRuleContext } from "./contracts";

const SCENARIO_RULE_CONTEXT: InjectionKey<ScenarioRuleContext> = Symbol(
  "conquering-editor.scenario-rule-context"
);

export function provideScenarioRuleContext(context: ScenarioRuleContext): void {
  provide(SCENARIO_RULE_CONTEXT, context);
}

export function useScenarioRuleContext(): ScenarioRuleContext {
  const context = inject(SCENARIO_RULE_CONTEXT);
  if (!context) {
    throw new Error("场景规则贡献必须运行在 ScenarioRuleHost 宿主内。");
  }
  return context;
}
