import { useCallback, useRef } from "react";

/**
 * Canonical RAF-throttled callback hook.
 *
 * Runs at most once per animation frame and always receives the LATEST
 * arguments, so a fast drag cannot queue stale engine updates.
 *
 * This is the single shared implementation; the old features-path module is
 * now a re-export so existing imports keep working unchanged.
 */
export function useRafThrottle<A extends unknown[]>(
  callback: (...args: A) => void,
): (...args: A) => void {
  const rafRef = useRef<number | null>(null);
  const latestArgs = useRef<A | null>(null);
  const callbackRef = useRef(callback);
  callbackRef.current = callback;

  return useCallback((...args: A) => {
    latestArgs.current = args;
    if (rafRef.current !== null) return;
    rafRef.current = requestAnimationFrame(() => {
      rafRef.current = null;
      const pending = latestArgs.current;
      if (pending) callbackRef.current(...pending);
    });
  }, []);
}
