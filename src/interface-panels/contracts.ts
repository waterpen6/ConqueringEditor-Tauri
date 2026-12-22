import type { Component, DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";

export const INTERFACE_PANEL_API_VERSION = 1 as const;

export type InterfacePanelId = string;
export type InterfacePanelLoader = () => Promise<Component>;

export interface InterfacePanelContribution {
  apiVersion: typeof INTERFACE_PANEL_API_VERSION;
  id: InterfacePanelId;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
   
  navigation?: boolean;
  component: InterfacePanelLoader;
  componentProps?: Readonly<Record<string, unknown>>;
   
  resourceKinds?: readonly string[];
  formats?: readonly string[];
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface InterfacePanelRegistration {
  readonly id: InterfacePanelId;
  dispose(): boolean;
}

export interface InterfacePanelRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: InterfacePanelId): InterfacePanelContribution | undefined;
  getGeneration(id: InterfacePanelId): symbol | undefined;
  list(): readonly InterfacePanelContribution[];
}

export function isInterfacePanelAvailable(
  contribution: InterfacePanelContribution,
  availableResourceKinds: ReadonlySet<string>
): boolean {
  return (
    !contribution.resourceKinds?.length ||
    contribution.resourceKinds.some((kind) => availableResourceKinds.has(kind))
  );
}
