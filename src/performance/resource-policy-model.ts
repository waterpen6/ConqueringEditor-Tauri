export const MEBIBYTE = 1024 * 1024;
export const GIBIBYTE = 1024 * MEBIBYTE;
export const MIN_CUSTOM_MEMORY_LIMIT_BYTES = 512 * MEBIBYTE;
export const CUSTOM_MEMORY_LIMIT_STEP_BYTES = 256 * MEBIBYTE;
export const DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES = 512 * MEBIBYTE;
export const MEMORY_PRESSURE_RELEASE_RATIO = 0.88;
export const MAX_MAP_TEXTURE_CACHE_BYTES = 768 * MEBIBYTE;
const MIN_ADAPTIVE_MEMORY_LIMIT_BYTES = 512 * MEBIBYTE;
const MAX_ADAPTIVE_MEMORY_LIMIT_BYTES = 4 * GIBIBYTE;

export function systemMemoryReserveBytes(total: number): number {
  return Math.min(2 * GIBIBYTE, Math.max(512 * MEBIBYTE, total / 10));
}

export function mapTextureCacheBudgetBytes(total: number, available: number | null = null): number {
  if (!validPositiveInteger(total) || available === null) return 128 * MEBIBYTE;
  const headroom = Math.max(0, available - systemMemoryReserveBytes(total));
  const ceiling = Math.min(MAX_MAP_TEXTURE_CACHE_BYTES, total / 16, headroom / 4);
  return Math.max(48 * MEBIBYTE, Math.floor(ceiling / (16 * MEBIBYTE)) * 16 * MEBIBYTE);
}

export function mapTextureRetentionBytes(workingSetBytes: number, ceiling: number): number {
  
  return Math.floor(Math.min(ceiling, Math.max(48 * MEBIBYTE, workingSetBytes * 2 + 24 * MEBIBYTE)));
}

export function nextSystemMemoryPressureState(current: boolean, total: number, available: number | null): boolean {
  if (!validPositiveInteger(total) || available === null) return false;
  const reserve = systemMemoryReserveBytes(total);
  return available < reserve * (current ? 1.25 : 1);
}

export function performanceMemoryLimitBytes(
  systemMemoryTotalBytes: number,
  systemMemoryAvailableBytes: number | null = null
): number {
  const total = validPositiveInteger(systemMemoryTotalBytes) ? systemMemoryTotalBytes : 8 * GIBIBYTE;
  const reserve = systemMemoryReserveBytes(total);
  const availableHeadroom = systemMemoryAvailableBytes !== null
    && validPositiveInteger(systemMemoryAvailableBytes)
    ? Math.max(0, systemMemoryAvailableBytes - reserve)
    : total;
  
  
  
  const target = Math.min(
    total,
    MAX_ADAPTIVE_MEMORY_LIMIT_BYTES,
    Math.max(MIN_ADAPTIVE_MEMORY_LIMIT_BYTES, total * 0.35, availableHeadroom * 0.75)
  );
  return Math.floor(target / (64 * MEBIBYTE)) * 64 * MEBIBYTE;
}

export type ResourceMode = "economy" | "performance" | "custom";

export function isResourceMode(value: unknown): value is ResourceMode {
  return value === "economy" || value === "performance" || value === "custom";
}

export function clampCustomMemoryLimit(
  value: number,
  systemMemoryTotalBytes: number
): number {
  const total = validPositiveInteger(systemMemoryTotalBytes)
    ? systemMemoryTotalBytes
    : 64 * GIBIBYTE;
  const minimum = Math.min(MIN_CUSTOM_MEMORY_LIMIT_BYTES, total);
  const candidate = validPositiveInteger(value) ? value : DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES;
  const rounded = Math.round(candidate / CUSTOM_MEMORY_LIMIT_STEP_BYTES)
    * CUSTOM_MEMORY_LIMIT_STEP_BYTES;
  return Math.min(total, Math.max(minimum, rounded));
}

export function nextMemoryPressureState(
  current: boolean,
  mode: ResourceMode,
  processPhysicalMemoryBytes: number,
  memoryLimitBytes: number
): boolean {
  if (
    mode === "economy"
    || !validPositiveInteger(processPhysicalMemoryBytes)
    || !validPositiveInteger(memoryLimitBytes)
  ) return false;
  return current
    ? processPhysicalMemoryBytes > memoryLimitBytes * MEMORY_PRESSURE_RELEASE_RATIO
    : processPhysicalMemoryBytes > memoryLimitBytes;
}

export function hiddenResourceReleaseDelayMs(
  mode: ResourceMode,
  memoryPressureActive: boolean
): number {
  if (memoryPressureActive) return 0;
  if (mode === "performance") return 15_000;
  if (mode === "economy") return 750;
  return 5_000;
}

export function resourceSampleIntervalMs(
  mode: ResourceMode,
  memoryPressureActive: boolean
): number {
  if (mode === "economy") return 15_000;
  if (memoryPressureActive) return 2_000;
  return 5_000;
}

function validPositiveInteger(value: number): boolean {
  return Number.isSafeInteger(value) && value > 0;
}
