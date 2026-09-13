/**
 * render/background-scheduler.ts
 * ─────────────────────────────────────────────────────────────
 * Chunk 1 — BackgroundWorkScheduler (thin layer over RenderQueue)
 *
 * Single global scheduler for GPU shader warming, preview baking
 * (via RenderQueue), thumbnails, and housekeeping.  All background
 * work shares one budget and one emergency brake.
 *
 * Design (frozen plan §5):
 *   - Priorities: 100 user-visible / 90 interaction / 70 requested
 *     effect / 50 preview gen / 30 shader warming / 20 thumbnails / 10 housekeeping
 *   - Idle scheduling: requestIdleCallback + setTimeout fallback
 *   - Slice budget: 2–5 ms → yield
 *   - Interaction always wins → pause within one slice
 *   - Emergency brake: raf-monitor p95 / long-task → pause → auto-resume
 *
 * This is a thin coordinator.  Preview bake jobs continue to go
 * through RenderQueue; this scheduler governs shader/housekeeping
 * jobs and yields to RenderQueue when it has playhead/visible work.
 */

import { diagnostics } from "./diagnostics";
import { rafMonitor } from "./raf-monitor";
import { getRenderQueue } from "./render-queue";

// ─────────────────────────────────────────────────────────────
// Priorities (frozen plan §5)
// ─────────────────────────────────────────────────────────────

export const BgPriority = {
  USER_VISIBLE: 100,
  INTERACTION: 90,
  REQUESTED_EFFECT: 70,
  PREVIEW_GEN: 50,
  SHADER_WARM: 30,
  THUMBNAIL: 20,
  HOUSEKEEPING: 10,
} as const;

export type BgPriorityValue = (typeof BgPriority)[keyof typeof BgPriority];

// ─────────────────────────────────────────────────────────────
// Job
// ─────────────────────────────────────────────────────────────

export interface BgJob {
  id: string;
  priority: BgPriorityValue;
  /** Budget-aware run — should check signal.aborted periodically. */
  run: (signal: AbortSignal) => Promise<void>;
  onDone?: () => void;
  onError?: (err: Error) => void;
  createdAt: number;
  abortController: AbortController;
}

// ─────────────────────────────────────────────────────────────
// Scheduler
// ─────────────────────────────────────────────────────────────

export interface BackgroundSchedulerOptions {
  /** Max ms per idle slice (default 5). */
  maxSliceMs?: number;
  /** Min remaining ms to start next job (default 2). */
  minBudgetMs?: number;
  /** Frame-time p95 threshold for emergency brake (default 30ms). */
  brakeThresholdMs?: number;
  /** How long brake stays engaged after trigger (default 1000ms). */
  brakeCooldownMs?: number;
  /** Custom idle callback for testing. */
  requestIdleFn?: (cb: IdleRequestCallback) => number;
  cancelIdleFn?: (id: number) => void;
  /** Custom brake check for testing. */
  brakeCheckFn?: () => boolean;
  /** Custom queue check for testing — returns true if RenderQueue has high-priority work. */
  hasHighPriorityWorkFn?: () => boolean;
}

type IdleDeadline = { timeRemaining: () => number; didTimeout: boolean };
type IdleRequestCallback = (deadline: IdleDeadline) => void;

const DEFAULT_MAX_SLICE_MS = 5;
const DEFAULT_MIN_BUDGET_MS = 2;

export class BackgroundScheduler {
  private queue: BgJob[] = [];
  private jobsById = new Map<string, BgJob>();
  private scheduledId: number | null = null;
  private running = false;
  private pausedForInteraction = false;
  private brakeEngagedUntil = 0;
  private interactionTimer: ReturnType<typeof setTimeout> | null = null;

  private maxSliceMs: number;
  private minBudgetMs: number;
  private brakeThresholdMs: number;
  private brakeCooldownMs: number;
  private requestIdleFn: (cb: IdleRequestCallback) => number;
  private cancelIdleFn: (id: number) => void;
  private brakeCheckFn?: () => boolean;
  private hasHighPriorityWorkFn?: () => boolean;

