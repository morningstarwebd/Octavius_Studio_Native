/**
 * export-workspace/bottom-bar.tsx — derived estimate and export actions.
 */

"use client";

import { Info, Layers3, Upload } from "lucide-react";
import { clockLabel } from "./source-metadata";
import { estimateSize } from "./estimate";
import type { WorkspaceController } from "./use-export-workspace";

export function BottomBar({ controller }: { controller: WorkspaceController }) {
  const estimate = estimateSize(controller.config, controller.source.durationMs ?? 0);
  const activeJobs =
    controller.jobs.filter((job) => job.status === "Queued" || job.status === "Running").length +
    controller.queuedJobs.length;

  return (
    <footer className="flex h-[104px] shrink-0 items-center border-t border-[#272B31] bg-[#101114] px-6">
      <Info className="mr-3 h-4 w-4 shrink-0 text-[#8E8C99]" />
      <div className="min-w-0">
        <div className="text-[10px] uppercase tracking-[0.06em] text-[#77757F]">Estimated Size</div>
        <div className="truncate text-[14px] text-[#DAD9E1]">{estimate.label}</div>
      </div>
      <div className="ml-8 hidden min-w-0 md:block">
        <div className="text-[10px] uppercase tracking-[0.06em] text-[#77757F]">Duration</div>
        <div className="truncate font-mono text-[13px] text-[#DAD9E1]">
          {clockLabel(controller.source.durationMs)}
        </div>
      </div>

      <div className="ml-auto flex shrink-0 items-center gap-3">
        <button
          type="button"
          title={controller.native ? "Add current settings to the render queue (does not start rendering)" : "Export requires the native desktop shell."}
          disabled={controller.busy}
          className="flex h-[42px] w-[132px] items-center justify-center gap-2 rounded-[4px] border border-[#3A3A44] bg-[#1A1A20] text-[13px] font-medium text-[#DAD9E1] hover:bg-[#24242C] disabled:opacity-50"
          onClick={() => void controller.start("queue")}
        >
          <Layers3 className="h-4 w-4" />
          Queue{activeJobs > 0 ? ` (${activeJobs})` : ""}
        </button>
        <button
          type="button"
          title={controller.native ? "Start export now" : "Export requires the native desktop shell."}
          disabled={controller.busy}
          className="flex h-[42px] w-[132px] items-center justify-center gap-2 rounded-[4px] bg-[#8B78D6] text-[13px] font-semibold text-[#171321] hover:bg-[#9B89E5] disabled:opacity-50"
          onClick={() => void controller.start("export")}
        >
          <Upload className="h-4 w-4" />
          {controller.busy ? "Starting…" : "Export"}
        </button>
      </div>
    </footer>
  );
}
