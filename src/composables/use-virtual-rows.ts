import {
  computed,
  nextTick,
  onActivated,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
  type ComputedRef
} from "vue";

export interface VirtualRowItem {
  key: string;
}

export interface VirtualRowEntry<T> {
  item: T;
  index: number;
  offset: number;
  size: number;
}

export interface VirtualRowsOptions {
  overscan?: number;
  initialViewportSize?: number;
}

export function useVirtualRows<T extends VirtualRowItem>(
  rows: ComputedRef<readonly T[]>,
  sizeOf: (item: T) => number,
  options: VirtualRowsOptions = {}
) {
  const containerRef = ref<HTMLElement | null>(null);
  const scrollOffset = ref(0);
  const viewportSize = ref(options.initialViewportSize ?? 600);
  const overscan = options.overscan ?? 240;
  let resizeObserver: ResizeObserver | null = null;

  const layout = computed<readonly VirtualRowEntry<T>[]>(() => {
    let offset = 0;
    return rows.value.map((item, index) => {
      const size = Math.max(1, sizeOf(item));
      const entry = { item, index, offset, size };
      offset += size;
      return entry;
    });
  });
  const totalSize = computed(() => {
    const last = layout.value.at(-1);
    return last ? last.offset + last.size : 0;
  });
  const visibleRows = computed<readonly VirtualRowEntry<T>[]>(() => {
    const entries = layout.value;
    if (entries.length === 0) return [];
    const start = Math.max(0, scrollOffset.value - overscan);
    const end = scrollOffset.value + viewportSize.value + overscan;
    const first = firstVisibleIndex(entries, start);
    const last = lastVisibleIndex(entries, end);
    return entries.slice(first, last + 1);
  });

  function measure(): void {
    const size = containerRef.value?.clientHeight ?? 0;
    if (size <= 0) return;
    viewportSize.value = size;
    clampScrollOffset();
  }

  function onScroll(event: Event): void {
    const target = event.currentTarget;
    if (!(target instanceof HTMLElement)) return;
    if (!target.isConnected || target.clientHeight <= 0) return;
    scrollOffset.value = target.scrollTop;
  }

  function scrollToKey(key: string, align: "auto" | "start" | "center" = "auto"): void {
    const container = containerRef.value;
    const entry = layout.value.find((candidate) => candidate.item.key === key);
    if (!container || !entry) return;
    const viewportEnd = container.scrollTop + viewportSize.value;
    const entryEnd = entry.offset + entry.size;
    if (align === "auto" && entry.offset >= container.scrollTop && entryEnd <= viewportEnd) return;
    const nextOffset = align === "center"
      ? entry.offset - (viewportSize.value - entry.size) / 2
      : align === "start" || entry.offset < container.scrollTop
        ? entry.offset
        : entryEnd - viewportSize.value;
    container.scrollTop = Math.max(0, Math.min(nextOffset, totalSize.value - viewportSize.value));
    scrollOffset.value = container.scrollTop;
  }

  function clampScrollOffset(): void {
    const maximum = Math.max(0, totalSize.value - viewportSize.value);
    if (scrollOffset.value <= maximum) return;
    scrollOffset.value = maximum;
    if (containerRef.value) containerRef.value.scrollTop = maximum;
  }

  onMounted(() => {
    measure();
    if (typeof ResizeObserver !== "undefined") {
      resizeObserver = new ResizeObserver(measure);
      if (containerRef.value) resizeObserver.observe(containerRef.value);
    }
    window.addEventListener("resize", measure);
  });

  watch(containerRef, (container, previous) => {
    if (previous) resizeObserver?.unobserve(previous);
    if (container) {
      resizeObserver?.observe(container);
      scrollOffset.value = container.scrollTop;
      measure();
    }
  }, { flush: "post" });
  onActivated(() => {
    measure();
    if (containerRef.value) containerRef.value.scrollTop = scrollOffset.value;
  });

  onBeforeUnmount(() => {
    resizeObserver?.disconnect();
    window.removeEventListener("resize", measure);
  });

  watch(rows, () => void nextTick(clampScrollOffset), { flush: "post" });

  return {
    containerRef,
    onScroll,
    scrollToKey,
    totalSize,
    visibleRows,
    viewportSize
  };
}

function firstVisibleIndex<T>(entries: readonly VirtualRowEntry<T>[], offset: number): number {
  let low = 0;
  let high = entries.length;
  while (low < high) {
    const middle = Math.floor((low + high) / 2);
    const entry = entries[middle]!;
    if (entry.offset + entry.size < offset) low = middle + 1;
    else high = middle;
  }
  return Math.min(low, entries.length - 1);
}

function lastVisibleIndex<T>(entries: readonly VirtualRowEntry<T>[], offset: number): number {
  let low = 0;
  let high = entries.length;
  while (low < high) {
    const middle = Math.floor((low + high) / 2);
    if (entries[middle]!.offset <= offset) low = middle + 1;
    else high = middle;
  }
  return Math.max(0, low - 1);
}
