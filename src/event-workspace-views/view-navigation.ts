import type { EditorModuleNavigationTarget } from "../commands/contracts";

export const EVENT_WORKSPACE_VIEW_NAVIGATION_KIND = "event-workspace-view";

export function createEventWorkspaceViewNavigationTarget(
  viewId: string
): EditorModuleNavigationTarget {
  return {
    kind: EVENT_WORKSPACE_VIEW_NAVIGATION_KIND,
    params: { viewId }
  };
}

export function eventWorkspaceViewIdFromNavigationTarget(
  target: EditorModuleNavigationTarget
): string | null {
  if (target.kind !== EVENT_WORKSPACE_VIEW_NAVIGATION_KIND) return null;
  const viewId = target.params.viewId;
  return typeof viewId === "string" ? viewId : null;
}
