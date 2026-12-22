import { invoke } from "@tauri-apps/api/core";

export type AppLogLevel = "DEBUG" | "INFO" | "WARN" | "ERROR";

export interface AppLogStatus {
  directoryPath: string;
  activeFilePath: string;
  currentFileBytes: number;
  maxEntryBytes: number;
  maxFileBytes: number;
  maxFiles: number;
  maxQueueEntries: number;
  maxTotalBytes: number;
}

export interface AppLoggerState {
  droppedEntries: number;
  lastSendError: string;
  queueLength: number;
}

export interface AppLogRecord {
  timestamp: string;
  receivedAtUnixMs: number;
  level: AppLogLevel;
  module: string;
  message: string;
  details: unknown;
  stack: string;
  thread: string;
  fileName: string;
}

export interface AppLogOverview {
  entries: AppLogRecord[];
  totalEntries: number;
  skippedEntries: number;
  fileCount: number;
  totalBytes: number;
}

export interface AppLogExportReceipt {
  path: string;
  fileCount: number;
  entryCount: number;
  totalBytes: number;
  skippedEntries?: number;
}

export interface AppLogClearReceipt {
  removedFiles: number;
  removedBytes: number;
  activeFilePath: string;
}

interface AppLogEntry {
  timestamp: string;
  level: AppLogLevel;
  module: string;
  message: string;
  details: unknown;
  stack: string;
  thread: "renderer";
}

const LOG_LEVEL_STORAGE_KEY = "conquering-editor.log-level.v1";
const LEVEL_VALUES: Readonly<Record<AppLogLevel, number>> = Object.freeze({
  DEBUG: 10,
  INFO: 20,
  WARN: 30,
  ERROR: 40
});
const SENSITIVE_KEY = /password|passwd|token|secret|authorization|cookie|credential/i;
const MAX_BATCH_ENTRIES = 100;
const MAX_QUEUE_ENTRIES = 500;
const FLUSH_INTERVAL_MS = 150;

let level = readInitialLevel();
let queue: AppLogEntry[] = [];
let flushTimer: number | null = null;
let flushInFlight: Promise<boolean> | null = null;
let droppedEntries = 0;
let lastSendError = "";
let installed = false;
let memoryWarningAt = 0;

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function normalizeLevel(value: unknown, fallback: AppLogLevel = "INFO"): AppLogLevel {
  const normalized = String(value ?? "").trim().toUpperCase();
  return normalized in LEVEL_VALUES ? normalized as AppLogLevel : fallback;
}

function readInitialLevel(): AppLogLevel {
  if (typeof window === "undefined") return "INFO";
  try {
    return normalizeLevel(window.localStorage.getItem(LOG_LEVEL_STORAGE_KEY), "INFO");
  } catch {
    return "INFO";
  }
}

function truncateText(value: unknown, maxLength: number): string {
  try {
    return String(value ?? "").slice(0, maxLength);
  } catch {
    return "[unprintable]";
  }
}

function sanitizeModule(value: unknown): string {
  const normalized = truncateText(value, 160)
    .trim()
    .replace(/[^a-zA-Z0-9._-]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return (normalized || "general").slice(0, 80);
}

function sanitizeValue(
  value: unknown,
  depth: number,
  seen: WeakSet<object>,
  budget: { remaining: number }
): unknown {
  if (budget.remaining <= 0) return "[Truncated]";
  if (value === null || value === undefined || typeof value === "boolean" || typeof value === "number") {
    budget.remaining -= 16;
    return value ?? null;
  }
  if (typeof value === "string") {
    const text = value.slice(0, Math.min(32 * 1024, budget.remaining));
    budget.remaining -= text.length;
    return text;
  }
  if (typeof value === "bigint" || typeof value === "symbol" || typeof value === "function") {
    const text = truncateText(value, Math.min(256, budget.remaining));
    budget.remaining -= text.length;
    return text;
  }
  if (value instanceof Error) {
    return {
      name: truncateText(value.name, 128),
      message: truncateText(value.message, 32 * 1024),
      stack: truncateText(value.stack, 64 * 1024)
    };
  }
  if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) {
    return `[${value.constructor.name} ${value.byteLength} bytes]`;
  }
  if (depth >= 6) return "[MaxDepth]";
  if (seen.has(value)) return "[Circular]";
  seen.add(value);
  if (Array.isArray(value)) {
    return value
      .slice(0, 100)
      .map((entry) => sanitizeValue(entry, depth + 1, seen, budget));
  }
  const result: Record<string, unknown> = {};
  for (const [key, entry] of Object.entries(value).slice(0, 100)) {
    if (budget.remaining <= 0) break;
    const normalizedKey = key.slice(0, 256);
    budget.remaining -= normalizedKey.length;
    result[normalizedKey] = SENSITIVE_KEY.test(normalizedKey)
      ? "[REDACTED]"
      : sanitizeValue(entry, depth + 1, seen, budget);
  }
  return result;
}

