import { useEffect, useRef } from "react";

/**
 * Periodic meter sampling — own lifecycle, no extra throttling.
 *
 * AUDIT FIX: removed the in-flight guard (the original meter poll had none,
 * and suppressing overlapping slow samples reduced the effective sample rate).
 * The `isActive()` guard lets callers avoid state writes after unmount.
 */
export interface MeterFrameOptions {
  sample: (isActive: () => boolean) => Promise<void> | void;
  mode?: "raf" | "interval";
  intervalMs?: number;
  enabled?: boolean;
}

export function useMeterFrame(options: MeterFrameOptions): void {
  const optionsRef = useRef(options);
  optionsRef.current = options;

  const mode = options.mode ?? "interval";
  const intervalMs = options.intervalMs ?? 120;
  const enabled = options.enabled ?? true;

  useEffect(() => {
    if (!enabled) return;
    let running = true;
    let rafId = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const schedule = () => {
      if (!running) return;
      if (mode === "interval") timer = setTimeout(tick, intervalMs);
      else rafId = requestAnimationFrame(tick);
    };

    const tick = () => {
      if (!running) return;
      void Promise.resolve(optionsRef.current.sample(() => running));
      schedule();
    };

    // Original meter used setInterval with no immediate poll — preserve that.
    if (mode === "interval") timer = setTimeout(tick, intervalMs);
    else rafId = requestAnimationFrame(tick);
    return () => {
      running = false;
      if (timer !== undefined) clearTimeout(timer);
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, [mode, intervalMs, enabled]);
}
