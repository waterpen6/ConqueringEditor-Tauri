import { nextTick, onBeforeUnmount, onMounted, type Ref } from "vue";

const FOCUSABLE_SELECTOR = [
  "button:not([disabled])",
  "a[href]",
  "input:not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "[tabindex]:not([tabindex='-1'])"
].join(",");

export function useDialogFocus(
  dialog: Ref<HTMLElement | null>,
  initialFocus?: () => HTMLElement | null
) {
  const returnFocus =
    typeof document !== "undefined" && document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;

  onMounted(() => {
    void nextTick(() => (initialFocus?.() ?? focusableElements(dialog.value)[0])?.focus());
  });

  onBeforeUnmount(() => {
    if (!returnFocus?.isConnected) return;
    void nextTick(() => returnFocus.focus());
  });

  function trapFocus(event: KeyboardEvent): void {
    if (event.key !== "Tab") return;
    const focusable = focusableElements(dialog.value);
    if (focusable.length === 0) {
      event.preventDefault();
      dialog.value?.focus();
      return;
    }

    const first = focusable[0];
    const last = focusable.at(-1);
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last?.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first?.focus();
    }
  }

  return { trapFocus };
}

function focusableElements(root: HTMLElement | null): HTMLElement[] {
  if (!root) return [];
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)].filter(
    (element) =>
      !element.closest("[inert]") &&
      element.getAttribute("aria-hidden") !== "true" &&
      getComputedStyle(element).display !== "none" &&
      getComputedStyle(element).visibility !== "hidden"
  );
}