  constructor(opts: BackgroundSchedulerOptions = {}) {
    this.maxSliceMs = opts.maxSliceMs ?? DEFAULT_MAX_SLICE_MS;
    this.minBudgetMs = opts.minBudgetMs ?? DEFAULT_MIN_BUDGET_MS;
    this.brakeThresholdMs = opts.brakeThresholdMs ?? 30;
    this.brakeCooldownMs = opts.brakeCooldownMs ?? 1000;
    this.brakeCheckFn = opts.brakeCheckFn;
    this.hasHighPriorityWorkFn = opts.hasHighPriorityWorkFn;

    if (opts.requestIdleFn && opts.cancelIdleFn) {
      this.requestIdleFn = opts.requestIdleFn;
      this.cancelIdleFn = opts.cancelIdleFn;
    } else if (typeof window !== "undefined" && "requestIdleCallback" in window) {
      this.requestIdleFn = (cb) => (window as any).requestIdleCallback(cb, { timeout: 1000 });
      this.cancelIdleFn = (id) => (window as any).cancelIdleCallback(id);
    } else {
      // Fallback: setTimeout-based idle (always reports 5ms remaining)
      this.requestIdleFn = (cb) => {
        const id = setTimeout(() => {
          const start = performance.now();
          cb({
            timeRemaining: () => Math.max(0, this.maxSliceMs - (performance.now() - start)),
            didTimeout: false,
          });
        }, 16) as unknown as number;
        return id;
      };
      this.cancelIdleFn = (id) => clearTimeout(id);
    }
  }

  // ───────────────────────────────────────────────────────────
  // Queue
  // ───────────────────────────────────────────────────────────

  enqueue(job: Omit<BgJob, "createdAt" | "abortController"> & { abortController?: AbortController }): string {
    if (this.jobsById.has(job.id)) return job.id;
    const full: BgJob = {
      ...job,
      createdAt: Date.now(),
      abortController: job.abortController ?? new AbortController(),
    };
    this.queue.push(full);
    this.jobsById.set(full.id, full);
    // Sort descending by priority (higher first), then FIFO
    this.queue.sort((a, b) => b.priority - a.priority || a.createdAt - b.createdAt);
    diagnostics.emit("bg-scheduler-enqueue", { id: full.id, priority: full.priority, queueSize: this.queue.length });
    this.schedule();
    return full.id;
  }

  cancel(id: string): boolean {
    const job = this.jobsById.get(id);
    if (!job) return false;
    job.abortController.abort();
    this.jobsById.delete(id);
    const idx = this.queue.indexOf(job);
    if (idx >= 0) this.queue.splice(idx, 1);
    diagnostics.emit("bg-scheduler-cancel", { id });
    return true;
  }

  cancelAll(): void {
    for (const j of this.queue) j.abortController.abort();
    this.queue = [];
    this.jobsById.clear();
    diagnostics.emit("bg-scheduler-cancel-all", {});
  }

  peek(): BgJob | null {
    return this.queue[0] ?? null;
  }

  get size(): number {
    return this.queue.length;
  }

  // ───────────────────────────────────────────────────────────
  // Interaction pause — "user interaction always wins"
  // ───────────────────────────────────────────────────────────

  /** Pause background work for `durationMs` (default 500ms). Auto-resumes. */
  pauseForInteraction(durationMs = 500): void {
    this.pausedForInteraction = true;
    diagnostics.emit("bg-scheduler-pause-interaction", { durationMs });
    if (this.interactionTimer) clearTimeout(this.interactionTimer);
    this.interactionTimer = setTimeout(() => {
      this.pausedForInteraction = false;
      diagnostics.emit("bg-scheduler-resume-interaction", {});
      this.schedule();
    }, durationMs);
  }

  /** Immediate pause until resume() is called. */
  pause(): void {
    this.pausedForInteraction = true;
    diagnostics.emit("bg-scheduler-pause", {});
  }

  resume(): void {
    this.pausedForInteraction = false;
    diagnostics.emit("bg-scheduler-resume", {});
    this.schedule();
  }

  get isPaused(): boolean {
    return this.pausedForInteraction || this.isBrakeEngaged();
  }

  // ───────────────────────────────────────────────────────────
  // Emergency brake
  // ───────────────────────────────────────────────────────────

  private isBrakeEngaged(): boolean {
    return performance.now() < this.brakeEngagedUntil;
  }

  private checkEmergencyBrake(): boolean {
    if (this.brakeCheckFn) return this.brakeCheckFn();

    // Default: check gpu-wrapper p95 and recent long-tasks
    try {
      const metrics = rafMonitor.getAllMetrics();
      const gpu = metrics["gpu-wrapper"];
      if (gpu && gpu.p95 > this.brakeThresholdMs) {
        return true;
      }
      // Also check any loop with p95 > threshold
      for (const m of Object.values(metrics)) {
        if (m.p95 > this.brakeThresholdMs * 1.5) return true;
      }
    } catch {
      // rafMonitor not ready — no brake
    }
    return false;
  }

