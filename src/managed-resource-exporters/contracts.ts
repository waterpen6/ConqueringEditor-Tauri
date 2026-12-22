import type { Component, DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";
import type { ProjectArtifactFormat } from "../types/contracts";

export const MANAGED_RESOURCE_EXPORTER_API_VERSION = 1 as const;

export interface ManagedResourceExporterContribution {
  apiVersion: typeof MANAGED_RESOURCE_EXPORTER_API_VERSION;
  id: string;
  resourceKind: string;
  format: ProjectArtifactFormat;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  targetLabel: string;
  targetLabelKey?: string;
  actionLabel: string;
  actionLabelKey?: string;
  busyLabel: string;
  busyLabelKey?: string;
  completedLabel: string;
  completedLabelKey?: string;
  placeholder: string;
  order: number;
  icon?: Component;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface ManagedResourceExporterRegistration {
  readonly id: string;
  dispose(): boolean;
}

export interface ManagedResourceExporterRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: string): ManagedResourceExporterContribution | undefined;
  find(
    resourceKind: string,
    format: ProjectArtifactFormat
  ): ManagedResourceExporterContribution | undefined;
  list(): readonly ManagedResourceExporterContribution[];
}
