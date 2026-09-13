"use client";

import { cn } from "@/lib/utils";

export function NewTrackPreviewLane({
  label,
  payload,
  trackHeight,
  collapsing,
}: {
  label: string;
  payload: { name: string; type: string; durationMs: number; x: number; widthPx: number } | null;
  trackHeight: number;
  collapsing: boolean;
}) {
  const durText =
    payload && Number.isFinite(payload.durationMs)
      ? `${(payload.durationMs / 1000).toFixed(1)}s`
      : null;

  return (
    <div
      className={cn(
        "border-b border-dashed flex items-stretch overflow-hidden select-none",
        "border-primary/40 bg-primary/[0.08]",
        collapsing ? "opacity-60" : "opacity-100",
      )}
      style={{
        height: trackHeight,
        transition: "height 140ms ease-out, opacity 140ms ease-out, background-color 140ms ease-out",
      }}
      data-preview-track
      data-preview-label={label}
      aria-label={`New track ${label}`}
    >
      <div className="flex-1 relative min-w-0">
        {/* Track label chip */}
        <div className="absolute left-2 top-1/2 -translate-y-1/2 flex items-center gap-1.5 pointer-events-none">
          <span className="inline-flex items-center rounded bg-primary/20 border border-primary/30 px-1.5 py-0.5 text-[10px] font-medium tracking-wide text-primary">
            {label}
          </span>
          <span className="text-[10px] text-primary/70 hidden sm:inline">New Track</span>
        </div>

        {/* Clip preview ghost inside the lane */}
        {payload && (
          <div
            className="absolute top-1 bottom-1 rounded-sm border border-primary/40 bg-primary/15 flex items-center px-2 min-w-0 overflow-hidden"
            style={{
              left: Math.max(56, payload.x),
              width: Math.max(20, Math.min(payload.widthPx, 520)),
            }}
          >
            <span className="text-[10px] font-medium truncate text-primary/90">{payload.name}</span>
            {durText && <span className="ml-1.5 text-[9px] text-primary/60 shrink-0">{durText}</span>}
          </div>
        )}
      </div>
    </div>
  );
}

export function NewTrackPreviewHeaderRow({
  label,
  trackHeight,
  collapsing,
}: {
  label: string;
  trackHeight: number;
  collapsing: boolean;
}) {
  return (
    <div
      className={cn(
        "flex items-center justify-between px-2.5 border-b border-dashed bg-primary/[0.06] border-primary/20",
        collapsing ? "opacity-60" : "opacity-100",
      )}
      style={{
        height: trackHeight,
        transition: "height 140ms ease-out, opacity 140ms ease-out",
      }}
      data-preview-track-header
    >
      <span className="text-[11px] font-medium text-primary/80">{label}</span>
      <span className="text-[9px] text-primary/50">New</span>
    </div>
  );
}
