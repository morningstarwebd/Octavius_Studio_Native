// Part 1 of the split module (mechanical; logic unchanged).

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

export const TRANSITION_DEBUG_ENABLED =
  typeof window !== "undefined" &&
  (window as unknown as Record<string, unknown>).__TRANSITION_DEBUG__ === true;

export const ENABLED =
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
