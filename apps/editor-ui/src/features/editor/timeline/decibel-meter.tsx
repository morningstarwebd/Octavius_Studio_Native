"use client";

/**
 * Decibel Meter
 * ─────────────
 * Real-time audio level meter on the right side of the timeline.
 *
 * Source: AudioDataManager → Remotion getAudioData / visualizeAudio (FFT, 512 bins).
 * Computes RMS → decibels → normalized 0–1 fill level. Not random.
 *
 * Rendered as a single continuous gradient bar with a peak-hold line.
 *
 * Performance contract: this component renders ONCE. The rAF loop writes
 * levels straight to element styles (no setState), so a 60fps meter costs
 * zero React renders. The loop also idles when playback is paused — the old
 * version ran 3 setStates/frame even with transport stopped. The previous
 * useCurrentPlayerFrame subscription is gone too: the loop reads the frame
 * from the engine playhead inside the rAF tick, which also removes the
 * per-frame teardown/restart of the rAF chain the old [currentFrame]
 * dependency caused.
 */

import { useEffect, useRef } from "react";
import { audioDataManager } from "../player/lib/audio-data";
import { useAudioMeterFeed } from "../player/lib/use-audio-meter-feed";
import { getRMS, toDecibel, range, clamp } from "../player/items/audio-bars/audio-utils";
import { useEngineSelector } from "../engine/engine-hooks";
import { engineStore } from "../engine/engine-core";
import { readNativePlayheadMs } from "../player/native-playhead-anchor";
import { selectFps } from "../engine/selectors";

const MIN_DB = -60;
const MAX_DB = 0;
const PEAK_HOLD_FRAMES = 30;

export default function DecibelMeter() {
  // Register the timeline's audible clips with audioDataManager — without this
  // feed the manager has no items and the meter reads silence forever.
  useAudioMeterFeed();
  const fps = useEngineSelector(selectFps);
  const isPlaying = useEngineSelector((s) => s.ui?.isPlaying ?? false);

  const fillRef = useRef<HTMLDivElement>(null);
  const peakLineRef = useRef<HTMLDivElement>(null);
  const dbTextRef = useRef<HTMLDivElement>(null);
  const levelRef = useRef(0);
  const peakRef = useRef(0);
  const peakTimerRef = useRef(0);
  const rafRef = useRef<number | null>(null);

  // Latest-value refs so the loop is stable (never torn down/restarted).
  const isPlayingRef = useRef(isPlaying);
  isPlayingRef.current = isPlaying;
  const fpsRef = useRef(fps);
  fpsRef.current = fps;

  useEffect(() => {
    const tick = () => {
      rafRef.current = requestAnimationFrame(tick);

      // Paused → keep the last painted value on screen, do zero work.
      if (!isPlayingRef.current) return;

      // Phase 4: the frame index comes from the native playhead anchor (the
      // clock itself, sampled per animation frame), falling back to the store
      // mirror before the first anchor lands.
      const fpsNow = fpsRef.current || 30;
      const playheadMs =
        readNativePlayheadMs() ?? engineStore.getState().ui?.playheadTime ?? 0;
      const currentFrame = Math.floor((playheadMs / 1000) * fpsNow);

      const fft = audioDataManager.getAudioDataForFrame(currentFrame);
      const rms = getRMS(fft);
      const db = rms > 0 ? toDecibel(rms) : -Infinity;
      const normalized = clamp(range(db, MIN_DB, MAX_DB), 0, 1);
      levelRef.current = normalized;

      // Direct DOM writes — no setState, no React render.
      if (fillRef.current) {
        fillRef.current.style.height = `${normalized * 100}%`;
      }
      if (dbTextRef.current) {
        dbTextRef.current.textContent = rms > 0 ? db.toFixed(1) : "-∞";
      }

      if (normalized >= peakRef.current) {
        peakRef.current = normalized;
        peakTimerRef.current = 0;
        if (peakLineRef.current) {
          peakLineRef.current.style.bottom = `${normalized * 100}%`;
        }
      } else {
        peakTimerRef.current++;
        if (peakTimerRef.current > PEAK_HOLD_FRAMES * (fpsNow / 30)) {
          peakRef.current = normalized;
          peakTimerRef.current = 0;
          if (peakLineRef.current) {
            peakLineRef.current.style.bottom = `${normalized * 100}%`;
          }
        }
      }
    };

    rafRef.current = requestAnimationFrame(tick);
    return () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
    };
  }, []);

  return (
    <div
      className="flex flex-col items-center bg-sidebar border-l-2 border-r border-border h-full w-14 shrink-0 select-none relative shadow-sm"
      style={{ zIndex: 40 }}
    >
      {/* dB readout */}
      <div
        ref={dbTextRef}
        className="text-[9px] font-mono text-muted-foreground mt-2 mb-1.5 tabular-nums"
      >
        -∞
      </div>

      {/* Continuous bar track */}
      <div className="relative w-2 flex-1 rounded-full overflow-hidden bg-white/5 mx-auto">
        {/* Gradient fill — green → yellow → red */}
        <div
          ref={fillRef}
          className="absolute bottom-0 left-0 right-0 transition-[height] duration-[50ms] ease-linear"
          style={{
            height: "0%",
            background:
              "linear-gradient(to top, #22c55e 0%, #22c55e 50%, #eab308 75%, #ef4444 100%)",
          }}
        />

        {/* Peak hold line */}
        <div
          ref={peakLineRef}
          className="absolute left-0 right-0 h-[2px] bg-white/70 transition-[bottom] duration-100"
          style={{ bottom: "0%" }}
        />
      </div>

      {/* Scale labels */}
      <div className="absolute top-8 bottom-2 right-0.5 flex flex-col justify-between pointer-events-none">
        <span className="text-[7px] text-muted-foreground/40">0</span>
        <span className="text-[7px] text-muted-foreground/40">-30</span>
        <span className="text-[7px] text-muted-foreground/40">-60</span>
      </div>
    </div>
  );
}
