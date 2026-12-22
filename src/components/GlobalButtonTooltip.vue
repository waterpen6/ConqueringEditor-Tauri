<script setup lang="ts">
import { Info } from "@lucide/vue";
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  type CSSProperties
} from "vue";
import { useLocaleStore } from "../stores/locale";

type TooltipPlacement = "top" | "bottom";

interface TooltipPosition {
  readonly left: number;
  readonly top: number;
  readonly arrowX: number;
}

const POINTER_SHOW_DELAY_MS = 320;
const POINTER_SWITCH_DELAY_MS = 80;
const TOOLTIP_ID = "global-button-tooltip";
const TOOLTIP_VIEWPORT_MARGIN = 12;
const TOOLTIP_TARGET_GAP = 11;
const MAX_TOOLTIP_CHARACTERS = 320;

const locale = useLocaleStore();
const tooltip = ref<HTMLElement | null>(null);
const tooltipText = ref("");
const placement = ref<TooltipPlacement>("top");
const position = ref<TooltipPosition>({ left: 0, top: 0, arrowX: 20 });
const visible = ref(false);
const positioned = ref(false);
const tooltipOpen = computed(() => visible.value && positioned.value);
const tooltipStyle = computed(() => ({
  left: `${position.value.left}px`,
  top: `${position.value.top}px`,
  "--button-tooltip-arrow-x": `${position.value.arrowX}px`
}) as CSSProperties);

const nativeTitles = new WeakMap<HTMLElement, string>();
const transientAriaLabels = new WeakMap<HTMLElement, string>();
let activeButton: HTMLElement | null = null;
let pointerButton: HTMLElement | null = null;
let showTimer: number | null = null;
let positionFrame: number | null = null;
let targetObserver: MutationObserver | null = null;
let activeButtonObserver: MutationObserver | null = null;

onMounted(() => {
  document.addEventListener("pointerover", onPointerOver, true);
  document.addEventListener("pointerout", onPointerOut, true);
  document.addEventListener("click", onDocumentClick, true);
  document.addEventListener("visibilitychange", onVisibilityChange);
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("resize", onViewportChange);
  window.addEventListener("scroll", onViewportChange, true);
  window.addEventListener("blur", resetInteraction);
  targetObserver = new MutationObserver(onDocumentMutation);
  targetObserver.observe(document.body, { childList: true, subtree: true });
  activeButtonObserver = new MutationObserver(onActiveButtonMutation);
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerover", onPointerOver, true);
  document.removeEventListener("pointerout", onPointerOut, true);
  document.removeEventListener("click", onDocumentClick, true);
  document.removeEventListener("visibilitychange", onVisibilityChange);
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("resize", onViewportChange);
  window.removeEventListener("scroll", onViewportChange, true);
  window.removeEventListener("blur", resetInteraction);
  targetObserver?.disconnect();
  targetObserver = null;
  activeButtonObserver?.disconnect();
  activeButtonObserver = null;
  resetInteraction();
});

function onPointerOver(event: PointerEvent): void {
  if (event.pointerType === "touch") {
    resetInteraction();
    return;
  }
  const button = buttonFromTarget(event.target);
  if (!button || button === pointerButton) return;
  pointerButton = button;
  activateTooltip(button);
}

function onPointerOut(event: PointerEvent): void {
  const button = buttonFromTarget(event.target);
  if (!button || button !== pointerButton) return;
  if (event.relatedTarget instanceof Node && button.contains(event.relatedTarget)) return;
  const nextButton = buttonFromTarget(event.relatedTarget);
  if (nextButton && nextButton !== button) {
    pointerButton = nextButton;
    restoreNativeTitleIfUnused(button);
    activateTooltip(nextButton);
    return;
  }
  pointerButton = null;
  restoreNativeTitleIfUnused(button);
  if (activeButton === button) dismissTooltip();
}

function onDocumentClick(event: MouseEvent): void {
  if (buttonFromTarget(event.target) === activeButton) dismissTooltip();
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") dismissTooltip();
}

function onVisibilityChange(): void {
  if (document.hidden) resetInteraction();
}

function onDocumentMutation(): void {
  if (
    (activeButton && !activeButton.isConnected)
    || (pointerButton && !pointerButton.isConnected)
  ) {
    resetInteraction();
  }
}

function onActiveButtonMutation(): void {
  if (!pointerButton?.isConnected || activeButton !== pointerButton) {
    resetInteraction();
    return;
  }
  if (!tooltipEnabled(pointerButton)) {
    resetInteraction();
    return;
  }
  suppressNativeTitle(pointerButton);
  tooltipText.value = resolveTooltipText(pointerButton);
  if (visible.value) schedulePosition();
}

function onViewportChange(): void {
  if (!activeButton?.isConnected) {
    dismissTooltip();
    return;
  }
  if (visible.value) schedulePosition();
}

