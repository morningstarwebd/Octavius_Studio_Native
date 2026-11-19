"use client";

import React, { useCallback } from "react";
import {
  useEnginePlayhead,
  useEngineDuration,
  useEngineDispatch,
  useEngineSelector,
} from "../../engine";
import { setPlayhead, setPlaying } from "../../engine/commands";
import { selectFps } from "../../engine/selectors";
import { driveNativeTransport } from "../../player/native-transport-driver";
import { driveNativeAudio } from "../../player/native-audio-driver";
import { formatTimelineUnit } from "../../utils/format";
import {
  SkipBack,
  SkipForward,
  Play,
  Pause,
  Repeat,
  Camera,
  Maximize2,
  Minimize2,
  Share2,
  ChevronLeft,
  ChevronRight,
} from "lucide-react";
import { cn } from "@/lib/utils";

interface TransportProps {
  onFullscreenChange?: (fullscreen: boolean) => void;
  fullscreen?: boolean;
}

export function Transport({ onFullscreenChange, fullscreen }: TransportProps) {
  const playhead = useEnginePlayhead();
  const duration = useEngineDuration();
  const dispatch = useEngineDispatch();
  const fpsSelector = useEngineSelector(selectFps);
  const fps = typeof fpsSelector === "number" && fpsSelector > 0 ? fpsSelector : 24;
  const playing = useEngineSelector((state) => state.ui?.isPlaying ?? false);

  const togglePlay = useCallback(() => {
    const next = !playing;
    dispatch(setPlaying(next), { skipHistory: true });
    if (next) {
      void driveNativeTransport({ type: "play" });
      void driveNativeAudio({ type: "play" });
    } else {
      void driveNativeTransport({ type: "pause" });
      void driveNativeAudio({ type: "pause" });
    }
  }, [dispatch, playing]);

  const step = useCallback(
    (direction: -1 | 1) => {
      const frameDurationMs = 1000 / fps;
      const target = Math.max(0, Math.min(duration || 0, (playhead || 0) + direction * frameDurationMs));
      dispatch(setPlayhead(target));
      void driveNativeTransport({ type: "seek", timeMs: target });
      void driveNativeAudio({ type: "seek", timeMs: target });
    },
    [dispatch, duration, fps, playhead]
  );

  return (
    <div className="flex items-center justify-between px-3 py-1.5 border-t border-[#23252b] bg-[#12141a] text-[10px] select-none flex-shrink-0">
      {/* Left: Share/Export */}
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          className="p-1 rounded text-zinc-400 hover:text-white hover:bg-[#1f212a] transition-colors"
          title="Export / Share Frame"
        >
          <Share2 className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Center: Playback Transport */}
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => step(-1)}
          className="p-1 rounded text-zinc-400 hover:text-white transition-colors"
          title="Previous Frame"
        >
          <SkipBack className="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onClick={() => step(-1)}
          className="p-1 rounded text-zinc-400 hover:text-white transition-colors"
          title="Step Back"
        >
          <ChevronLeft className="w-3.5 h-3.5" />
        </button>

        {/* Play / Pause circular button */}
        <button
          type="button"
          onClick={togglePlay}
          className="w-7 h-7 rounded-full bg-white hover:bg-zinc-200 text-black flex items-center justify-center shadow-lg transition-transform hover:scale-105 active:scale-95"
          title={playing ? "Pause (Space)" : "Play (Space)"}
        >
          {playing ? <Pause className="w-3.5 h-3.5 fill-black" /> : <Play className="w-3.5 h-3.5 fill-black ml-0.5" />}
        </button>

        <button
          type="button"
          onClick={() => step(1)}
          className="p-1 rounded text-zinc-400 hover:text-white transition-colors"
          title="Step Forward"
        >
          <ChevronRight className="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onClick={() => step(1)}
          className="p-1 rounded text-zinc-400 hover:text-white transition-colors"
          title="Next Frame"
        >
          <SkipForward className="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          className="p-1 rounded text-zinc-400 hover:text-white transition-colors ml-1"
          title="Loop Playback"
        >
          <Repeat className="w-3 h-3" />
        </button>
      </div>

      {/* Right: Timecode + Snapshot Camera + Fullscreen */}
      <div className="flex items-center gap-2">
        <span className="font-mono text-[10px] text-zinc-200 bg-[#0a0b0f] px-1.5 py-0.5 rounded border border-[#232530] tabular-nums">
          {formatTimelineUnit(playhead || 0, fps)}
        </span>

        <button
          type="button"
          className="p-1 rounded text-zinc-400 hover:text-white hover:bg-[#1f212a] transition-colors"
          title="Take Snapshot"
        >
          <Camera className="w-3.5 h-3.5" />
        </button>

        {onFullscreenChange && (
          <button
            type="button"
            onClick={() => onFullscreenChange(!fullscreen)}
            className="p-1 rounded text-zinc-400 hover:text-white hover:bg-[#1f212a] transition-colors"
            title={fullscreen ? "Exit Fullscreen" : "Fullscreen"}
          >
            {fullscreen ? <Minimize2 className="w-3.5 h-3.5" /> : <Maximize2 className="w-3.5 h-3.5" />}
          </button>
        )}
      </div>
    </div>
  );
}
