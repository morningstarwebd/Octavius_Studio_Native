import { useEffect, type MutableRefObject, type RefObject } from "react";

/**
 * RAF-coalesced scroll sync for canvas overlays.
 *
 * Reads the live `scrollLeft` once per animation frame and redraws only when
 * it moved by at least 0.5px from the last drawn value. Cancels any pending
 * frame on cleanup. Shared by the timeline ruler and the preview render bar.
 */
export function useRafScrollSync(
  elementRef: RefObject<HTMLElement | null> | undefined,
  lastDrawnScrollLeftRef: MutableRefObject<number>,
  draw: (scrollLeft: number) => void,
): void {
  useEffect(() => {
    const el = elementRef?.current;
    if (!el) return;

    let rafId: number | null = null;
    const onScroll = () => {
      if (rafId !== null) return;
      rafId = requestAnimationFrame(() => {
        rafId = null;
        const actual = el.scrollLeft;
        if (Math.abs(actual - lastDrawnScrollLeftRef.current) < 0.5) return;
        draw(actual);
      });
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      el.removeEventListener("scroll", onScroll);
      if (rafId !== null) {
        cancelAnimationFrame(rafId);
        rafId = null;
      }
    };
  }, [elementRef, lastDrawnScrollLeftRef, draw]);
}
