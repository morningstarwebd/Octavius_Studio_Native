/**
 * panels/render-queue-panel.tsx
 *
 * Render queue dashboard panel.
 *
 * Displays:
 *   - Active render jobs with progress bars
 *   - Pending jobs count and priority breakdown
 *   - Completed/failed jobs history
 *   - ETA for current jobs
 *   - Cancel/prioritize controls
 *
 * Used for observability during background rendering.
 */

"use client";

import React, { useEffect, useState, useCallback, useMemo } from "react";
import {
  getRenderQueue,
  type RenderJob,
  type RenderPriority,
  type RenderQueueStats,
} from "../render/render-queue";

interface RenderQueuePanelProps {
  /** Whether the panel is visible */
  visible?: boolean;
  /** Callback to close the panel */
  onClose?: () => void;
}

interface JobInfo {
  id: string;
  priority: RenderPriority;
  startMs: number;
  endMs: number;
  tier: string;
  status: "pending" | "running" | "done" | "failed";
  progress: number;
  enqueuedAt: number;
  startedAt?: number;
  durationMs?: number;
}

const priorityColors: Record<RenderPriority, string> = {
  playhead: "#ef4444",
  visible: "#eab308",
  workarea: "#60a5fa",
  background: "#6b7280",
};

const priorityLabels: Record<RenderPriority, string> = {
  playhead: "Playhead",
  visible: "Visible",
  workarea: "Workarea",
  background: "Background",
};

const statusLabels: Record<string, string> = {
  pending: "Pending",
  running: "Running",
  done: "Done",
  failed: "Failed",
};

const statusColors: Record<string, string> = {
  pending: "#eab308",
  running: "#60a5fa",
  done: "#22c55e",
  failed: "#ef4444",
};

