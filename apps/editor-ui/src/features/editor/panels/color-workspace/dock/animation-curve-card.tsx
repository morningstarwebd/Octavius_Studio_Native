"use client";

import React, { useState } from "react";
import { Copy, Maximize2, RotateCcw } from "lucide-react";

export function AnimationCurveCard() {
  const [curveEase, setCurveEase] = useState("Ease In/Out");

  return (
    <div className="w-[145px] flex-shrink-0 flex flex-col bg-[#111218] border-r border-[#20222b] select-none text-[8px]">
      {/* Header */}
      <div className="h-5 flex items-center justify-between px-2 bg-[#14151b] border-b border-[#20222a] text-zinc-300">
        <span className="font-semibold text-zinc-200">Animation Curve</span>
        <div className="flex items-center gap-1 text-zinc-400">
          <button className="p-0.5 hover:text-zinc-200" title="Reset Curve">
            <RotateCcw className="w-2.5 h-2.5" />
          </button>
          <Copy className="w-2.5 h-2.5" />
        </div>
      </div>

      {/* S-Curve Canvas */}
      <div className="flex-1 p-1 flex items-center justify-center bg-[#090a0e] relative overflow-hidden">
        <svg className="w-full h-full" viewBox="0 0 100 80">
          {/* Diagonal grid lines */}
          <line x1="0" y1="20" x2="100" y2="20" stroke="rgba(255,255,255,0.05)" strokeWidth="0.8" />
          <line x1="0" y1="40" x2="100" y2="40" stroke="rgba(255,255,255,0.05)" strokeWidth="0.8" />
          <line x1="0" y1="60" x2="100" y2="60" stroke="rgba(255,255,255,0.05)" strokeWidth="0.8" />
          <line x1="25" y1="0" x2="25" y2="80" stroke="rgba(255,255,255,0.05)" strokeWidth="0.8" />
          <line x1="50" y1="0" x2="50" y2="80" stroke="rgba(255,255,255,0.05)" strokeWidth="0.8" />
          <line x1="75" y1="0" x2="75" y2="80" stroke="rgba(255,255,255,0.05)" strokeWidth="0.8" />

          {/* Glowing Purple Ease S-Curve */}
          <path
            d="M 5 75 C 20 75, 25 70, 45 45 C 65 20, 80 10, 95 10"
            fill="none"
            stroke="#a855f7"
            strokeWidth="2"
            filter="drop-shadow(0 0 4px #a855f7)"
          />

          {/* Keyframe control points */}
          <circle cx="5" cy="75" r="2.5" fill="#a855f7" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="45" cy="45" r="2.5" fill="#a855f7" stroke="#ffffff" strokeWidth="0.8" />
          <circle cx="95" cy="10" r="2.5" fill="#a855f7" stroke="#ffffff" strokeWidth="0.8" />
        </svg>
      </div>

      {/* Preset Ease Selector */}
      <div className="h-5 flex items-center justify-between px-1.5 bg-[#121319] border-t border-[#1c1d26] text-zinc-400">
        <select
          value={curveEase}
          onChange={(e) => setCurveEase(e.target.value)}
          className="bg-transparent text-[7.5px] text-zinc-300 outline-none w-full cursor-pointer"
        >
          <option>Ease In/Out</option>
          <option>Linear</option>
          <option>Cubic Bezier</option>
          <option>Exponential</option>
        </select>
      </div>
    </div>
  );
}
