/**
 * transition-debug.ts
 * ─────────────────────────────────────────────────────────────
 * Execution trace infrastructure for transition debugging.
 *
 * Logs execution flow, not telemetry. Every stage gets
 * START → END → RESULT. Only flags frames exceeding budget
 * or stages that fail/timeout.
 *
 * Debug activation:
 *   window.__TRANSITION_DEBUG__ = true;
 *   // or
 *   TRANSITION_DEBUG=true npm run dev
 *
 * Usage:
 *   import { transitionDebug } from "./transition-debug";
 *
 *   transitionDebug.startTransition("t1", { transitionId: "t1", kind: "cross-fade" });
 *   transitionDebug.recordEvent("t1", "activation", currentTimeMs, { kind: "cross-fade" });
 *   // ... do work ...
 *   transitionDebug.endTransition("t1");
 */

// ─────────────────────────────────────────────────────────────
// DEBUG GATE
// ─────────────────────────────────────────────────────────────

const TRANSITION_DEBUG_ENABLED =
  typeof window !== "undefined" &&
  (window as unknown as Record<string, unknown>).__TRANSITION_DEBUG__ === true;

const ENABLED =
  TRANSITION_DEBUG_ENABLED ||
  (typeof process !== "undefined" && process.env?.TRANSITION_DEBUG === "true");

export function isTransitionDebugEnabled(): boolean {
  return ENABLED;
}

// ─────────────────────────────────────────────────────────────
// TYPES
// ─────────────────────────────────────────────────────────────

export interface StageRecord {
  name: string;
  startMs: number;
  endMs: number | null;
  result: "running" | "success" | "failed" | "timeout";
  error?: string;
  waitingFor?: string;
}

export interface TraceEvent {
  sequenceNumber: number;
  absoluteMs: number;
  elapsedMs: number;
  progress: number;
  type: string;
  data: Record<string, unknown>;
  action?: "recovered" | "aborted";
}

export interface TransitionTraceConfig {
  transitionId: string;
  kind: string;
  clipA?: string;
  clipB?: string;
  timelineMs?: { start: number; end: number };
  sessionId?: string;
}

export interface RenderSessionConfig {
  projectId?: string;
  timelineDurationMs?: number;
}

export interface ResourceSnapshotData {
  at: "transition-start" | "transition-end";
  memoryMB: number;
  fpsBaseline: number;
  timestamp: number;
}

export interface FrameBudgetConfig {
  fps: number;
  multiplier: number;
}

// ─────────────────────────────────────────────────────────────
// TRANSITION TRACE
// ─────────────────────────────────────────────────────────────

export class TransitionTrace {
  readonly transitionId: string;
  readonly kind: string;
  readonly clipA: string;
  readonly clipB: string;
  readonly sessionId: string;
  readonly timelineMs: { start: number; end: number } | null;

  stages: StageRecord[] = [];
  currentStage: string | null = null;
  currentStageStartMs: number = 0;
  private waitingSinceMs: number = 0;
  private waitingForWhat: string = "";

  frameTimes: number[] = [];
  framesOverBudget: number = 0;
  failedStages: number = 0;
  watchdogTriggers: number = 0;

  events: TraceEvent[] = [];
  private _eventSequence: number = 0;
  private _startAbsoluteMs: number = performance.now();
  private _lastTimelineTimeMs: number = 0;
  private _sessionPrefix: string;

  constructor(config: TransitionTraceConfig) {
    this.transitionId = config.transitionId;
    this.kind = config.kind;
    this.clipA = config.clipA ?? "unknown";
    this.clipB = config.clipB ?? "unknown";
    this.sessionId = config.sessionId ?? "";
    this.timelineMs = config.timelineMs ?? null;
    this._sessionPrefix = this.sessionId ? `[${this.sessionId}]` : "";
  }

  /**
   * Get the last timeline time recorded.
   */
  getLastTimelineTime(): number {
    return this._lastTimelineTimeMs;
  }

  /**
   * Start timing a stage. If another stage is running, end it first.
   */
  start(stage: string): void {
    if (!ENABLED) return;
    if (this.currentStage) {
      this.end("success");
    }
    this.currentStage = stage;
    this.currentStageStartMs = performance.now();
    this.stages.push({
      name: stage,
      startMs: this.currentStageStartMs,
      endMs: null,
      result: "running",
    });
    console.log(
      `${this._sessionPrefix}  ${stage}\n${this._sessionPrefix}    START`
    );
  }

