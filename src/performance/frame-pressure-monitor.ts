export interface FramePressureRuntime {
  requestFrame(callback: (timestamp: number) => void): number;
  cancelFrame(handle: number): void;
  isVisible(): boolean;
  onVisibilityChange(callback: () => void): () => void;
}

export interface FramePressurePolicy {
  sampleWindowSize: number;
  pressureWindows: number;
  recoveryWindows: number;
  pressureP95Ms: number;
  pressureAverageMs: number;
  recoveryP95Ms: number;
  recoveryAverageMs: number;
  suspendedFrameMs: number;
}

export interface FrameSampleObservation {
  readonly timestamp: number;
  readonly durationMs: number;
}

export interface FrameWindowObservation {
  readonly timestamp: number;
  readonly sampleCount: number;
  readonly averageMs: number;
  readonly p95Ms: number;
  readonly maximumMs: number;
  readonly framesOverBudget: number;
  readonly reduced: boolean;
}

export interface FramePressureObserver {
  onSample?(observation: FrameSampleObservation): void;
  onWindow?(observation: FrameWindowObservation): void;
  onVisibilityChange?(visible: boolean): void;
  onSuspendedFrame?(observation: FrameSampleObservation): void;
  onError?(phase: "sample" | "window" | "visibility" | "suspended-frame", error: unknown): void;
}

export const DEFAULT_FRAME_PRESSURE_POLICY: Readonly<FramePressurePolicy> = Object.freeze({
  sampleWindowSize: 120,
  pressureWindows: 2,
  recoveryWindows: 6,
  pressureP95Ms: 22,
  pressureAverageMs: 18.5,
  recoveryP95Ms: 19,
  recoveryAverageMs: 17.5,
  suspendedFrameMs: 250
});

const PERFORMANCE_FRAME_BUDGET_MS = 16.7;

export class FramePressureMonitor {
  private readonly samples: number[] = [];
  private frameHandle: number | null = null;
  private lastTimestamp: number | null = null;
  private pressureStreak = 0;
  private recoveryStreak = 0;
  private reduced = false;
  private running = false;
  private removeVisibilityListener: (() => void) | null = null;

  constructor(
    private readonly runtime: FramePressureRuntime,
    private readonly onReductionChange: (reduced: boolean) => void,
    private readonly policy: Readonly<FramePressurePolicy> = DEFAULT_FRAME_PRESSURE_POLICY,
    private readonly observer: Readonly<FramePressureObserver> = {}
  ) {
    assertPolicy(policy);
  }

  start(): void {
    if (this.running) return;
    this.running = true;
    this.removeVisibilityListener = this.runtime.onVisibilityChange(() =>
      this.handleVisibilityChange()
    );
    if (this.runtime.isVisible()) this.scheduleFrame();
  }

  stop(): void {
    if (!this.running) return;
    this.running = false;
    this.cancelScheduledFrame();
    this.removeVisibilityListener?.();
    this.removeVisibilityListener = null;
    this.resetObservations();
    this.setReduced(false);
  }

  private readonly handleFrame = (timestamp: number): void => {
    this.frameHandle = null;
    if (!this.running || !this.runtime.isVisible()) return;

    if (this.lastTimestamp !== null) {
      const duration = timestamp - this.lastTimestamp;
      if (duration > 0 && duration <= this.policy.suspendedFrameMs) {
        this.notify("sample", () => this.observer.onSample?.({ timestamp, durationMs: duration }));
        this.samples.push(duration);
        if (this.samples.length >= this.policy.sampleWindowSize) this.evaluateWindow(timestamp);
      } else {
        if (duration > this.policy.suspendedFrameMs) {
          this.notify("suspended-frame", () =>
            this.observer.onSuspendedFrame?.({ timestamp, durationMs: duration })
          );
        }
        this.resetWindow();
      }
    }
    this.lastTimestamp = timestamp;
    this.scheduleFrame();
  };

  private handleVisibilityChange(): void {
    this.resetObservations();
    const visible = this.runtime.isVisible();
    this.notify("visibility", () => this.observer.onVisibilityChange?.(visible));
    if (!this.running) return;
    if (visible) {
      this.scheduleFrame();
    } else {
      this.cancelScheduledFrame();
    }
  }

