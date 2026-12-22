import type { Component } from "vue";

export const EDITOR_COMMAND_API_VERSION = 1 as const;
export const KEYBINDING_API_VERSION = 1 as const;

export type EditorCommandId = string;
export type InputBinding = string;
export type MapResourceDialogMode = "manage" | "import" | "export";
export type EditorModuleNavigationValue = string | number | boolean;

export interface EditorModuleNavigationTarget {
  readonly kind: string;
  readonly params: Readonly<Record<string, EditorModuleNavigationValue>>;
}

export interface EditorCommandRuntime {
  readonly activeModuleId: string;
  readonly commandPaletteOpen: boolean;
  readonly globalSearchOpen: boolean;
  readonly mapResourceDialogMode: MapResourceDialogMode | null;
  readonly startupNoticeOpen?: boolean;
  readonly helpOpen?: boolean;
  readonly transientPanelsOpen: boolean;
  readonly workspaceBusy: boolean;
  readonly backgroundOperationActive: boolean;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  readonly hasInspector: boolean;
  activateModule(moduleId: string): boolean;
  navigateToModule(moduleId: string, target: EditorModuleNavigationTarget): boolean;
  openCommandPalette(): void;
  closeCommandPalette(): void;
  openGlobalSearch(): void;
  closeGlobalSearch(): void;
  closeTransientPanels(): void;
  save(): void | Promise<void>;
  undo(): void | Promise<void>;
  redo(): void | Promise<void>;
  validate(): void | Promise<void>;
  openMapResourceDialog(mode: MapResourceDialogMode): void;
  closeMapResourceDialog(): void;
  acceptStartupNotice?(): void;
  openHelp?(): void;
  closeHelp?(): void;
  buildRemakeDebugApk(): void | Promise<void>;
  toggleTheme(): void;
  toggleTransparency(): void;
  adjustFontScale(direction: -1 | 1): void;
  resetFontScale(): void;
  toggleNavigation(): void;
  toggleInspector(): void;
  toggleToolbar(): void;
  toggleStatusDock(): void;
}

export interface EditorCommandContribution {
  apiVersion: typeof EDITOR_COMMAND_API_VERSION;
  id: EditorCommandId;
  label: string;
  labelKey?: string;
  description?: string;
  descriptionKey?: string;
  keywords?: readonly string[];
  icon?: Component;
  order?: number;
  defaultBindings?: readonly InputBinding[];
  bindingContext?: string;
  allowInEditable?: boolean;
  isVisible?(runtime: EditorCommandRuntime): boolean;
  isEnabled?(runtime: EditorCommandRuntime): boolean;
  run(runtime: EditorCommandRuntime): void | Promise<void>;
}

export interface EditorCommandRegistration {
  readonly id: EditorCommandId;
  dispose(): boolean;
}

export interface KeybindingContribution {
  apiVersion: typeof KEYBINDING_API_VERSION;
  commandId: EditorCommandId;
  ownerId: string;
  defaultBindings: readonly InputBinding[];
  context: string;
  allowInEditable: boolean;
}

export interface KeybindingDescriptor extends KeybindingContribution {
  override: InputBinding | null | undefined;
  effectiveBindings: readonly InputBinding[];
}

export interface KeybindingRegistration {
  readonly commandId: EditorCommandId;
  dispose(): boolean;
}

export interface KeybindingConflict {
  binding: InputBinding;
  context: string;
  commandIds: readonly EditorCommandId[];
}

export interface KeybindingUpdateResult {
  accepted: boolean;
  binding?: InputBinding;
  conflictWith?: readonly EditorCommandId[];
  reason?: string;
}

export interface KeybindingOverrideReplacementResult {
  accepted: boolean;
  conflicts: readonly KeybindingConflict[];
  importedOverrideCount: number;
  unknownCommandIds: readonly EditorCommandId[];
  reason?: string;
}

export interface InputEventContext {
  readonly editableTarget: boolean;
  readonly activeContexts: readonly string[];
}

export interface InputResolution {
  binding: InputBinding;
  commandId?: EditorCommandId;
  conflict?: KeybindingConflict;
}
