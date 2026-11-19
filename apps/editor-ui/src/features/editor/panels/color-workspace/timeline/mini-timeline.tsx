"use client";

import React, { useState } from "react";
import { Eye, Lock, Volume2 } from "lucide-react";
import { cn } from "@/lib/utils";

const TIMECODES = [
  "00:00:00:00",
  "00:00:01:00",
  "00:00:02:00",
  "00:00:03:00",
  "00:00:04:00",
  "00:00:05:00",
  "00:00:06:00",
  "00:00:07:00",
  "00:00:08:00",
  "00:00:09:00",
];

export function MiniTimeline() {
  const [playheadX, setPlayheadX] = useState(120);
  const [isDragging, setIsDragging] = useState(false);

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    setIsDragging(true);
    const rect = e.currentTarget.getBoundingClientRect();
    const x = Math.max(0, Math.min(rect.width, e.clientX - rect.left));
    setPlayheadX(x);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!isDragging) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const x = Math.max(0, Math.min(rect.width, e.clientX - rect.left));
    setPlayheadX(x);
  };

  const handlePointerUp = () => {
    setIsDragging(false);
  };

  return (
    <div className="h-full flex bg-[#0c0d12] border-y border-[#23252b] select-none text-[9px] overflow-hidden">
      {/* Track Headers Column */}
      <div className="w-24 bg-[#121319] border-r border-[#20222a] flex flex-col justify-end pb-1 px-1.5 gap-1.5 flex-shrink-0">
        {/* Track V2 */}
        <div className="flex items-center justify-between text-zinc-400">
          <span className="font-semibold text-zinc-300">V2</span>
          <div className="flex items-center gap-1">
            <Lock className="w-2.5 h-2.5 text-zinc-600 hover:text-zinc-400 cursor-pointer" />
            <Eye className="w-2.5 h-2.5 text-zinc-400 hover:text-zinc-200 cursor-pointer" />
          </div>
        </div>

        {/* Track V1 */}
        <div className="flex items-center justify-between text-zinc-400">
          <span className="font-semibold text-zinc-200">V1</span>
          <div className="flex items-center gap-1">
            <Lock className="w-2.5 h-2.5 text-zinc-600 hover:text-zinc-400 cursor-pointer" />
            <Eye className="w-2.5 h-2.5 text-purple-400 hover:text-purple-300 cursor-pointer" />
          </div>
        </div>

        {/* Track A1 */}
        <div className="flex items-center justify-between text-zinc-400">
          <span className="font-semibold text-zinc-300">A1</span>
          <div className="flex items-center gap-1">
            <Lock className="w-2.5 h-2.5 text-zinc-600 hover:text-zinc-400 cursor-pointer" />
            <Volume2 className="w-2.5 h-2.5 text-zinc-400 hover:text-zinc-200 cursor-pointer" />
          </div>
        </div>
      </div>

      {/* Timeline Ruler & Tracks Area */}
      <div
        className="flex-1 flex flex-col relative overflow-hidden cursor-pointer"
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
      >
        {/* Timecode Ruler */}
        <div className="h-4 flex items-center justify-between px-2 bg-[#14151b] border-b border-[#20222a] text-[8px] font-mono text-zinc-500">
          {TIMECODES.map((tc) => (
            <span key={tc}>{tc}</span>
          ))}
        </div>

        {/* Tracks Content */}
        <div className="flex-1 flex flex-col justify-end pb-1 px-2 gap-1 relative bg-[#090a0e]">
          {/* Track V2 empty lane */}
          <div className="h-3.5 w-full bg-[#12131a] rounded-[2px] border border-[#1b1c26]/60" />

          {/* Track V1: Video Filmstrip Clip with Purple Border */}
          <div className="h-6 w-full rounded-[2px] bg-[#1a1829] border border-[#9333ea] relative flex items-center overflow-hidden shadow-sm">
            {/* Left and right trim handles */}
            <div className="w-1 h-full bg-[#9333ea] flex-shrink-0" />

            {/* Filmstrip frames */}
            <div className="flex-1 h-full flex items-center gap-0.5 px-0.5 overflow-hidden opacity-90">
              {Array.from({ length: 18 }).map((_, i) => (
                <div
                  key={i}
                  className="w-9 h-full bg-[#1e202e] border-r border-[#9333ea]/40 flex flex-col justify-between p-0.5 flex-shrink-0 relative overflow-hidden"
                >
                  {/* Sprocket holes */}
                  <div className="flex justify-between w-full opacity-60">
                    <div className="w-1 h-0.5 bg-black rounded-[0.5px]" />
                    <div className="w-1 h-0.5 bg-black rounded-[0.5px]" />
                  </div>

                  <div className="flex items-center justify-center flex-1">
                    <span className="text-[6px] font-mono text-zinc-500 font-medium">
                      00:0{Math.floor(i / 2)}
                    </span>
                  </div>

                  <div className="flex justify-between w-full opacity-60">
                    <div className="w-1 h-0.5 bg-black rounded-[0.5px]" />
                    <div className="w-1 h-0.5 bg-black rounded-[0.5px]" />
                  </div>
                </div>
              ))}
            </div>

            <div className="w-1 h-full bg-[#9333ea] flex-shrink-0" />
          </div>

          {/* Track A1: Audio Waveform Lane */}
          <div className="h-3.5 w-full rounded-[2px] bg-[#121420] border border-[#202336] flex items-center px-1 overflow-hidden">
            <svg className="w-full h-full" preserveAspectRatio="none" viewBox="0 0 400 20">
              <path
                d="M 0 10 Q 20 2, 40 10 T 80 10 T 120 4 T 160 10 T 200 1 T 240 10 T 280 5 T 320 10 T 360 2 T 400 10"
                fill="none"
                stroke="#a855f7"
                strokeWidth="1.6"
              />
              <path
                d="M 0 10 Q 20 18, 40 10 T 80 10 T 120 16 T 160 10 T 200 19 T 240 10 T 280 15 T 320 10 T 360 18 T 400 10"
                fill="none"
                stroke="#a855f7"
                strokeWidth="1.6"
                opacity="0.8"
              />
            </svg>
          </div>

          {/* Synchronized Red Playhead Line */}
          <div
            className="absolute top-0 bottom-0 pointer-events-none z-30 flex flex-col items-center"
            style={{ left: `${playheadX}px` }}
          >
            {/* Playhead Scrubber Diamond Top */}
            <div className="w-2.5 h-3 bg-red-600 shadow -mt-4 rotate-45 transform" />
            {/* Vertical Red Line */}
            <div className="w-[1.5px] flex-1 bg-red-500 shadow-[0_0_4px_rgba(239,68,68,0.8)]" />
          </div>
        </div>
      </div>
    </div>
  );
}