  /**
   * End the current stage with a result.
   */
  end(result: "success" | "failed" | "timeout", error?: string): void {
    if (!ENABLED) return;
    if (!this.currentStage) return;
    const now = performance.now();
    const duration = now - this.currentStageStartMs;
    const lastStage = this.stages[this.stages.length - 1];
    if (lastStage && lastStage.result === "running") {
      lastStage.endMs = now;
      lastStage.result = result;
      if (error) lastStage.error = error;
    }

    const icon = result === "success" ? "✓" : result === "failed" ? "FAILED" : "TIMEOUT";
    const durationStr = result === "success" ? ` ${duration.toFixed(1)}ms` : "";
    const errorStr = error ? `\n${this._sessionPrefix}    Reason: ${error}` : "";

    console.log(
      `${this._sessionPrefix}    ${icon}${durationStr}${errorStr}`
    );

    if (result === "failed" || result === "timeout") {
      this.failedStages++;
    }

    this.currentStage = null;
    this.waitingForWhat = "";
  }

  /**
   * Log that we're waiting for something (decoder, texture, etc.).
   */
  waitingFor(what: string): void {
    if (!ENABLED) return;
    if (this.waitingForWhat === what) return;
    this.waitingForWhat = what;
    this.waitingSinceMs = performance.now();
    console.log(
      `${this._sessionPrefix}    ⚠ Waiting for: ${what}`
    );
  }

  /**
   * Log elapsed waiting time (called periodically by watchdog).
   */
  logWaitingElapsed(): void {
    if (!this.waitingForWhat) return;
    const elapsed = performance.now() - this.waitingSinceMs;
    console.log(
      `${this._sessionPrefix}    ⚠ Waiting for: ${this.waitingForWhat} (${(elapsed / 1000).toFixed(1)}s)`
    );
  }

  /**
   * Get elapsed time since waiting started.
   */
  getWaitingElapsed(): number {
    if (!this.waitingForWhat) return 0;
    return performance.now() - this.waitingSinceMs;
  }

  /**
   * Get the current waiting target.
   */
  getWaitingFor(): string {
    return this.waitingForWhat;
  }

  /**
   * Verify transition inputs before execution.
   */
  verifyInputs(inputs: Record<string, boolean>): void {
    if (!ENABLED) return;
    const allReady = Object.values(inputs).every(Boolean);
    console.log(`${this._sessionPrefix}  Transition Inputs Verified`);
    for (const [key, ready] of Object.entries(inputs)) {
      const status = ready ? "READY" : "NOT READY";
      const icon = ready ? "✓" : "✗";
      console.log(`${this._sessionPrefix}    ${key}: ${icon} ${status}`);
    }
    if (!allReady) {
      console.warn(
        `${this._sessionPrefix}    ⚠ Some inputs not ready!`
      );
    }
  }

  /**
   * Record a frame time and check budget.
   */
  recordFrame(frameTimeMs: number, budgetMs: number): void {
    this.frameTimes.push(frameTimeMs);
    if (frameTimeMs > budgetMs) {
      this.framesOverBudget++;
    }
  }

