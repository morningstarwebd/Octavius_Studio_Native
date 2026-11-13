"use client";

import React, { useCallback } from "react";
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  ChevronFirst,
  ChevronLast,
} from "lucide-react";
import {
  useEnginePlayhead,
  useEngineDuration,
  useEngineDispatch,
  useEngineSelector,
} from "../../engine";
import {
  setPlayhead,
  setPlaying,
} from "../../engine/commands";
import { selectFps, selectActiveClip, selectAllClips, selectSelection } from "../../engine/selectors";
import { driveNativeTransport } from "../../player/native-transport-driver";
import { driveNativeAudio } from "../../player/native-audio-driver";
import { formatTimelineUnit } from "../../utils/format";

/**
 * Compact transport bar for the audio workspace. All transport operations go
 * through the same native drivers the main transport uses. Track-editing
 * (mute/lock/clips/waveforms) lives in the embedded <Timeline audioOnly />.
 */
export function AudioTransportStrip() {
  const dispatch = useEngineDispatch();
  const playhead = useEnginePlayhead();
  const rawDuration = useEngineDuration();
  const duration = Math.max(rawDuration || 10000, 10000);
  const fpsSelector = useEngineSelector(selectFps);
  const fps = typeof fpsSelector === "number" && fpsSelector > 0 ? fpsSelector : 30;
  const isPlaying = useEngineSelector((s) => s.ui?.isPlaying ?? false);
  const selection = useEngineSelector(selectSelection);
  const rawActiveClip = useEngineSelector(selectActiveClip);
  const allClips = useEngineSelector(selectAllClips);

  const activeClip =
    rawActiveClip ??
    (selection.length > 0 ? allClips.find((c) => c.id === selection[0]) : undefined) ??
    allClips.find((c) => c.type === "audio" || (c.details as any)?.hasAudio) ??
    allClips[0] ??
    null;

  const togglePlay = useCallback(() => {
    const next = !isPlaying;
    dispatch(setPlaying(next), { skipHistory: true });
    if (next) {
      void driveNativeTransport({ type: "play" });
      void driveNativeAudio({ type: "play" });
    } else {
      void driveNativeTransport({ type: "pause" });
      void driveNativeAudio({ type: "pause" });
    }
  }, [dispatch, isPlaying]);

  const seek = useCallback(
    (timeMs: number) => {
      const next = Math.max(0, Math.min(duration, timeMs));
      dispatch(setPlayhead(next));
      void driveNativeTransport({ type: "seek", timeMs: next });
      void driveNativeAudio({ type: "seek", timeMs: next });
    },
    [dispatch, duration],
  );

  const step = useCallback((deltaMs: number) => seek(playhead + deltaMs), [seek, playhead]);

  return (
    <div className="h-7 px-3 flex items-center justify-between border-b border-border/30 bg-[#0E1015] shrink-0 text-muted-foreground select-none">
      {/* Active clip pill */}
      <div className="flex items-center gap-2 min-w-0">
        <span className="text-[8.5px] uppercase tracking-wider text-muted-foreground/60 font-semibold">
          Editing Clip
        </span>
        <span className="px-2 py-0.5 rounded bg-[#9B73FF]/15 text-[#B895FF] border border-[#9B73FF]/35 font-medium text-[9px] truncate max-w-[200px]">
          {activeClip ? activeClip.name || `Clip #${String(activeClip.id).slice(0, 6)}` : "No clip selected"}
        </span>
      </div>

      {/* Center transport cluster */}
      <div className="flex items-center gap-1">
        <button onClick={() => seek(0)} title="Go to start" className="p-1 rounded hover:bg-white/5 hover:text-foreground transition-colors">
          <ChevronFirst className="w-3 h-3" />
        </button>
        <button onClick={() => step(-1000 / fps)} title="Back 1 frame" className="p-1 rounded hover:bg-white/5 hover:text-foreground transition-colors">
          <SkipBack className="w-3 h-3" />
        </button>
        <button
          onClick={togglePlay}
          title={isPlaying ? "Pause" : "Play"}
          className="p-1.5 rounded-full bg-[#9B73FF] hover:bg-[#8B5CF6] text-white shadow-[0_0_8px_rgba(155,115,255,0.4)] transition-colors flex items-center justify-center"
        >
          {isPlaying ? <Pause className="w-3 h-3 fill-white" /> : <Play className="w-3 h-3 fill-white ml-px" />}
        </button>
        <button onClick={() => step(1000 / fps)} title="Forward 1 frame" className="p-1 rounded hover:bg-white/5 hover:text-foreground transition-colors">
          <SkipForward className="w-3 h-3" />
        </button>
        <button onClick={() => seek(duration)} title="Go to end" className="p-1 rounded hover:bg-white/5 hover:text-foreground transition-colors">
          <ChevronLast className="w-3 h-3" />
        </button>

        <div className="ml-2 px-1.5 py-0.5 rounded bg-[#171920] border border-white/5 font-mono text-[9px] text-[#B895FF] tabular-nums">
          {formatTimelineUnit(playhead, fps)}
          <span className="text-muted-foreground/40 mx-1">/</span>
          <span className="text-muted-foreground/70">{formatTimelineUnit(duration, fps)}</span>
        </div>
      </div>

      {/* Right format readout (native session facts) */}
      <div className="hidden sm:flex items-center gap-3 text-[8px] font-mono text-muted-foreground/60">
        <span>48.0 kHz</span>
        <span>128 f block</span>
        <span className="text-[#B895FF]/80">Stereo</span>
      </div>
    </div>
  );
}
