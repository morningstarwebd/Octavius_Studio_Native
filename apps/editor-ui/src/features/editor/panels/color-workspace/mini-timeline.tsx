"use client";

import React, { useEffect, useMemo, useRef, useState, useCallback } from "react";
import {
  useEngineTracks,
  useEngineClips,
  useEnginePlayhead,
  useEngineDispatch,
  useEngineSelector,
  useEngineDuration,
} from "../../engine";
import { setPlayhead, setSelection } from "../../engine/commands";
import { driveNativeTransport } from "../../player/native-transport-driver";
import { driveNativeAudio } from "../../player/native-audio-driver";
import { selectActiveClip } from "../../engine/selectors";
import { pxToMs } from "../../engine/time-scale";
import { cn } from "@/lib/utils";
import { Eye, Lock, Volume2 } from "lucide-react";

export function MiniTimeline() {
  const tracks = useEngineTracks();
  const clips = useEngineClips();
  const playhead = useEnginePlayhead();
  const dispatch = useEngineDispatch();
  const duration = useEngineDuration();
  const activeClip = useEngineSelector(selectActiveClip);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const [containerWidth, setContainerWidth] = useState(0);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? 0;
      setContainerWidth(w);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const totalDuration = Math.max(duration || 9000, 1000);
  const pxPerMs = containerWidth > 0 ? containerWidth / totalDuration : 0.1;
  const playheadX = (playhead ?? 0) * pxPerMs;

  const handleScrub = useCallback(
    (clientX: number) => {
      const el = containerRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const x = Math.max(0, Math.min(rect.width, clientX - rect.left));
      const ms = pxToMs(x, pxPerMs);
      dispatch(setPlayhead(ms));
      if (Number.isFinite(ms)) {
        void driveNativeTransport({ type: "seek", timeMs: ms });
        void driveNativeAudio({ type: "seek", timeMs: ms });
      }
    },
    [dispatch, pxPerMs]
  );

  return (
    <div className="flex flex-col h-full bg-[#101115] border-t border-[#23252b] select-none text-[10px]">
      {/* ─────────────────────────────────────────────────────────────
          TIMECODE RULER
      ───────────────────────────────────────────────────────────── */}
      <div className="h-4 flex items-center border-b border-[#20222a] bg-[#14151c]">
        {/* Track header spacer */}
        <div className="w-14 border-r border-[#20222a] h-full flex-shrink-0" />
        {/* Ruler ticks */}
        <div className="flex-1 flex items-center justify-between px-3 text-[7.5px] font-mono text-zinc-500">
          <span>00:00:00:00</span>
          <span>00:00:01:00</span>
          <span>00:00:02:00</span>
          <span>00:00:03:00</span>
          <span>00:00:04:00</span>
          <span>00:00:05:00</span>
          <span>00:00:06:00</span>
          <span>00:00:07:00</span>
          <span>00:00:08:00</span>
          <span>00:00:09:00</span>
        </div>
      </div>

      {/* ─────────────────────────────────────────────────────────────
          MULTI-TRACK BODY: V2, V1, A1
      ───────────────────────────────────────────────────────────── */}
      <div className="flex-1 flex relative overflow-hidden">
        {/* Left Track Headers */}
        <div className="w-14 flex flex-col border-r border-[#20222a] bg-[#13141a] flex-shrink-0 text-[8.5px] font-mono">
          {/* V2 Header */}
          <div className="h-6 flex items-center justify-between px-1.5 border-b border-[#1c1d25] text-zinc-400">
            <span className="font-semibold text-zinc-300">V2</span>
            <div className="flex items-center gap-1">
              <Lock className="w-2.5 h-2.5 text-zinc-600" />
              <Eye className="w-2.5 h-2.5 text-zinc-500" />
            </div>
          </div>

          {/* V1 Header */}
          <div className="h-9 flex items-center justify-between px-1.5 border-b border-[#1c1d25] text-zinc-400">
            <span className="font-semibold text-zinc-300">V1</span>
            <div className="flex items-center gap-1">
              <Lock className="w-2.5 h-2.5 text-zinc-600" />
              <Eye className="w-2.5 h-2.5 text-zinc-500" />
            </div>
          </div>

          {/* A1 Header */}
          <div className="h-6 flex items-center justify-between px-1.5 text-zinc-400">
            <span className="font-semibold text-zinc-300">A1</span>
            <div className="flex items-center gap-1">
              <Lock className="w-2.5 h-2.5 text-zinc-600" />
              <Volume2 className="w-2.5 h-2.5 text-zinc-500" />
            </div>
          </div>
        </div>

        {/* Tracks Content Area & Scrub Lane */}
        <div
          ref={containerRef}
          onPointerDown={(e) => {
            handleScrub(e.clientX);
            const move = (ev: PointerEvent) => handleScrub(ev.clientX);
            const up = () => {
              window.removeEventListener("pointermove", move);
              window.removeEventListener("pointerup", up);
            };
            window.addEventListener("pointermove", move);
            window.addEventListener("pointerup", up);
          }}
          className="flex-1 flex flex-col relative cursor-pointer overflow-hidden bg-[#0a0b0e]"
        >
          {/* V2 Lane: Empty / Adjustment overlay */}
          <div className="h-6 border-b border-[#1c1d25] relative">
            <div className="absolute top-1 bottom-1 left-[15%] w-[45%] rounded bg-purple-900/30 border border-purple-500/30 text-[7px] text-purple-300 px-1.5 flex items-center">
              Adjustment Layer 1
            </div>
          </div>

          {/* V1 Lane: Filmstrip thumbnails */}
          <div className="h-9 border-b border-[#1c1d25] relative flex items-center">
            <div className="absolute top-0.5 bottom-0.5 left-[5%] right-[10%] rounded border border-[#9333ea] bg-[#1a1c24] overflow-hidden flex items-stretch shadow-md">
              {/* Repeated filmstrip thumbnail frames */}
              {Array.from({ length: 18 }).map((_, i) => (
                <div
                  key={i}
                  className="flex-1 min-w-[28px] border-r border-black/40 bg-[#16171e] relative overflow-hidden flex items-center justify-center"
                >
                  <svg viewBox="0 0 24 24" className="w-4 h-4 text-amber-200/80">
                    <circle cx="12" cy="8" r="4" fill="currentColor" opacity="0.8" />
                    <path d="M4 22 C4 16 8 13 12 13 C16 13 20 16 20 22 Z" fill="#9333ea" opacity="0.7" />
                  </svg>
                </div>
              ))}
            </div>
          </div>

          {/* A1 Lane: Waveform representation */}
          <div className="h-6 relative flex items-center">
            <div className="absolute top-1 bottom-1 left-[5%] right-[10%] rounded bg-purple-950/40 border border-purple-800/40 overflow-hidden flex items-center px-1">
              <svg className="w-full h-full text-purple-400/80" viewBox="0 0 200 20" preserveAspectRatio="none">
                <path
                  d="M 0 10 Q 10 2, 20 10 T 40 10 T 60 10 T 80 10 T 100 10 T 120 10 T 140 10 T 160 10 T 180 10 T 200 10"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.2"
                />
                <path
                  d="M 0 10 Q 5 18, 10 10 T 20 10 T 30 10 T 40 10 T 50 10 T 60 10 T 70 10 T 80 10 T 90 10 T 100 10 T 110 10 T 120 10 T 130 10 T 140 10 T 150 10 T 160 10 T 170 10 T 180 10 T 190 10 T 200 10"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="0.8"
                  opacity="0.6"
                />
              </svg>
            </div>
          </div>

          {/* Red Playhead Line & Handle */}
          <div
            className="absolute top-0 bottom-0 pointer-events-none z-30 flex flex-col items-center"
            style={{ left: `${Math.max(0, playheadX)}px` }}
          >
            {/* Playhead Diamond/Arrow */}
            <div className="w-2.5 h-2.5 bg-red-500 rotate-45 -mt-1 shadow-md" />
            {/* Vertical Line */}
            <div className="w-0.5 flex-1 bg-red-500 shadow" />
          </div>
        </div>
      </div>
    </div>
  );
}
