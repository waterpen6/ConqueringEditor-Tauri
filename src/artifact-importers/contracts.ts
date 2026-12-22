import type { Component, DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";
import type { ProjectImportFormatHint } from "../types/contracts";

export const ARTIFACT_IMPORTER_API_VERSION = 1 as const;

export type ArtifactImportSourceKind = "file" | "directory";

export interface ArtifactImporterContribution {
  apiVersion: typeof ARTIFACT_IMPORTER_API_VERSION;
  id: string;
  formatHint: ProjectImportFormatHint;
  sourceKinds: readonly ArtifactImportSourceKind[];
  fileExtensions: readonly string[];
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  pathLabel: string;
  pathLabelKey?: string;
  placeholder: string;
  placeholderKey?: string;
  actionLabel: string;
  actionLabelKey?: string;
  filePickerLabel: string;
  filePickerLabelKey?: string;
  directoryPickerLabel?: string;
  directoryPickerLabelKey?: string;
  filterLabel: string;
  filterLabelKey?: string;
  order: number;
  icon: Component;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface ArtifactImporterRegistration {
  readonly id: string;
  dispose(): boolean;
}

export interface ArtifactImporterRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: string): ArtifactImporterContribution | undefined;
  list(): readonly ArtifactImporterContribution[];
}