  /**
   * Record an event with centralized progress calculation.
   * Progress is computed from the timeline, not passed by the caller.
   */
  recordEvent(
    type: string,
    currentTimeMs: number,
    data: Record<string, unknown> = {},
    action?: "recovered" | "aborted"
  ): void {
    if (!ENABLED) return;

    const absoluteMs = performance.now();
    const elapsedMs = absoluteMs - this._startAbsoluteMs;
    this._lastTimelineTimeMs = currentTimeMs;

    let progress = 0;
    if (this.timelineMs) {
      progress = Math.max(0, Math.min(1,
        (currentTimeMs - this.timelineMs.start) / (this.timelineMs.end - this.timelineMs.start)
      ));
    }

    this._eventSequence++;
    const event: TraceEvent = {
      sequenceNumber: this._eventSequence,
      absoluteMs,
      elapsedMs,
      progress,
      type,
      data,
      action,
    };
    this.events.push(event);

    const seq = String(this._eventSequence).padStart(2, "0");
    const elapsed = elapsedMs.toFixed(0);
    const prog = (progress * 100).toFixed(0);
    const actionStr = action ? ` [${action}]` : "";

    switch (type) {
      case "activation":
        console.log(`${this._sessionPrefix}  #${seq} ACTIVATED +${elapsed}ms progress ${prog}%${actionStr}`);
        break;
      case "mode-switch":
        console.log(`${this._sessionPrefix}  #${seq} MODE SWITCH: ${data.from} → ${data.to} +${elapsed}ms progress ${prog}%${actionStr}`);
        break;
      case "boundary-hold":
        console.log(`${this._sessionPrefix}  #${seq} BOUNDARY HOLD +${elapsed}ms progress ${prog}%${actionStr}`);
        break;
      case "boundary-cross":
        console.log(`${this._sessionPrefix}  #${seq} BOUNDARY CROSS +${elapsed}ms progress ${prog}%${actionStr}`);
        break;
      case "over-budget":
        console.log(`${this._sessionPrefix}  #${seq} OVER BUDGET +${elapsed}ms progress ${prog}% (${data.frameTime}ms, budget ${data.budgetMs}ms)${actionStr}`);
        break;
      case "failure":
        console.log(`${this._sessionPrefix}  #${seq} FAILURE +${elapsed}ms progress ${prog}% (${data.reason})${actionStr}`);
        break;
      case "cache-ready":
        console.log(`${this._sessionPrefix}  #${seq} CACHE READY: ${data.segmentId} +${elapsed}ms${actionStr}`);
        break;
      case "cache-miss":
        console.log(`${this._sessionPrefix}  #${seq} CACHE MISS +${elapsed}ms${actionStr}`);
        break;
      case "render-start":
        console.log(`${this._sessionPrefix}  #${seq} RENDER STARTED: ${data.segmentId} +${elapsed}ms${actionStr}`);
        break;
      case "render-finish":
        console.log(`${this._sessionPrefix}  #${seq} RENDER FINISHED: ${data.segmentId} +${elapsed}ms${actionStr}`);
        break;
      case "render-transition-enter":
        console.log(`${this._sessionPrefix}  #${seq} RENDER TRANSITION ENTER +${elapsed}ms frame ${data.frame}${actionStr}`);
        break;
      case "deactivation":
        console.log(`${this._sessionPrefix}  #${seq} DEACTIVATED +${elapsed}ms progress ${prog}%${actionStr}`);
        break;
    }
  }

  /**
   * Finish the trace: record deactivation, print lifecycle, return summary data.
   */
  finish(): { totalFrames: number; overBudgetFrames: number; failedStages: number } {
    this.recordEvent("deactivation", this._lastTimelineTimeMs, {
      totalFrames: this.frameTimes.length,
      overBudgetFrames: this.framesOverBudget,
    }, "recovered");
    this.end("success");
    return {
      totalFrames: this.frameTimes.length,
      overBudgetFrames: this.framesOverBudget,
      failedStages: this.failedStages,
    };
  }

