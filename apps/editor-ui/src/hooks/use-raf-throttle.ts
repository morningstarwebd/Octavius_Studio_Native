import { useMemo, useRef } from "react";

/**
 * Returns a throttled version of the given callback that runs at most
 * once per animation frame, always receiving the LATEST arguments.
 *
 * AUDIT FIX: exposes `cancel()` so callers can drop a queued frame at
 * gesture end / unmount (the original genie-panel and divider did this).
 */
export interface Throttled<A extends unknown[]> {
  (...args: A): void;
  cancel(): void;
}

export function useRafThrottle<A extends unknown[]>(
  callback: (...args: A) => void,
): Throttled<A> {
  const rafRef = useRef<number | null>(null);
  const latestArgs = useRef<A | null>(null);
  const callbackRef = useRef(callback);
  callbackRef.current = callback;

  return useMemo(() => {
    const throttled = ((...args: A) => {
      latestArgs.current = args;
      if (rafRef.current !== null) return;
      rafRef.current = requestAnimationFrame(() => {
        rafRef.current = null;
        const pending = latestArgs.current;
        if (pending) callbackRef.current(...pending);
      });
    }) as Throttled<A>;
    throttled.cancel = () => {
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };
    return throttled;
  }, []);
}
