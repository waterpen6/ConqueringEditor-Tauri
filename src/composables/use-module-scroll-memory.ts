import { nextTick, onActivated, onBeforeUnmount, onDeactivated, onMounted, watch } from "vue";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";

 
export function useModuleScrollMemory(moduleId: string, root: () => HTMLElement | null): void {
  const shell = useShellStore();
  const workspace = useWorkspaceStore();
  const positions = new Map<HTMLElement, { top: number; left: number }>();
  let host: HTMLElement | null = null;
  let active = shell.activeModuleId === moduleId;
  let restoring = false;
  let transition = 0;

  function remember(element: HTMLElement): void {
    if (!element.isConnected || !element.getClientRects().length) return;
    if (element.scrollTop || element.scrollLeft || positions.has(element)) {
      positions.set(element, { top: element.scrollTop, left: element.scrollLeft });
    }
  }

  function capture(): void {
    if (!host) return;
    for (const element of positions.keys()) {
      if (element !== host && !host.contains(element)) positions.delete(element);
    }
    remember(host);
    for (const element of host.querySelectorAll<HTMLElement>("*")) remember(element);
  }

  function onScroll(event: Event): void {
    if (active && !restoring && event.target instanceof HTMLElement) remember(event.target);
  }

  function attach(): void {
    const next = root();
    if (next === host) return;
    host?.removeEventListener("scroll", onScroll, true);
    host = next;
    host?.addEventListener("scroll", onScroll, true);
  }

  onMounted(attach);
  watch(() => shell.activeModuleId === moduleId, (next) => {
    if (!next && active) capture();
    active = next;
    transition += 1;
  }, { flush: "sync" });
  watch(() => shell.moduleNavigationRequest, (request) => {
    if (request?.moduleId === moduleId) {
      positions.clear();
      transition += 1;
    }
  }, { flush: "sync" });
  watch(() => workspace.projectSessionGeneration, () => {
    positions.clear();
    transition += 1;
  }, { flush: "sync" });

  onActivated(() => {
    active = true;
    const current = ++transition;
    void nextTick(() => {
      if (!active || current !== transition) return;
      attach();
      restoring = true;
      try {
        for (const [element, position] of positions) {
          if (!host?.contains(element) && element !== host) continue;
          if (!element.isConnected || !element.getClientRects().length) continue;
          element.scrollTop = position.top;
          element.scrollLeft = position.left;
          
          element.dispatchEvent(new Event("scroll"));
        }
      } finally {
        restoring = false;
      }
    });
  });
  onDeactivated(() => { active = false; transition += 1; });
  onBeforeUnmount(() => {
    transition += 1;
    host?.removeEventListener("scroll", onScroll, true);
    positions.clear();
  });
}