function sanitizeDetails(details: unknown): unknown {
  try {
    return sanitizeValue(details, 0, new WeakSet<object>(), { remaining: 64 * 1024 });
  } catch (error) {
    return { serializationError: truncateText(error instanceof Error ? error.message : error, 1024) };
  }
}

function normalizeError(error: unknown): Error | null {
  if (error === null || error === undefined) return null;
  if (error instanceof Error) return error;
  if (typeof error === "object" && "message" in error) {
    return new Error(truncateText(error.message, 32 * 1024));
  }
  return new Error(truncateText(error, 32 * 1024));
}

function createEntry(
  entryLevel: AppLogLevel,
  module: string,
  message: string,
  details?: unknown,
  error?: unknown
): AppLogEntry {
  const normalizedError = normalizeError(error);
  return {
    timestamp: new Date().toISOString(),
    level: normalizeLevel(entryLevel),
    module: sanitizeModule(module),
    message: truncateText(message, 64 * 1024),
    details: sanitizeDetails(error !== null && typeof error === "object" && !(error instanceof Error)
      ? { context: details, error } : details),
    stack: normalizedError
      ? truncateText(normalizedError.stack || normalizedError.message, 256 * 1024)
      : "",
    thread: "renderer"
  };
}

function shouldLog(entryLevel: AppLogLevel): boolean {
  return LEVEL_VALUES[entryLevel] >= LEVEL_VALUES[level];
}

function enqueue(entry: AppLogEntry): boolean {
  if (!shouldLog(entry.level)) return false;
  if (queue.length >= MAX_QUEUE_ENTRIES) {
    droppedEntries += 1;
    if (entry.level !== "ERROR") return false;
    const replaceIndex = queue.findIndex((queued) => queued.level !== "ERROR");
    if (replaceIndex >= 0) queue.splice(replaceIndex, 1);
    else queue.shift();
  }
  queue.push(entry);
  scheduleFlush();
  return true;
}

function scheduleFlush(): void {
  if (flushTimer !== null || typeof window === "undefined") return;
  flushTimer = window.setTimeout(() => {
    flushTimer = null;
    void flush(false);
  }, FLUSH_INTERVAL_MS);
}

function prependDropWarning(): void {
  if (droppedEntries === 0) return;
  queue.unshift(createEntry(
    "WARN",
    "logging",
    "渲染日志队列达到上限，已丢弃低优先级日志。",
    { droppedEntries }
  ));
  droppedEntries = 0;
}

async function sendNextBatch(): Promise<boolean> {
  if (flushInFlight) return flushInFlight;
  const batch = queue.splice(0, MAX_BATCH_ENTRIES);
  if (batch.length === 0) return true;
  flushInFlight = invoke("append_app_logs", { entries: batch })
    .then(() => {
      lastSendError = "";
      return true;
    })
    .catch((error: unknown) => {
      lastSendError = truncateText(error instanceof Error ? error.message : error, 2048);
      queue = batch.concat(queue).slice(-MAX_QUEUE_ENTRIES);
      return false;
    })
    .finally(() => {
      flushInFlight = null;
    });
  return flushInFlight;
}

