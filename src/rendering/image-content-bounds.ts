export interface ImageContentBounds { x: number; y: number; width: number; height: number }

const boundsCache = new WeakMap<HTMLImageElement, ImageContentBounds>();

 
export function imageContentBounds(image: HTMLImageElement): ImageContentBounds {
  const cached = boundsCache.get(image);
  if (cached) return cached;
  const width = image.naturalWidth, height = image.naturalHeight;
  const canvas = document.createElement('canvas');
  canvas.width = width; canvas.height = height;
  const context = canvas.getContext('2d', { willReadFrequently: true });
  if (!context) throw new Error('无法读取建筑图标的可见区域');
  context.drawImage(image, 0, 0);
  const pixels = context.getImageData(0, 0, width, height).data;
  let left = width, top = height, right = -1, bottom = -1;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    if (pixels[(y * width + x) * 4 + 3] === 0) continue;
    left = Math.min(left, x); right = Math.max(right, x);
    top = Math.min(top, y); bottom = Math.max(bottom, y);
  }
  canvas.width = canvas.height = 0;
  const result = right < left ? { x: 0, y: 0, width, height }
    : { x: left, y: top, width: right - left + 1, height: bottom - top + 1 };
  boundsCache.set(image, result);
  return result;
}
