import { inject, provide, type InjectionKey } from "vue";
import type { EventInspectorContext } from "./contracts";

const eventInspectorContextKey: InjectionKey<EventInspectorContext> = Symbol(
  "event-inspector-context"
);

export function provideEventInspectorContext(context: EventInspectorContext): void {
  provide(eventInspectorContextKey, context);
}

export function useEventInspectorContext(): EventInspectorContext {
  const context = inject(eventInspectorContextKey);
  if (!context) throw new Error("事件详情贡献必须挂载在 EventInspectorHost 内。");
  return context;
}
