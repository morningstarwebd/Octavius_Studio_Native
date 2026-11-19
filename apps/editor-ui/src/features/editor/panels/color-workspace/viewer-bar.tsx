"use client";

import React from "react";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Button } from "@/components/ui/button";
import { Settings2, SplitSquareVertical, Columns, Maximize2 } from "lucide-react";
import { cn } from "@/lib/utils";
import { useEngineSelector } from "../../engine";
import { selectActiveClip } from "../../engine/selectors";

export type CompareMode = "original" | "grade" | "split" | "sbs" | "wipe";

interface ViewerBarProps {
  compare: CompareMode;
  onCompareChange: (c: CompareMode) => void;
}

export function ViewerBar({ compare, onCompareChange }: ViewerBarProps) {
  const activeClip = useEngineSelector(selectActiveClip);

  const clipName = activeClip?.name ?? "cartesia_audio_2026-03-23T18_51_20+05_30.mp4";

  return (
    <div className="flex items-center justify-between gap-2 px-3 py-1 border-b border-[#23252b] bg-[#14151c] text-[10px] select-none flex-shrink-0">
      {/* Left: Viewer dropdown (Fit) */}
      <div className="flex items-center gap-2">
        <span className="font-semibold text-zinc-300">Viewer</span>
        <select className="h-5 bg-[#1b1d24] border border-[#2e313d] rounded px-1.5 text-[9px] text-zinc-300 outline-none">
          <option value="fit">Fit</option>
          <option value="fill">Fill</option>
          <option value="50">50%</option>
          <option value="100">100%</option>
          <option value="200">200%</option>
        </select>
      </div>

      {/* Center: Clip name + Resolution & Frame rate */}
      <div className="flex items-center gap-2 text-[9px] font-mono text-zinc-400 truncate">
        <span className="text-zinc-200 font-medium truncate max-w-[240px]">{clipName}</span>
        <span className="text-zinc-600">|</span>
        <span className="text-zinc-400">1080 x 1920 | 24 fps</span>
      </div>

      {/* Right: Compare & View mode toggles */}
      <div className="flex items-center gap-1">
        <button
          onClick={() => onCompareChange(compare === "original" ? "grade" : "original")}
          className={cn(
            "px-1.5 py-0.5 rounded text-[9px] font-mono font-medium border border-[#2b2d38] transition-colors",
            compare === "original"
              ? "bg-[#9333ea] text-white border-[#9333ea]"
              : "bg-[#181a22] text-zinc-300 hover:text-white"
          )}
          title="Compare A/B (Original vs Grade)"
        >
          A/B
        </button>

        <button
          onClick={() => onCompareChange(compare === "split" ? "grade" : "split")}
          className={cn(
            "p-1 rounded text-zinc-400 hover:text-white",
            compare === "split" && "text-[#c084fc] bg-[#282a36]"
          )}
          title="Split View"
        >
          <SplitSquareVertical className="w-3.5 h-3.5" />
        </button>

        <button
          onClick={() => onCompareChange(compare === "sbs" ? "grade" : "sbs")}
          className={cn(
            "p-1 rounded text-zinc-400 hover:text-white",
            compare === "sbs" && "text-[#c084fc] bg-[#282a36]"
          )}
          title="Side by Side"
        >
          <Columns className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
}
