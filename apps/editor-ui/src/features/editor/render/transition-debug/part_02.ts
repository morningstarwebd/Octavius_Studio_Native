// Part 2 of the split module (mechanical; logic unchanged).
import type { FrameBudgetConfig, RenderSessionConfig, ResourceSnapshotData, TransitionTraceConfig } from "./part_01";
import { ENABLED, TransitionTrace } from "./part_01";


// ─────────────────────────────────────────────────────────────
// WATCHDOG
// ─────────────────────────────────────────────────────────────

export class TransitionWatchdog {
  private intervalId: ReturnType<typeof setInterval> | null = null;
  private traces: TransitionTrace[] = [];
  private thresholdMs: number;
  private checkIntervalMs: number;

  constructor(config: { thresholdMs?: number; checkIntervalMs?: number } = {}) {
    this.thresholdMs = config.thresholdMs ?? 5000;
    this.checkIntervalMs = config.checkIntervalMs ?? 100;
  }

  watch(trace: TransitionTrace): void {
    this.traces.push(trace);
  }

  unwatch(trace: TransitionTrace): void {
    this.traces = this.traces.filter(t => t !== trace);
  }

  start(): void {
    if (this.intervalId) return;
    this.intervalId = setInterval(() => this.check(), this.checkIntervalMs);
  }

  stop(): void {
    if (this.intervalId) {
      clearInterval(this.intervalId);
      this.intervalId = null;
    }
  }

  private check(): void {
    const now = performance.now();
    for (const trace of this.traces) {
      if (!trace.currentStage) continue;
      const elapsed = now - trace.currentStageStartMs;
      if (elapsed > this.thresholdMs) {
        trace.watchdogTriggers++;
        trace.logWaitingElapsed();

        const stages = trace.stages;
        const currentIdx = stages.length - 1;
        const prevStage = currentIdx > 0 ? stages[currentIdx - 1] : null;
        const lastSuccessful = [...stages].reverse().find(
          s => s.result === "success"
        );

        console.warn(
          `${trace.sessionId ? `[${trace.sessionId}]` : ""}⚠ STAGE TIMEOUT\n` +
          `${trace.sessionId ? `[${trace.sessionId}]` : ""}  Stage: ${trace.currentStage}\n` +
          `${trace.sessionId ? `[${trace.sessionId}]` : ""}  Previous Stage: ${prevStage ? `${prevStage.name} ✓` : "none"}\n` +
          `${trace.sessionId ? `[${trace.sessionId}]` : ""}  Last Successful Stage: ${lastSuccessful ? `${lastSuccessful.name} END` : "none"}\n` +
          `${trace.sessionId ? `[${trace.sessionId}]` : ""}  Waiting Since: ${(elapsed / 1000).toFixed(1)}s\n` +
          `${trace.sessionId ? `[${trace.sessionId}]` : ""}  Transition ID: ${trace.transitionId}`
        );
      }
    }
  }
}

// ─────────────────────────────────────────────────────────────
// BUDGET DETECTOR
// ─────────────────────────────────────────────────────────────

export class FrameBudgetDetector {
  private fps: number;
  private multiplier: number;

  constructor(config: FrameBudgetConfig = { fps: 30, multiplier: 2.0 }) {
    this.fps = config.fps;
    this.multiplier = config.multiplier;
  }

  get budgetMs(): number {
    return (1000 / this.fps) * this.multiplier;
  }

  check(frameTimeMs: number, frameNumber: number, sessionId?: string): boolean {
    const budget = this.budgetMs;
    if (frameTimeMs > budget) {
      const prefix = sessionId ? `[${sessionId}]` : "";
      console.warn(
        `${prefix}⚠ FRAME OVER BUDGET\n` +
        `${prefix}  Frame: ${frameNumber}\n` +
        `${prefix}  Frame Time: ${frameTimeMs.toFixed(1)}ms\n` +
        `${prefix}  Budget: ${budget.toFixed(1)}ms`
      );
      return true;
    }
    return false;
  }
}

// ─────────────────────────────────────────────────────────────
// RESOURCE SNAPSHOT
// ─────────────────────────────────────────────────────────────

