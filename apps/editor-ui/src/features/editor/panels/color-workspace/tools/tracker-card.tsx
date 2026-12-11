"use client";

import React, { useState } from "react";
import { ChevronLeft, ChevronRight, Play, RotateCcw, SkipBack, SkipForward } from "lucide-react";
import { cn } from "@/lib/utils";

interface TrackerCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function TrackerCard({ params, onUpdate }: TrackerCardProps) {
  // F-05: mode/motion now read+write bridge params (tracker.*) instead of
  // local-only state. NOTE: no tracking engine consumes these yet — they
  // persist in effect params as preference state (recorded residual).
  // isTracking stays local: it is a transport-action state, not a param.
  const [isTracking, setIsTracking] = useState(false);
  const tracker = (params.tracker || {}) as Record<string, unknown>;
  const trackerMode =
    tracker.mode === "Planar" || tracker.mode === "Object" ? tracker.mode : "Point";
  const motion = typeof tracker.motion === "string" ? tracker.motion : "Perspective";

  return (
    <div className="w-[185px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <span className="font-semibold text-zinc-200">Tracker</span>
        <div className="flex items-center bg-[#181a24] rounded p-0.5 border border-[#272938]">
          {(["Point", "Planar", "Object"] as const).map((mode) => (
            <button
              key={mode}
              onClick={() => onUpdate("tracker.mode", mode)}
              className={cn(
                "px-1.5 py-0.2 rounded text-[7px] font-medium transition-colors",
                trackerMode === mode ? "bg-[#9333ea] text-white" : "text-zinc-400 hover:text-zinc-200"
              )}
            >
              {mode}
            </button>
          ))}
        </div>
      </div>

      {/* Track Target Preview with Crosshairs Box */}
      <div className="flex-1 h-[62px] bg-[#0c0d12] rounded border border-[#2b2e3d] relative flex items-center justify-center overflow-hidden mt-1">
        <div className="w-full h-full opacity-30 flex items-center justify-center">
          <div className="w-full h-[0.5px] bg-zinc-700" />
          <div className="h-full w-[0.5px] bg-zinc-700 absolute" />
        </div>

        {/* Tracking Crosshair Target Box */}
        <div className="w-8 h-8 border border-purple-400 bg-purple-500/20 absolute flex items-center justify-center pointer-events-none shadow-sm">
          <div className="w-full h-[0.5px] bg-purple-300" />
          <div className="h-full w-[0.5px] bg-purple-300 absolute" />
          <div className="w-1.5 h-1.5 rounded-full bg-purple-400" />
        </div>
      </div>

      {/* Mini Transport Toolbar */}
      <div className="flex items-center justify-center gap-2 py-1 text-zinc-400 border-b border-[#1e202c]">
        <button className="p-0.5 hover:text-zinc-200" title="First Frame"><SkipBack className="w-2.5 h-2.5" /></button>
        <button className="p-0.5 hover:text-zinc-200" title="Step Back"><ChevronLeft className="w-2.5 h-2.5" /></button>
        <button
          onClick={() => setIsTracking(!isTracking)}
          className={cn("p-1 rounded-full", isTracking ? "bg-[#9333ea] text-white" : "bg-white text-zinc-900")}
        >
          <Play className="w-2 h-2 fill-current" />
        </button>
        <button className="p-0.5 hover:text-zinc-200" title="Step Forward"><ChevronRight className="w-2.5 h-2.5" /></button>
        <button className="p-0.5 hover:text-zinc-200" title="Last Frame"><SkipForward className="w-2.5 h-2.5" /></button>
      </div>

      {/* Track Buttons & Motion dropdown */}
      <div className="flex flex-col gap-1 pt-1">
        <div className="flex items-center gap-1">
          <button
            onClick={() => setIsTracking(true)}
            className="flex-1 py-0.5 rounded bg-[#1c1d29] hover:bg-[#252738] border border-[#2c2f40] text-center text-[7.5px] font-medium text-zinc-200"
          >
            Track Forward
          </button>
          <button
            onClick={() => setIsTracking(true)}
            className="flex-1 py-0.5 rounded bg-[#1c1d29] hover:bg-[#252738] border border-[#2c2f40] text-center text-[7.5px] font-medium text-zinc-200"
          >
            Track Backward
          </button>
        </div>

        <div className="flex items-center justify-between text-[7.5px]">
          <span className="text-zinc-400">Motion:</span>
          <select
            value={motion}
            onChange={(e) => onUpdate("tracker.motion", e.target.value)}
            className="bg-[#181a24] border border-[#2b2e3c] rounded px-1 text-[7.5px] text-zinc-300 outline-none"
          >
            <option value="Perspective">Perspective</option>
            <option value="Affine">Affine</option>
            <option value="Translation">Translation</option>
          </select>
        </div>
      </div>
    </div>
  );
}
