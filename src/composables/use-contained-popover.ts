import { nextTick, onBeforeUnmount, onMounted, ref, watch, type Ref } from "vue";

export function containedPopoverStyle(
  anchor: Pick<DOMRect, "top" | "bottom">,
  boundary: Pick<DOMRect, "top" | "bottom">,
  viewportHeight: number,
  maximumHeight: number,
  gap: number
): Record<string, string> {
  const above = Math.max(0, anchor.top - Math.max(8, boundary.top) - gap);
  const below = Math.max(0, Math.min(viewportHeight - 8, boundary.bottom) - anchor.bottom - gap);
  const upwards = below < maximumHeight && above > below;
  return {
    top: upwards ? "auto" : `calc(100% + ${gap}px)`,
    bottom: upwards ? `calc(100% + ${gap}px)` : "auto",
    maxHeight: `${Math.floor(Math.min(maximumHeight, upwards ? above : below))}px`
  };
}

export function useContainedPopover(
  anchor: Ref<HTMLElement | null>,
  isOpen: () => boolean,
  boundarySelector: string,
  maximumHeight = 320,
  gap = 6
): Ref<Record<string, string>> {
  const style = ref<Record<string, string>>({});
  function update(): void {
    const element = anchor.value;
    if (!isOpen() || !element) return;
    const boundary = element.closest<HTMLElement>(boundarySelector);
    if (!boundary) return;
    style.value = containedPopoverStyle(element.getBoundingClientRect(), boundary.getBoundingClientRect(), window.innerHeight, maximumHeight, gap);
  }
  watch(() => [anchor.value, isOpen()], () => void nextTick(update), { flush: "post" });
  onMounted(() => {
    window.addEventListener("resize", update);
    document.addEventListener("scroll", update, true);
  });
  onBeforeUnmount(() => {
    window.removeEventListener("resize", update);
    document.removeEventListener("scroll", update, true);
  });
  return style;
}
