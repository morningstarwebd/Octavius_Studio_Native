"use client";

import React, { useState } from "react";
import {
  Activity,
  Anchor,
  Circle,
  Crosshair,
  GitCommit,
  Magnet,
  Maximize2,
  PenTool,
  Repeat,
  SmoothCurveIcon,
} from "@/components/shared/premium-lucide";

export function SplineGraphCanvas() {
  const [playheadX, setPlayheadX] = useState(85);

  return (
    <div className="flex-1 min-w-0 flex flex-col bg-[#0b0c10] border-r border-[#20222b] select-none text-[8px] overflow-hidden">
      {/* Spline Toolbar */}
      <div className="h-5 flex items-center justify-between px-2 bg-[#13141a] border-b border-[#202228] text-zinc-400 flex-shrink-0">
        <div className="flex items-center gap-1.5">
          <button className="p-0.5 text-purple-400 hover:text-purple-300" title="Pen Tool"><PenTool className="w-2.5 h-2.5" /></button>
          <button className="p-0.5 hover:text-zinc-200" title="Linear"><Activity className="w-2.5 h-2.5" /></button>
          <button className="p-0.5 hover:text-zinc-200" title="Bezier"><Anchor className="w-2.5 h-2.5" /></button>
          <button className="p-0.5 hover:text-zinc-200" title="Smooth"><SmoothCurveIcon className="w-2.5 h-2.5" /></button>
          <button className="p-0.5 hover:text-zinc-200" title="Add Keyframe"><GitCommit className="w-2.5 h-2.5" /></button>
        </div>

        <div className="flex items-center gap-1.5">
          <button className="p-0.5 hover:text-zinc-200" title="Snap to Grid"><Magnet className="w-2.5 h-2.5" /></button>
          <button className="p-0.5 hover:text-zinc-200" title="Loop"><Repeat className="w-2.5 h-2.5" /></button>
          <select className="h-3.5 bg-[#1a1c26] border border-[#2b2e3c] rounded px-1 text-[7.5px] text-zinc-300 outline-none">
            <option>Value</option>
            <option>Speed</option>
          </select>
          <button className="p-0.5 hover:text-zinc-200"><Maximize2 className="w-2.5 h-2.5" /></button>
        </div>
      </div>

      {/* Timecode Ruler */}
      <div className="h-3.5 flex items-center justify-between px-2 bg-[#0e0f14] border-b border-[#1c1d24] font-mono text-[7px] text-zinc-500">
        <span>00:00:00:00</span>
        <span>00:00:01:00</span>
        <span>00:00:03:00</span>
        <span>00:00:06:00</span>
        <span>00:00:08:00</span>
        <span>00:00:09:00</span>
      </div>

      {/* Spline Graph Curves Canvas */}
      <div
        className="flex-1 relative overflow-hidden bg-[#08090d] cursor-crosshair"
        onClick={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          setPlayheadX(Math.max(0, Math.min(rect.width, e.clientX - rect.left)));
        }}
      >
        <svg className="w-full h-full" viewBox="0 0 500 100" preserveAspectRatio="none">
          {/* Horizontal grid lines */}
          <line x1="0" y1="20" x2="500" y2="20" stroke="rgba(255,255,255,0.04)" strokeWidth="0.8" />
          <line x1="0" y1="40" x2="500" y2="40" stroke="rgba(255,255,255,0.04)" strokeWidth="0.8" />
          <line x1="0" y1="60" x2="500" y2="60" stroke="rgba(255,255,255,0.04)" strokeWidth="0.8" />
          <line x1="0" y1="80" x2="500" y2="80" stroke="rgba(255,255,255,0.04)" strokeWidth="0.8" />

          {/* Curve 1: Magenta Spline (Lumetri Color Exposure / Lift) */}
          <path
            d="M 20 70 C 80 75, 120 40, 200 45 C 280 50, 360 80, 480 75"
            fill="none"
            stroke="#d946ef"
            strokeWidth="1.6"
          />
          {/* Keyframe points */}
          <circle cx="20" cy="70" r="3" fill="#d946ef" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="200" cy="45" r="3" fill="#d946ef" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="480" cy="75" r="3" fill="#d946ef" stroke="#ffffff" strokeWidth="0.8" />

          {/* Curve 2: Gold Spline (Saturation / Warmth) */}
          <path
            d="M 20 85 C 100 80, 160 55, 260 58 C 360 62, 420 82, 480 85"
            fill="none"
            stroke="#eab308"
            strokeWidth="1.6"
          />
          <circle cx="100" cy="80" r="3" fill="#eab308" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="260" cy="58" r="3" fill="#eab308" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="420" cy="82" r="3" fill="#eab308" stroke="#ffffff" strokeWidth="0.8" />

          {/* Curve 3: Cyan Spline (Contrast / S-Curve) */}
          <path
            d="M 20 40 C 120 30, 220 70, 320 65 C 400 60, 440 35, 480 30"
            fill="none"
            stroke="#06b6d4"
            strokeWidth="1.6"
          />
          <circle cx="120" cy="30" r="3" fill="#06b6d4" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="320" cy="65" r="3" fill="#06b6d4" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="480" cy="30" r="3" fill="#06b6d4" stroke="#ffffff" strokeWidth="0.8" />
        </svg>

        {/* Synchronized Red Playhead in Spline Canvas */}
        <div
          className="absolute top-0 bottom-0 pointer-events-none z-20 flex flex-col items-center"
          style={{ left: `${playheadX}px` }}
        >
          <div className="w-1.5 h-1.5 bg-red-500 rotate-45 transform" />
          <div className="w-[1px] flex-1 bg-red-500 shadow-[0_0_4px_rgba(239,68,68,0.8)]" />
        </div>
      </div>
    </div>
  );
}
