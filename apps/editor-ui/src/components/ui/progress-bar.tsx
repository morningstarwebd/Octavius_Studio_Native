"use client";

/** Shared export-progress bar (the purple 64px track used by both export modals). */
export function ProgressBar({ value }: { value: number }) {
  return (
    <div className="w-64">
      <div className="h-2 overflow-hidden rounded-full bg-zinc-800">
        <div
          className="h-full rounded-full bg-[#A78BFA] transition-[width] duration-300"
          style={{ width: `${value}%` }}
        />
      </div>
    </div>
  );
}

export default ProgressBar;