async function flush(all = true): Promise<AppLoggerState> {
  if (flushTimer !== null && typeof window !== "undefined") {
    window.clearTimeout(flushTimer);
    flushTimer = null;
  }
  prependDropWarning();
  if (!isTauriRuntime()) {
    queue = [];
    return getState();
  }
  do {
    const sent = await sendNextBatch();
    if (!sent) {
      scheduleFlush();
      break;
    }
  } while (all && queue.length > 0);
  if (queue.length > 0) scheduleFlush();
  return getState();
}

function write(
  entryLevel: AppLogLevel,
  module: string,
  message: string,
  details?: unknown,
  error?: unknown
): boolean {
  return enqueue(createEntry(entryLevel, module, message, details, error));
}

function setLevel(nextLevel: AppLogLevel, persist = true): AppLogLevel {
  level = normalizeLevel(nextLevel, level);
  if (persist) {
    try {
      window.localStorage.setItem(LOG_LEVEL_STORAGE_KEY, level);
    } catch {
      
    }
  }
  return level;
}

function getState(): AppLoggerState {
  return { droppedEntries, lastSendError, queueLength: queue.length };
}

function discardPendingEntries(): number {
  if (flushTimer !== null && typeof window !== "undefined") {
    window.clearTimeout(flushTimer);
    flushTimer = null;
  }
  const discarded = queue.length;
  queue = [];
  lastSendError = "";
  return discarded;
}

function checkMemoryPressure(): void {
  const memory = (performance as Performance & {
    memory?: { usedJSHeapSize: number; jsHeapSizeLimit: number };
  }).memory;
  if (!memory?.jsHeapSizeLimit) return;
  const ratio = memory.usedJSHeapSize / memory.jsHeapSizeLimit;
  if (ratio < 0.85 || Date.now() - memoryWarningAt < 60_000) return;
  memoryWarningAt = Date.now();
  write("WARN", "performance", "渲染进程内存占用接近阈值", {
    heapLimitBytes: memory.jsHeapSizeLimit,
    ratio: Number(ratio.toFixed(4)),
    usedHeapBytes: memory.usedJSHeapSize
  });
}

function install(): void {
  if (installed || typeof window === "undefined") return;
  installed = true;
  window.addEventListener("error", (event) => {
    write(
      "ERROR",
      "runtime",
      "渲染进程运行时异常",
      { column: event.colno, file: event.filename, line: event.lineno },
      event.error ?? new Error(event.message || "未知脚本错误")
    );
    void flush(true);
  });
  window.addEventListener("unhandledrejection", (event) => {
    write("ERROR", "runtime", "渲染进程存在未处理的 Promise 拒绝", undefined, event.reason);
    void flush(true);
  });
  window.addEventListener("beforeunload", () => {
    void flush(true);
  });
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") void flush(true);
  });
  window.setInterval(checkMemoryPressure, 60_000);
  write("INFO", "logging", "Tauri 渲染日志服务已启动", { level });
}

export const appLogger = Object.freeze({
  audit(module: string, message: string, details?: unknown): boolean {
    return write("INFO", module, message, details);
  },
  debug(module: string, message: string, details?: unknown): boolean {
    return write("DEBUG", module, message, details);
  },
  error(module: string, message: string, error?: unknown, details?: unknown): boolean {
    return write("ERROR", module, message, details, error);
  },
  flush,
  getLevel(): AppLogLevel {
    return level;
  },
  getState,
  getStatus(): Promise<AppLogStatus> {
    return invoke<AppLogStatus>("get_app_log_status");
  },
  list(limit = 500): Promise<AppLogOverview> {
    return invoke<AppLogOverview>("list_app_logs", { limit });
  },
  export(path: string, hours = 24): Promise<AppLogExportReceipt> {
    return invoke<AppLogExportReceipt>("export_app_logs", { path, hours });
  },
  clear(): Promise<AppLogClearReceipt> {
    return invoke<AppLogClearReceipt>("clear_app_logs");
  },
  discardPendingEntries,
  info(module: string, message: string, details?: unknown): boolean {
    return write("INFO", module, message, details);
  },
  install,
  setLevel,
  warn(module: string, message: string, details?: unknown): boolean {
    return write("WARN", module, message, details);
  }
});
