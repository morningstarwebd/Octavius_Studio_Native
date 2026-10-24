/**
 * timeline-dialogs.tsx
 *
 * Rename clip modal and Speed / Duration adjustment modal.
 */

import React from "react";

interface RenameDialogProps {
  renameTarget: { clipId: string; name: string } | null;
  setRenameTarget: (v: { clipId: string; name: string } | null) => void;
  renameValue: string;
  setRenameValue: (v: string) => void;
  confirmRename: () => void;
}

export const RenameDialog: React.FC<RenameDialogProps> = ({
  renameTarget,
  setRenameTarget,
  renameValue,
  setRenameValue,
  confirmRename,
}) => {
  if (!renameTarget) return null;
  return (
    <div
      className="fixed inset-0 z-[10050] flex items-center justify-center bg-black/60"
      onClick={() => setRenameTarget(null)}
    >
      <div
        className="bg-card border border-border rounded-md shadow-xl w-[360px] p-4 flex flex-col gap-3"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="text-sm font-medium">Rename Clip</div>
        <input
          autoFocus
          value={renameValue}
          onChange={(e) => setRenameValue(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") confirmRename();
            if (e.key === "Escape") setRenameTarget(null);
          }}
          className="w-full h-8 px-3 rounded-md border border-input bg-background text-sm focus:outline-none focus:ring-1 focus:ring-ring"
          placeholder="Clip name"
        />
        <div className="flex justify-end gap-2">
          <button
            onClick={() => setRenameTarget(null)}
            className="h-8 px-3 rounded-md border border-border text-xs hover:bg-muted"
          >
            Cancel
          </button>
          <button
            onClick={confirmRename}
            className="h-8 px-4 rounded-md bg-primary text-primary-foreground text-xs hover:bg-primary/90"
          >
            Rename
          </button>
        </div>
      </div>
    </div>
  );
};

interface SpeedDialogProps {
  speedTarget: { clipId: string; rate: number; durationMs: number } | null;
  setSpeedTarget: (v: { clipId: string; rate: number; durationMs: number } | null) => void;
  speedValue: number;
  setSpeedValue: (v: number) => void;
  confirmSpeed: () => void;
}

export const SpeedDialog: React.FC<SpeedDialogProps> = ({
  speedTarget,
  setSpeedTarget,
  speedValue,
  setSpeedValue,
  confirmSpeed,
}) => {
  if (!speedTarget) return null;
  return (
    <div
      className="fixed inset-0 z-[10050] flex items-center justify-center bg-black/60"
      onClick={() => setSpeedTarget(null)}
    >
      <div
        className="bg-card border border-border rounded-md shadow-xl w-[360px] p-4 flex flex-col gap-3"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="text-sm font-medium">Speed / Duration</div>
        <div className="text-[11px] text-muted-foreground">
          Adjust playback speed. Duration updates automatically (0.1× – 4×).
        </div>
        <div className="flex items-center gap-3">
          <span className="text-xs w-16 shrink-0">Speed</span>
          <input
            type="range"
            min={0.1}
            max={4}
            step={0.1}
            value={speedValue}
            onChange={(e) => setSpeedValue(parseFloat(e.target.value))}
            className="flex-1 accent-primary"
          />
          <span className="text-xs font-mono w-12 text-right tabular-nums">
            {speedValue.toFixed(1)}×
          </span>
        </div>
        <div className="text-[11px] text-muted-foreground">
          Original: {(speedTarget.durationMs / 1000).toFixed(2)}s • New:{" "}
          {(speedTarget.durationMs / speedValue).toFixed(2)}s
        </div>
        <div className="flex justify-end gap-2">
          <button
            onClick={() => setSpeedTarget(null)}
            className="h-8 px-3 rounded-md border border-border text-xs hover:bg-muted"
          >
            Cancel
          </button>
          <button
            onClick={confirmSpeed}
            className="h-8 px-4 rounded-md bg-primary text-primary-foreground text-xs hover:bg-primary/90"
          >
            Apply
          </button>
        </div>
      </div>
    </div>
  );
};
