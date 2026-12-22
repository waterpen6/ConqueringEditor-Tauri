import { createServer } from "vite";

import { readViteMemoryPolicy } from "./vite-memory-policy.mjs";

const policy = readViteMemoryPolicy();
const host = process.env.VITE_DEV_HOST?.trim() || "127.0.0.1";
const port = parsePort(process.env.VITE_DEV_PORT, 1420);
let server = null;
let closing = false;

const memoryTimer = setInterval(() => reportMemory("interval"), policy.sampleIntervalMs);
memoryTimer.unref();

process.on("message", (message) => {
  if (!message || typeof message !== "object") return;
  if (message.type === "collect") {
    if (typeof global.gc === "function") global.gc();
    setImmediate(() => reportMemory("after-gc"));
    return;
  }
  if (message.type === "shutdown") {
    void shutdown(0, String(message.reason || "supervisor-request"));
  }
});
process.on("disconnect", () => void shutdown(0, "supervisor-disconnected"));
process.on("SIGINT", () => void shutdown(0, "sigint"));
process.on("SIGTERM", () => void shutdown(0, "sigterm"));

try {
  server = await createServer({
    server: { host, port, strictPort: true }
  });
  await server.listen();
  server.printUrls();
  send({ type: "ready", pid: process.pid, host, port });
  reportMemory("ready");
} catch (error) {
  const message = error instanceof Error ? error.stack || error.message : String(error);
  send({ type: "fatal", pid: process.pid, message });
  console.error(`[vite-worker] ${message}`);
  await shutdown(1, "startup-failed");
}

function reportMemory(reason) {
  const usage = process.memoryUsage();
  send({
    type: "memory",
    reason,
    pid: process.pid,
    uptimeSeconds: Math.round(process.uptime()),
    rssMiB: bytesToMiB(usage.rss),
    heapUsedMiB: bytesToMiB(usage.heapUsed),
    heapTotalMiB: bytesToMiB(usage.heapTotal),
    externalMiB: bytesToMiB(usage.external),
    arrayBuffersMiB: bytesToMiB(usage.arrayBuffers),
    activeResourceCount: process.getActiveResourcesInfo().length
  });
}

async function shutdown(exitCode, reason) {
  if (closing) return;
  closing = true;
  clearInterval(memoryTimer);
  try {
    await server?.close();
  } catch (error) {
    console.error(`[vite-worker] close failed: ${error instanceof Error ? error.message : String(error)}`);
    exitCode = 1;
  }
  send({ type: "stopped", pid: process.pid, reason, exitCode });
  process.exit(exitCode);
}

function send(message) {
  if (!process.connected) return;
  try {
    process.send(message);
  } catch {
    
  }
}

function bytesToMiB(bytes) {
  return Math.round((bytes / 1024 / 1024) * 10) / 10;
}

function parsePort(value, fallback) {
  const parsed = Number.parseInt(String(value ?? ""), 10);
  return Number.isInteger(parsed) && parsed >= 1 && parsed <= 65535 ? parsed : fallback;
}
