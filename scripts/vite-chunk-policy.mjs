export const MAX_JAVASCRIPT_CHUNK_BYTES = 500_000;

export function findOversizedJavaScriptChunks(bundle, maximumBytes = MAX_JAVASCRIPT_CHUNK_BYTES) {
  return Object.values(bundle)
    .filter((output) => output.type === "chunk")
    .map((chunk) => ({
      fileName: chunk.fileName,
      bytes: Buffer.byteLength(chunk.code, "utf8"),
      largestModules: Object.entries(chunk.modules ?? {})
        .map(([id, module]) => ({ id, bytes: module.renderedLength ?? 0 }))
        .filter((module) => module.bytes > 0)
        .sort((left, right) => right.bytes - left.bytes || left.id.localeCompare(right.id))
        .slice(0, 5)
    }))
    .filter((chunk) => chunk.bytes > maximumBytes)
    .sort((left, right) => right.bytes - left.bytes || left.fileName.localeCompare(right.fileName));
}

export function createChunkBudgetPlugin(maximumBytes = MAX_JAVASCRIPT_CHUNK_BYTES) {
  return {
    name: "conquering-editor-chunk-budget",
    apply: "build",
    generateBundle(_options, bundle) {
      const oversized = findOversizedJavaScriptChunks(bundle, maximumBytes);
      if (oversized.length === 0) return;
      const details = oversized
        .map((chunk) => {
          const modules = chunk.largestModules
            .map((module) => `${module.id} (${module.bytes.toLocaleString("en-US")})`)
            .join("; ");
          return `${chunk.fileName}: ${chunk.bytes.toLocaleString("en-US")} bytes${modules ? ` [${modules}]` : ""}`;
        })
        .join(", ");
      this.error(`JavaScript chunk budget exceeded (${maximumBytes.toLocaleString("en-US")} bytes): ${details}`);
    }
  };
}
