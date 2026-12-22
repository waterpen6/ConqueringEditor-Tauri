import {
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
  type Ref
} from "vue";

interface CanvasViewportZoomOptions {
  viewport: Ref<HTMLElement | null>;
  canvas: Ref<HTMLElement | null>;
  contentWidth: () => number;
  contentHeight: () => number;
  zoom: () => number;
  setZoom: (value: number) => void;
  zoomStep: number;
  fitPadding?: number;
  maximumFitZoom?: number;
}

export function useCanvasViewportZoom(options: CanvasViewportZoomOptions) {
  const autoFit = ref(true);
  let resizeObserver: ResizeObserver | null = null;

  function fitCanvas(): void {
    const viewport = options.viewport.value;
    if (!autoFit.value || !viewport || viewport.clientWidth <= 0 || viewport.clientHeight <= 0) return;
    const padding = options.fitPadding ?? 0;
    const availableWidth = Math.max(1, viewport.clientWidth - padding * 2);
    const availableHeight = Math.max(1, viewport.clientHeight - padding * 2);
    const width = Math.max(1, options.contentWidth());
    const height = Math.max(1, options.contentHeight());
    const exactZoom = Math.min(
      options.maximumFitZoom ?? Number.POSITIVE_INFINITY,
      availableWidth / width,
      availableHeight / height
    );
    const fittedZoom = Math.floor(exactZoom / options.zoomStep + 1e-6)
      * options.zoomStep;
    options.setZoom(Math.max(options.zoomStep, fittedZoom));
  }

  function zoomAt(value: number, clientX?: number, clientY?: number): void {
    const viewport = options.viewport.value;
    const canvas = options.canvas.value;
    const currentZoom = options.zoom();
    let anchorX = 0.5;
    let anchorY = 0.5;

    if (viewport && canvas && clientX !== undefined && clientY !== undefined) {
      const bounds = canvas.getBoundingClientRect();
      if (bounds.width > 0 && bounds.height > 0) {
        anchorX = clamp((clientX - bounds.left) / bounds.width, 0, 1);
        anchorY = clamp((clientY - bounds.top) / bounds.height, 0, 1);
      }
    }

    options.setZoom(value);
    if (!viewport || !canvas || Math.abs(options.zoom() - currentZoom) < 0.001) return;

    void nextTick(() => {
      const nextBounds = canvas.getBoundingClientRect();
      if (clientX !== undefined) {
        viewport.scrollLeft += nextBounds.left + nextBounds.width * anchorX - clientX;
      }
      if (clientY !== undefined) {
        viewport.scrollTop += nextBounds.top + nextBounds.height * anchorY - clientY;
      }
    });
  }

  function changeZoom(delta: number): void {
    autoFit.value = false;
    const viewport = options.viewport.value;
    const bounds = viewport?.getBoundingClientRect();
    zoomAt(
      options.zoom() + delta,
      bounds ? bounds.left + bounds.width / 2 : undefined,
      bounds ? bounds.top + bounds.height / 2 : undefined
    );
  }

  function onWheel(event: WheelEvent): void {
    if (event.deltaY === 0) return;
    event.preventDefault();
    autoFit.value = false;
    const pixelDelta = event.deltaMode === WheelEvent.DOM_DELTA_LINE
      ? event.deltaY * 16
      : event.deltaMode === WheelEvent.DOM_DELTA_PAGE
        ? event.deltaY * Math.max(1, options.viewport.value?.clientHeight ?? 1)
        : event.deltaY;
    const increments = clamp(Math.ceil(Math.abs(pixelDelta) / 100), 1, 4);
    const direction = pixelDelta < 0 ? 1 : -1;
    zoomAt(
      options.zoom() + direction * options.zoomStep * increments,
      event.clientX,
      event.clientY
    );
  }

  function resetZoom(): void {
    autoFit.value = true;
    fitCanvas();
  }

  onMounted(() => {
    if (typeof ResizeObserver !== "undefined") {
      resizeObserver = new ResizeObserver(fitCanvas);
      if (options.viewport.value) resizeObserver.observe(options.viewport.value);
    }
    window.addEventListener("resize", fitCanvas);
    void nextTick(fitCanvas);
  });

  watch(options.viewport, (viewport, previous) => {
    if (previous) resizeObserver?.unobserve(previous);
    if (viewport) resizeObserver?.observe(viewport);
    void nextTick(fitCanvas);
  }, { flush: 'post' });

  onBeforeUnmount(() => {
    resizeObserver?.disconnect();
    window.removeEventListener("resize", fitCanvas);
  });

  return {
    autoFit,
    changeZoom,
    fitCanvas,
    onWheel,
    resetZoom
  };
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, value));
}