  /**
   * Print the complete timeline trace.
   */
  toTimeline(): string {
    const lines: string[] = [];
    lines.push(`${this._sessionPrefix}═══════════════════════════════════════`);
    lines.push(`${this._sessionPrefix}TRANSITION LIFECYCLE`);
    lines.push(`${this._sessionPrefix}═══════════════════════════════════════`);
    lines.push(`${this._sessionPrefix}  ID: ${this.transitionId}`);
    lines.push(`${this._sessionPrefix}  Type: ${this.kind}`);
    lines.push(`${this._sessionPrefix}  Clip A: ${this.clipA}`);
    lines.push(`${this._sessionPrefix}  Clip B: ${this.clipB}`);
    if (this.timelineMs) {
      lines.push(`${this._sessionPrefix}  Timeline: ${this.timelineMs.start}ms → ${this.timelineMs.end}ms`);
    }
    lines.push(`${this._sessionPrefix}`);
    for (const stage of this.stages) {
      const icon = stage.result === "success" ? "✓" :
                   stage.result === "failed" ? "✗" :
                   stage.result === "timeout" ? "⚠" : "...";
      const duration = stage.endMs !== null ? ` ${(stage.endMs - stage.startMs).toFixed(1)}ms` : "";
      const error = stage.error ? ` (${stage.error})` : "";
      lines.push(`${this._sessionPrefix}  ${stage.name} ${icon}${duration}${error}`);
    }
    if (this.events.length > 0) {
      lines.push(`${this._sessionPrefix}`);
      lines.push(`${this._sessionPrefix}  Events (relative to transition start):`);
      for (const event of this.events) {
        const seq = String(event.sequenceNumber).padStart(2, "0");
        const elapsed = event.elapsedMs.toFixed(0);
        const prog = (event.progress * 100).toFixed(0);
        const dataStr = Object.entries(event.data)
          .map(([k, v]) => `${k}=${v}`)
          .join(", ");
        const actionStr = event.action ? ` [${event.action}]` : "";
        lines.push(`${this._sessionPrefix}    #${seq} +${elapsed}ms [${prog}%] ${event.type}${dataStr ? ` (${dataStr})` : ""}${actionStr}`);
      }
    }
    lines.push(`${this._sessionPrefix}`);
    lines.push(`${this._sessionPrefix}  Total Frames: ${this.frameTimes.length}`);
    if (this.frameTimes.length > 0) {
      const avg = this.frameTimes.reduce((a, b) => a + b, 0) / this.frameTimes.length;
      const sorted = [...this.frameTimes].sort((a, b) => a - b);
      const p95 = sorted[Math.floor(sorted.length * 0.95)] ?? 0;
      const worst = sorted[sorted.length - 1] ?? 0;
      lines.push(`${this._sessionPrefix}  Avg Frame Time: ${avg.toFixed(1)}ms`);
      lines.push(`${this._sessionPrefix}  Worst Frame: ${worst.toFixed(1)}ms`);
      lines.push(`${this._sessionPrefix}  P95: ${p95.toFixed(1)}ms`);
    }
    lines.push(`${this._sessionPrefix}  Frames Over Budget: ${this.framesOverBudget}`);
    lines.push(`${this._sessionPrefix}  Failed Stages: ${this.failedStages}`);
    lines.push(`${this._sessionPrefix}  Watchdog Triggers: ${this.watchdogTriggers}`);

    // Analysis summary
    lines.push(`${this._sessionPrefix}`);
    lines.push(`${this._sessionPrefix}═══════════════════════════════════════`);
    lines.push(`${this._sessionPrefix}ANALYSIS`);
    lines.push(`${this._sessionPrefix}═══════════════════════════════════════`);
    const modeSwitches = this.events.filter(e => e.type === "mode-switch").length;
    const boundaryHolds = this.events.filter(e => e.type === "boundary-hold").length;
    const cacheMisses = this.events.filter(e => e.type === "cache-miss").length;
    const failures = this.events.filter(e => e.type === "failure").length;
    lines.push(`${this._sessionPrefix}  Mode switches: ${modeSwitches}`);
    lines.push(`${this._sessionPrefix}  Boundary holds: ${boundaryHolds}`);
    lines.push(`${this._sessionPrefix}  Cache misses: ${cacheMisses}`);
    lines.push(`${this._sessionPrefix}  Slow frames: ${this.framesOverBudget}`);
    lines.push(`${this._sessionPrefix}  Failures: ${failures}`);

    // Find likely bottleneck
    if (this.frameTimes.length > 0 && this.framesOverBudget > 0) {
      const avg = this.frameTimes.reduce((a, b) => a + b, 0) / this.frameTimes.length;
      lines.push(`${this._sessionPrefix}  Likely bottleneck: avg frame ${avg.toFixed(1)}ms (budget ${(1000 / 30 * 2).toFixed(1)}ms)`);
    }
    lines.push(`${this._sessionPrefix}═══════════════════════════════════════`);
    return lines.join("\n");
  }

  /**
   * Print the lifecycle trace to console.
   */
  printLifecycle(): void {
    console.log(this.toTimeline());
  }
}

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

let _defaultWatchdog: TransitionWatchdog | null = null;

export function getDefaultWatchdog(): TransitionWatchdog {
  if (!_defaultWatchdog) {
    _defaultWatchdog = new TransitionWatchdog();
    _defaultWatchdog.start();
  }
  return _defaultWatchdog;
}

