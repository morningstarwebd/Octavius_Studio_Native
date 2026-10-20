import { useCallback, useRef } from "react";

/**
 * Returns a throttled version of the given callback that runs at most
 * once per animation frame via requestAnimationFrame.
 *
 * The callback receives the LATEST arguments (not stale closures)
 * so it always processes the most recent input.
 *
 * Usage:
 *   const throttledDispatch = useRafThrottle((value) => {
 *     void dispatchEditorCommand(updateDetails(id, { prop: value }));
 *   });
 *
 *   // In a drag handler:
 *   onValueChange={([v]) => {
 *     setLocalValue(v);                    // instant visual feedback
 *     throttledDispatch(v);                // RAF-throttled engine update
 *   }}
 */
export function useRafThrottle<T extends (...args: any[]) => void>(
  callback: T,
): T {
  const rafRef = useRef<number | null>(null);
  const latestArgs = useRef<any[]>([]);
  const callbackRef = useRef(callback);
  callbackRef.current = callback;

  const throttled = useCallback(
    (...args: any[]) => {
      latestArgs.current = args;
      if (rafRef.current !== null) return; // already scheduled
      rafRef.current = requestAnimationFrame(() => {
        rafRef.current = null;
        callbackRef.current(...latestArgs.current);
      });
    },
    [],
  ) as unknown as T;

  return throttled;
}
