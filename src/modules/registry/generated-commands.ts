import type { Component } from "vue";
import { createCampaignViewNavigationTarget } from "../../campaign-views/view-navigation";
import {
  EDITOR_COMMAND_API_VERSION,
  type EditorCommandContribution,
  type EditorModuleNavigationTarget
} from "../../commands/contracts";
import { createEventWorkspaceViewNavigationTarget } from "../../event-workspace-views/view-navigation";
import { createInterfaceViewNavigationTarget } from "../../interface-panels/view-navigation";
import { mapContextActionShortcutCommand } from "../../map-context-actions/shortcuts";
import { mapToolShortcutCommand } from "../../map-tools/shortcuts";
import { createSettingsPanelNavigationTarget } from "../../shell-contributions/settings-navigation";
import type { EditorModuleContribution } from "../contracts";

const NAVIGATION_ORDER = 20_000;

export function generatedEditorCommands(
  contribution: EditorModuleContribution
): readonly EditorCommandContribution[] {
  const commands: EditorCommandContribution[] = [];

  contribution.campaignViews?.forEach((view) => {
    commands.push(navigationCommand({
      id: `navigation.campaign.${view.id}`,
      module: contribution,
      targetModuleId: "campaign",
      target: createCampaignViewNavigationTarget(view.id),
      childId: view.id,
      label: view.label,
      labelKey: view.labelKey,
      description: view.description,
      descriptionKey: view.descriptionKey,
      icon: view.icon,
      order: NAVIGATION_ORDER + view.order
    }));
  });

  contribution.eventWorkspaceViews?.forEach((view) => {
    commands.push(navigationCommand({
      id: `navigation.events.${view.id}`,
      module: contribution,
      targetModuleId: "events",
      target: createEventWorkspaceViewNavigationTarget(view.id),
      childId: view.id,
      label: view.label,
      labelKey: view.labelKey,
      description: view.description,
      descriptionKey: view.descriptionKey,
      icon: contribution.icon,
      order: NAVIGATION_ORDER + 1_000 + view.order
    }));
  });

  contribution.interfacePanels?.forEach((panel) => {
    if (panel.navigation === false || hasDedicatedPanelOpenCommand(contribution, panel.id)) return;
    commands.push(navigationCommand({
      id: `navigation.interface.${panel.id}`,
      module: contribution,
      targetModuleId: "interface",
      target: createInterfaceViewNavigationTarget(panel.id),
      childId: panel.id,
      label: panel.label,
      labelKey: panel.labelKey,
      description: panel.description,
      descriptionKey: panel.descriptionKey,
      icon: contribution.icon,
      order: NAVIGATION_ORDER + 2_000 + panel.order
    }));
  });

  contribution.shellContributions?.forEach((item) => {
    if (item.kind !== "settings-panel") return;
    commands.push(navigationCommand({
      id: `navigation.settings.${item.id}`,
      module: contribution,
      targetModuleId: "settings",
      target: createSettingsPanelNavigationTarget(item.id),
      childId: item.id,
      label: item.label,
      labelKey: item.labelKey,
      description: item.description,
      descriptionKey: item.descriptionKey,
      icon: item.icon,
      order: NAVIGATION_ORDER + 3_000 + item.order
    }));
  });

  contribution.mapContextActions?.forEach((action) => {
    commands.push(mapContextActionShortcutCommand(action));
  });

  contribution.mapTools?.forEach((tool) => {
    commands.push(mapToolShortcutCommand(tool));
  });

  return commands;
}

interface NavigationCommandOptions {
  readonly id: string;
  readonly module: EditorModuleContribution;
  readonly targetModuleId: string;
  readonly target: EditorModuleNavigationTarget;
  readonly childId: string;
  readonly label: string;
  readonly labelKey?: string;
  readonly description: string;
  readonly descriptionKey?: string;
  readonly icon: Component;
  readonly order: number;
}

function navigationCommand(options: NavigationCommandOptions): EditorCommandContribution {
  return {
    apiVersion: EDITOR_COMMAND_API_VERSION,
    id: options.id,
    label: options.label,
    labelKey: options.labelKey,
    description: options.description,
    descriptionKey: options.descriptionKey,
    keywords: uniqueKeywords([
      options.module.label,
      options.module.labelKey ?? "",
      options.module.description,
      options.module.descriptionKey ?? "",
      options.module.id,
      options.label,
      options.labelKey ?? "",
      options.description,
      options.descriptionKey ?? "",
      options.childId,
      "二级菜单",
      "子页面",
      "页签",
      "标签页",
      "打开",
      "导航",
      "快捷键",
      "secondary menu",
      "submenu",
      "tab",
      "view",
      "open",
      "navigation",
      "shortcut"
    ]),
    icon: options.icon,
    order: options.order,
    defaultBindings: [],
    allowInEditable: false,
    run: (runtime) => {
      runtime.navigateToModule(options.targetModuleId, options.target);
    }
  };
}

function hasDedicatedPanelOpenCommand(
  contribution: EditorModuleContribution,
  panelId: string
): boolean {
  return contribution.navigation === false
    && panelId === `${contribution.id}.workspace`
    && (contribution.commands ?? []).some((command) => command.id === `${contribution.id}.open`);
}

function uniqueKeywords(values: readonly string[]): readonly string[] {
  return [...new Set(values.map((value) => value.trim()).filter(Boolean))];
}
