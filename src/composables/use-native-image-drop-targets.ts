import { getCurrentWebview } from "@tauri-apps/api/webview";
import { onMounted, onScopeDispose, ref, type Ref } from "vue";
import { isTauriRuntime } from "../services/tauri-client";

export type NativeImageDropRejection =
  | "single-file-required"
  | "unsupported-image";

interface NativeImageDropTargetOptions<Key extends string> {
  root: Ref<HTMLElement | null>;
  disabled?: () => boolean;
  onDrop: (key: Key, sourcePath: string) => void | Promise<void>;
  onRejected?: (reason: NativeImageDropRejection) => void;
  onError?: (error: unknown) => void;
}

export function useNativeImageDropTargets<Key extends string>(
  options: NativeImageDropTargetOptions<Key>
) {
  const activeKey = ref<Key | null>(null);
  let disposed = false;
  let unlisten: (() => void) | null = null;

  onMounted(async () => {
    if (!isTauriRuntime()) return;
    try {
      const detach = await getCurrentWebview().onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "leave") {
          activeKey.value = null;
          return;
        }
        const key = targetAt(payload.position);
        activeKey.value = key;
        if (payload.type !== "drop") return;
        activeKey.value = null;
        if (!key || options.disabled?.()) return;
        if (payload.paths.length !== 1) {
          options.onRejected?.("single-file-required");
          return;
        }
        const sourcePath = payload.paths[0]!;
        if (!/\.(?:png|jpe?g|webp)$/i.test(sourcePath)) {
          options.onRejected?.("unsupported-image");
          return;
        }
        void Promise.resolve(options.onDrop(key, sourcePath)).catch((error) => {
          options.onError?.(error);
        });
      });
      if (disposed) detach();
      else unlisten = detach;
    } catch (error) {
      options.onError?.(error);
    }
  });

  onScopeDispose(() => {
    disposed = true;
    unlisten?.();
    unlisten = null;
    activeKey.value = null;
  });

  function targetAt(position: { x: number; y: number }): Key | null {
    const root = options.root.value;
    if (!root || options.disabled?.()) return null;
    const scale = window.devicePixelRatio || 1;
    const points = [
      [position.x / scale, position.y / scale],
      [position.x, position.y]
    ] as const;
    for (const [x, y] of points) {
      const element = document.elementFromPoint(x, y);
      const target = element?.closest<HTMLElement>("[data-native-image-drop-key]");
      if (!target || !root.contains(target)) continue;
      const key = target.dataset.nativeImageDropKey;
      if (key) return key as Key;
    }
    return null;
  }

  return { activeKey };
}
