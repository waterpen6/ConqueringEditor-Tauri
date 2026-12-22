import { inject, provide, type InjectionKey } from "vue";
import type { ScenarioEditorContext } from "./contracts";

const SCENARIO_EDITOR_CONTEXT: InjectionKey<ScenarioEditorContext> = Symbol(
  "conquering-editor.scenario-editor-context"
);

export function provideScenarioEditorContext(context: ScenarioEditorContext): void {
  provide(SCENARIO_EDITOR_CONTEXT, context);
}

export function useScenarioEditorContext(): ScenarioEditorContext {
  const context = useOptionalScenarioEditorContext();
  if (!context) {
    throw new Error("场景编辑贡献必须运行在 ScenarioObjectEditor 宿主内。");
  }
  return context;
}

export function useOptionalScenarioEditorContext(): ScenarioEditorContext | null {
  return inject(SCENARIO_EDITOR_CONTEXT, null);
}
