import { open, save } from "@tauri-apps/plugin-dialog";
import type { EventAssetSlotContribution } from "../event-assets";
import { selectAssetSource } from "./asset-source-picker";

export interface LocalFileFilter {
  name: string;
  extensions: string[];
}

export async function selectLocalFile(
  title: string,
  filters: LocalFileFilter[]
): Promise<string | null> {
  const selected = await open({
    title,
    multiple: false,
    directory: false,
    filters
  });
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}

export async function selectLocalFiles(
  title: string,
  filters: LocalFileFilter[]
): Promise<string[]> {
  const selected = await open({
    title,
    multiple: true,
    directory: false,
    filters
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function selectLocalDirectory(title: string): Promise<string | null> {
  const selected = await open({
    title,
    multiple: false,
    directory: true
  });
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}

export function selectEventAssetFile(
  slot: EventAssetSlotContribution
): Promise<string | null> {
  const audio = slot.acceptedKinds.includes("media-audio");
  return selectAssetSource({
    title: `选择${slot.label}`,
    filterName: slot.label,
    extensions: slot.extensions,
    libraryKinds: audio ? ["sound", "music"] : ["image"],
    importKind: audio ? "sound" : "image"
  });
}

export function selectCardUiAssetFile(label: string): Promise<string | null> {
  return selectImageAssetSource(`选择${label}`, label, ["png", "jpg", "jpeg", "webp"]);
}

export function selectCardUiTitleAssetFile(label: string): Promise<string | null> {
  return selectImageAssetSource(`选择${label}`, `${label} · 202 x 36 PNG`, ["png"]);
}

export function selectMainHudAssetFile(label: string): Promise<string | null> {
  return selectImageAssetSource(`选择${label}`, label, ["png", "jpg", "jpeg", "webp"]);
}

export function selectMapPresentationAssetFile(
  title: string,
  mimeType: string
): Promise<string | null> {
  const extensions = mimeType === "image/png"
    ? ["png"]
    : mimeType === "image/jpeg"
      ? ["jpg", "jpeg"]
      : mimeType === "image/webp"
        ? ["webp"]
        : [];
  if (!extensions.length) return Promise.resolve(null);
  return selectImageAssetSource(title, title, extensions);
}

export function selectMainMenuBackgroundFile(): Promise<string | null> {
  return selectImageAssetSource(
    "选择主菜单背景源图",
    "PNG、JPEG 或 WebP 图片",
    ["png", "jpg", "jpeg", "webp"]
  );
}

export function selectMainMenuTitleFile(): Promise<string | null> {
  return selectImageAssetSource(
    "选择主菜单标题源图",
    "PNG、JPEG 或 WebP 图片",
    ["png", "jpg", "jpeg", "webp"]
  );
}

export function selectMainMenuElementFile(label: string): Promise<string | null> {
  return selectImageAssetSource(
    `选择${label}素材`,
    "PNG、JPEG 或 WebP 图片",
    ["png", "jpg", "jpeg", "webp"]
  );
}

export function selectGeneralPortraitFile(
  title: string,
  filterName: string
): Promise<string | null> {
  return selectImageAssetSource(title, filterName, ["png", "jpg", "jpeg", "webp"]);
}

export function selectCampaignCardFile(seriesLabel: string): Promise<string | null> {
  return selectImageAssetSource(
    `选择${seriesLabel}成品卡`,
    "PNG、JPEG 或 WebP 图片",
    ["png", "jpg", "jpeg", "webp"]
  );
}

export function selectBattlePanelCoverFile(
  title: string,
  filterName: string
): Promise<string | null> {
  return selectImageAssetSource(title, filterName, ["png", "jpg", "jpeg", "webp"]);
}

export function selectBattleEntryImageFile(
  title: string,
  filterName: string
): Promise<string | null> {
  return selectImageAssetSource(title, filterName, ["png", "jpg", "jpeg", "webp"]);
}

export function selectAppIconFile(): Promise<string | null> {
  return selectImageAssetSource(
    "选择应用图标源图",
    "PNG、JPEG 或 WebP 图片",
    ["png", "jpg", "jpeg", "webp"]
  );
}

export function selectBattleMusicFile(slotLabel: string): Promise<string | null> {
  return selectAssetSource({
    title: `选择${slotLabel}`,
    filterName: "MP3 音频",
    extensions: ["mp3"],
    libraryKinds: ["music", "sound"],
    importKind: "music"
  });
}

function selectImageAssetSource(
  title: string,
  filterName: string,
  extensions: readonly string[]
): Promise<string | null> {
  return selectAssetSource({
    title,
    filterName,
    extensions,
    libraryKinds: ["image"],
    importKind: "image"
  });
}

export async function selectExportFile(
  title: string,
  defaultPath: string,
  filters: LocalFileFilter[]
): Promise<string | null> {
  return save({ title, defaultPath, filters });
}
