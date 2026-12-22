import { computed, onBeforeUnmount, onDeactivated, watch } from 'vue';
import { useWorkspaceStore } from '../stores/workspace';
import { useGameplayRuleDraft } from './use-gameplay-rule-draft';
import { resourceDisplayLayout, scaleResourceDisplay } from '../features/gameplay/resource-display';
import { resizeCanvasRect, type CanvasResizeHandle } from '../features/canvas-resize';
import type { ResourceDisplayId, ResourceDisplayLayout } from '../types/gameplay-rules';

export function useResourceDisplayLayout(moduleId: string, id: () => ResourceDisplayId,
  options: () => { editable?: boolean; zoom: number; scale: number }, select: () => void) {
  const { draft, save } = useGameplayRuleDraft(moduleId, '界面资源排布');
  const box = computed(() => resourceDisplayLayout(draft.value, id()));
  let drag: { pointer: number; x: number; y: number; origin: ResourceDisplayLayout; factor: number;
    session: number; capture: HTMLElement; handle?: CanvasResizeHandle; changed: boolean } | null = null;
  const workspace = useWorkspaceStore();
  const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, Math.round(value)));
  function update(target: ResourceDisplayId, patch: Partial<ResourceDisplayLayout>): boolean {
    const current = resourceDisplayLayout(draft.value, target), next = { ...current, ...patch, id: target };
    if (JSON.stringify(next) === JSON.stringify(current)) return false;
    draft.value.resourceDisplays = [...(draft.value.resourceDisplays ?? []).filter(d => d.id !== target), next];
    return true;
  }
  function finish(persist = true) {
    const gesture = drag; drag = null;
    if (!gesture) return;
    if (gesture.capture.hasPointerCapture(gesture.pointer)) gesture.capture.releasePointerCapture(gesture.pointer);
    if (persist && gesture.changed && gesture.session === workspace.projectSessionGeneration) void save();
  }
  watch(() => workspace.projectSessionGeneration, () => finish(false));
  watch(() => [id(), options().editable, options().zoom, options().scale], () => finish());
  onBeforeUnmount(() => finish());
  onDeactivated(() => finish());
  function start(event: PointerEvent, handle?: CanvasResizeHandle) {
    if (!options().editable || event.button !== 0) return;
    finish();
    event.preventDefault(); event.stopPropagation(); select();
    const capture = event.currentTarget as HTMLElement;
    capture.closest<HTMLElement>('[data-resource-layout]')?.focus({ preventScroll: true });
    drag = { pointer: event.pointerId, x: event.clientX, y: event.clientY, origin: { ...box.value },
      factor: options().zoom * options().scale, session: workspace.projectSessionGeneration, capture, handle, changed: false };
    capture.setPointerCapture(event.pointerId);
  }
  function begin(event: PointerEvent) { start(event); }
  function beginResize(event: PointerEvent, handle: CanvasResizeHandle) { start(event, handle); }
  function move(event: PointerEvent) {
    if (!drag || drag.pointer !== event.pointerId || drag.session !== workspace.projectSessionGeneration) return;
    const source = drag.origin, handle = drag.handle;
    const dx = (event.clientX - drag.x) / drag.factor, dy = (event.clientY - drag.y) / drag.factor;
    let next: Partial<ResourceDisplayLayout>;
    if (!handle) next = { x: clamp(source.x + dx, 0, 1100), y: clamp(source.y + dy, 0, 700) };
    else if (handle.length === 2) {
      const deltaX = dx * (handle.includes('w') ? -1 : 1) / source.width;
      const deltaY = dy * (handle.includes('n') ? -1 : 1) / source.height;
      const minimum = Math.max(0, handle.includes('w') ? (source.x + source.width - 1100) / source.width : 0,
        handle.includes('n') ? (source.y + source.height - 700) / source.height : 0);
      const maximum = Math.min(handle.includes('w') ? (source.x + source.width) / source.width : Infinity,
        handle.includes('n') ? (source.y + source.height) / source.height : Infinity);
      const factor = Math.max(minimum, Math.min(maximum, Math.max(.01, 1 + (Math.abs(deltaX) >= Math.abs(deltaY) ? deltaX : deltaY))));
      const scaled = scaleResourceDisplay(source, factor);
      next = { ...scaled, x: handle.includes('w') ? source.x + source.width - scaled.width : source.x,
        y: handle.includes('n') ? source.y + source.height - scaled.height : source.y };
    } else {
      const resized = resizeCanvasRect(source, handle, dx, dy, { width: 2200, height: 1400 }, 8);
      const width = clamp(resized.width, Math.max(16, handle === 'w' ? source.x + source.width - 1100 : 0),
        Math.min(1100, handle === 'w' ? source.x + source.width : Infinity));
      const height = clamp(resized.height, Math.max(8, handle === 'n' ? source.y + source.height - 700 : 0),
        Math.min(700, handle === 'n' ? source.y + source.height : Infinity));
      next = { width, height, x: handle === 'w' ? source.x + source.width - width : source.x,
        y: handle === 'n' ? source.y + source.height - height : source.y };
    }
    drag.changed = update(source.id, next) || drag.changed;
  }
  function end(event: PointerEvent) { if (drag?.pointer === event.pointerId) finish(); }
  function key(event: KeyboardEvent) {
    if (!options().editable || event.ctrlKey || event.metaKey || event.altKey) return;
    if (['+', '=', '-', '_'].includes(event.key)) {
      event.preventDefault(); event.stopPropagation(); select();
      if (update(id(), scaleResourceDisplay(box.value, event.key === '+' || event.key === '=' ? 1.1 : 1 / 1.1))) void save();
      return;
    }
    const delta = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, number[]>)[event.key];
    if (!delta) return;
    event.preventDefault(); event.stopPropagation(); select();
    const step = event.shiftKey ? 10 : 1;
    if (update(id(), { x: clamp(box.value.x + delta[0]! * step, 0, 1100), y: clamp(box.value.y + delta[1]! * step, 0, 700) })) void save();
  }
  return { box, begin, beginResize, move, end, key };
}
