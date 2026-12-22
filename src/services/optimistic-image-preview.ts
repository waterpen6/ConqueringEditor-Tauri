import { invoke } from "@tauri-apps/api/core";
import { shallowRef, watch } from "vue";
import type { EditorCommand, ManagedImagePreviewPayload } from "../types/contracts";
import { previewSessionIdentity, stablePreviewJson } from "./preview-revisions";

interface OptimisticPreview {
  url: string;
  revision: number | null;
  token: symbol;
}
const previews = shallowRef<ReadonlyMap<string, OptimisticPreview>>(new Map());
const activeCleanups = new Set<() => void>();
watch(previewSessionIdentity, () => {
  for (const cleanup of activeCleanups) cleanup();
}, { flush: "sync" });

function key(request: ManagedImagePreviewPayload<object>): string {
  return `${previewSessionIdentity()}:${request.resourceId}:${stablePreviewJson(request.selector)}`;
}

export function optimisticImagePreview(request: ManagedImagePreviewPayload<object> | null, identity?: string): OptimisticPreview | undefined {
  return identity ? previews.value.get(`${previewSessionIdentity()}:${identity}`)
    : request ? previews.value.get(key(request)) : undefined;
}

function targets(command: EditorCommand): ManagedImagePreviewPayload<object>[] {
  switch (command.type) {
    case "putMainHudAsset":
      return ["normal", "wide"].map((variant) => ({ resourceId: command.importId,
        selector: { element: command.element, variant, ...(command.countryTarget ? { countryTarget: command.countryTarget } : {}) } }));
    case "putCardUiAsset": return [{ resourceId: command.importId, selector: { slot: command.slot } }];
    case "replaceGeneralPortrait": return [{ resourceId: command.importId, selector: { name: command.name } }];
    case "putCountryVisualSprite": return [{ resourceId: command.importId,
      selector: { descriptorFile: command.descriptorFile, spriteName: command.spriteName } }];
    case "putConquestButtonVisual": return [{ resourceId: command.importId, selector: { conquestIndex: command.index } }];
    case "putConquestBackground": return [{ resourceId: command.importId, selector: { conquestBackgroundIndex: command.index } }];
    case "replaceMainMenuBackgrounds": return ["standard", "wide", "ultraWide", "tablet"].map((slot) => ({ resourceId: command.importId, selector: { slot } }));
    default: return [];
  }
}

export function beginOptimisticImageReplacement(command: EditorCommand, identity?: string) {
  const requests = targets(command);
  if ((!requests.length && !identity) || !("sourcePath" in command)) return null;
  while (activeCleanups.size >= 4) activeCleanups.values().next().value?.();
  const session = previewSessionIdentity();
  const keys = identity ? [`${session}:${identity}`] : requests.map(key);
  const token = Symbol();
  let disposed = false;
  let revision: number | null = null;
  let url: string | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const publish = () => {
    if (!url || disposed || previewSessionIdentity() !== session) return;
    const next = new Map(previews.value);
    for (const id of keys) next.set(id, { url, revision, token });
    previews.value = next;
  };
  const remove = () => {
    activeCleanups.delete(remove);
    disposed = true;
    clearTimeout(timer);
    const next = new Map(previews.value);
    for (const id of keys) if (next.get(id)?.token === token) next.delete(id);
    previews.value = next;
    if (url) URL.revokeObjectURL(url);
    url = null;
  };
  activeCleanups.add(remove);
  void invoke<ArrayBuffer>("read_import_image", { path: command.sourcePath }).then(async (buffer) => {
    if (disposed || previewSessionIdentity() !== session) return;
    const bytes = new Uint8Array(buffer);
    const mimeType = bytes[0] === 0x89 ? "image/png" : bytes[0] === 0xff ? "image/jpeg" : "image/webp";
    const sourceUrl = URL.createObjectURL(new Blob([buffer], { type: mimeType }));
    const image = new Image();
    image.src = sourceUrl;
    try { await image.decode(); }
    catch { URL.revokeObjectURL(sourceUrl); return; }
    if (disposed || previewSessionIdentity() !== session) { URL.revokeObjectURL(sourceUrl); return; }
    url = sourceUrl;
    publish();
  }).catch(() => {
    
  });
  return {
    commit(nextRevision: number) {
      revision = nextRevision;
      publish();
      timer = setTimeout(remove, 60_000);
    },
    rollback: remove
  };
}
