/**
 * transport.tsx
 *
 * Playback control bar under the preview in the Color Workspace.
 * Phase 4: playback state and seeking come from the engine store (the native
 * clock's mirror) plus the native transport/audio drivers — the old Remotion
 * PlayerRef polling loop is gone, so the button state follows the same
 * authority the Program Monitor does.
 */
import { useCallback } from "react";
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
  const fpsSelector = useEngineSelector(selectFps);
  const fps = typeof fpsSelector === "number" && fpsSelector > 0 ? fpsSelector : 30;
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
    (deltaMs: number) => {
      const next = Math.max(0, Math.min(duration || 0, playhead + deltaMs));
      dispatch(setPlayhead(next));
      void driveNativeTransport({ type: "seek", timeMs: next });
      void driveNativeAudio({ type: "seek", timeMs: next });
    },
    [dispatch, duration, playhead]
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