export function captureResourceSnapshot(
  at: "transition-start" | "transition-end",
): ResourceSnapshotData {
  const nav = performance as any;
  return {
    at,
    memoryMB: Math.round((nav.memory?.usedJSHeapSize ?? 0) / 1048576),
    fpsBaseline: 0,
    timestamp: performance.now(),
  };
}

export function logResourceSnapshot(data: ResourceSnapshotData, sessionId?: string): void {
  if (!ENABLED) return;
  const prefix = sessionId ? `[${sessionId}]` : "";
  console.log(
    `${prefix}═══ RESOURCE SNAPSHOT ═══\n` +
    `${prefix}  At: ${data.at === "transition-start" ? "Transition Start" : "Transition End"}\n` +
    `${prefix}  Memory: ${data.memoryMB} MB\n` +
    `${prefix}  FPS Baseline: ${data.fpsBaseline || "N/A"}\n` +
    `${prefix}══════════════════════════`
  );
}

// ─────────────────────────────────────────────────────────────
// RENDER SESSION
// ─────────────────────────────────────────────────────────────

export class RenderSession {
  readonly sessionId: string;
  readonly projectId: string;
  readonly timelineDurationMs: number;
  readonly startedAt: number;
  traces: TransitionTrace[] = [];

  private watchdog: TransitionWatchdog;

