import { computed, onBeforeUnmount, onMounted, reactive, shallowRef } from "vue";

export type FloatingPanelResizeHandle = "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw";

interface FloatingPanelRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface FloatingPanelOptions {
  initialWidth: number;
  initialHeight: number;
  minWidth: number;
  minHeight: number;
  viewportMargin?: number;
}

interface PointerInteraction {
  pointerId: number;
  kind: "drag" | "resize";
  handle?: FloatingPanelResizeHandle;
  startClientX: number;
  startClientY: number;
  source: FloatingPanelRect;
}

export function useDraggableResizablePanel(options: FloatingPanelOptions) {
  const viewportMargin = options.viewportMargin ?? 12;
  const geometry = reactive<FloatingPanelRect>({
    x: viewportMargin,
    y: viewportMargin,
    width: options.initialWidth,
    height: options.initialHeight
  });
  const interaction = shallowRef<PointerInteraction | null>(null);
  let initialized = false;

  const panelStyle = computed(() => ({
    left: `${geometry.x}px`,
    top: `${geometry.y}px`,
    width: `${geometry.width}px`,
    height: `${geometry.height}px`
  }));
  const isInteracting = computed(() => interaction.value !== null);

  onMounted(() => {
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", endInteraction);
    window.addEventListener("pointercancel", endInteraction);
    window.addEventListener("resize", ensureVisible);
  });

  onBeforeUnmount(() => {
    window.removeEventListener("pointermove", onPointerMove);
    window.removeEventListener("pointerup", endInteraction);
    window.removeEventListener("pointercancel", endInteraction);
    window.removeEventListener("resize", ensureVisible);
    clearInteractionState();
  });

  function ensureVisible(): void {
    if (!initialized) {
      Object.assign(geometry, centeredInitialRect(options, viewportMargin));
      initialized = true;
      return;
    }
    Object.assign(geometry, constrainRect(geometry, viewportBounds(), viewportMargin));
  }

  function beginDrag(event: PointerEvent): void {
    beginInteraction(event, "drag");
  }

  function beginResize(event: PointerEvent, handle: FloatingPanelResizeHandle): void {
    beginInteraction(event, "resize", handle);
  }

  function beginInteraction(
    event: PointerEvent,
    kind: PointerInteraction["kind"],
    handle?: FloatingPanelResizeHandle
  ): void {
    if (event.button !== 0) return;
    ensureVisible();
    event.preventDefault();
    interaction.value = {
      pointerId: event.pointerId,
      kind,
      handle,
      startClientX: event.clientX,
      startClientY: event.clientY,
      source: { ...geometry }
    };
    document.documentElement.classList.add("is-interacting-floating-panel");
  }

  function onPointerMove(event: PointerEvent): void {
    const active = interaction.value;
    if (!active || active.pointerId !== event.pointerId) return;
    event.preventDefault();
    const deltaX = event.clientX - active.startClientX;
    const deltaY = event.clientY - active.startClientY;
    const bounds = viewportBounds();
    const next = active.kind === "drag"
      ? moveRect(active.source, deltaX, deltaY, bounds, viewportMargin)
      : resizeRect(
          active.source,
          active.handle ?? "se",
          deltaX,
          deltaY,
          bounds,
          options.minWidth,
          options.minHeight,
          viewportMargin
        );
    Object.assign(geometry, next);
  }

  function endInteraction(event: PointerEvent): void {
    if (interaction.value && interaction.value.pointerId !== event.pointerId) return;
    clearInteractionState();
  }

  function clearInteractionState(): void {
    interaction.value = null;
    document.documentElement.classList.remove("is-interacting-floating-panel");
  }

  return { beginDrag, beginResize, ensureVisible, isInteracting, panelStyle };
}

function centeredInitialRect(options: FloatingPanelOptions, margin: number): FloatingPanelRect {
  const bounds = viewportBounds();
  const width = Math.min(options.initialWidth, Math.max(1, bounds.width - margin * 2));
  const height = Math.min(options.initialHeight, Math.max(1, bounds.height - margin * 2));
  return {
    x: Math.round((bounds.width - width) / 2),
    y: Math.round((bounds.height - height) / 2),
    width: Math.round(width),
    height: Math.round(height)
  };
}

function moveRect(
  source: FloatingPanelRect,
  deltaX: number,
  deltaY: number,
  bounds: { width: number; height: number },
  margin: number
): FloatingPanelRect {
  return {
    ...source,
    x: Math.round(clamp(source.x + deltaX, margin, Math.max(margin, bounds.width - margin - source.width))),
    y: Math.round(clamp(source.y + deltaY, margin, Math.max(margin, bounds.height - margin - source.height)))
  };
}

function resizeRect(
  source: FloatingPanelRect,
  handle: FloatingPanelResizeHandle,
  deltaX: number,
  deltaY: number,
  bounds: { width: number; height: number },
  requestedMinWidth: number,
  requestedMinHeight: number,
  margin: number
): FloatingPanelRect {
  const minWidth = Math.min(requestedMinWidth, Math.max(1, bounds.width - margin * 2));
  const minHeight = Math.min(requestedMinHeight, Math.max(1, bounds.height - margin * 2));
  let left = source.x;
  let top = source.y;
  let right = source.x + source.width;
  let bottom = source.y + source.height;

  if (handle.includes("w")) left += deltaX;
  if (handle.includes("e")) right += deltaX;
  if (handle.includes("n")) top += deltaY;
  if (handle.includes("s")) bottom += deltaY;

  if (handle.includes("w")) left = clamp(left, margin, right - minWidth);
  if (handle.includes("e")) right = clamp(right, left + minWidth, bounds.width - margin);
  if (handle.includes("n")) top = clamp(top, margin, bottom - minHeight);
  if (handle.includes("s")) bottom = clamp(bottom, top + minHeight, bounds.height - margin);

  return {
    x: Math.round(left),
    y: Math.round(top),
    width: Math.round(right - left),
    height: Math.round(bottom - top)
  };
}

function constrainRect(
  source: FloatingPanelRect,
  bounds: { width: number; height: number },
  margin: number
): FloatingPanelRect {
  const width = Math.min(source.width, Math.max(1, bounds.width - margin * 2));
  const height = Math.min(source.height, Math.max(1, bounds.height - margin * 2));
  return {
    x: Math.round(clamp(source.x, margin, Math.max(margin, bounds.width - margin - width))),
    y: Math.round(clamp(source.y, margin, Math.max(margin, bounds.height - margin - height))),
    width: Math.round(width),
    height: Math.round(height)
  };
}

function viewportBounds(): { width: number; height: number } {
  return { width: Math.max(1, window.innerWidth), height: Math.max(1, window.innerHeight) };
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, value));
}