  private engageBrake(): void {
    this.brakeEngagedUntil = performance.now() + this.brakeCooldownMs;
    diagnostics.emit("bg-scheduler-brake-engaged", { until: this.brakeEngagedUntil, cooldownMs: this.brakeCooldownMs });
  }

  // ───────────────────────────────────────────────────────────
  // RenderQueue coordination — yield if high-priority bake work exists
  // ───────────────────────────────────────────────────────────

  private hasHighPriorityWork(): boolean {
    if (this.hasHighPriorityWorkFn) return this.hasHighPriorityWorkFn();
    try {
      const q = getRenderQueue();
      const pending = q.getAllPending();
      return pending.some((j) => j.priority === "playhead" || j.priority === "visible");
    } catch {
      return false;
    }
  }

  // ───────────────────────────────────────────────────────────
  // Idle loop
  // ───────────────────────────────────────────────────────────

  private schedule(): void {
    if (this.scheduledId !== null) return;
    if (this.queue.length === 0) return;
    this.scheduledId = this.requestIdleFn((deadline) => {
      this.scheduledId = null;
      void this.onIdle(deadline);
    });
  }

  private async onIdle(deadline: IdleDeadline): Promise<void> {
    if (this.running) return;
    this.running = true;

    try {
      // Emergency brake check at start of slice
      if (this.checkEmergencyBrake()) {
        this.engageBrake();
        // Reschedule after cooldown
        setTimeout(() => this.schedule(), this.brakeCooldownMs);
        return;
      }

      if (this.isBrakeEngaged()) {
        setTimeout(() => this.schedule(), 50);
        return;
      }

      if (this.pausedForInteraction) {
        // Will be rescheduled on resume
        return;
      }

      if (this.hasHighPriorityWork()) {
        // Yield to RenderQueue — reschedule shortly
        setTimeout(() => this.schedule(), 16);
        return;
      }

      const sliceStart = performance.now();

      while (this.queue.length > 0) {
        // Budget check before starting next job
        const remaining = deadline.timeRemaining();
        const elapsed = performance.now() - sliceStart;
        if (remaining < this.minBudgetMs || elapsed >= this.maxSliceMs) {
          diagnostics.emit("bg-scheduler-yield-budget", { remaining: Number(remaining.toFixed(2)), elapsed: Number(elapsed.toFixed(2)) });
          break;
        }

        if (this.pausedForInteraction || this.isBrakeEngaged() || this.checkEmergencyBrake()) {
          if (this.checkEmergencyBrake()) this.engageBrake();
          break;
        }

        const job = this.queue.shift()!;
        this.jobsById.delete(job.id);

        if (job.abortController.signal.aborted) {
          diagnostics.emit("bg-scheduler-skip-aborted", { id: job.id });
          continue;
        }

        const jobStart = performance.now();
        try {
          diagnostics.emit("bg-scheduler-job-start", { id: job.id, priority: job.priority });
          await job.run(job.abortController.signal);
          const dur = performance.now() - jobStart;
          diagnostics.emit("bg-scheduler-job-done", { id: job.id, durationMs: Number(dur.toFixed(2)) });
          // Slice budget: if this job exceeded maxSlice, yield regardless of deadline
          if (dur > this.maxSliceMs) {
            diagnostics.emit("bg-scheduler-yield-job-budget", { id: job.id, durationMs: Number(dur.toFixed(2)) });
            break;
          }
          job.onDone?.();
        } catch (err) {
          const error = err instanceof Error ? err : new Error(String(err));
          diagnostics.emit("bg-scheduler-job-error", { id: job.id, error: error.message });
          job.onError?.(error);
        }

        // Re-check budget after each job
        if (deadline.timeRemaining() < this.minBudgetMs) break;
      }
    } finally {
      this.running = false;
      if (this.queue.length > 0) this.schedule();
    }
  }

  // ───────────────────────────────────────────────────────────
  // Lifecycle
  // ───────────────────────────────────────────────────────────

  destroy(): void {
    if (this.scheduledId !== null) {
      this.cancelIdleFn(this.scheduledId);
      this.scheduledId = null;
    }
    if (this.interactionTimer) clearTimeout(this.interactionTimer);
    this.cancelAll();
  }
}

// ─────────────────────────────────────────────────────────────
// Singleton (global background-work budget)
// ─────────────────────────────────────────────────────────────

let singleton: BackgroundScheduler | null = null;

export function getBackgroundScheduler(opts?: BackgroundSchedulerOptions): BackgroundScheduler {
  if (!singleton) singleton = new BackgroundScheduler(opts);
  return singleton;
}

export function destroyBackgroundScheduler(): void {
  singleton?.destroy();
  singleton = null;
}
