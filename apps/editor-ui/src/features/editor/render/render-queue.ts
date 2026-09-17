/**
 * render/render-queue.ts
 *
 * Priority render queue for background segment baking.
 *
 * Jobs are enqueued with a priority level and time range.  The queue
 * drains jobs in priority order (playhead > visible > workarea >
 * background), and within each priority by proximity to the playhead.
 *
 * The queue is designed to be driven by a single background worker.
 * When the playhead moves or the visible range changes, the queue
 * is reprioritized so the most relevant jobs run first.
 *
 * Abort signals allow jobs to be cancelled when they become irrelevant
 * (e.g., the user scrolled past them).
 */

import { dbg } from "../utils/debug-logger";
import { queueMonitor } from "./queue-monitor";
import { diagnostics } from "./diagnostics";

// ---- Priority ----

export type RenderPriority = "playhead" | "visible" | "workarea" | "background";

const PRIORITY_ORDER: Record<RenderPriority, number> = {
  playhead: 0,
  visible: 1,
  workarea: 2,
  background: 3,
};

// ---- Job ----

export interface RenderJob {
  id: string;
  priority: RenderPriority;
  startMs: number;
  endMs: number;
  tier: string;
  status: "pending" | "running" | "done" | "failed";
  /** Set by the queue when the job is started. */
  abortController: AbortController;
  /** Callback when job completes or fails. */
  onDone?: (entry: unknown) => void;
  onError?: (error: Error) => void;
  /** Timestamp when the job was enqueued. */
  enqueuedAt: number;
  /** Timestamp when the job started running. */
  startedAt?: number;
  /** Progress 0-1 while running. */
  progress: number;
}

// ---- Heap helpers ----

/**
 * Min-heap ordered by (priority_score, distance_to_playhead).
 * Lower score = higher priority = dequeued first.
 */
function heapParent(i: number): number {
  return (i - 1) >> 1;
}

function heapLeft(i: number): number {
  return 2 * i + 1;
}

function heapRight(i: number): number {
  return 2 * i + 2;
}

function heapSwap(arr: RenderJob[], a: number, b: number): void {
  const tmp = arr[a];
  arr[a] = arr[b];
  arr[b] = tmp;
}

/**
 * Compare two jobs for heap ordering.
 * Returns true if `a` should be dequeued before `b`.
 */
function jobBetterThan(
  a: RenderJob,
  b: RenderJob,
  playheadMs: number,
): boolean {
  const pa = PRIORITY_ORDER[a.priority];
  const pb = PRIORITY_ORDER[b.priority];
  if (pa !== pb) return pa < pb;
  // Same priority — prefer job closer to playhead.
  const da = Math.abs((a.startMs + a.endMs) / 2 - playheadMs);
  const db = Math.abs((b.startMs + b.endMs) / 2 - playheadMs);
  return da < db;
}

function heapUp(arr: RenderJob[], i: number, playheadMs: number): void {
  while (i > 0) {
    const p = heapParent(i);
    if (jobBetterThan(arr[i], arr[p], playheadMs)) {
      heapSwap(arr, i, p);
      i = p;
    } else {
      break;
    }
  }
}

function heapDown(arr: RenderJob[], i: number, playheadMs: number): void {
  const n = arr.length;
  while (true) {
    let best = i;
    const l = heapLeft(i);
    const r = heapRight(i);
    if (l < n && jobBetterThan(arr[l], arr[best], playheadMs)) best = l;
    if (r < n && jobBetterThan(arr[r], arr[best], playheadMs)) best = r;
    if (best === i) break;
    heapSwap(arr, i, best);
    i = best;
  }
}

// ---- RenderQueue ----

export interface RenderQueueStats {
  pending: number;
  running: number;
  done: number;
  failed: number;
  total: number;
}

export type JobHandler = (job: RenderJob) => Promise<void>;

