import { coreCommands } from "./core-commands";
import { KeybindingRegistry } from "./keybinding-registry";
import { EditorCommandRegistry } from "./registry";

export const editorKeybindingRegistry = new KeybindingRegistry();
export const editorCommandRegistry = new EditorCommandRegistry(
  editorKeybindingRegistry,
  coreCommands
);

export * from "./contracts";
export * from "./core-commands";
export * from "./dispatcher";
export * from "./input-binding";
export * from "./keybinding-registry";
export * from "./registry";
export * from "./shortcut-search";
export * from "./shortcut-menu";
