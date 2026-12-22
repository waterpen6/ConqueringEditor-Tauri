import { computed, nextTick, type ComputedRef } from "vue";
import { useVirtualRows } from "./use-virtual-rows";

export function useVirtualGroups<G, T>(
  groups: ComputedRef<readonly G[]>,
  groupKey: (group: G) => string,
  itemsOf: (group: G) => readonly T[],
  itemKey: (item: T) => string,
  rowHeight: () => number,
  headerHeight: () => number
) {
  const sections = computed(() => groups.value.map(group => ({
    group,
    key: groupKey(group),
    items: itemsOf(group)
  })));
  const rows = computed(() => sections.value.flatMap(section => [
    { key: `header:${section.key}`, section: section.key, item: null as T | null, index: -1 },
    ...section.items.map((item, index) => ({ key: itemKey(item), section: section.key, item, index }))
  ]));
  const virtual = useVirtualRows(rows, row => row.index < 0 ? headerHeight() : rowHeight());
  const windows = computed(() => {
    const visible = new Map<string, { item: T; index: number }[]>();
    for (const { item: entry } of virtual.visibleRows.value) {
      if (entry.index < 0 || entry.item === null) continue;
      const items = visible.get(entry.section) ?? [];
      items.push({ item: entry.item, index: entry.index });
      visible.set(entry.section, items);
    }
    return sections.value.map(section => {
      const items = visible.get(section.key) ?? [];
      const first = items[0]?.index ?? 0;
      const after = section.items.length - first - items.length;
      return {
        group: section.group,
        key: section.key,
        items,
        before: first * rowHeight(),
        after: after * rowHeight()
      };
    });
  });
  async function onKeydown(event: KeyboardEvent): Promise<void> {
    if (event.altKey || event.ctrlKey || event.metaKey || !["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    const element = event.target instanceof HTMLElement ? event.target.closest<HTMLElement>("[data-virtual-key]") : null;
    if (!element || !virtual.containerRef.value?.contains(element)) return;
    const entries = rows.value.filter(row => row.index >= 0);
    const index = entries.findIndex(row => row.key === element.dataset.virtualKey);
    if (index < 0) return;
    const next = event.key === "Home" ? 0 : event.key === "End" ? entries.length - 1
      : Math.max(0, Math.min(entries.length - 1, index + (event.key === "ArrowDown" ? 1 : -1)));
    const target = entries[next];
    if (!target) return;
    event.preventDefault();
    virtual.scrollToKey(target.key);
    await nextTick();
    const elements = virtual.containerRef.value?.querySelectorAll<HTMLElement>("[data-virtual-key]");
    [...elements ?? []].find(candidate => candidate.dataset.virtualKey === target.key)?.focus({ preventScroll: true });
  }
  return { ...virtual, windows, onKeydown };
}
