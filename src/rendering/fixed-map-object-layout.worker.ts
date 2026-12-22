import { resolveFixedLayout, type FixedLayout, type LayoutArea, type LayoutShapes } from './fixed-map-object-resolver';

interface Job { id: number; shapes: LayoutShapes; flagScale: number; resourceIds: string[]; areas: [string, LayoutArea][]; continuous?: boolean }
let current: Job | null = null;
self.onmessage = (event: MessageEvent<Job>) => {
  const job = current = event.data;
  const result: [string, FixedLayout][] = [];
  let index = 0;
  const step = () => {
    if (job !== current) return;
    const until = job.continuous ? Infinity : performance.now() + 8;
    while (index < job.areas.length && performance.now() < until) {
      const [key, area] = job.areas[index++]!;
      result.push([key, resolveFixedLayout(job.shapes, area, job.flagScale, job.resourceIds)]);
    }
    if (index < job.areas.length) setTimeout(step, 0);
    else { current = null; self.postMessage({ id: job.id, layouts: result }); }
  };
  step();
};