class TransitionDebugServiceImpl {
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

const PERF_WINDOW_SIZE = 120; // 4 seconds at 30fps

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

function computePercentile(values: number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.floor(sorted.length * p);
  return sorted[idx] ?? 0;
}

function computeVariance(values: number[]): number {
  if (values.length < 2) return 0;
  const mean = values.reduce((a, b) => a + b, 0) / values.length;
  const squaredDiffs = values.map(v => Math.pow(v - mean, 2));
  return squaredDiffs.reduce((a, b) => a + b, 0) / values.length;
}

function isSpike(currentMs: number, stats: StageStats): boolean {
  if (stats.values.length < 10) return false; // need baseline
  return currentMs > stats.p95 * 2 || currentMs > stats.p50 * 5;
}

function computeConsecutiveSpikes(values: number[], stats: StageStats): { count: number; start: number; end: number } {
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

function getReadyStateLabel(readyState: number): string {
  const map: Record<number, string> = {
    0: "HAVE_NOTHING",
    1: "HAVE_METADATA",
    2: "HAVE_CURRENT_DATA",
    3: "HAVE_FUTURE_DATA",
    4: "HAVE_ENOUGH_DATA",
  };
  return map[readyState] ?? `UNKNOWN(${readyState})`;
}

export class TransitionPerformanceStats {
  private frameHistory: FrameTiming[] = [];
  private stageStats: Map<string, StageStats> = new Map();
  private transitionId: string = "";
  private kind: string = "";

  startTransition(transitionId: string, kind: string): void {
    this.transitionId = transitionId;
    this.kind = kind;
    this.frameHistory = [];
    this.stageStats.clear();
  }

  recordFrame(timing: FrameTiming): void {
    this.frameHistory.push(timing);
    if (this.frameHistory.length > PERF_WINDOW_SIZE) {
      this.frameHistory.shift();
    }

    // Update per-stage stats
    const stages: [string, number][] = [
      ["resolveOutFind", timing.resolveOutFind],
      ["resolveOutSeek", timing.resolveOutSeek],
      ["resolveInFind", timing.resolveInFind],
      ["resolveInSeek", timing.resolveInSeek],
      ["bakeOut", timing.bakeOut],
      ["bakeIn", timing.bakeIn],
      ["uploadOut", timing.uploadOut],
      ["uploadIn", timing.uploadIn],
      ["shader", timing.shader],
      ["blit", timing.blit],
    ];

    for (const [name, value] of stages) {
      let stats = this.stageStats.get(name);
      if (!stats) {
        stats = {
          values: [],
          p50: 0,
          p95: 0,
          max: 0,
          variance: 0,
          maxConsecutiveSpikes: 0,
          spikeRunStartFrame: 0,
          spikeRunEndFrame: 0,
        };
        this.stageStats.set(name, stats);
      }

      stats.values.push(value);
      if (stats.values.length > PERF_WINDOW_SIZE) {
        stats.values.shift();
      }

      stats.p50 = computePercentile(stats.values, 0.5);
      stats.p95 = computePercentile(stats.values, 0.95);
      stats.max = stats.values.length > 0 ? Math.max(...stats.values) : 0;
      stats.variance = computeVariance(stats.values);

      const spikes = computeConsecutiveSpikes(stats.values, stats);
      stats.maxConsecutiveSpikes = spikes.count;
      stats.spikeRunStartFrame = spikes.start;
      stats.spikeRunEndFrame = spikes.end;
    }
  }

  isSpike(currentMs: number, stageName: string): boolean {
    const stats = this.stageStats.get(stageName);
    if (!stats || stats.values.length < 10) return false;
    return isSpike(currentMs, stats);
  }

  getStats(): Record<string, StageStats> {
    const result: Record<string, StageStats> = {};
    for (const [key, value] of this.stageStats) {
      result[key] = value;
    }
    return result;
  }

  computeFrameAvailability(): FrameAvailabilityState {
    const recent = this.frameHistory.slice(-30); // last 1 second
    const waitingFrames = recent.filter(f => !f.incomingFrameUsable);
    const drifts = recent.map(f => f.incomingDrift);
    const readyStates = recent.map(f => f.incomingReadyState);

    return {
      framesWaiting: waitingFrames.length,
      totalDrift: drifts.reduce((a, b) => a + Math.abs(b), 0),
      maxDrift: Math.max(...drifts.map(d => Math.abs(d))),
      avgDrift: drifts.reduce((a, b) => a + Math.abs(b), 0) / drifts.length,
      avgReadyState: readyStates.reduce((a, b) => a + b, 0) / readyStates.length,
      readyStateLabel: getReadyStateLabel(Math.round(readyStates.reduce((a, b) => a + b, 0) / readyStates.length)),
    };
  }

  findWorstFrame(): { frame: FrameTiming; index: number } | null {
    if (this.frameHistory.length === 0) return null;
    let worst = { frame: this.frameHistory[0], index: 0 };
    for (let i = 1; i < this.frameHistory.length; i++) {
      if (this.frameHistory[i].total > worst.frame.total) {
        worst = { frame: this.frameHistory[i], index: i };
      }
    }
    return worst;
  }

  getBottleneck(): { stage: string; percentage: number } {
    const totals: Record<string, number> = {};
    for (const [name, stats] of this.stageStats) {
      totals[name] = stats.p50; // use p50 as representative
    }
    const totalP50 = Object.values(totals).reduce((a, b) => a + b, 0);
    if (totalP50 === 0) return { stage: "none", percentage: 0 };

    let maxStage = "";
    let maxPct = 0;
    for (const [name, val] of Object.entries(totals)) {
      const pct = (val / totalP50) * 100;
      if (pct > maxPct) {
        maxPct = pct;
        maxStage = name;
      }
    }
    return { stage: maxStage, percentage: maxPct };
  }

  printSummary(overBudgetFrames: number, fps: number): void {
    const worst = this.findWorstFrame();
    const availability = this.computeFrameAvailability();
    const bottleneck = this.getBottleneck();

    console.log(`\n${"═".repeat(80)}`);
    console.log(`[Transition] SUMMARY (${this.kind}, ${this.frameHistory.length} frames)`);
    console.log(`${"═".repeat(80)}`);

    // Header
    const header = [
      "Stage".padEnd(30),
      "avg".padStart(6),
      "p50".padStart(6),
      "p95".padStart(6),
      "max".padStart(6),
      "var".padStart(8),
      "spikes".padStart(7),
      "maxRun".padStart(7),
      "% total".padStart(8),
    ].join(" ");
    console.log(header);
    console.log("─".repeat(80));

    // Compute total p50 for percentages
    let totalP50 = 0;
    for (const stats of this.stageStats.values()) {
      totalP50 += stats.p50;
    }

    // Stage rows
    const stageOrder = [
      "resolveOutFind", "resolveOutSeek",
      "resolveInFind", "resolveInSeek",
      "bakeOut", "bakeIn",
      "uploadOut", "uploadIn",
      "shader", "blit",
    ];
    const stageLabels: Record<string, string> = {
      resolveOutFind: "Resolve Out (Find)",
      resolveOutSeek: "Resolve Out (Seek)",
      resolveInFind: "Resolve In (Find)",
      resolveInSeek: "Resolve In (Seek)",
      bakeOut: "Bake Out",
      bakeIn: "Bake In",
      uploadOut: "Upload Out",
      uploadIn: "Upload In",
      shader: "Shader",
      blit: "Blit",
    };

    for (const stageName of stageOrder) {
      const stats = this.stageStats.get(stageName);
      if (!stats) continue;
      const label = stageLabels[stageName] ?? stageName;
      const avg = stats.values.length > 0
        ? stats.values.reduce((a, b) => a + b, 0) / stats.values.length
        : 0;
      const pct = totalP50 > 0 ? (stats.p50 / totalP50) * 100 : 0;
      const isBottleneck = stageName === bottleneck.stage;

      console.log(
        `${label.padEnd(30)}${avg.toFixed(1).padStart(6)}${stats.p50.toFixed(1).padStart(6)}${stats.p95.toFixed(1).padStart(6)}${stats.max.toFixed(1).padStart(6)}${stats.variance.toFixed(1).padStart(8)}${String(stats.maxConsecutiveSpikes).padStart(7)}${String(stats.maxConsecutiveSpikes).padStart(7)}${pct.toFixed(0).padStart(7)}%${isBottleneck ? "  ← BOTTLENECK" : ""}`
      );
    }

    console.log("─".repeat(80));

    // Totals
    const allTotals = this.frameHistory.map(f => f.total);
    const totalAvg = allTotals.length > 0 ? allTotals.reduce((a, b) => a + b, 0) / allTotals.length : 0;
    const totalP50Val = computePercentile(allTotals, 0.5);
    const totalP95 = computePercentile(allTotals, 0.95);
    const totalMax = allTotals.length > 0 ? Math.max(...allTotals) : 0;
    console.log(
      `${"Total".padEnd(30)}${totalAvg.toFixed(1).padStart(6)}${totalP50Val.toFixed(1).padStart(6)}${totalP95.toFixed(1).padStart(6)}${totalMax.toFixed(1).padStart(6)}`
    );

    console.log(`\nOver-budget frames: ${overBudgetFrames}/${this.frameHistory.length} (${((overBudgetFrames / Math.max(1, this.frameHistory.length)) * 100).toFixed(0)}%)`);

    if (worst) {
      console.log(`Worst frame: ${worst.frame.total.toFixed(1)}ms at progress ${worst.frame.progress.toFixed(2)} (frame ${worst.frame.frameNumber})`);
    }

    // Frame availability
    console.log(`\nIncoming Frame Availability:`);
    console.log(`  Frames waiting: ${availability.framesWaiting}/30`);
    console.log(`  Average drift: ${availability.avgDrift.toFixed(3)}s`);
    console.log(`  Maximum drift: ${availability.maxDrift.toFixed(3)}s`);
    console.log(`  Average readyState: ${availability.readyStateLabel}`);

    // Bottleneck analysis
    console.log(`\nBottleneck analysis:`);
    console.log(`  ${stageLabels[bottleneck.stage] ?? bottleneck.stage} (p50) consumes ${bottleneck.percentage.toFixed(0)}% of frame budget`);

    // Find spike runs
    for (const stageName of stageOrder) {
      const stats = this.stageStats.get(stageName);
      if (stats && stats.maxConsecutiveSpikes >= 3) {
        console.log(`  ${stageLabels[stageName] ?? stageName} has ${stats.maxConsecutiveSpikes} consecutive spikes at frames ${stats.spikeRunStartFrame}-${stats.spikeRunEndFrame}`);
      }
    }

    console.log(`${"═".repeat(80)}\n`);
  }

  reset(): void {
    this.frameHistory = [];
    this.stageStats.clear();
  }
}

export const transitionPerfStats = new TransitionPerformanceStats();

// ─────────────────────────────────────────────────────────────
// VIDEO STATE LOGGING
// ─────────────────────────────────────────────────────────────

export interface VideoStateResult {
  readyState: number;
  readyStateLabel: string;
  currentTime: number;
  expectedTime: number;
  drift: number;
  frameUsable: boolean;
  playbackRate: number;
  paused: boolean;
  seeking: boolean;
  ended: boolean;
}

export function logVideoState(
  label: string,
  video: HTMLVideoElement | null,
  expectedTime: number,
): VideoStateResult {
  const noResult: VideoStateResult = {
    readyState: -1,
    readyStateLabel: "NO_ELEMENT",
    currentTime: 0,
    expectedTime,
    drift: Infinity,
    frameUsable: false,
    playbackRate: 1,
    paused: true,
    seeking: false,
    ended: false,
  };

  if (!video) {
    console.log(`  ${label}: NO ELEMENT`);
    return noResult;
  }

  const readyStateMap: Record<number, string> = {
    0: "HAVE_NOTHING",
    1: "HAVE_METADATA",
    2: "HAVE_CURRENT_DATA",
    3: "HAVE_FUTURE_DATA",
    4: "HAVE_ENOUGH_DATA",
  };

  const drift = expectedTime - video.currentTime;
  const readyStateLabel = readyStateMap[video.readyState] ?? `UNKNOWN(${video.readyState})`;

  // Frame is usable if: readyState >= 2 AND drift is within 1 frame tolerance (assuming 30fps)
  const FRAME_TOLERANCE = 1 / 30;
  const frameUsable = video.readyState >= 2 && Math.abs(drift) <= FRAME_TOLERANCE;

  const result: VideoStateResult = {
    readyState: video.readyState,
    readyStateLabel,
    currentTime: video.currentTime,
    expectedTime,
    drift,
    frameUsable,
    playbackRate: video.playbackRate,
    paused: video.paused,
    seeking: video.seeking,
    ended: video.ended,
  };

  console.log(`  ${label}:`);
  console.log(`    readyState: ${readyStateLabel}`);
  console.log(`    currentTime: ${video.currentTime.toFixed(3)}`);
  console.log(`    expected: ${expectedTime.toFixed(3)}`);
  console.log(`    drift: ${drift.toFixed(3)}`);
  console.log(`    Frame Usable: ${frameUsable ? "YES" : "NO"}`);
  console.log(`    playbackRate: ${video.playbackRate}`);
  console.log(`    paused: ${video.paused}`);
  console.log(`    seeking: ${video.seeking}`);
  console.log(`    ended: ${video.ended}`);

  return result;
}