export class RenderQueue {
  private heap: RenderJob[] = [];
  private jobsById = new Map<string, RenderJob>();
  private playheadMs = 0;
  private running = false;
  private maxConcurrent = 1;
  private activeCount = 0;
  private handler: JobHandler | null = null;

  /**
   * @param handler Called for each job when it is dequeued. Must call
   *   `job.abortController.signal` to detect cancellation.
   * @param maxConcurrent Max jobs running in parallel (default 1).
   */
  constructor(handler?: JobHandler, maxConcurrent = 1) {
    if (handler) this.handler = handler;
    this.maxConcurrent = maxConcurrent;
  }

  // ---- Enqueue / Dequeue ----

  enqueue(job: RenderJob): void {
    if (this.jobsById.has(job.id)) {
      dbg("queue", `enqueue: already exists, skipping`, { id: job.id });
      return;
    }
    this.heap.push(job);
    this.jobsById.set(job.id, job);
    heapUp(this.heap, this.heap.length - 1, this.playheadMs);
    dbg("queue", `enqueue`, {
      id: job.id,
      priority: job.priority,
      range: `[${job.startMs}, ${job.endMs}]`,
      tier: job.tier,
      heapSize: this.heap.length,
    });
  }

  dequeue(): RenderJob | null {
    if (this.heap.length === 0) return null;
    const top = this.heap[0];
    const last = this.heap.pop()!;
    this.jobsById.delete(top.id);
    if (this.heap.length > 0) {
      this.heap[0] = last;
      heapDown(this.heap, 0, this.playheadMs);
    }
    return top;
  }

  peek(): RenderJob | null {
    return this.heap[0] ?? null;
  }

  // ---- Reprioritize ----

  /**
   * Recompute priorities when the playhead moves or the visible range
   * changes.  Jobs outside the workarea that have priority "background"
   * stay at "background".  Jobs whose time range overlaps the visible
   * range are bumped to "visible" if they are currently "background".
   */
  reprioritize(
    playheadMs: number,
    visibleStartMs: number,
    visibleEndMs: number,
  ): void {
    this.playheadMs = playheadMs;
    let changed = false;

    for (const job of this.heap) {
      if (job.status !== "pending") continue;

      // Determine the ideal priority based on time range.
      const jobMid = (job.startMs + job.endMs) / 2;
      const nearPlayhead =
        Math.abs(jobMid - playheadMs) < 5_000; // within 5s
      const inVisible =
        job.startMs < visibleEndMs && job.endMs > visibleStartMs;

      let ideal: RenderPriority = "background";
      if (nearPlayhead) {
        ideal = "playhead";
      } else if (inVisible) {
        ideal = "visible";
      }

      // Never downgrade from user-enqueued priority.
      const currentOrder = PRIORITY_ORDER[job.priority];
      const idealOrder = PRIORITY_ORDER[ideal];
      if (idealOrder < currentOrder) {
        job.priority = ideal;
        changed = true;
      }
    }

    if (changed) {
      // Rebuild the heap.
      for (let i = (this.heap.length >> 1) - 1; i >= 0; i--) {
        heapDown(this.heap, i, this.playheadMs);
      }
      dbg("queue", `reprioritized`, {
        playheadMs,
        visible: `[${visibleStartMs}, ${visibleEndMs}]`,
        heapSize: this.heap.length,
      });
    }
  }

  // ---- Cancel ----

  cancelJob(id: string): boolean {
    const job = this.jobsById.get(id);
    if (!job) return false;

    // Signal abort.
    job.abortController.abort();

    // Remove from heap if still pending.
    if (job.status === "pending") {
      const idx = this.heap.indexOf(job);
      if (idx >= 0) {
        const last = this.heap.pop()!;
        if (idx < this.heap.length) {
          this.heap[idx] = last;
          heapDown(this.heap, idx, this.playheadMs);
          heapUp(this.heap, idx, this.playheadMs);
        }
      }
    }

    this.jobsById.delete(id);
    dbg("queue", `cancelJob`, { id, status: job.status });
    return true;
  }

