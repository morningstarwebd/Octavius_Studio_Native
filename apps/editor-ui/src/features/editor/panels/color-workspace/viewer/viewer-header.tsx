"use client";

import React from "react";
import { ChevronDown, Columns, Maximize2, SplitSquareVertical } from "lucide-react";
import { cn } from "@/lib/utils";
import type { CompareMode } from "../viewer-bar";

interface ViewerHeaderProps {
  compare: CompareMode;
  onCompareChange: (mode: CompareMode) => void;
  title?: string;
  resolution?: string;
  fps?: number;
}

export function ViewerHeader({
  compare,
  onCompareChange,
  title = "cartesia_audio_2026-03-23T18_51_20+05_30.mp4",
  resolution = "1080 x 1920",
  fps = 24,
}: ViewerHeaderProps) {
  return (
    <div className="h-6 flex items-center justify-between px-2 bg-[#14151b] border-b border-[#23252b] text-[9.5px] select-none flex-shrink-0">
      {/* Left: View mode */}
      <div className="flex items-center gap-1.5">
        <span className="font-semibold text-zinc-300">Viewer</span>
        <button className="flex items-center gap-1 px-1.5 py-0.5 rounded bg-[#1c1e28] text-zinc-300 hover:text-white border border-[#2b2e3c]">
          <span>Fit</span>
          <ChevronDown className="w-2.5 h-2.5 text-zinc-400" />
        </button>
      </div>

      {/* Center: Clip info matching reference image */}
      <div className="flex items-center gap-2 text-zinc-400 font-mono text-[9px] truncate max-w-[50%]">
        <span className="text-zinc-200 truncate">{title}</span>
        <span className="text-zinc-600">|</span>
        <span>{resolution} | {fps} fps</span>
      </div>

      {/* Right: Compare & Fullscreen icons */}
      <div className="flex items-center gap-1.5">
        <button
          onClick={() => onCompareChange(compare === "split" ? "grade" : "split")}
          className={cn(
            "p-1 rounded transition-colors",
            compare === "split" ? "bg-[#9333ea] text-white" : "text-zinc-400 hover:text-zinc-200"
          )}
          title="Split View Compare"
        >
          <SplitSquareVertical className="w-3 h-3" />
        </button>

        <button
          onClick={() => onCompareChange(compare === "grade" ? "original" : "grade")}
          className={cn(
            "px-1.5 py-0.5 rounded text-[8.5px] font-mono font-semibold transition-colors",
            compare === "grade" ? "bg-[#9333ea] text-white" : "text-zinc-400 hover:text-zinc-200 bg-[#1c1e28]"
          )}
          title="A/B Grade Bypass"
        >
          A/B
        </button>

        <button className="p-1 text-zinc-400 hover:text-zinc-200" title="Side-by-side">
          <Columns className="w-3 h-3" />
        </button>
        <button className="p-1 text-zinc-400 hover:text-zinc-200" title="Fullscreen">
          <Maximize2 className="w-3 h-3" />
        </button>
      </div>
    </div>
  );
}