export const RenderQueuePanel: React.FC<RenderQueuePanelProps> = ({
  visible = true,
  onClose,
}) => {
  const [stats, setStats] = useState<RenderQueueStats>({
    pending: 0,
    running: 0,
    done: 0,
    failed: 0,
    total: 0,
  });
  const [jobs, setJobs] = useState<JobInfo[]>([]);
  const [selectedJobId, setSelectedJobId] = useState<string | null>(null);

  // Poll queue state.
  useEffect(() => {
    if (!visible) return;

    const interval = setInterval(() => {
      const queue = getRenderQueue();
      setStats(queue.getStats());

      // Get all jobs from the queue.
      const allJobs = queue.getAllPending();
      const jobInfos: JobInfo[] = allJobs.map((j) => ({
        id: j.id,
        priority: j.priority,
        startMs: j.startMs,
        endMs: j.endMs,
        tier: j.tier,
        status: j.status,
        progress: j.progress,
        enqueuedAt: j.enqueuedAt,
        startedAt: j.startedAt,
        durationMs: j.startedAt ? Date.now() - j.startedAt : undefined,
      }));
      setJobs(jobInfos);
    }, 250);

    return () => clearInterval(interval);
  }, [visible]);

  const handleCancelJob = useCallback((jobId: string) => {
    const queue = getRenderQueue();
    queue.cancelJob(jobId);
  }, []);

  const handleCancelAll = useCallback(() => {
    const queue = getRenderQueue();
    queue.cancelAll();
  }, []);

  const handlePrioritize = useCallback(
    (jobId: string, priority: RenderPriority) => {
      const queue = getRenderQueue();
      const job = queue.getJob(jobId);
      if (job) {
        job.priority = priority;
        queue.reprioritize(0, 0, Infinity);
      }
    },
    []
  );

  const formatMs = useCallback((ms: number): string => {
    if (ms < 1000) return `${ms.toFixed(0)}ms`;
    if (ms < 60_000) return `${(ms / 1000).toFixed(1)}s`;
    const minutes = Math.floor(ms / 60_000);
    const seconds = Math.floor((ms % 60_000) / 1000);
    return `${minutes}m ${seconds}s`;
  }, []);

  const formatTimeRange = useCallback(
    (startMs: number, endMs: number): string => {
      return `${formatMs(startMs)} - ${formatMs(endMs)}`;
    },
    [formatMs]
  );

  const estimatedTimeRemaining = useMemo(() => {
    const runningJobs = jobs.filter((j) => j.status === "running");
    if (runningJobs.length === 0) return null;

    const totalProgress = runningJobs.reduce((sum, j) => sum + j.progress, 0);
    const avgProgress = totalProgress / runningJobs.length;

    if (avgProgress <= 0) return null;

    const elapsed = runningJobs.reduce(
      (sum, j) => sum + (j.durationMs ?? 0),
      0
    ) / runningJobs.length;

    const remaining = (elapsed / avgProgress) * (1 - avgProgress);
    return remaining;
  }, [jobs]);

  if (!visible) return null;

  return (
    <div className="flex flex-col h-full bg-[#1a1b1e] border-l border-border/35">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2 border-b border-border/35">
        <h3 className="text-xs font-medium text-[#a1a1aa]">Render Queue</h3>
        {onClose && (
          <button
            onClick={onClose}
            className="text-[#71717a] hover:text-[#a1a1aa] text-xs"
          >
            âœ•
          </button>
        )}
      </div>

      {/* Stats Summary */}
      <div className="px-3 py-2 border-b border-border/35 text-[10px]">
        <div className="flex justify-between mb-1">
          <span className="text-[#71717a]">Total:</span>
          <span className="text-[#a1a1aa]">{stats.total}</span>
        </div>
        <div className="flex justify-between mb-1">
          <span className="text-[#71717a]">Running:</span>
          <span style={{ color: statusColors.running }}>{stats.running}</span>
        </div>
        <div className="flex justify-between mb-1">
          <span className="text-[#71717a]">Pending:</span>
          <span style={{ color: statusColors.pending }}>{stats.pending}</span>
        </div>
        <div className="flex justify-between mb-1">
          <span className="text-[#71717a]">Done:</span>
          <span style={{ color: statusColors.done }}>{stats.done}</span>
        </div>
        <div className="flex justify-between">
          <span className="text-[#71717a]">Failed:</span>
          <span style={{ color: statusColors.failed }}>{stats.failed}</span>
        </div>

        {estimatedTimeRemaining !== null && (
          <div className="mt-2 pt-2 border-t border-border/35">
            <span className="text-[#71717a]">ETA: </span>
            <span className="text-[#a1a1aa]">
              ~{formatMs(estimatedTimeRemaining)}
            </span>
          </div>
        )}
      </div>

      {/* Actions */}
      <div className="flex gap-1 px-3 py-2 border-b border-border/35">
        <button
          onClick={handleCancelAll}
          disabled={stats.total === 0}
          className="flex-1 px-2 py-1 text-[10px] bg-[#27272a] text-[#a1a1aa] rounded hover:bg-[#3f3f46] disabled:opacity-50 disabled:cursor-not-allowed"
        >
          Cancel All
        </button>
      </div>

      {/* Job List */}
      <div className="flex-1 overflow-y-auto">
        {jobs.length === 0 ? (
          <div className="flex items-center justify-center h-24 text-[11px] text-[#71717a]">
            No active jobs
          </div>
        ) : (
          <div className="divide-y divide-border/35">
            {jobs.map((job) => (
              <div
                key={job.id}
                className={`px-3 py-2 cursor-pointer hover:bg-[#27272a] ${
                  selectedJobId === job.id ? "bg-[#27272a]" : ""
                }`}
                onClick={() =>
                  setSelectedJobId(
                    selectedJobId === job.id ? null : job.id
                  )
                }
              >
                {/* Job Header */}
                <div className="flex items-center justify-between mb-1">
                  <div className="flex items-center gap-1">
                    <div
                      className="w-2 h-2 rounded-full"
                      style={{ backgroundColor: priorityColors[job.priority] }}
                    />
                    <span className="text-[10px] text-[#a1a1aa]">
                      {priorityLabels[job.priority]}
                    </span>
                  </div>
                  <span
                    className="text-[10px]"
                    style={{ color: statusColors[job.status] }}
                  >
                    {statusLabels[job.status]}
                  </span>
                </div>

                {/* Time Range */}
                <div className="text-[10px] text-[#71717a] mb-1">
                  {formatTimeRange(job.startMs, job.endMs)}
                </div>

                {/* Progress Bar */}
                {job.status === "running" && (
                  <div className="w-full h-1 bg-[#27272a] rounded-full overflow-hidden">
                    <div
                      className="h-full bg-[#60a5fa] transition-[width] duration-200"
                      style={{ width: `${job.progress * 100}%` }}
                    />
                  </div>
                )}

                {/* Job Details (expanded) */}
                {selectedJobId === job.id && (
                  <div className="mt-2 pt-2 border-t border-border/35 text-[10px]">
                    <div className="flex justify-between mb-1">
                      <span className="text-[#71717a]">ID:</span>
                      <span className="text-[#a1a1aa] font-mono">
                        {job.id.substring(0, 12)}...
                      </span>
                    </div>
                    <div className="flex justify-between mb-1">
                      <span className="text-[#71717a]">Tier:</span>
                      <span className="text-[#a1a1aa]">{job.tier}</span>
                    </div>
                    <div className="flex justify-between mb-1">
                      <span className="text-[#71717a]">Enqueued:</span>
                      <span className="text-[#a1a1aa]">
                        {new Date(job.enqueuedAt).toLocaleTimeString()}
                      </span>
                    </div>
                    {job.durationMs !== undefined && (
                      <div className="flex justify-between mb-2">
                        <span className="text-[#71717a]">Duration:</span>
                        <span className="text-[#a1a1aa]">
                          {formatMs(job.durationMs)}
                        </span>
                      </div>
                    )}

                    {/* Priority Controls */}
                    <div className="flex gap-1">
                      {(
                        ["playhead", "visible", "workarea", "background"] as RenderPriority[]
                      ).map((p) => (
                        <button
                          key={p}
                          onClick={(e) => {
                            e.stopPropagation();
                            handlePrioritize(job.id, p);
                          }}
                          disabled={job.priority === p}
                          className="flex-1 px-1 py-0.5 text-[9px] rounded disabled:opacity-50 disabled:cursor-not-allowed"
                          style={{
                            backgroundColor:
                              job.priority === p
                                ? priorityColors[p]
                                : "#3f3f46",
                            color: job.priority === p ? "#fff" : "#a1a1aa",
                          }}
                        >
                          {priorityLabels[p].substring(0, 3)}
                        </button>
                      ))}
                    </div>

                    {/* Cancel Button */}
                    {job.status === "pending" && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          handleCancelJob(job.id);
                        }}
                        className="w-full mt-2 px-2 py-1 text-[10px] bg-[#ef4444] text-white rounded hover:bg-[#dc2626]"
                      >
                        Cancel
                      </button>
                    )}
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Footer */}
      <div className="px-3 py-2 border-t border-border/35 text-[10px] text-[#71717a]">
        {stats.running > 0 && (
          <div className="flex items-center gap-1">
            <div className="w-1.5 h-1.5 rounded-full bg-[#60a5fa] animate-pulse" />
            <span>Rendering {stats.running} job(s)...</span>
          </div>
        )}
        {stats.running === 0 && stats.pending === 0 && (
          <span>Queue idle</span>
        )}
      </div>
    </div>
  );
};

export default RenderQueuePanel;
