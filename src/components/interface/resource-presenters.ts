export const MAIN_MENU_BACKGROUNDS_IMPORT_ID = "project-main-menu-backgrounds";
export const MAIN_MENU_TITLE_ATLASES_IMPORT_ID = "project-main-menu-title-atlases";
export const CAMPAIGN_CARD_ATLASES_IMPORT_ID = "project-campaign-card-atlases";
export const BATTLE_MUSIC_IMPORT_ID = "project-battle-music";
export const APP_ICONS_IMPORT_ID = "project-app-icons";
export const APP_NAMES_IMPORT_ID = "project-app-names";

export interface ResourceInventoryState {
  initialized: boolean;
  complete: boolean;
}

export function projectStatusKey(project: ResourceInventoryState): string {
  if (project.complete) return "interface.workspace.status.complete";
  if (project.initialized) return "interface.workspace.status.partial";
  return "interface.workspace.status.empty";
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

export function shortHash(hash: string): string {
  return hash.length <= 20 ? hash : `${hash.slice(0, 8)}...${hash.slice(-8)}`;
}

export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