  constructor(config: RenderSessionConfig = {}) {
    this.sessionId = `render_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
    this.projectId = config.projectId ?? "unknown";
    this.timelineDurationMs = config.timelineDurationMs ?? 0;
    this.startedAt = performance.now();
    this.watchdog = new TransitionWatchdog();
  }

  createTrace(config: Omit<TransitionTraceConfig, "sessionId">): TransitionTrace {
    const trace = new TransitionTrace({ ...config, sessionId: this.sessionId });
    this.traces.push(trace);
    this.watchdog.watch(trace);
    return trace;
  }

  startWatchdog(): void {
    this.watchdog.start();
  }

  stopWatchdog(): void {
    this.watchdog.stop();
  }

  printStart(): void {
    console.log(
      `\n${"═".repeat(60)}\n` +
      `RENDER SESSION START\n` +
      `Session ID: ${this.sessionId}\n` +
      `Project ID: ${this.projectId}\n` +
      `Timeline Duration: ${this.timelineDurationMs}ms\n` +
      `${"═".repeat(60)}\n`
    );
  }

  printSummary(): void {
    const totalFrames = this.traces.reduce((sum, t) => sum + t.frameTimes.length, 0);
    const totalTransitions = this.traces.length;
    const failedStages = this.traces.reduce((sum, t) => sum + t.failedStages, 0);
    const failedTransitions = this.traces.filter(t => t.failedStages > 0).length;
    const allFrameTimes = this.traces.flatMap(t => t.frameTimes);
    const avgFrame = allFrameTimes.length > 0
      ? allFrameTimes.reduce((a, b) => a + b, 0) / allFrameTimes.length
      : 0;
    const worstFrame = allFrameTimes.length > 0
      ? Math.max(...allFrameTimes)
      : 0;
    const overBudget = this.traces.reduce((sum, t) => sum + t.framesOverBudget, 0);
    const totalMs = performance.now() - this.startedAt;

    console.log(
      `\n${"═".repeat(60)}\n` +
      `RENDER SESSION END\n` +
      `Session: ${this.sessionId}\n` +
      `Total Frames: ${totalFrames}\n` +
      `Total Transitions: ${totalTransitions}\n` +
      `Failed Stages: ${failedStages}\n` +
      `Failed Transitions: ${failedTransitions}\n` +
      `Average Frame: ${avgFrame.toFixed(1)}ms\n` +
      `Worst Frame: ${worstFrame.toFixed(1)}ms\n` +
      `Frames Over Budget: ${overBudget}\n` +
      `Total Time: ${(totalMs / 1000).toFixed(1)}s\n` +
      `${"═".repeat(60)}\n`
    );

    for (const trace of this.traces) {
      if (trace.frameTimes.length > 0) {
        const avg = trace.frameTimes.reduce((a, b) => a + b, 0) / trace.frameTimes.length;
        const worst = Math.max(...trace.frameTimes);
        console.log(
          `  Transition ${trace.transitionId} (${trace.kind}):\n` +
          `    Frames: ${trace.frameTimes.length}\n` +
          `    Avg: ${avg.toFixed(1)}ms\n` +
          `    Worst: ${worst.toFixed(1)}ms`
        );
      }
    }
  }

  printFailureTrace(trace: TransitionTrace): void {
    const lastSuccessful = [...trace.stages].reverse().find(s => s.result === "success");
    const currentStage = trace.currentStage ?? trace.stages[trace.stages.length - 1]?.name ?? "unknown";

    console.warn(
      `\n${"═".repeat(50)}\n` +
      `FAILURE TRACE\n` +
      `${"═".repeat(50)}\n` +
      `  Session: ${this.sessionId}\n` +
      `  Frame: ${trace.frameTimes.length}\n` +
      `  Transition: ${trace.kind} (${trace.transitionId})\n` +
      `  Last Successful Stage: ${lastSuccessful ? `${lastSuccessful.name} END` : "none"}\n` +
      `  Current Stage: ${currentStage}\n` +
      `  Waiting For: ${trace.getWaitingFor() || "N/A"}\n` +
      `  Elapsed: ${trace.getWaitingElapsed() > 0 ? `${(trace.getWaitingElapsed() / 1000).toFixed(1)}s` : "N/A"}\n` +
      `${"═".repeat(50)}\n`
    );
  }
}

// ─────────────────────────────────────────────────────────────
// SCHEDULER LOGGER
// ─────────────────────────────────────────────────────────────

export class SchedulerLogger {
  private sessionId: string;

  constructor(sessionId: string) {
    this.sessionId = sessionId;
  }

  logDecision(
    currentFrame: number,
    nextFrame: number | null,
    canAdvance: boolean,
    reason?: string,
  ): void {
    if (!ENABLED) return;
    const prefix = `[${this.sessionId}]`;
    if (canAdvance) {
      console.log(
        `${prefix}  Scheduler Decision\n` +
        `${prefix}    START\n` +
        `${prefix}    Current Frame: ${currentFrame}\n` +
        `${prefix}    Next Frame: ${nextFrame}\n` +
        `${prefix}    Can Advance: YES\n` +
        `${prefix}    END ✓`
      );
    } else {
      console.log(
        `${prefix}  Scheduler Decision\n` +
        `${prefix}    START\n` +
        `${prefix}    Current Frame: ${currentFrame}\n` +
        `${prefix}    Can Advance: NO\n` +
        `${prefix}    Reason: ${reason ?? "unknown"}\n` +
        `${prefix}    END ⚠`
      );
    }
  }
}

// ─────────────────────────────────────────────────────────────
// SINGLETON SERVICE
// ─────────────────────────────────────────────────────────────

export let _defaultWatchdog: TransitionWatchdog | null = null;

export function getDefaultWatchdog(): TransitionWatchdog {
  if (!_defaultWatchdog) {
    _defaultWatchdog = new TransitionWatchdog();
    _defaultWatchdog.start();
  }
  return _defaultWatchdog;
}

export class TransitionDebugServiceImpl {
  private _traces: Map<string, TransitionTrace> = new Map();

  startTransition(transitionId: string, config: TransitionTraceConfig): TransitionTrace {
    if (this._traces.has(transitionId)) {
      this.endTransition(transitionId);
    }

    const trace = new TransitionTrace(config);
    this._traces.set(transitionId, trace);
    getDefaultWatchdog().watch(trace);
    return trace;
  }

  recordEvent(
    transitionId: string,
    type: string,
    currentTimeMs: number,
    data: Record<string, unknown> = {},
    action?: "recovered" | "aborted"
  ): void {
    this._traces.get(transitionId)?.recordEvent(type, currentTimeMs, data, action);
  }

  endTransition(transitionId: string): void {
    const trace = this._traces.get(transitionId);
    if (trace) {
      trace.finish();
      trace.printLifecycle();
      getDefaultWatchdog().unwatch(trace);
      this._traces.delete(transitionId);
    }
  }

  currentTrace(transitionId: string): TransitionTrace | null {
    return this._traces.get(transitionId) ?? null;
  }

  /**
   * Find the active trace whose timeline contains the given time.
   */
  findByTimelineTime(currentTimeMs: number): TransitionTrace | null {
    for (const trace of this._traces.values()) {
      if (trace.timelineMs) {
        if (currentTimeMs >= trace.timelineMs.start && currentTimeMs <= trace.timelineMs.end) {
          return trace;
        }
      }
    }
    return null;
  }

  /**
   * Find active traces that involve the given clip IDs.
   */
  findActiveTransition(clipIds: string[]): TransitionTrace | null {
    for (const trace of this._traces.values()) {
      if (clipIds.includes(trace.clipA) || clipIds.includes(trace.clipB)) {
        return trace;
      }
    }
    return null;
  }

  allTraces(): TransitionTrace[] {
    return Array.from(this._traces.values());
  }

  reset(): void {
    this._traces.clear();
  }
}

export const transitionDebug = new TransitionDebugServiceImpl();

// ─────────────────────────────────────────────────────────────
// TRANSITION PERFORMANCE STATISTICS
// ─────────────────────────────────────────────────────────────

export const PERF_WINDOW_SIZE = 120; // 4 seconds at 30fps

export interface StageStats {
  values: number[];
  p50: number;
  p95: number;
  max: number;
  variance: number;
  maxConsecutiveSpikes: number;
  spikeRunStartFrame: number;
  spikeRunEndFrame: number;
}

export interface FrameAvailabilityState {
  framesWaiting: number;
  totalDrift: number;
  maxDrift: number;
  avgDrift: number;
  avgReadyState: number; // numeric average of readyState values
  readyStateLabel: string;
}

export interface FrameTiming {
  resolveOutFind: number;
  resolveOutSeek: number;
  resolveInFind: number;
  resolveInSeek: number;
  bakeOut: number;
  bakeIn: number;
  uploadOut: number;
  uploadIn: number;
  shader: number;
  blit: number;
  total: number;
  progress: number; // 0.0 to 1.0
  frameNumber: number;
  outgoingReadyState: number;
  incomingReadyState: number;
  incomingDrift: number;
  incomingFrameUsable: boolean;
}

export interface TransitionSummary {
  transitionId: string;
  kind: string;
  totalFrames: number;
  overBudgetFrames: number;
  worstFrameMs: number;
  worstFrameProgress: number;
  worstFrameNumber: number;
  stageStats: Record<string, StageStats>;
  frameAvailability: FrameAvailabilityState;
  bottleneckStage: string;
  bottleneckPercentage: number;
}

export function computePercentile(values: number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.floor(sorted.length * p);
  return sorted[idx] ?? 0;
}

export function computeVariance(values: number[]): number {
  if (values.length < 2) return 0;
  const mean = values.reduce((a, b) => a + b, 0) / values.length;
  const squaredDiffs = values.map(v => Math.pow(v - mean, 2));
  return squaredDiffs.reduce((a, b) => a + b, 0) / values.length;
}

export function isSpike(currentMs: number, stats: StageStats): boolean {
  if (stats.values.length < 10) return false; // need baseline
  return currentMs > stats.p95 * 2 || currentMs > stats.p50 * 5;
}

export function computeConsecutiveSpikes(values: number[], stats: StageStats): { count: number; start: number; end: number } {
  let maxRun = 0;
  let currentRun = 0;
  let runStart = 0;
  let bestStart = 0;
  let bestEnd = 0;

  for (let i = 0; i < values.length; i++) {
    if (isSpike(values[i], stats)) {
      if (currentRun === 0) runStart = i;
      currentRun++;
      if (currentRun > maxRun) {
        maxRun = currentRun;
        bestStart = runStart;
        bestEnd = i;
      }
    } else {
      currentRun = 0;
    }
  }

  return { count: maxRun, start: bestStart, end: bestEnd };
}

export function getReadyStateLabel(readyState: number): string {
  const map: Record<number, string> = {
    0: "HAVE_NOTHING",
    1: "HAVE_METADATA",
    2: "HAVE_CURRENT_DATA",
    3: "HAVE_FUTURE_DATA",
    4: "HAVE_ENOUGH_DATA",
  };
  return map[readyState] ?? `UNKNOWN(${readyState})`;
}
