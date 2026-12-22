import type { Component, DeepReadonly, Ref } from "vue";

export const CAMPAIGN_VIEW_API_VERSION = 1 as const;
export type CampaignViewId = string;
export type CampaignViewLoader = () => Promise<Component>;

export interface CampaignWorkspaceViewContribution {
  apiVersion: typeof CAMPAIGN_VIEW_API_VERSION;
  id: CampaignViewId;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  icon: Component;
  component: CampaignViewLoader;
  componentProps?: Readonly<Record<string, unknown>>;
  capability?: string;
}

export interface CampaignWorkspaceViewRegistration {
  readonly id: CampaignViewId;
  dispose(): boolean;
}

export interface CampaignWorkspaceViewRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: CampaignViewId): CampaignWorkspaceViewContribution | undefined;
  list(): readonly CampaignWorkspaceViewContribution[];
}
