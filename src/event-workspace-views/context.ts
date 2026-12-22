import { inject, provide, type InjectionKey } from "vue";
import type { EventWorkspaceViewContext } from "./contracts";

const eventWorkspaceViewContextKey: InjectionKey<EventWorkspaceViewContext> = Symbol(
  "event-workspace-view-context"
);

export function provideEventWorkspaceViewContext(context: EventWorkspaceViewContext): void {
  provide(eventWorkspaceViewContextKey, context);
}

export function useEventWorkspaceViewContext(): EventWorkspaceViewContext {
  const context = inject(eventWorkspaceViewContextKey);
  if (!context) throw new Error("事件工作区视图必须挂载在 EventWorkspaceViewHost 内。");
  return context;
}
