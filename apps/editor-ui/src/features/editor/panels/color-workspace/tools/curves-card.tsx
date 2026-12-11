"use client";

import React, { useState } from "react";
import { Pipette, RotateCcw } from "lucide-react";
import { cn } from "@/lib/utils";

interface CurvesCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

const CHANNEL_KEYS: Record<"RGB" | "R" | "G" | "B", string> = {
  RGB: "master",
  R: "red",
  G: "green",
  B: "blue",
};

const IDENTITY_POINTS = [
  { x: 0, y: 0 },
  { x: 255, y: 255 },
];

export function CurvesCard({ params, onUpdate }: CurvesCardProps) {
  const [channel, setChannel] = useState<"RGB" | "R" | "G" | "B">("RGB");
  // F-05: points come from bridge params (canonical rgbCurves.<channel>
  // 0..255 contract, same as curves.tsx). Stored shape is either a raw
  // point array (panel writes) or {enabled, points} (model defaults).
  const channelKey = CHANNEL_KEYS[channel];
  const rgbCurves = (params.rgbCurves || {}) as Record<string, unknown>;
  const rawPoints = rgbCurves[channelKey];
  const storedPoints = Array.isArray(rawPoints)
    ? rawPoints
    : (rawPoints as { points?: unknown })?.points;
  const points: { x: number; y: number }[] =
    Array.isArray(storedPoints) && storedPoints.length >= 2
      ? (storedPoints as { x: number; y: number }[])
      : IDENTITY_POINTS;
  const curvePath = points
    .map((pt, i) => `${i === 0 ? "M" : "L"} ${(pt.x / 255) * 100} ${(1 - pt.y / 255) * 100}`)
    .join(" ");

  return (
    <div className="w-[185px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <div className="flex items-center gap-1.5">
          <span className="font-semibold text-zinc-200">Curves</span>
          <span className="text-[7.5px] text-zinc-500">Advanced</span>
        </div>

        <button
          onClick={() => onUpdate(`rgbCurves.${channelKey}`, IDENTITY_POINTS)}
          className="p-0.5 text-zinc-400 hover:text-zinc-200"
          title="Reset Curve"
        >
          <RotateCcw className="w-2.5 h-2.5" />
        </button>
      </div>

      {/* Channel Pills */}
      <div className="flex items-center gap-1 py-1">
        {(["RGB", "R", "G", "B"] as const).map((ch) => (
          <button
            key={ch}
            onClick={() => setChannel(ch)}
            className={cn(
              "px-1.5 py-0.2 rounded text-[7.5px] font-bold transition-colors",
              channel === ch
                ? ch === "R"
                  ? "bg-red-600 text-white"
                  : ch === "G"
                  ? "bg-green-600 text-white"
                  : ch === "B"
                  ? "bg-blue-600 text-white"
                  : "bg-[#9333ea] text-white"
                : "bg-[#181a24] text-zinc-400 hover:text-zinc-200"
            )}
          >
            {ch}
          </button>
        ))}
      </div>

      {/* Interactive S-Curve Graph Canvas */}
      <div className="flex-1 flex gap-1 items-center">
        <div className="flex-1 h-[78px] bg-[#0c0d12] border border-[#262836] rounded relative overflow-hidden">
          {/* Diagonal grid lines */}
          <svg className="w-full h-full" viewBox="0 0 100 100" preserveAspectRatio="none">
            {/* Grid */}
            <line x1="0" y1="25" x2="100" y2="25" stroke="rgba(255,255,255,0.06)" strokeWidth="0.8" />
            <line x1="0" y1="50" x2="100" y2="50" stroke="rgba(255,255,255,0.06)" strokeWidth="0.8" />
            <line x1="0" y1="75" x2="100" y2="75" stroke="rgba(255,255,255,0.06)" strokeWidth="0.8" />
            <line x1="25" y1="0" x2="25" y2="100" stroke="rgba(255,255,255,0.06)" strokeWidth="0.8" />
            <line x1="50" y1="0" x2="50" y2="100" stroke="rgba(255,255,255,0.06)" strokeWidth="0.8" />
            <line x1="75" y1="0" x2="75" y2="100" stroke="rgba(255,255,255,0.06)" strokeWidth="0.8" />
            <line x1="0" y1="100" x2="100" y2="0" stroke="rgba(255,255,255,0.12)" strokeWidth="0.8" strokeDasharray="2,2" />

            {/* Curve through the param points (0..255 space, y-up) */}
            <path
              d={curvePath}
              fill="none"
              stroke="#ffffff"
              strokeWidth="1.8"
            />

            {/* Curve keyframe points */}
            {points.map((pt, i) => (
              <circle
                key={i}
                cx={(pt.x / 255) * 100}
                cy={(1 - pt.y / 255) * 100}
                r="3"
                fill="#9333ea"
                stroke="#ffffff"
                strokeWidth="1"
              />
            ))}
          </svg>
        </div>

        {/* Right Eyedroppers toolbar */}
        <div className="flex flex-col gap-1 text-zinc-400">
          <button className="p-1 rounded bg-[#181a24] hover:text-white" title="Pick Black Point">
            <Pipette className="w-2.5 h-2.5" />
          </button>
          <button className="p-1 rounded bg-[#181a24] hover:text-white" title="Pick Gray Point">
            <Pipette className="w-2.5 h-2.5 text-zinc-300" />
          </button>
          <button className="p-1 rounded bg-[#181a24] hover:text-white" title="Pick White Point">
            <Pipette className="w-2.5 h-2.5 text-white" />
          </button>
        </div>
      </div>

      {/* Bottom controls */}
      <div className="flex items-center justify-between pt-1 border-t border-[#1e202c] text-[7.5px] text-zinc-400">
        <span>Soft Clip: 0.0</span>
        <span>High: 1.0</span>
      </div>
    </div>
  );
}
