import { useCallback, useEffect, useRef } from "react";

/**
 * Delta-time visual ticker. A1/A4 rule: this SCHEDULES visual updates only —
 * it is never the authoritative clock for media playback (Rust owns that).
 *
 * Deltas outside 0 < dt < 0.1s are discarded (tab switches, first frame).
 */
export function useRafTicker(
  active: boolean,
  onTick: (deltaSeconds: number) => void,
): void {
  const lastTimeRef = useRef(0);
  const frameRef = useRef(0);
  const tickRef = useRef(onTick);
  tickRef.current = onTick;

  const loop = useCallback((timestamp: number) => {
    if (lastTimeRef.current === 0) lastTimeRef.current = timestamp;
    const dt = (timestamp - lastTimeRef.current) / 1000;
    lastTimeRef.current = timestamp;
    if (dt > 0 && dt < 0.1) tickRef.current(dt);
    frameRef.current = requestAnimationFrame(loop);
  }, []);

  useEffect(() => {
    if (!active) return;
    lastTimeRef.current = 0;
    frameRef.current = requestAnimationFrame(loop);
    return () => {
      if (frameRef.current) cancelAnimationFrame(frameRef.current);
      frameRef.current = 0;
    };
  }, [active, loop]);
}
