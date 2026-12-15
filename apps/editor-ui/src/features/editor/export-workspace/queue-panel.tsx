/**
 * export-workspace/queue-panel.tsx — live export jobs from octavius_export_status.
 *
 * Speed and ETA are derived from locally recorded progress timestamps; jobs
 * without such evidence show "—". Size and format come from the config snapshot
 * captured when the job was started here.
 */

"use client";

import { X } from "lucide-react";
import { CODEC_LABELS, CONTAINER_LABELS } from "../render/export/export-formats";
import { estimateSize } from "./estimate";
import type { ExportJobWire } from "./export-client";
import type { JobMeta, WorkspaceController } from "./use-export-workspace";

function stats(job: ExportJobWire, meta: JobMeta | undefined, fallbackMs: number) {
  const elapsed = meta ? Math.max(0.01, (Date.now() - meta.startedAt) / 1000) : null;
  const lastProgress = meta?.progress ?? job.progress_0_1 ?? 0;
  const rate = elapsed && lastProgress > 0 ? lastProgress / elapsed : null;
  const eta = rate && rate > 0 && lastProgress < 1 ? (1 - lastProgress) / rate : null;
  const duration = meta
    ? (job.range_out_ms ?? fallbackMs) - (job.range_in_ms ?? 0)
    : fallbackMs;
  const size = meta ? estimateSize(meta.config, duration) : null;
  return {
    percent: Math.round((job.progress_0_1 ?? 0) * 100),
    elapsed: elapsed ? `${elapsed.toFixed(1)}s` : "—",
    speed: rate ? `${(rate * 100).toFixed(1)}%/s` : "—",
    eta: eta !== null ? `${eta.toFixed(1)}s` : "—",
    size: size?.label ?? "—",
    format: meta ? `${CODEC_LABELS[meta.config.video.codec as keyof typeof CODEC_LABELS] ?? meta.config.video.codec} · ${CONTAINER_LABELS[meta.config.container]}` : "—",
  };
}

export function QueuePanel({ controller }: { controller: WorkspaceController }) {
  if (!controller.queueOpen) return null;
  return (
    <div className="absolute bottom-[116px] right-5 z-20 flex max-h-[440px] w-[min(480px,calc(100%-40px))] flex-col overflow-hidden rounded-[4px] border border-[#3A3A44] bg-[#17191E] shadow-2xl">
      <div className="flex h-11 shrink-0 items-center border-b border-[#303039] px-4">
        <span className="text-[13px] font-semibold text-[#F2F1F6]">Export Queue</span>
        <span className="ml-2 text-[11px] text-[#77757F]">{controller.jobs.length + controller.queuedJobs.length}</span>
        <button
          type="button"
          aria-label="Close queue"
          className="ml-auto text-[#A1A6B0] hover:text-white"
          onClick={() => controller.setQueueOpen(false)}
        >
          <X className="h-4 w-4" />
        </button>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {controller.queuedJobs.map((queued) => (
          <div key={queued.id} className="border-b border-[#26262E] px-4 py-3 last:border-b-0">
            <div className="flex items-center gap-2">
              <span className="min-w-0 flex-1 truncate text-[12px] text-[#E4E3EA]">{queued.name}</span>
              <span className="shrink-0 text-[10px] text-[#A5A3AE]">Queued</span>
              <button
                type="button"
                className="ml-1 shrink-0 text-[10px] text-[#A78BFA] hover:underline"
                onClick={() => void controller.startQueued(queued.id)}
              >
                Start
              </button>
              <button
                type="button"
                className="ml-1 shrink-0 text-[10px] text-[#F0BFC1] hover:underline"
                onClick={() => controller.removeQueued(queued.id)}
              >
                Remove
              </button>
            </div>
            <div className="mt-1 text-[10px] text-[#77757F]">
              Waiting — press Start to render with these settings
            </div>
          </div>
        ))}
        {controller.jobs.length === 0 && controller.queuedJobs.length === 0 ? (
          <p className="px-4 py-6 text-center text-[12px] text-[#77757F]">
            No export jobs. Use Queue or Export to start one.
          </p>
        ) : (
          controller.jobs.map((job) => {
            const s = stats(job, controller.jobMeta[job.id], controller.source.durationMs ?? 0);
            const terminal = ["Done", "Failed", "Cancelled"].includes(job.status);
            return (
              <div key={job.id} className="border-b border-[#26262E] px-4 py-3 last:border-b-0">
                <div className="flex items-center gap-2">
                  <span className="min-w-0 flex-1 truncate text-[12px] text-[#E4E3EA]">{job.name}</span>
                  <span className="shrink-0 text-[10px] text-[#A1A6B0]">{job.status}</span>
                  {!terminal ? (
                    <button
                      type="button"
                      className="ml-1 shrink-0 text-[10px] text-[#F0BFC1] hover:underline"
                      onClick={() => void controller.cancel(job.id)}
                    >
                      Cancel
                    </button>
                  ) : null}
                </div>
                <div className="mt-2 h-[3px] w-full overflow-hidden rounded-full bg-[#2C2C35]">
                  <div className="h-full bg-[#8B78D6]" style={{ width: `${Math.min(100, s.percent)}%` }} />
                </div>
                <div className="mt-2 grid grid-cols-2 gap-x-3 gap-y-1 text-[10px] text-[#8E8C99]">
                  <span>Progress: <span className="text-[#DAD9E1]">{s.percent}%</span></span>
                  <span>Speed: <span className="text-[#DAD9E1]">{s.speed}</span></span>
                  <span>Elapsed: <span className="text-[#DAD9E1]">{s.elapsed}</span></span>
                  <span>ETA: <span className="text-[#DAD9E1]">{s.eta}</span></span>
                  <span>Size: <span className="text-[#DAD9E1]">{s.size}</span></span>
                  <span>Format: <span className="text-[#DAD9E1]">{s.format}</span></span>
                </div>
                {job.output ? (
                  <div className="mt-1 truncate text-[10px] text-[#77757F]" title={job.output}>
                    {job.output}
                  </div>
                ) : null}
                {job.error ? (
                  <div className="mt-1 text-[10px] text-[#F0BFC1]" title={job.error}>
                    {job.error}
                  </div>
                ) : null}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
