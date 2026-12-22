import type { OutputBundle } from "rollup";
import type { Plugin } from "vite";

export const MAX_JAVASCRIPT_CHUNK_BYTES: number;

export function findOversizedJavaScriptChunks(
  bundle: OutputBundle | Record<string, unknown>,
  maximumBytes?: number
): Array<{
  fileName: string;
  bytes: number;
  largestModules: Array<{ id: string; bytes: number }>;
}>;

export function createChunkBudgetPlugin(maximumBytes?: number): Plugin;