function activateTooltip(button: HTMLElement): void {
  if (!button.isConnected) return;
  const wasOpen = tooltipOpen.value;
  if (activeButton === button && visible.value) {
    tooltipText.value = resolveTooltipText(button);
    schedulePosition();
    return;
  }

  cancelPendingShow();
  if (activeButton && activeButton !== button) {
    detachTooltipDescription(activeButton);
    restoreNativeTitleIfUnused(activeButton);
  }
  activeButton = button;
  observeActiveButton(button);
  tooltipText.value = resolveTooltipText(button);
  suppressNativeTitle(button);
  visible.value = false;
  positioned.value = false;

  const delay = wasOpen ? POINTER_SWITCH_DELAY_MS : POINTER_SHOW_DELAY_MS;
  showTimer = window.setTimeout(() => revealTooltip(button), delay);
}

function revealTooltip(button: HTMLElement): void {
  showTimer = null;
  if (
    activeButton !== button
    || !button.isConnected
    || pointerButton !== button
  ) return;
  visible.value = true;
  positioned.value = false;
  attachTooltipDescription(button);
  void nextTick().then(schedulePosition);
}

function dismissTooltip(): void {
  cancelPendingShow();
  const previous = activeButton;
  activeButton = null;
  activeButtonObserver?.disconnect();
  visible.value = false;
  positioned.value = false;
  cancelPendingPosition();
  if (previous) {
    detachTooltipDescription(previous);
    restoreNativeTitleIfUnused(previous);
  }
}

function resetInteraction(): void {
  const buttons = new Set([activeButton, pointerButton]);
  activeButton = null;
  pointerButton = null;
  activeButtonObserver?.disconnect();
  visible.value = false;
  positioned.value = false;
  cancelPendingShow();
  cancelPendingPosition();
  for (const button of buttons) {
    if (!button) continue;
    detachTooltipDescription(button);
    restoreNativeTitle(button);
  }
}

function schedulePosition(): void {
  if (positionFrame !== null) return;
  positionFrame = window.requestAnimationFrame(() => {
    positionFrame = null;
    positionTooltip();
  });
}

function positionTooltip(): void {
  const button = activeButton;
  const bubble = tooltip.value;
  if (!button?.isConnected || !bubble || !visible.value) return;

  const targetRect = button.getBoundingClientRect();
  const bubbleRect = bubble.getBoundingClientRect();
  const topSpace = targetRect.top - TOOLTIP_VIEWPORT_MARGIN;
  const bottomSpace = window.innerHeight - targetRect.bottom - TOOLTIP_VIEWPORT_MARGIN;
  const nextPlacement: TooltipPlacement =
    topSpace >= bubbleRect.height + TOOLTIP_TARGET_GAP || topSpace >= bottomSpace
      ? "top"
      : "bottom";
  const targetCenter = targetRect.left + targetRect.width / 2;
  const maximumLeft = Math.max(
    TOOLTIP_VIEWPORT_MARGIN,
    window.innerWidth - bubbleRect.width - TOOLTIP_VIEWPORT_MARGIN
  );
  const left = clamp(
    targetCenter - bubbleRect.width / 2,
    TOOLTIP_VIEWPORT_MARGIN,
    maximumLeft
  );
  const desiredTop = nextPlacement === "top"
    ? targetRect.top - bubbleRect.height - TOOLTIP_TARGET_GAP
    : targetRect.bottom + TOOLTIP_TARGET_GAP;
  const top = clamp(
    desiredTop,
    TOOLTIP_VIEWPORT_MARGIN,
    Math.max(
      TOOLTIP_VIEWPORT_MARGIN,
      window.innerHeight - bubbleRect.height - TOOLTIP_VIEWPORT_MARGIN
    )
  );
  const arrowX = clamp(targetCenter - left, 15, Math.max(15, bubbleRect.width - 15));

  placement.value = nextPlacement;
  position.value = { left, top, arrowX };
  positioned.value = true;
}

function resolveTooltipText(button: HTMLElement): string {
  const explicit = normalizeText(button.getAttribute("data-tooltip"));
  if (explicit) return limitText(explicit);

  const ariaLabel = normalizeText(button.getAttribute("aria-label"));
  if (ariaLabel) return limitText(ariaLabel);

  const labelledBy = labelledByText(button);
  if (labelledBy) return limitText(labelledBy);

  const title = normalizeText(button.getAttribute("title") ?? nativeTitles.get(button));
  if (title) return limitText(title);

  const visibleText = buttonVisibleText(button);
  if (visibleText) {
    return limitText(locale.t(
      "button-tooltip.action",
      { label: visibleText },
      `执行“${visibleText}”操作`
    ));
  }
  return locale.t("button-tooltip.generic", {}, "执行此按钮对应的操作");
}