  cancelAll(): void {
    for (const job of this.heap) {
      if (job.status === "pending") {
        job.abortController.abort();
      }
    }
    this.heap = [];
    this.jobsById.clear();
    dbg("queue", `cancelAll`);
  }

  // ---- Drain ----

  /**
   * Start draining the queue.  Calls `handler` for each job.
   * Respects `maxConcurrent`.  Safe to call multiple times — only
   * one drain loop runs at a time.
   */
  async drain(): Promise<void> {
    if (this.running) return;
    this.running = true;

    try {
      while (this.heap.length > 0) {
        if (this.activeCount >= this.maxConcurrent) {
          // Wait for a slot to open.
          await new Promise<void>((resolve) => {
            const check = () => {
              if (this.activeCount < this.maxConcurrent || this.heap.length === 0) {
                resolve();
              } else {
                setTimeout(check, 100);
              }
            };
            check();
          });
          if (this.heap.length === 0) break;
        }

        const job = this.dequeue();
        if (!job) break;
        if (job.status !== "pending") continue;

        job.status = "running";
        job.startedAt = Date.now();
        this.activeCount++;

        // Run the job (fire-and-forget, decrement on completion).
        this.runJob(job).finally(() => {
          this.activeCount--;
          // Continue drain loop if there's more work.
          if (this.running) {
            this.drain().catch(() => {});
          }
        });
      }
    } finally {
      this.running = false;
    }
  }

  private async runJob(job: RenderJob): Promise<void> {
    if (!this.handler) {
      dbg("queue", `runJob: no handler, marking done`, { id: job.id });
      job.status = "done";
      job.onDone?.(null);
      return;
    }

    try {
      await this.handler(job);
      if (!job.abortController.signal.aborted) {
        job.status = "done";
        job.progress = 1;
        const finishTime = Date.now();
        queueMonitor.recordJobCompletion(job.id, job.priority, job.enqueuedAt, job.startedAt ?? finishTime, finishTime, true);
        dbg("queue", `runJob: DONE`, {
          id: job.id,
          durationMs: finishTime - (job.startedAt ?? finishTime),
        });
        job.onDone?.(null);
      }
    } catch (err) {
      if (job.abortController.signal.aborted) {
        dbg("queue", `runJob: ABORTED`, { id: job.id });
      } else {
        job.status = "failed";
        const finishTime = Date.now();
        queueMonitor.recordJobCompletion(job.id, job.priority, job.enqueuedAt, job.startedAt ?? finishTime, finishTime, false);
        const error = err instanceof Error ? err : new Error(String(err));
        dbg("queue", `runJob: FAILED`, { id: job.id, error: error.message });
        job.onError?.(error);
      }
    }
  }

  // ---- Stats ----

  getStats(): RenderQueueStats {
    let pending = 0;
    let running = 0;
    let done = 0;
    let failed = 0;
    for (const job of this.jobsById.values()) {
      switch (job.status) {
        case "pending": pending++; break;
        case "running": running++; break;
        case "done": done++; break;
        case "failed": failed++; break;
      }
    }
    return { pending, running, done, failed, total: this.jobsById.size };
  }

  getJob(id: string): RenderJob | undefined {
    return this.jobsById.get(id);
  }

  getAllPending(): RenderJob[] {
    return this.heap.filter((j) => j.status === "pending");
  }

  // ---- Lifecycle ----

  destroy(): void {
    this.cancelAll();
    this.running = false;
    this.handler = null;
  }
}

// ---- Singleton ----

/**
 * Global render queue instance.  The bake host and UI both interact
 * with this singleton.
 */
let instance: RenderQueue | null = null;

export function getRenderQueue(handler?: JobHandler): RenderQueue {
  if (!instance) {
    instance = new RenderQueue(handler);
  }
  return instance;
}

export function destroyRenderQueue(): void {
  instance?.destroy();
  instance = null;
}
