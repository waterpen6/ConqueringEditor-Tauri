import { onBeforeUnmount, watch, type Ref } from "vue";

const dialogStack: HTMLElement[] = [];
const originalInertStates = new Map<HTMLElement, boolean>();
let bodyObserver: MutationObserver | null = null;

export function useExclusiveBodyDialog(
  root: Ref<HTMLElement | null>,
  enabled?: Readonly<Ref<boolean>>
): void {
  let registeredRoot: HTMLElement | null = null;
  function unregister(): void {
    if (!registeredRoot) return;
    const index = dialogStack.lastIndexOf(registeredRoot);
    if (index >= 0) dialogStack.splice(index, 1);
    registeredRoot = null;
    applyDialogIsolation();
  }

  watch([root, () => enabled?.value ?? true], ([dialog, active]) => {
    if (registeredRoot === dialog && active) return;
    unregister();
    if (!dialog || !active || typeof document === "undefined") return;
    registeredRoot = dialog;
    dialogStack.push(dialog);
    ensureObserver();
    applyDialogIsolation();
  }, { immediate: true, flush: "post" });

  onBeforeUnmount(unregister);
}

function ensureObserver(): void {
  if (bodyObserver || typeof MutationObserver === "undefined") return;
  bodyObserver = new MutationObserver(applyDialogIsolation);
  bodyObserver.observe(document.body, { childList: true });
}

function applyDialogIsolation(): void {
  if (typeof document === "undefined") return;
  const activeDialog = [...dialogStack].reverse().find((dialog) => dialog.isConnected) ?? null;
  if (!activeDialog) {
    bodyObserver?.disconnect();
    bodyObserver = null;
    restoreOriginalInertStates();
    return;
  }

  for (const child of document.body.children) {
    if (!(child instanceof HTMLElement)) continue;
    if (!originalInertStates.has(child)) originalInertStates.set(child, child.inert);
    const containsActiveDialog = child === activeDialog || child.contains(activeDialog);
    child.inert = !containsActiveDialog;
  }

  for (const child of [...originalInertStates.keys()]) {
    if (child.isConnected) continue;
    originalInertStates.delete(child);
  }
}

function restoreOriginalInertStates(): void {
  for (const [element, inert] of originalInertStates) {
    if (element.isConnected) element.inert = inert;
  }
  originalInertStates.clear();
}