  private evaluateWindow(timestamp: number): void {
    const ordered = [...this.samples].sort((left, right) => left - right);
    const average = ordered.reduce((total, duration) => total + duration, 0) / ordered.length;
    const p95Index = Math.max(0, Math.ceil(ordered.length * 0.95) - 1);
    const p95 = ordered[p95Index] ?? 0;
    const maximum = ordered.at(-1) ?? 0;
    const framesOverBudget = ordered.filter(
      (duration) => duration > PERFORMANCE_FRAME_BUDGET_MS
    ).length;
    const sampleCount = ordered.length;
    this.samples.length = 0;

    if (!this.reduced) {
      const underPressure =
        p95 >= this.policy.pressureP95Ms && average >= this.policy.pressureAverageMs;
      this.pressureStreak = underPressure ? this.pressureStreak + 1 : 0;
      this.recoveryStreak = 0;
      if (this.pressureStreak >= this.policy.pressureWindows) this.setReduced(true);
    } else {
      const recovered =
        p95 <= this.policy.recoveryP95Ms && average <= this.policy.recoveryAverageMs;
      this.recoveryStreak = recovered ? this.recoveryStreak + 1 : 0;
      this.pressureStreak = 0;
      if (this.recoveryStreak >= this.policy.recoveryWindows) this.setReduced(false);
    }

    this.notify("window", () =>
      this.observer.onWindow?.({
        timestamp,
        sampleCount,
        averageMs: average,
        p95Ms: p95,
        maximumMs: maximum,
        framesOverBudget,
        reduced: this.reduced
      })
    );
  }

  private setReduced(reduced: boolean): void {
    if (this.reduced === reduced) return;
    this.reduced = reduced;
    this.pressureStreak = 0;
    this.recoveryStreak = 0;
    this.samples.length = 0;
    this.onReductionChange(reduced);
  }

  private resetWindow(): void {
    this.samples.length = 0;
    this.lastTimestamp = null;
  }

  private resetObservations(): void {
    this.resetWindow();
    this.pressureStreak = 0;
    this.recoveryStreak = 0;
  }

  private scheduleFrame(): void {
    if (!this.running || this.frameHandle !== null || !this.runtime.isVisible()) return;
    this.frameHandle = this.runtime.requestFrame(this.handleFrame);
  }

  private cancelScheduledFrame(): void {
    if (this.frameHandle === null) return;
    this.runtime.cancelFrame(this.frameHandle);
    this.frameHandle = null;
  }

  private notify(
    phase: "sample" | "window" | "visibility" | "suspended-frame",
    callback: () => void
  ): void {
    try {
      callback();
    } catch (error) {
      if (this.observer.onError) {
        try {
          this.observer.onError(phase, error);
          return;
        } catch (observerError) {
          console.error("FramePressureMonitor observer error handler failed", observerError);
        }
      }
      console.error(`FramePressureMonitor ${phase} observer failed`, error);
    }
  }
}

export function supportsFramePressureMonitoring(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof document !== "undefined" &&
    typeof window.requestAnimationFrame === "function" &&
    typeof window.cancelAnimationFrame === "function"
  );
}

export function createBrowserFramePressureRuntime(): FramePressureRuntime {
  if (!supportsFramePressureMonitoring()) {
    throw new Error("当前 WebView 不支持帧压力监测");
  }
  return {
    requestFrame: (callback) => window.requestAnimationFrame(callback),
    cancelFrame: (handle) => window.cancelAnimationFrame(handle),
    isVisible: () => document.visibilityState !== "hidden",
    onVisibilityChange: (callback) => {
      document.addEventListener("visibilitychange", callback);
      return () => document.removeEventListener("visibilitychange", callback);
    }
  };
}

function assertPolicy(policy: Readonly<FramePressurePolicy>): void {
  const positiveIntegerFields: Array<keyof FramePressurePolicy> = [
    "sampleWindowSize",
    "pressureWindows",
    "recoveryWindows"
  ];
  for (const field of positiveIntegerFields) {
    const value = policy[field];
    if (!Number.isInteger(value) || value <= 0) {
      throw new Error(`帧压力策略 ${field} 必须是正整数`);
    }
  }
  if (
    policy.recoveryP95Ms >= policy.pressureP95Ms ||
    policy.recoveryAverageMs >= policy.pressureAverageMs ||
    policy.suspendedFrameMs <= policy.pressureP95Ms
  ) {
    throw new Error("帧压力策略缺少有效的降级/恢复滞回区间");
  }
}
