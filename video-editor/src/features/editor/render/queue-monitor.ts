/**
 * render/queue-monitor.ts
 * ─────────────────────────────────────────────────────────────
 * Render queue diagnostics: aggregated queue stats, per-job
 * timing, and stall detection.
 *
 * Usage:
 *   import { queueMonitor } from "./queue-monitor";
 *   queueMonitor.updateFromQueue(renderQueue);
 */

import { diagnostics, DiagLevel, getDiagLevel, updateSnapshotData } from "./diagnostics";
import type { AggregatedQueueStats } from "./diagnostics";

// ─────────────────────────────────────────────────────────────
// TYPES
// ─────────────────────────────────────────────────────────────

interface JobTiming {
  id: string;
  priority: string;
  status: string;
  enqueueTime: number;
  startTime: number | null;
  finishTime: number | null;
  latency: number | null;
  executionTime: number | null;
}

// ─────────────────────────────────────────────────────────────
// STATE
// ─────────────────────────────────────────────────────────────

const completedJobs: JobTiming[] = [];
const MAX_COMPLETED = 100;
let lastThroughputCalcTime = 0;
let lastThroughputCount = 0;
let throughputPerMin = 0;

// ─────────────────────────────────────────────────────────────
// QUEUE INTEGRATION
// ─────────────────────────────────────────────────────────────

interface QueueLike {
  getStats(): { pending: number; running: number; done: number; failed: number; total: number };
  getAllPending(): Array<{
    id: string;
    priority: string;
    enqueuedAt: number;
    startedAt?: number;
    status: string;
  }>;
  getJob(id: string): {
    id: string;
    priority: string;
    status: string;
    enqueuedAt: number;
    startedAt?: number;
  } | undefined;
}

/**
 * Update queue monitor from a RenderQueue instance.
 * Call this periodically or on queue events.
 */
function updateFromQueue(queue: QueueLike): void {
  if (getDiagLevel() < DiagLevel.VERBOSE) return;

  const stats = queue.getStats();
  const pending = queue.getAllPending();
  const now = Date.now();

  // Compute oldest pending age
  let oldestPendingAge = 0;
  for (const job of pending) {
    const age = now - job.enqueuedAt;
    if (age > oldestPendingAge) oldestPendingAge = age;
  }

  // Compute throughput
  if (lastThroughputCalcTime === 0) {
    lastThroughputCalcTime = now;
    lastThroughputCount = stats.done;
  } else {
    const elapsed = (now - lastThroughputCalcTime) / 1000 / 60; // minutes
    if (elapsed > 0.1) { // every ~6s
      const completed = stats.done - lastThroughputCount;
      throughputPerMin = completed / elapsed;
      lastThroughputCalcTime = now;
      lastThroughputCount = stats.done;
    }
  }

  // Compute latencies from completed jobs
  const latencies = completedJobs.filter((j) => j.latency !== null).map((j) => j.latency!);
  const execTimes = completedJobs.filter((j) => j.executionTime !== null).map((j) => j.executionTime!);

  const avgLatency = latencies.length > 0
    ? latencies.reduce((a, b) => a + b, 0) / latencies.length
    : 0;
  const avgExecTime = execTimes.length > 0
    ? execTimes.reduce((a, b) => a + b, 0) / execTimes.length
    : 0;

  // P95 latency
  const sortedLatencies = [...latencies].sort((a, b) => a - b);
  const p95Latency = sortedLatencies[Math.floor(sortedLatencies.length * 0.95)] ?? 0;

  const aggregated: AggregatedQueueStats = {
    pending: stats.pending,
    running: stats.running,
    completed: stats.done,
    failed: stats.failed,
    avgLatency,
    avgExecutionTime: avgExecTime,
    p95Latency,
    oldestPendingAge,
    throughput: throughputPerMin,
  };

  // Update snapshot data
  updateSnapshotData({
    renderQueue: {
      ...aggregated,
      jobs: pending.slice(0, 10).map((j) => ({
        id: j.id,
        priority: j.priority,
        status: j.status,
        enqueueTime: j.enqueuedAt,
        startTime: j.startedAt ?? null,
        finishTime: null,
        latency: j.startedAt ? j.startedAt - j.enqueuedAt : null,
        executionTime: null,
      })),
    },
  });

  // Log queue stats
  diagnostics.emit("queue-stats", {
    pending: stats.pending,
    running: stats.running,
    done: stats.done,
    failed: stats.failed,
    avgLatency: avgLatency.toFixed(0),
    avgExec: avgExecTime.toFixed(0),
    p95Latency: p95Latency.toFixed(0),
    oldest: oldestPendingAge.toFixed(0),
    throughput: throughputPerMin.toFixed(1),
  });

  // Stall detection
  if (oldestPendingAge > 10_000) {
    diagnostics.emit("queue-stall", {
      oldestPending: oldestPendingAge,
      pending: stats.pending,
      running: stats.running,
    });
  }
}

/**
 * Record a job completion for timing metrics.
 */
function recordJobCompletion(
  id: string,
  priority: string,
  enqueuedAt: number,
  startedAt: number,
  finishedAt: number,
  success: boolean,
): void {
  const timing: JobTiming = {
    id,
    priority,
    status: success ? "done" : "failed",
    enqueueTime: enqueuedAt,
    startTime: startedAt,
    finishTime: finishedAt,
    latency: startedAt - enqueuedAt,
    executionTime: finishedAt - startedAt,
  };
  completedJobs.push(timing);
  if (completedJobs.length > MAX_COMPLETED) {
    completedJobs.shift();
  }
}

// ─────────────────────────────────────────────────────────────
// SNAPSHOT DATA PROVIDER
// ─────────────────────────────────────────────────────────────

function getSnapshotData() {
  return {
    completedJobs: completedJobs.slice(-20),
  };
}

// ─────────────────────────────────────────────────────────────
// EXPORTED OBJECT
// ─────────────────────────────────────────────────────────────

export const queueMonitor = {
  updateFromQueue,
  recordJobCompletion,
  getSnapshotData,
};
