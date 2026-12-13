/**
 * export-workspace/job-tracking.ts — local evidence for queue speed/size.
 *
 * `ExportJob` carries progress but no start timestamp or config, so the page
 * records those locally at submit time. Unknown values stay unknown ("—").
 */

import type { ExportConfiguration } from "../render/export/export-config";
import type { ExportJobWire, ExportProgressWire } from "./export-client";

export interface JobMeta {
  startedAt: number;
  lastProgressAt: number;
  progress: number;
  config: ExportConfiguration;
}

/** Merge a fresh status pull with locally recorded job evidence. */
export function mergeStatus(
  previous: Record<string, JobMeta>,
  jobs: ExportJobWire[],
  fallbackConfig: ExportConfiguration,
): Record<string, JobMeta> {
  const now = Date.now();
  const merged: Record<string, JobMeta> = { ...previous };
  for (const job of jobs) {
    const existing = merged[job.id];
    merged[job.id] = {
      startedAt: existing?.startedAt ?? now,
      lastProgressAt: existing?.lastProgressAt ?? now,
      progress: Math.max(existing?.progress ?? 0, job.progress_0_1 ?? 0),
      config: existing?.config ?? fallbackConfig,
    };
  }
  return merged;
}

/** Fold an export-progress event into the same map. */
export function mergeProgress(
  previous: Record<string, JobMeta>,
  payload: ExportProgressWire,
  fallbackConfig: ExportConfiguration,
): Record<string, JobMeta> {
  const id = payload.job_id;
  const existing = previous[id];
  return {
    ...previous,
    [id]: {
      startedAt: existing?.startedAt ?? Date.now(),
      lastProgressAt: Date.now(),
      progress: payload.progress_0_1 ?? existing?.progress ?? 0,
      config: existing?.config ?? fallbackConfig,
    },
  };
}

/**
 * A locally queued export (Phase 3, Issue #11): settings captured at Queue
 * time, NOT yet started natively. Queueing must defer rendering (Resolve
 * Deliver-page model); starting happens only via explicit Start.
 */
export interface QueuedJob {
  id: string;
  name: string;
  config: ExportConfiguration;
  queuedAt: number;
}

export function enqueueJob(list: QueuedJob[], job: QueuedJob): QueuedJob[] {
  return [...list, job];
}

export function dequeueJob(list: QueuedJob[], id: string): QueuedJob[] {
  return list.filter((job) => job.id !== id);
}
