const DEFAULTS = Object.freeze({
  rssLimitMiB: 1024,
  heapLimitMiB: 768,
  sampleIntervalMs: 5000,
  consecutiveLimitSamples: 3,
  activeResourceLimit: 10000,
  heartbeatTimeoutMs: 45000,
  startupGraceMs: 120000,
  restartDelayMs: 1000,
  maxRestarts: 6,
  restartWindowMs: 10 * 60 * 1000
});

export function readViteMemoryPolicy(environment = process.env) {
  const rssLimitMiB = boundedInteger(
    environment.VITE_DEV_RSS_LIMIT_MB,
    DEFAULTS.rssLimitMiB,
    512,
    4096
  );
  const requestedHeapLimitMiB = boundedInteger(
    environment.VITE_DEV_HEAP_LIMIT_MB,
    DEFAULTS.heapLimitMiB,
    256,
    2048
  );
  const heapLimitMiB = Math.min(
    requestedHeapLimitMiB,
    Math.max(256, rssLimitMiB - 192)
  );
  return Object.freeze({
    rssLimitMiB,
    heapLimitMiB,
    collectAtMiB: Math.max(384, Math.floor(rssLimitMiB * 0.72)),
    sampleIntervalMs: boundedInteger(
      environment.VITE_DEV_SAMPLE_INTERVAL_MS,
      DEFAULTS.sampleIntervalMs,
      1000,
      60000
    ),
    consecutiveLimitSamples: boundedInteger(
      environment.VITE_DEV_CONSECUTIVE_LIMIT_SAMPLES,
      DEFAULTS.consecutiveLimitSamples,
      2,
      12
    ),
    activeResourceLimit: boundedInteger(
      environment.VITE_DEV_ACTIVE_RESOURCE_LIMIT,
      DEFAULTS.activeResourceLimit,
      2000,
      100000
    ),
    heartbeatTimeoutMs: boundedInteger(
      environment.VITE_DEV_HEARTBEAT_TIMEOUT_MS,
      DEFAULTS.heartbeatTimeoutMs,
      15000,
      5 * 60 * 1000
    ),
    startupGraceMs: boundedInteger(
      environment.VITE_DEV_STARTUP_GRACE_MS,
      DEFAULTS.startupGraceMs,
      30000,
      10 * 60 * 1000
    ),
    restartDelayMs: boundedInteger(
      environment.VITE_DEV_RESTART_DELAY_MS,
      DEFAULTS.restartDelayMs,
      250,
      30000
    ),
    maxRestarts: boundedInteger(
      environment.VITE_DEV_MAX_RESTARTS,
      DEFAULTS.maxRestarts,
      1,
      24
    ),
    restartWindowMs: boundedInteger(
      environment.VITE_DEV_RESTART_WINDOW_MS,
      DEFAULTS.restartWindowMs,
      60000,
      60 * 60 * 1000
    )
  });
}

export function evaluateMemorySample(policy, sample, previousLimitSamples = 0) {
  const rssMiB = finiteNonNegative(sample.rssMiB, "rssMiB");
  const heapUsedMiB = finiteNonNegative(sample.heapUsedMiB, "heapUsedMiB");
  const activeResourceCount = finiteNonNegative(
    sample.activeResourceCount ?? 0,
    "activeResourceCount"
  );
  const overRssLimit = rssMiB >= policy.rssLimitMiB;
  const overResourceLimit = activeResourceCount >= policy.activeResourceLimit;
  const overLimit = overRssLimit || overResourceLimit;
  const consecutiveLimitSamples = overLimit ? previousLimitSamples + 1 : 0;
  return Object.freeze({
    overLimit,
    overRssLimit,
    overResourceLimit,
    consecutiveLimitSamples,
    shouldCollect: rssMiB >= policy.collectAtMiB
      || heapUsedMiB >= Math.floor(policy.heapLimitMiB * 0.85),
    shouldRestart: consecutiveLimitSamples >= policy.consecutiveLimitSamples
  });
}

export function retainRecentRestarts(timestamps, now, windowMs) {
  return timestamps.filter((timestamp) =>
    Number.isFinite(timestamp)
      && timestamp <= now
      && now - timestamp < windowMs
  );
}

function boundedInteger(value, fallback, minimum, maximum) {
  const parsed = Number.parseInt(String(value ?? ""), 10);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(maximum, Math.max(minimum, parsed));
}

function finiteNonNegative(value, label) {
  if (!Number.isFinite(value) || value < 0) {
    throw new TypeError(`${label} must be a finite non-negative number`);
  }
  return value;
}
