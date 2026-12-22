import type { EditorModuleNavigationTarget } from "../commands/contracts";

export const SETTINGS_PANEL_NAVIGATION_KIND = "settings-panel";

export function createSettingsPanelNavigationTarget(
  panelId: string
): EditorModuleNavigationTarget {
  return {
    kind: SETTINGS_PANEL_NAVIGATION_KIND,
    params: { panelId }
  };
}

export function settingsPanelIdFromNavigationTarget(
  target: EditorModuleNavigationTarget
): string | null {
  if (target.kind !== SETTINGS_PANEL_NAVIGATION_KIND) return null;
  const panelId = target.params.panelId;
  return typeof panelId === "string" ? panelId : null;
}
