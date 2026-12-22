import type { Component } from "vue";
import type { EditorCommandId, EditorCommandRuntime } from "../commands/contracts";

export const SHELL_CONTRIBUTION_API_VERSION = 1 as const;

export type ShellContributionId = string;
export type ShellSurfaceLoader = () => Promise<Component>;
export type ToolbarPlacement = "leading" | "trailing";
export type ToolbarPresentation = "icon" | "quiet" | "primary";
export type ToolbarResponsiveBehavior =
  | "persistent"
  | "compact-icon"
  | "compact-hidden"
  | "medium-hidden"
  | "narrow-hidden";
export type StatusPlacement = "leading" | "trailing";

interface ShellContributionBase {
  apiVersion: typeof SHELL_CONTRIBUTION_API_VERSION;
  id: ShellContributionId;
  label: string;
  labelKey?: string;
  order: number;
}

export interface ToolbarActionContribution extends ShellContributionBase {
  kind: "toolbar-action";
  commandId: EditorCommandId;
  placement: ToolbarPlacement;
  group: string;
  presentation: ToolbarPresentation;
  showLabel: boolean;
  responsive: ToolbarResponsiveBehavior;
  busy?: Readonly<{
    source: "workspace" | "background";
    action?: string;
    label: string;
    labelKey?: string;
  }>;
}

export interface StatusItemContribution extends ShellContributionBase {
  kind: "status-item";
  placement: StatusPlacement;
  component: ShellSurfaceLoader;
  componentProps?: Readonly<Record<string, unknown>>;
}

export interface SettingsPanelContribution extends ShellContributionBase {
  kind: "settings-panel";
  description: string;
  descriptionKey?: string;
  icon: Component;
  component: ShellSurfaceLoader;
  componentProps?: Readonly<Record<string, unknown>>;
}

export interface GlobalOverlayContribution extends ShellContributionBase {
  kind: "global-overlay";
  component: ShellSurfaceLoader;
  componentProps?: Readonly<Record<string, unknown>>;
  isVisible(runtime: EditorCommandRuntime): boolean;
}

export interface LauncherPanelContribution extends ShellContributionBase {
  kind: "launcher-panel";
  component: ShellSurfaceLoader;
  componentProps?: Readonly<Record<string, unknown>>;
}

export interface BackgroundServiceContribution extends ShellContributionBase {
  kind: "background-service";
  component: ShellSurfaceLoader;
  componentProps?: Readonly<Record<string, unknown>>;
}

export type ShellContribution =
  | ToolbarActionContribution
  | StatusItemContribution
  | SettingsPanelContribution
  | GlobalOverlayContribution
  | LauncherPanelContribution
  | BackgroundServiceContribution;

export interface ShellContributionRegistration {
  readonly id: ShellContributionId;
  dispose(): boolean;
}
