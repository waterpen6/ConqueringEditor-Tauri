import type { EditorModuleNavigationTarget } from "../commands/contracts";

export const CAMPAIGN_VIEW_NAVIGATION_KIND = "campaign-view";

export function createCampaignViewNavigationTarget(
  viewId: string
): EditorModuleNavigationTarget {
  return {
    kind: CAMPAIGN_VIEW_NAVIGATION_KIND,
    params: { viewId }
  };
}

export function campaignViewIdFromNavigationTarget(
  target: EditorModuleNavigationTarget
): string | null {
  if (target.kind !== CAMPAIGN_VIEW_NAVIGATION_KIND) return null;
  const viewId = target.params.viewId;
  return typeof viewId === "string" ? viewId : null;
}
