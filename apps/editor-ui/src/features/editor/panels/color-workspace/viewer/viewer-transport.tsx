"use client";

import React, { useState } from "react";
import {
  Camera,
  ChevronLeft,
  ChevronRight,
  Maximize2,
  Pause,
  Play,
  Repeat,
  RotateCcw,
  SkipBack,
  SkipForward,
} from "@/components/shared/premium-lucide";
import { cn } from "@/lib/utils";
import { showEditorNotice } from "../../../editor-notice";
import { takeEditorSnapshot } from "../../../snapshot-capture";

interface ViewerTransportProps {
  isPlaying?: boolean;
  onPlayToggle?: () => void;
  timecode?: string;
}

export function ViewerTransport({
  isPlaying = false,
  onPlayToggle,
  timecode = "00:00:00:00",
}: ViewerTransportProps) {
  const [playing, setPlaying] = useState(isPlaying);
  const [progress, setProgress] = useState(0);
  const [isLoop, setIsLoop] = useState(true);

  const handleToggle = () => {
    setPlaying(!playing);
    onPlayToggle?.();
  };

  return (
    <div className="h-9 flex flex-col justify-between px-2 py-1 bg-[#121319] border-t border-[#23252b] select-none flex-shrink-0">
      {/* Scrubber track */}
      <div
        className="w-full h-1 bg-[#20222c] rounded-full relative cursor-pointer"
        onClick={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const p = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          setProgress(p);
        }}
      >
        <div
          className="h-full bg-[#9333ea] rounded-full"
          style={{ width: `${progress * 100}%` }}
        />
        <div
          className="w-2 h-2 rounded-full bg-white shadow-md absolute top-1/2 -translate-y-1/2 -translate-x-1/2 pointer-events-none"
          style={{ left: `${progress * 100}%` }}
        />
      </div>

      {/* Buttons & Timecode row */}
      <div className="flex items-center justify-between pt-0.5">
        {/* Left tools */}
        <div className="flex items-center gap-1.5 text-zinc-400">
          <button className="p-0.5 hover:text-zinc-200" title="Reset Grade">
            <RotateCcw className="w-3 h-3" />
          </button>
        </div>

        {/* Center transport controls */}
        <div className="flex items-center gap-1.5">
          <button className="p-1 text-zinc-400 hover:text-zinc-100" title="Prev Keyframe">
            <SkipBack className="w-3 h-3" />
          </button>
          <button className="p-1 text-zinc-400 hover:text-zinc-100" title="Step Back 1 Frame">
            <ChevronLeft className="w-3.5 h-3.5" />
          </button>

          {/* Large circular play button */}
          <button
            onClick={handleToggle}
            className="w-6 h-6 rounded-full bg-white text-zinc-900 flex items-center justify-center hover:bg-zinc-200 transition-transform active:scale-95 shadow-md mx-1"
            title={playing ? "Pause" : "Play"}
          >
            {playing ? (
              <Pause className="w-3 h-3 fill-current" />
            ) : (
              <Play className="w-3 h-3 fill-current translate-x-0.2" />
            )}
          </button>

          <button className="p-1 text-zinc-400 hover:text-zinc-100" title="Step Forward 1 Frame">
            <ChevronRight className="w-3.5 h-3.5" />
          </button>
          <button className="p-1 text-zinc-400 hover:text-zinc-100" title="Next Keyframe">
            <SkipForward className="w-3 h-3" />
          </button>
          <button
            onClick={() => setIsLoop(!isLoop)}
            className={cn("p-1 transition-colors", isLoop ? "text-[#9333ea]" : "text-zinc-500 hover:text-zinc-300")}
            title="Loop Playback"
          >
            <Repeat className="w-3 h-3" />
          </button>
        </div>

        {/* Right timecode & snapshot */}
        <div className="flex items-center gap-2">
          <div className="px-1.5 py-0.5 rounded bg-[#181922] border border-[#262835] font-mono text-[9.5px] text-zinc-200 font-semibold tracking-wider">
            {timecode}
          </div>
          <button
            className="p-1 text-zinc-400 hover:text-zinc-200"
            title="Grab Still Snapshot"
            onClick={async () => {
              const result = await takeEditorSnapshot();
              showEditorNotice(
                result.ok
                  ? `Snapshot added to media: ${result.fileName}`
                  : `Snapshot failed: ${result.error}`,
              );
            }}
          >
            <Camera className="w-3 h-3" />
          </button>
          <button className="p-1 text-zinc-400 hover:text-zinc-200" title="Viewer Fullscreen">
            <Maximize2 className="w-3 h-3" />
          </button>
        </div>
      </div>
    </div>
  );
}
