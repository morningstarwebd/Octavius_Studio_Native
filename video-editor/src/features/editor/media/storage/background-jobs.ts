/**
 * media/storage/background-jobs.ts
 *
 * Generic background job manager. Persistence is the only job type today;
 * proxy generation, waveform rendering, thumbnail regeneration and relinking
 * register new job types later without touching the pipeline.
 */

export type BackgroundJobType = "persist" | "proxy" | "waveform" | "thumbnail" | "relink";

export type BackgroundJobStatus = "queued" | "running" | "completed" | "failed" | "cancelled";

export interface BackgroundJob<T = unknown> {
  id: string;
  type: BackgroundJobType;
  payload: T;
  status: BackgroundJobStatus;
  progress: number;
  error?: string;
  result?: unknown;
  createdAt: number;
  startedAt?: number;
  finishedAt?: number;
}

export interface BackgroundJobRunContext {
  reportProgress(percent: number): void;
  isCancelled(): boolean;
}

export interface BackgroundJobRunner<T = unknown> {
  run(payload: T, ctx: BackgroundJobRunContext): Promise<unknown>;
}

export type BackgroundJobListener = (job: BackgroundJob) => void;

function makeId(): string {
  if (typeof globalThis.crypto !== "undefined" && "randomUUID" in globalThis.crypto) {
    return `job_${globalThis.crypto.randomUUID()}`;
  }
  return `job_${Date.now()}_${Math.random().toString(36).slice(2)}`;
}

export class BackgroundJobManager {
  private queue: BackgroundJob[] = [];
  private runningJob: BackgroundJob | null = null;
  private completed: BackgroundJob[] = [];
  private readonly maxCompleted = 50;
  private runners = new Map<BackgroundJobType, BackgroundJobRunner>();
  private listeners = new Set<BackgroundJobListener>();
  private cancelled = new Set<string>();
  private activeRunIds = new Set<string>();

  register<T>(type: BackgroundJobType, runner: BackgroundJobRunner<T>): void {
    this.runners.set(type, runner as BackgroundJobRunner);
  }

  submit<T>(type: BackgroundJobType, payload: T): string {
    const job: BackgroundJob = {
      id: makeId(),
      type,
      payload,
      status: "queued",
      progress: 0,
      createdAt: Date.now(),
    };
    this.queue.push(job);
    this.emit(job);
    void this.tick();
    return job.id;
  }

  cancel(jobId: string): void {
    this.cancelled.add(jobId);
    const queued = this.queue.find((j) => j.id === jobId);
    if (queued && queued.status === "queued") {
      queued.status = "cancelled";
      queued.finishedAt = Date.now();
      this.queue = this.queue.filter((j) => j.id !== jobId);
      this.emit(queued);
    }
  }

  get(jobId: string): BackgroundJob | null {
    return (
      this.queue.find((j) => j.id === jobId) ??
      (this.runningJob?.id === jobId ? this.runningJob : null) ??
      this.completed.find((j) => j.id === jobId) ??
      null
    );
  }

  all(): BackgroundJob[] {
    return [...this.queue, ...(this.runningJob ? [this.runningJob] : []), ...this.completed];
  }

  subscribe(listener: BackgroundJobListener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private async tick(): Promise<void> {
    if (this.runningJob) return;
    const next = this.queue.shift();
    if (!next) return;

    this.runningJob = next;
    next.status = "running";
    next.startedAt = Date.now();
    this.activeRunIds.add(next.id);
    this.emit(next);

    const runner = this.runners.get(next.type);
    try {
      if (!runner) throw new Error(`No runner registered for job type: ${next.type}`);
      const result = await runner.run(next.payload, {
        reportProgress: (percent) => {
          next.progress = Math.max(0, Math.min(100, Math.round(percent)));
          this.emit(next);
        },
        isCancelled: () => this.cancelled.has(next.id),
      });
      if (this.cancelled.has(next.id)) {
        next.status = "cancelled";
      } else {
        next.status = "completed";
        next.result = result;
        next.progress = 100;
      }
    } catch (error) {
      next.status = "failed";
      next.error = error instanceof Error ? error.message : String(error);
    } finally {
      next.finishedAt = Date.now();
      this.activeRunIds.delete(next.id);
      this.cancelled.delete(next.id);
      this.completed.push(next);
      if (this.completed.length > this.maxCompleted) this.completed.shift();
      this.emit(next);
      this.runningJob = null;
      // Process the next queued job.
      void this.tick();
    }
  }

  private emit(job: BackgroundJob): void {
    for (const listener of this.listeners) {
      try {
        listener(job);
      } catch (error) {
        console.error("[background-jobs] listener failed", error);
      }
    }
  }
}

/** Singleton background job manager for media operations. */
export const backgroundJobs = new BackgroundJobManager();
