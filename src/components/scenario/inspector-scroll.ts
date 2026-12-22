export function revealInspectorElement(target: HTMLElement): void {
  const scroll = target.closest<HTMLElement>(".scenario-inspector-scroll");
  if (scroll) {
    const box = scroll.getBoundingClientRect();
    const item = target.getBoundingClientRect();
    if (item.top < box.top) scroll.scrollTop += item.top - box.top;
    else if (item.bottom > box.bottom) scroll.scrollTop += Math.min(item.top - box.top, item.bottom - box.bottom);
  }
  target.focus({ preventScroll: true });
}