function suppressNativeTitle(button: HTMLElement): void {
  if (nativeTitles.has(button)) {
    if (button.hasAttribute("title")) button.removeAttribute("title");
    return;
  }
  if (!button.hasAttribute("title")) return;
  const title = button.getAttribute("title") ?? "";
  nativeTitles.set(button, title);
  if (!hasAccessibleNameWithoutTitle(button) && title.trim()) {
    transientAriaLabels.set(button, title);
    button.setAttribute("aria-label", title);
  }
  button.removeAttribute("title");
}

function observeActiveButton(button: HTMLElement): void {
  activeButtonObserver?.disconnect();
  activeButtonObserver?.observe(button, {
    attributes: true,
    attributeFilter: ["title", "aria-label", "aria-labelledby", "data-tooltip", "data-tooltip-disabled"]
  });
}

function restoreNativeTitleIfUnused(button: HTMLElement): void {
  if (pointerButton === button) return;
  restoreNativeTitle(button);
}

function restoreNativeTitle(button: HTMLElement): void {
  if (!nativeTitles.has(button)) return;
  const title = nativeTitles.get(button) ?? "";
  if (!button.hasAttribute("title")) button.setAttribute("title", title);
  nativeTitles.delete(button);

  const transientLabel = transientAriaLabels.get(button);
  if (transientLabel !== undefined && button.getAttribute("aria-label") === transientLabel) {
    button.removeAttribute("aria-label");
  }
  transientAriaLabels.delete(button);
}

function attachTooltipDescription(button: HTMLElement): void {
  const ids = descriptionIds(button);
  if (ids.includes(TOOLTIP_ID)) return;
  button.setAttribute("aria-describedby", [...ids, TOOLTIP_ID].join(" "));
}

function detachTooltipDescription(button: HTMLElement): void {
  const ids = descriptionIds(button).filter((id) => id !== TOOLTIP_ID);
  if (ids.length > 0) {
    button.setAttribute("aria-describedby", ids.join(" "));
  } else {
    button.removeAttribute("aria-describedby");
  }
}

function descriptionIds(button: HTMLElement): string[] {
  return normalizeText(button.getAttribute("aria-describedby"))
    .split(" ")
    .filter(Boolean);
}

function hasAccessibleNameWithoutTitle(button: HTMLElement): boolean {
  return Boolean(
    normalizeText(button.getAttribute("aria-label"))
    || labelledByText(button)
    || buttonVisibleText(button)
  );
}

function labelledByText(button: HTMLElement): string {
  const ids = normalizeText(button.getAttribute("aria-labelledby"));
  if (!ids) return "";
  return normalizeText(ids
    .split(" ")
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" "));
}

function buttonVisibleText(button: HTMLElement): string {
  return normalizeText(visibleNodeText(button));
}

function buttonFromTarget(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) return null;
  const button = target.closest<HTMLElement>("button, [role='button']");
  return button && tooltipEnabled(button) ? button : null;
}

function tooltipEnabled(button: HTMLElement): boolean {
  if (button.dataset.tooltipDisabled === "true") return false;
  if (normalizeText(button.dataset.tooltip)) return true;
  if (buttonVisibleText(button)) return false;
  return Boolean(
    normalizeText(button.getAttribute("aria-label"))
    || labelledByText(button)
    || normalizeText(button.getAttribute("title") ?? nativeTitles.get(button))
  );
}

function visibleNodeText(node: Node): string {
  if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? "";
  if (!(node instanceof Element)) return "";
  if (
    !node.matches("button, [role='button']")
    && (
      node.getAttribute("aria-hidden") === "true"
      || node.classList.contains("visually-hidden")
      || node.tagName.toLowerCase() === "svg"
    )
  ) return "";
  return Array.from(node.childNodes, visibleNodeText).join(" ");
}

function normalizeText(value: string | undefined | null): string {
  return value?.replace(/\s+/gu, " ").trim() ?? "";
}

function limitText(value: string): string {
  if (value.length <= MAX_TOOLTIP_CHARACTERS) return value;
  return `${value.slice(0, MAX_TOOLTIP_CHARACTERS - 1).trimEnd()}…`;
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, value));
}

function cancelPendingShow(): void {
  if (showTimer !== null) window.clearTimeout(showTimer);
  showTimer = null;
}

function cancelPendingPosition(): void {
  if (positionFrame !== null) window.cancelAnimationFrame(positionFrame);
  positionFrame = null;
}
</script>

<template>
  <Teleport to="body">
    <div
      :id="TOOLTIP_ID"
      ref="tooltip"
      class="global-button-tooltip"
      :class="{ 'is-visible': tooltipOpen }"
      :data-placement="placement"
      :style="tooltipStyle"
      role="tooltip"
      :aria-hidden="tooltipOpen ? undefined : 'true'"
    >
      <Info :size="15" aria-hidden="true" />
      <span>{{ tooltipText }}</span>
    </div>
  </Teleport>
</template>
