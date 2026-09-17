/**
 * transport.tsx
 *
 * Playback control bar under the preview in the Color Workspace.
 * Wires to the engine'"'"'s playerRef + setPlayhead / seekPlayer.
 */
import { useCallback, useEffect, useState } from "react";
import {
  useEnginePlayhead,
  useEngineDuration,
  useEngineDispatch,
  usePlayerRef,
  useEngineSelector,
} from "../../engine";
import { setPlayhead, seekPlayer } from "../../engine/commands";
import { selectFps } from "../../engine/selectors";
import { formatTimelineUnit } from "../../utils/format";
import {
  SkipBack,
  ChevronFirst,
  ChevronLast,
  Play,
  Pause,
  SkipForward,
  Camera,
  Maximize2,
  Minimize2,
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
  const playerRef = usePlayerRef();
  const fpsSelector = useEngineSelector(selectFps);
  const fps = typeof fpsSelector === "number" && fpsSelector > 0 ? fpsSelector : 30;
  const [playing, setPlaying] = useState(false);

  // Subscribe to player playing state
  useEffect(() => {
    let raf = 0;
    const tick = () => {
      const p = playerRef as unknown as { isPlaying?: () => boolean } | null;
      if (p && typeof p.isPlaying === "function") {
        setPlaying(p.isPlaying());
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playerRef]);

  const togglePlay = useCallback(() => {
    const p = playerRef as unknown as
      | { play?: () => void; pause?: () => void }
      | null;
    if (!p) return;
    if (playing) p.pause?.();
    else p.play?.();
  }, [playerRef, playing]);

  const step = useCallback(
    (deltaMs: number) => {
      const next = Math.max(0, Math.min(duration || 0, playhead + deltaMs));
      dispatch(setPlayhead(next));
      if (playerRef) seekPlayer(Math.round((next / 1000) * fps));
    },
    [dispatch, duration, fps, playhead, playerRef]
  );

  return (
    <div className="flex items-center justify-between gap-2 px-2 py-1 border-t border-border/40 bg-card/40 text-[10px]">
      <div className="flex items-center gap-1">
        <button
          onClick={() => step(-1000)}
          className="p-1 rounded text-muted-foreground hover:text-foreground"
          title="Previous marker"
        >
          <ChevronFirst className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => step(-1000 / fps)}
          className="p-1 rounded text-muted-foreground hover:text-foreground"
          title="Step back 1 frame"
        >
          <SkipBack className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={togglePlay}
          className={cn(
            "p-1.5 rounded-full border",
            playing
              ? "border-primary text-primary bg-primary/10"
              : "border-border/60 text-foreground hover:bg-accent/30"
          )}
          title={playing ? "Pause" : "Play"}
        >
          {playing ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
        </button>
        <button
          onClick={() => step(1000 / fps)}
          className="p-1 rounded text-muted-foreground hover:text-foreground"
          title="Step forward 1 frame"
        >
          <SkipForward className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => step(1000)}
          className="p-1 rounded text-muted-foreground hover:text-foreground"
          title="Next marker"
        >
          <ChevronLast className="w-3.5 h-3.5" />
        </button>
        <button
          className="p-1 rounded text-muted-foreground hover:text-foreground"
          title="Snapshot"
        >
          <Camera className="w-3.5 h-3.5" />
        </button>
      </div>
      <div className="font-mono tabular-nums text-foreground">
        {formatTimelineUnit(playhead, fps)}
      </div>
      <div className="flex items-center gap-1">
        <button
          onClick={() => onFullscreenChange?.(!fullscreen)}
          className="p-1 rounded text-muted-foreground hover:text-foreground"
          title={fullscreen ? "Exit fullscreen" : "Fullscreen"}
        >
          {fullscreen ? (
            <Minimize2 className="w-3.5 h-3.5" />
          ) : (
            <Maximize2 className="w-3.5 h-3.5" />
          )}
        </button>
      </div>
    </div>
  );
}
