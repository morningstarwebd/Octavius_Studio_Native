import { useEffect, useRef } from "react";

/**
 * Async frame capture with in-flight protection and stale-sequence rejection.
 *
 * `mode: "raf"` and `mode: "interval"` are deliberately separate workloads —
 * a slow capture must not share or block another animation's clock.
 */
export interface ScopeCaptureResult<T> {
  value: T;
  sequence?: number | null;
  /** false = no usable frame (e.g. no native surface). */
  valid?: boolean;
}

export interface ScopeCaptureOptions<T> {
  sample: () => Promise<ScopeCaptureResult<T>>;
  onFrame: (value: T) => void;
  mode?: "raf" | "interval";
  intervalMs?: number;
  enabled?: boolean;
}

export function useScopeCapture<T>(options: ScopeCaptureOptions<T>): void {
  const optionsRef = useRef(options);
  optionsRef.current = options;

  const mode = options.mode ?? "raf";
  const intervalMs = options.intervalMs ?? 100;
  const enabled = options.enabled ?? true;

  useEffect(() => {
    if (!enabled) return;
    let running = true;
    let inflight = false;
    let lastSequence: number | null = null;
    let rafId = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const schedule = () => {
      if (!running) return;
      if (mode === "interval") timer = setTimeout(tick, intervalMs);
      else rafId = requestAnimationFrame(tick);
    };

    const tick = () => {
      if (!running) return;
      if (!inflight) {
        inflight = true;
        void (async () => {
          try {
            const result = await optionsRef.current.sample();
            if (!running) return;
            if (result.valid === false) return;
            const seq = result.sequence;
            if (seq !== null && seq !== undefined && seq === lastSequence) return;
            lastSequence = seq ?? null;
            optionsRef.current.onFrame(result.value);
          } finally {
            inflight = false;
          }
        })();
      }
      schedule();
    };

    // AUDIT FIX: sample immediately on mount, then schedule. The original
    // gallery loop called poll() before its first setTimeout; delaying the
    // first frame by a full interval was a silent behavior change.
    if (mode === "interval") tick();
    else rafId = requestAnimationFrame(tick);

    return () => {
      running = false;
      if (timer !== undefined) clearTimeout(timer);
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, [mode, intervalMs, enabled]);
}
