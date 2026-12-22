import { computed, onBeforeUnmount, ref } from "vue";

interface ResizableSidebarOptions {
  storageKey: string;
  initialWidth: number;
  minWidth: number;
  maxWidth: number;
  cssVariable?: `--${string}`;
  direction?: 1 | -1;
}

export function useResizableSidebar(options: ResizableSidebarOptions) {
  const stored = readStoredWidth(options.storageKey);
  const width = ref(clamp(stored ?? options.initialWidth, options.minWidth, options.maxWidth));
  const collapsed = ref(false);
  let originX = 0;
  let originWidth = width.value;

  const layoutStyle = computed(() => ({
    [options.cssVariable ?? "--workspace-sidebar-width"]:
      collapsed.value ? "0px" : `${width.value}px`
  }));

  function beginResize(event: PointerEvent): void {
    if (collapsed.value || event.button !== 0) return;
    event.preventDefault();
    originX = event.clientX;
    originWidth = width.value;
    window.addEventListener("pointermove", resize);
    window.addEventListener("pointerup", endResize, { once: true });
    window.addEventListener("pointercancel", endResize, { once: true });
    document.documentElement.classList.add("is-resizing-workspace-sidebar");
  }

  function resize(event: PointerEvent): void {
    width.value = clamp(
      originWidth + (event.clientX - originX) * (options.direction ?? 1),
      options.minWidth,
      options.maxWidth
    );
  }

  function endResize(): void {
    window.removeEventListener("pointermove", resize);
    window.removeEventListener("pointerup", endResize);
    window.removeEventListener("pointercancel", endResize);
    document.documentElement.classList.remove("is-resizing-workspace-sidebar");
    try {
      window.localStorage.setItem(options.storageKey, String(width.value));
    } catch {
      
    }
  }

  function toggle(): void {
    collapsed.value = !collapsed.value;
  }

  function adjust(delta: number): void {
    width.value = clamp(width.value + delta, options.minWidth, options.maxWidth);
    persist();
  }

  function reset(): void {
    width.value = clamp(options.initialWidth, options.minWidth, options.maxWidth);
    persist();
  }

  function persist(): void {
    try {
      window.localStorage.setItem(options.storageKey, String(width.value));
    } catch {
      
    }
  }

  onBeforeUnmount(() => {
    window.removeEventListener("pointermove", resize);
    window.removeEventListener("pointerup", endResize);
    window.removeEventListener("pointercancel", endResize);
    document.documentElement.classList.remove("is-resizing-workspace-sidebar");
  });

  return { adjust, beginResize, collapsed, layoutStyle, reset, toggle, width };
}

function readStoredWidth(key: string): number | null {
  try {
    const stored = window.localStorage.getItem(key);
    if (stored === null || stored.trim() === "") return null;
    const parsed = Number(stored);
    return Number.isFinite(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.max(minimum, Math.min(maximum, Math.round(value)));
}
