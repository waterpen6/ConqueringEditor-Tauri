import { fork, spawnSync } from "node:child_process";
import { once } from "node:events";
import { fileURLToPath } from "node:url";

import {
  evaluateMemorySample,
  readViteMemoryPolicy,
  retainRecentRestarts
} from "./vite-memory-policy.mjs";

const workerPath = fileURLToPath(new URL("./vite-dev-worker.mjs", import.meta.url));
const policy = readViteMemoryPolicy();
let worker = null;
let workerReady = false;
let lastHeartbeatAt = 0;
let consecutiveLimitSamples = 0;
let lastCollectionAt = 0;
let lastWarningAt = 0;
let restartTimestamps = [];
let memoryBaselineLogged = false;
let restarting = false;
let shuttingDown = false;

const monitorTimer = setInterval(checkHeartbeat, Math.min(policy.sampleIntervalMs, 5000));

startWorker();

process.on("SIGINT", () => void shutdownSupervisor("sigint"));
process.on("SIGTERM", () => void shutdownSupervisor("sigterm"));

function startWorker() {
  if (shuttingDown) return;
  const child = fork(workerPath, [], {
    cwd: process.cwd(),
    env: process.env,
    execArgv: ["--expose-gc", `--max-old-space-size=${policy.heapLimitMiB}`],
    stdio: ["inherit", "inherit", "inherit", "ipc"]
  });
  worker = child;
  workerReady = false;
  lastHeartbeatAt = Date.now();
  consecutiveLimitSamples = 0;
  memoryBaselineLogged = false;
  console.log(
    `[vite-supervisor] worker ${child.pid} started; RSS limit ${policy.rssLimitMiB} MiB, heap limit ${policy.heapLimitMiB} MiB, active resource limit ${policy.activeResourceLimit}`
  );
  child.on("message", (message) => handleWorkerMessage(child, message));
  child.on("exit", (code, signal) => {
    if (child !== worker) return;
    worker = null;
    if (shuttingDown || restarting) return;
    void restartWorker(`worker exited (code=${code ?? "null"}, signal=${signal ?? "none"})`);
  });
  child.on("error", (error) => {
    if (child !== worker || shuttingDown || restarting) return;
    void restartWorker(`worker process error: ${error.message}`);
  });
}

function handleWorkerMessage(child, message) {
  if (child !== worker || !message || typeof message !== "object") return;
  lastHeartbeatAt = Date.now();
  if (message.type === "ready") {
    workerReady = true;
    console.log(`[vite-supervisor] worker ${child.pid} ready at http://${message.host}:${message.port}/`);
    return;
  }
  if (message.type === "fatal") {
    console.error(`[vite-supervisor] worker ${child.pid} fatal: ${message.message}`);
    return;
  }
  if (message.type !== "memory") return;

  if (!memoryBaselineLogged) {
    memoryBaselineLogged = true;
    console.log(
      `[vite-supervisor] worker ${child.pid} baseline: RSS ${message.rssMiB} MiB, heap ${message.heapUsedMiB} MiB, active resources ${message.activeResourceCount}`
    );
  }

  const decision = evaluateMemorySample(policy, message, consecutiveLimitSamples);
  consecutiveLimitSamples = decision.consecutiveLimitSamples;
  const now = Date.now();
  if (decision.shouldCollect && now - lastCollectionAt >= 30000) {
    lastCollectionAt = now;
    sendWorker(child, { type: "collect" });
  }
  if (decision.overLimit && now - lastWarningAt >= 15000) {
    lastWarningAt = now;
    console.warn(
      `[vite-supervisor] worker ${child.pid} over limit: RSS ${message.rssMiB}/${policy.rssLimitMiB} MiB, active resources ${message.activeResourceCount}/${policy.activeResourceLimit} (${consecutiveLimitSamples}/${policy.consecutiveLimitSamples})`
    );
  }
  if (decision.shouldRestart) {
    void restartWorker(
      `worker remained over resource limits; RSS ${message.rssMiB}/${policy.rssLimitMiB} MiB, active resources ${message.activeResourceCount}/${policy.activeResourceLimit}`
    );
  }
}

function checkHeartbeat() {
  if (!worker || restarting || shuttingDown) return;
  const now = Date.now();
  const permittedSilence = workerReady ? policy.heartbeatTimeoutMs : policy.startupGraceMs;
  if (now - lastHeartbeatAt > permittedSilence) {
    void restartWorker(
      workerReady
        ? `worker heartbeat missing for ${now - lastHeartbeatAt} ms`
        : `worker startup exceeded ${permittedSilence} ms`
    );
  }
}

async function restartWorker(reason) {
  if (restarting || shuttingDown) return;
  restarting = true;
  const now = Date.now();
  restartTimestamps = retainRecentRestarts(
    restartTimestamps,
    now,
    policy.restartWindowMs
  );
  if (restartTimestamps.length >= policy.maxRestarts) {
    console.error(
      `[vite-supervisor] restart budget exhausted (${policy.maxRestarts} in ${policy.restartWindowMs} ms); last reason: ${reason}`
    );
    shuttingDown = true;
    clearInterval(monitorTimer);
    const current = worker;
    worker = null;
    await stopWorker(current, "restart-budget-exhausted");
    process.exit(1);
  }
  restartTimestamps.push(now);
  console.warn(`[vite-supervisor] restarting worker: ${reason}`);
  const current = worker;
  worker = null;
  await stopWorker(current, reason);
  await delay(policy.restartDelayMs);
  restarting = false;
  startWorker();
}

async function stopWorker(child, reason) {
  if (!child || child.exitCode !== null || child.signalCode !== null) return;
  const exited = once(child, "exit").then(() => true, () => false);
  if (child.connected) sendWorker(child, { type: "shutdown", reason });
  else child.kill("SIGTERM");
  if (await Promise.race([exited, delay(5000).then(() => false)])) return;

  if (process.platform === "win32" && child.pid) {
    spawnSync("taskkill.exe", ["/PID", String(child.pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true
    });
  } else {
    child.kill("SIGKILL");
  }
  await Promise.race([exited, delay(2000)]);
}

async function shutdownSupervisor(reason) {
  if (shuttingDown) return;
  shuttingDown = true;
  clearInterval(monitorTimer);
  const current = worker;
  worker = null;
  await stopWorker(current, reason);
  process.exit(0);
}

function delay(milliseconds) {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function sendWorker(child, message) {
  if (!child.connected) return false;
  try {
    child.send(message, (error) => {
      if (error && child === worker && !restarting && !shuttingDown) {
        void restartWorker(`worker IPC failed: ${error.message}`);
      }
    });
    return true;
  } catch (error) {
    if (child === worker && !restarting && !shuttingDown) {
      void restartWorker(
        `worker IPC failed: ${error instanceof Error ? error.message : String(error)}`
      );
    }
    return false;
  }
}
