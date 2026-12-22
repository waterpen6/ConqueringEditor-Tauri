import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface LoadedKeybindingProfile {
  contents: string;
  path: string;
}

const profileFilters = [{ name: "ConqueringEditor Keybindings", extensions: ["json"] }];

export async function chooseAndReadKeybindingProfile(): Promise<LoadedKeybindingProfile | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    filters: profileFilters
  });
  if (!selected || Array.isArray(selected)) return null;
  const contents = await invoke<string>("read_keybinding_profile_file", { path: selected });
  return { contents, path: selected };
}

export async function chooseAndWriteKeybindingProfile(contents: string): Promise<string | null> {
  const selected = await save({
    defaultPath: "conquering-editor-keybindings.json",
    filters: profileFilters
  });
  if (!selected) return null;
  return invoke<string>("write_keybinding_profile_file", { path: selected, contents });
}
