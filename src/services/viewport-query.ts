import type { ViewportQuery } from "../types/contracts";
import { queryViewport } from "./tauri-client";
import { decodeViewportPatch, ViewportPatchError, type ViewportPatch } from "./viewport-patch";

const CHUNK_SIZE = 512;
const PAGE_READ_CONCURRENCY = 3;
export const CONTINUOUS_VIEWPORT_CELL_BUDGET = 2_097_152;
const PAGE_CELL_BUDGET = 8_388_608;

interface MapGeometry {
  width: number;
  height: number;
  gridSize: number;
}


export async function loadViewportPatch(
  query: Omit<ViewportQuery, "operationId">,
  geometry: MapGeometry,
  isCurrent: () => boolean
): Promise<ViewportPatch | null> {
  const clip = {
    left: Math.max(0, Math.floor(query.left)),
    top: Math.max(0, Math.floor(query.top)),
    right: Math.min(geometry.width, Math.ceil(query.right)),
    bottom: Math.min(geometry.height, Math.ceil(query.bottom))
  };
  const pageChunks = Math.max(1, Math.floor(
    Math.sqrt(PAGE_CELL_BUDGET) * geometry.gridSize / CHUNK_SIZE
  ));
  const firstX = Math.floor(clip.left / CHUNK_SIZE);
  const firstY = Math.floor(clip.top / CHUNK_SIZE);
  const lastX = Math.ceil(clip.right / CHUNK_SIZE);
  const lastY = Math.ceil(clip.bottom / CHUNK_SIZE);
  const pages: typeof clip[] = [];
  const chunkCount = (lastX - firstX) * (lastY - firstY);
  if (clip.left >= clip.right || clip.top >= clip.bottom
    || (chunkCount <= 4_096 && chunkCount * (CHUNK_SIZE / geometry.gridSize) ** 2
      <= PAGE_CELL_BUDGET)) {
    pages.push(query);
  } else {
    for (let y = firstY; y < lastY; y += pageChunks) {
      for (let x = firstX; x < lastX; x += pageChunks) {
        pages.push({
          left: Math.max(clip.left, x * CHUNK_SIZE),
          top: Math.max(clip.top, y * CHUNK_SIZE),
          right: Math.min(clip.right, (x + pageChunks) * CHUNK_SIZE),
          bottom: Math.min(clip.bottom, (y + pageChunks) * CHUNK_SIZE)
        });
      }
    }
  }

  let result: ViewportPatch | null = null;
  for (let start = 0; start < pages.length; start += PAGE_READ_CONCURRENCY) {
    if (!isCurrent()) return null;
    const batch = pages.slice(start, start + PAGE_READ_CONCURRENCY);
    const responses = await Promise.all(batch.map(bounds => queryViewport({ ...query, ...bounds })));
    for (let index = 0; index < batch.length; index += 1) {
      if (!isCurrent()) return null;
      const bounds = batch[index]!;
      const response = responses[index]!;
      const page = decodeViewportPatch(response.buffer, {
        operationId: response.operationId, revision: query.revision, mapId: query.mapId
      });
      if (page.mapWidth !== geometry.width || page.mapHeight !== geometry.height
        || page.gridSize !== geometry.gridSize) {
        throw new ViewportPatchError("视口分页的地图几何与当前请求不一致");
      }
      const expectedClip = bounds.left >= geometry.width || bounds.top >= geometry.height
        || bounds.right <= 0 || bounds.bottom <= 0
        ? { left: 0, top: 0, right: 0, bottom: 0 }
        : { left: Math.max(0, Math.floor(bounds.left)), top: Math.max(0, Math.floor(bounds.top)),
          right: Math.min(geometry.width, Math.ceil(bounds.right)), bottom: Math.min(geometry.height, Math.ceil(bounds.bottom)) };
      if (page.clip.left !== expectedClip.left || page.clip.top !== expectedClip.top
        || page.clip.right !== expectedClip.right || page.clip.bottom !== expectedClip.bottom
        || page.layers.length !== query.layers.length || query.layers.some(layer => !page.layers.includes(layer))) {
        throw new ViewportPatchError("视口分页的覆盖范围或图层与当前请求不一致");
      }
      const columns = Math.ceil(page.clip.right / CHUNK_SIZE) - Math.floor(page.clip.left / CHUNK_SIZE);
      const rows = Math.ceil(page.clip.bottom / CHUNK_SIZE) - Math.floor(page.clip.top / CHUNK_SIZE);
      if (page.chunks.length !== columns * rows || page.chunks.some(chunk =>
        chunk.chunkX < Math.floor(page.clip.left / CHUNK_SIZE) || chunk.chunkX >= Math.ceil(page.clip.right / CHUNK_SIZE)
        || chunk.chunkY < Math.floor(page.clip.top / CHUNK_SIZE) || chunk.chunkY >= Math.ceil(page.clip.bottom / CHUNK_SIZE))) {
        throw new ViewportPatchError("视口分页的分块覆盖不完整");
      }
      if (result) {
        for (const [id, area] of page.areas) result.areas.set(id, area);
        for (const chunk of page.chunks) result.chunks.push(chunk);
        for (const label of page.labels) result.labels.push(label);
      } else {
        result = page;
      }
      
      if (pages.length > 1) await new Promise<void>(resolve => setTimeout(resolve, 0));
    }
  }
  if (!isCurrent()) return null;
  if (result && clip.left < clip.right && clip.top < clip.bottom) {
    result.clip = clip;
    result.chunks.sort((left, right) => left.chunkY - right.chunkY || left.chunkX - right.chunkX);
  }
  return result;
}
